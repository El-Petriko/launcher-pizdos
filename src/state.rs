use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
pub struct Entry {
    pub playtime_secs: u64,
    pub last_played: u64,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub favorite: bool,
    /// (start unix, secs) of sessions since this was added; older playtime lives only in `playtime_secs`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sessions: Vec<(u64, u64)>,
}

pub type State = BTreeMap<String, Entry>;

pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Messages (Romanian) about data that could not be read; keyed so a fixed problem disappears on the next scan.
static PROBLEMS: std::sync::Mutex<BTreeMap<String, String>> = std::sync::Mutex::new(BTreeMap::new());

pub fn set_problem(key: &str, msg: Option<String>) {
    if msg.is_none() && key.ends_with('/') {
        PROBLEMS.lock().unwrap_or_else(|e| e.into_inner()).retain(|k, _| !k.starts_with(key));
        return;
    }
    let mut p = PROBLEMS.lock().unwrap_or_else(|e| e.into_inner());
    match msg {
        Some(m) => p.insert(key.to_string(), m),
        None => p.remove(key),
    };
}

/// Current data problems (corrupt state, broken game TOMLs), for the UI.
pub fn problems() -> Vec<String> {
    PROBLEMS.lock().unwrap_or_else(|e| e.into_inner()).values().cloned().collect()
}

/// Runs `f` holding an exclusive flock on `<dir>/state.lock` (blocks other threads and processes).
fn locked<T>(dir: &Path, f: impl FnOnce() -> std::io::Result<T>) -> std::io::Result<T> {
    use std::os::fd::AsRawFd;
    std::fs::create_dir_all(dir)?;
    let lock = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(dir.join("state.lock"))?;
    if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX) } != 0 {
        return Err(std::io::Error::last_os_error());
    }
    f() // lock released when `lock` is closed
}

/// `schema_version` is a top-level scalar next to the per-game tables; absent = 1.
fn parse(s: &str) -> Option<State> {
    let mut t: toml::Table = toml::from_str(s).ok()?;
    t.remove("schema_version");
    t.try_into().ok()
}

pub fn load(dir: &Path) -> State {
    if !dir.join("state.toml").exists() {
        return State::new();
    }
    locked(dir, || Ok(load_raw(dir))).unwrap_or_else(|_| load_raw(dir))
}

fn load_raw(dir: &Path) -> State {
    let path = dir.join("state.toml");
    let key = format!("state:{}", dir.display());
    let Ok(txt) = std::fs::read_to_string(&path) else { return State::new() };
    if let Some(s) = parse(&txt) {
        set_problem(&key, None);
        return s;
    }
    let kept = dir.join(format!("state.toml.corrupt-{}", now()));
    let _ = std::fs::rename(&path, &kept);
    let name = kept.display();
    match std::fs::read_to_string(dir.join("state.toml.bak")).ok().and_then(|t| parse(&t)) {
        Some(s) => {
            set_problem(&key, Some(format!("state.toml era corupt; am recuperat din state.toml.bak (poate lipsesc ultimele sesiuni). Fișierul stricat: {name}")));
            s
        }
        None => {
            set_problem(&key, Some(format!("state.toml era corupt și backup-ul nu a ajutat; timpul de joc a fost resetat. Fișierul stricat: {name}")));
            State::new()
        }
    }
}

#[cfg(test)]
pub fn add_session(dir: &Path, slug: &str, secs: u64) -> std::io::Result<()> {
    add_session_at(dir, slug, now().saturating_sub(secs), secs)
}

pub fn add_session_at(dir: &Path, slug: &str, start: u64, secs: u64) -> std::io::Result<()> {
    locked(dir, || {
        let mut s = load_raw(dir);
        let e = s.entry(slug.to_string()).or_default();
        e.playtime_secs += secs;
        e.last_played = e.last_played.max(start + secs);
        e.sessions.push((start, secs));
        save(dir, &s)
    })
}

/// True if some process of ours has `WINEPREFIX=<prefix>` in its environment (the game is still up).
pub fn prefix_alive(prefix: &str) -> bool {
    let needle = format!("WINEPREFIX={prefix}\0").into_bytes();
    std::fs::read_dir("/proc").into_iter().flatten().flatten().any(|p| {
        std::fs::read(p.path().join("environ")).is_ok_and(|b| b.windows(needle.len()).any(|w| w == needle.as_slice()))
    })
}

/// Turns leftover `<dir>/running/<slug>` markers (launcher died mid-game) into sessions.
pub fn recover(dir: &Path) {
    let cfg = crate::game::config_dir();
    recover_with(dir, |slug| crate::game::load_all(&cfg).into_iter().find(|(s, _)| s == slug).map(|(_, g)| g.prefix));
}

fn recover_with(dir: &Path, prefix_of: impl Fn(&str) -> Option<String>) {
    for e in std::fs::read_dir(dir.join("running")).into_iter().flatten().flatten() {
        let slug = e.file_name().to_string_lossy().into_owned();
        if crate::launch::is_running(&slug) || prefix_of(&slug).is_some_and(|p| prefix_alive(&p)) {
            continue;
        }
        let txt = std::fs::read_to_string(e.path()).unwrap_or_default();
        if let Some((start, log)) = txt.trim().split_once(' ') {
            if let Ok(start) = start.parse::<u64>() {
                let end = std::fs::metadata(log).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(start, |d| d.as_secs());
                let _ = add_session_at(dir, &slug, start, end.saturating_sub(start));
            }
        }
        let _ = std::fs::remove_file(e.path());
    }
}

fn save(dir: &Path, s: &State) -> std::io::Result<()> {
    use std::io::Write;
    std::fs::create_dir_all(dir)?;
    let txt = format!("schema_version = 1\n{}", toml::to_string(s).map_err(std::io::Error::other)?);
    let (path, tmp) = (dir.join("state.toml"), dir.join("state.toml.tmp"));
    let mut f = std::fs::File::create(&tmp)?;
    f.write_all(txt.as_bytes())?;
    f.sync_all()?;
    if path.exists() {
        std::fs::copy(&path, dir.join("state.toml.bak"))?;
    }
    std::fs::rename(&tmp, &path)
}

/// Flip the favorite flag of `slug`; returns the new value.
pub fn toggle_favorite(dir: &Path, slug: &str) -> std::io::Result<bool> {
    locked(dir, || {
        let mut s = load_raw(dir);
        let e = s.entry(slug.to_string()).or_default();
        e.favorite = !e.favorite;
        let v = e.favorite;
        save(dir, &s)?;
        Ok(v)
    })
}

/// Seconds played per UTC day for the last `days` days (oldest first, last = today); a session counts
/// on the day it started. One game: `per_day(std::iter::once(&e), ..)`; all: `per_day(state.values(), ..)`.
pub fn per_day<'a>(entries: impl IntoIterator<Item = &'a Entry>, now: u64, days: usize) -> Vec<u64> {
    buckets(entries, now, days, 1)
}

/// Same as `per_day` but in blocks of 7 days ending today.
pub fn per_week<'a>(entries: impl IntoIterator<Item = &'a Entry>, now: u64, weeks: usize) -> Vec<u64> {
    buckets(entries, now, weeks, 7)
}

fn buckets<'a>(entries: impl IntoIterator<Item = &'a Entry>, now: u64, n: usize, span: u64) -> Vec<u64> {
    let (today, mut out) = (now / 86400, vec![0; n]);
    for &(start, secs) in entries.into_iter().flat_map(|e| &e.sessions) {
        let ago = today.saturating_sub(start / 86400) / span;
        if start / 86400 <= today && (ago as usize) < n {
            out[n - 1 - ago as usize] += secs;
        }
    }
    out
}

pub fn fmt_playtime(secs: u64) -> String {
    let (h, m) = (secs / 3600, secs % 3600 / 60);
    if h > 0 { format!("{h}h {m}m") } else { format!("{m}m") }
}

/// UTC date YYYY-MM-DD, or "niciodată" for 0.
pub fn fmt_date(ts: u64) -> String {
    if ts == 0 {
        return "niciodată".into();
    }
    let z = (ts / 86400) as i64 + 719468;
    let era = z / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + (m <= 2) as i64;
    format!("{y:04}-{m:02}-{d:02}")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn playtime_fmt() {
        assert_eq!(fmt_playtime(3 * 3600 + 12 * 60 + 5), "3h 12m");
        assert_eq!(fmt_playtime(59), "0m");
        assert_eq!(fmt_playtime(720), "12m");
    }
    #[test]
    fn date_fmt() {
        assert_eq!(fmt_date(0), "niciodată");
        assert_eq!(fmt_date(1_796_515_200), "2026-12-06");
    }
    #[test]
    fn accumulates() {
        let d = std::env::temp_dir().join(format!("lpz-state-{}", std::process::id()));
        add_session(&d, "a", 60).unwrap();
        add_session(&d, "a", 90).unwrap();
        let s = load(&d);
        std::fs::remove_dir_all(&d).ok();
        assert_eq!(s["a"].playtime_secs, 150);
        assert!(s["a"].last_played > 0);
    }
    #[test]
    fn recovers_dead_sessions() {
        let d = std::env::temp_dir().join(format!("lpz-rec-{}", std::process::id()));
        std::fs::create_dir_all(d.join("running")).unwrap();
        let log = d.join("g.log");
        std::fs::write(&log, "x").unwrap();
        let end = std::fs::metadata(&log).unwrap().modified().unwrap().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
        std::fs::write(d.join("running/dead"), format!("{} {}", end - 100, log.display())).unwrap();
        recover_with(&d, |_| None);
        let s = load(&d);
        assert_eq!((s["dead"].playtime_secs, s["dead"].sessions[0]), (100, (end - 100, 100)));
        assert!(!d.join("running/dead").exists());
        // a live prefix (our own env has PATH, not WINEPREFIX; fake one via a child) is left alone
        let mut c = std::process::Command::new("sleep").arg("5").env("WINEPREFIX", "/lpz/live").spawn().unwrap();
        std::fs::write(d.join("running/live"), format!("{} {}", end - 50, log.display())).unwrap();
        recover_with(&d, |_| Some("/lpz/live".into()));
        c.kill().ok();
        c.wait().ok();
        let left = d.join("running/live").exists();
        std::fs::remove_dir_all(&d).ok();
        assert!(left);
    }
    #[test]
    fn favorite_toggle_and_compat() {
        let d = std::env::temp_dir().join(format!("lpz-fav-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("state.toml"), "[old]\nplaytime_secs = 5\nlast_played = 7\n").unwrap();
        let s = load(&d);
        assert_eq!((s["old"].playtime_secs, s["old"].favorite, s["old"].sessions.len()), (5, false, 0));
        assert!(toggle_favorite(&d, "old").unwrap());
        add_session(&d, "old", 60).unwrap();
        let t = std::fs::read_to_string(d.join("state.toml")).unwrap();
        assert!(t.contains("favorite = true"));
        assert!(!toggle_favorite(&d, "old").unwrap());
        let s = load(&d);
        std::fs::remove_dir_all(&d).ok();
        assert!(!s["old"].favorite && s["old"].sessions.len() == 1 && s["old"].sessions[0].1 == 60);
        assert!(!toml::to_string(&s).unwrap().contains("favorite"));
    }
    fn tmp(n: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("lpz-{n}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    #[test]
    fn corrupt_state_uses_backup() {
        let d = tmp("corrupt");
        add_session(&d, "zz-corrupt", 60).unwrap();
        add_session(&d, "zz-corrupt", 40).unwrap(); // .bak now holds the 60s version
        assert!(d.join("state.toml.bak").exists());
        assert!(std::fs::read_to_string(d.join("state.toml")).unwrap().starts_with("schema_version = 1"));
        std::fs::write(d.join("state.toml"), "[[[broken").unwrap();
        let s = load(&d);
        assert_eq!(s["zz-corrupt"].playtime_secs, 60);
        let kept: Vec<_> = std::fs::read_dir(&d).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("state.toml.corrupt-")).collect();
        assert_eq!(kept.len(), 1);
        assert_eq!(std::fs::read_to_string(kept[0].path()).unwrap(), "[[[broken");
        assert!(problems().iter().any(|p| p.contains("recuperat din state.toml.bak")));
        // no usable backup: empty state, still reported
        std::fs::write(d.join("state.toml"), "[[[broken").unwrap();
        std::fs::write(d.join("state.toml.bak"), "also broken [").unwrap();
        assert!(load(&d).is_empty());
        assert!(problems().iter().any(|p| p.contains("backup-ul nu a ajutat")));
        std::fs::remove_dir_all(&d).ok();
    }
    #[test]
    fn old_file_without_schema_version() {
        let d = tmp("schema");
        std::fs::write(d.join("state.toml"), "[a]\nplaytime_secs = 5\nlast_played = 7\n").unwrap();
        assert_eq!(load(&d)["a"].playtime_secs, 5);
        std::fs::write(d.join("state.toml"), "schema_version = 1\n[a]\nplaytime_secs = 6\nlast_played = 7\n").unwrap();
        assert_eq!(load(&d)["a"].playtime_secs, 6);
        std::fs::remove_dir_all(&d).ok();
    }
    #[test]
    fn parallel_sessions_not_lost() {
        let d = tmp("par");
        let hs: Vec<_> = (0..4).map(|_| { let d = d.clone(); std::thread::spawn(move || for i in 0..15 { add_session_at(&d, "a", 1000 + i, 1).unwrap() }) }).collect();
        hs.into_iter().for_each(|h| h.join().unwrap());
        let s = load(&d);
        std::fs::remove_dir_all(&d).ok();
        assert_eq!((s["a"].sessions.len(), s["a"].playtime_secs), (60, 60));
    }
    #[test]
    fn day_and_week_buckets() {
        let now = 100 * 86400 + 500;
        let e = |v: &[(u64, u64)]| Entry { sessions: v.to_vec(), ..Default::default() };
        let a = e(&[(100 * 86400 + 10, 60), (99 * 86400, 30), (93 * 86400, 7), (90 * 86400, 1), (101 * 86400, 9)]);
        let b = e(&[(100 * 86400, 5)]);
        assert_eq!(per_day([&a], now, 3), vec![0, 30, 60]);
        assert_eq!(per_day([&a, &b], now, 3), vec![0, 30, 65]);
        assert_eq!(per_day([&a], now, 0), Vec::<u64>::new());
        // week 0 = days 94..=100, week 1 = 87..=93
        assert_eq!(per_week([&a], now, 2), vec![7 + 1, 90]);
        assert_eq!(per_week([&a], now, 1), vec![90]);
    }
}
