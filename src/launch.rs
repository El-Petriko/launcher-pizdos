use crate::game::Game;
use std::collections::BTreeMap;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};

pub struct Cmd {
    pub program: String,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
    pub cwd: PathBuf,
}

pub fn which(name: &str) -> bool {
    crate::proton::which(name)
}

pub fn build_command(g: &Game, proton_path: &Path) -> Cmd {
    let mut g = g.clone();
    g.prefix = crate::game::expand_tilde(&g.prefix);
    g.exe = crate::game::expand_tilde(&g.exe);
    let g = &g;
    let mut env: Vec<(String, String)> = vec![
        ("WINEPREFIX".into(), g.prefix.clone()),
        ("PROTONPATH".into(), proton_path.display().to_string()),
        ("GAMEID".into(), g.game_id.clone()),
    ];
    // only with the NVIDIA driver loaded: __GLX_VENDOR_LIBRARY_NAME=nvidia breaks OpenGL on AMD/Intel-only machines
    if g.prime && (cfg!(test) || Path::new("/proc/driver/nvidia").exists()) {
        for (k, v) in [("__NV_PRIME_RENDER_OFFLOAD", "1"), ("__GLX_VENDOR_LIBRARY_NAME", "nvidia"), ("__VK_LAYER_NV_optimus", "NVIDIA_only")] {
            env.push((k.into(), v.into()));
        }
    }
    if let Some(d) = &g.dll_overrides {
        env.push(("WINEDLLOVERRIDES".into(), d.clone()));
    }
    env.extend(g.env.iter().map(|(k, v)| (k.clone(), v.clone())));
    if g.mangohud {
        env.push(("MANGOHUD".into(), "1".into()));
    }
    let mut args = vec![g.exe.clone()];
    args.extend(g.args.iter().cloned());
    if g.gamemode {
        args.insert(0, "umu-run".into());
        return Cmd { program: "gamemoderun".into(), args, env, cwd: g.cwd() };
    }
    Cmd { program: "umu-run".into(), args, env, cwd: g.cwd() }
}

/// Running games: start (unix secs) and process group id (= pid of its `umu-run`; None if adopted).
static RUNNING: std::sync::Mutex<BTreeMap<String, (u64, Option<i32>)>> = std::sync::Mutex::new(BTreeMap::new());

pub fn is_running(slug: &str) -> bool {
    RUNNING.lock().unwrap().contains_key(slug)
}

/// (slug, start) of every running game, own or adopted.
pub fn running() -> Vec<(String, u64)> {
    RUNNING.lock().unwrap().iter().map(|(s, (t, _))| (s.clone(), *t)).collect()
}

fn norm(p: &str) -> String {
    crate::game::expand_tilde(p).trim_end_matches('/').to_string()
}

/// Err (Romanian message) if `slug` already runs or a running game shares its prefix.
/// `info` maps a slug to (name, prefix).
pub fn check_can_start(slug: &str, running: &[String], info: impl Fn(&str) -> Option<(String, String)>) -> Result<(), String> {
    if running.iter().any(|s| s == slug) {
        return Err("jocul rulează deja".into());
    }
    let Some((_, prefix)) = info(slug) else { return Ok(()) };
    for (name, p) in running.iter().filter_map(|s| info(s)) {
        if norm(&p) == norm(&prefix) {
            return Err(format!("rulează deja {name} (prefix comun)"));
        }
    }
    Ok(())
}

/// Adopts games a previous launcher left running: markers whose prefix is still `alive`.
/// Each gets a watcher thread that, once the prefix dies, books the session, drops the marker
/// and calls `on_end(slug, secs)`.
pub fn adopt(
    state: &Path,
    prefix_of: impl Fn(&str) -> Option<String>,
    alive: impl Fn(&str) -> bool + Send + Clone + 'static,
    on_end: impl Fn(&str, u64) + Send + Clone + 'static,
    poll: std::time::Duration,
) {
    for e in std::fs::read_dir(state.join("running")).into_iter().flatten().flatten() {
        let slug = e.file_name().to_string_lossy().into_owned();
        let Some(prefix) = prefix_of(&slug).filter(|p| alive(p)) else { continue };
        let Some(start) = std::fs::read_to_string(e.path()).ok().and_then(|t| t.split(' ').next()?.parse::<u64>().ok()) else { continue };
        match RUNNING.lock().unwrap().entry(slug.clone()) {
            std::collections::btree_map::Entry::Occupied(_) => continue, // already tracked
            std::collections::btree_map::Entry::Vacant(v) => v.insert((start, None)),
        };
        let (state, alive, on_end, marker) = (state.to_path_buf(), alive.clone(), on_end.clone(), e.path());
        std::thread::spawn(move || {
            while alive(&prefix) {
                std::thread::sleep(poll);
            }
            let secs = crate::state::now().saturating_sub(start);
            let _ = crate::state::add_session_at(&state, &slug, start, secs);
            let _ = std::fs::remove_file(marker);
            RUNNING.lock().unwrap().remove(&slug);
            on_end(&slug, secs);
        });
    }
}

fn proton_of(g: &Game) -> Result<PathBuf, String> {
    if !which("umu-run") {
        return Err("umu-run lipsește: instalează umu-launcher".into());
    }
    crate::proton::resolve(&g.proton)
}

/// Exit code of each game's last run (-1 if killed by a signal).
static LAST_EXIT: std::sync::Mutex<BTreeMap<String, i32>> = std::sync::Mutex::new(BTreeMap::new());

pub fn last_exit(slug: &str) -> Option<i32> {
    LAST_EXIT.lock().unwrap().get(slug).copied()
}

fn command(c: &Cmd) -> std::process::Command {
    let mut p = std::process::Command::new(&c.program);
    p.args(&c.args).envs(c.env.iter().map(|(k, v)| (k, v))).current_dir(&c.cwd).stdin(std::process::Stdio::null());
    p
}

/// Runs the game, logging to `<state>/logs/<slug>/<ts>.log`; returns seconds played and the log path.
/// A marker `<state>/running/<slug>` ("<start> <log>") lives while it runs, so `state::recover` can book it if we die.
pub fn run(slug: &str, g: &Game, state: &Path) -> Result<(u64, PathBuf), String> {
    let proton = proton_of(g)?;
    let c = build_command(g, &proton);
    let ld = state.join("logs").join(slug);
    std::fs::create_dir_all(&ld).map_err(|e| e.to_string())?;
    let (start, lp) = (crate::state::now(), ld.join(format!("{}.log", crate::state::now())));
    let mut log = std::fs::File::create(&lp).map_err(|e| e.to_string())?;
    if proton.file_name().is_some_and(|n| n != g.proton.as_str()) {
        use std::io::Write;
        let _ = writeln!(log, "avertisment: Proton '{}' lipsește, folosesc {}", g.proton, proton.display());
    }
    let t = std::time::Instant::now();
    let mut child = command(&c)
        .process_group(0)
        .stdout(log.try_clone().map_err(|e| e.to_string())?)
        .stderr(log)
        .spawn()
        .map_err(|e| format!("{}: {e}", c.program))?;
    let marker = state.join("running").join(slug);
    let _ = std::fs::create_dir_all(marker.parent().unwrap());
    let _ = std::fs::write(&marker, format!("{start} {}", lp.display()));
    RUNNING.lock().unwrap().insert(slug.into(), (start, Some(child.id() as i32)));
    let r = child.wait();
    RUNNING.lock().unwrap().remove(slug);
    let _ = std::fs::remove_file(marker); // always, or the game would stay "running"
    let st = r.map_err(|e| e.to_string())?;
    LAST_EXIT.lock().unwrap().insert(slug.into(), st.code().unwrap_or(-1));
    let secs = t.elapsed().as_secs();
    crate::state::add_session_at(state, slug, start, secs).map_err(|e| e.to_string())?;
    Ok((secs, lp))
}

/// Kills the game's wine processes, then SIGTERMs its process group (if known) and SIGKILLs it after 5 s;
/// `run` or the adoption watcher then ends. Returns at once.
pub fn stop(slug: &str, g: &Game) -> Result<(), String> {
    let pgid = RUNNING.lock().unwrap().get(slug).ok_or("jocul nu rulează")?.1;
    let ws = proton_of(g).map(|p| p.join("files/bin/wineserver")).ok().filter(|p| p.exists()).unwrap_or("wineserver".into());
    let prefix = crate::game::expand_tilde(&g.prefix);
    std::thread::spawn(move || {
        let _ = std::process::Command::new(ws).arg("-k").env("WINEPREFIX", prefix).status();
        let Some(pgid) = pgid else { return };
        unsafe { libc::kill(-pgid, libc::SIGTERM) };
        for _ in 0..50 {
            std::thread::sleep(std::time::Duration::from_millis(100));
            if unsafe { libc::kill(-pgid, 0) } != 0 {
                return; // group gone (reaped by `run`)
            }
        }
        unsafe { libc::kill(-pgid, libc::SIGKILL) };
    });
    Ok(())
}

/// `winecfg` (under the game's env), `winetricks` (on its prefix) or `folder` (exe's directory); detached.
pub fn prefix_tool(g: &Game, tool: &str) -> Result<(), String> {
    let mut p = match tool {
        "winecfg" => {
            let mut c = build_command(g, &proton_of(g)?);
            c.args = vec!["winecfg".into()];
            command(&c)
        }
        "winetricks" => {
            let mut p = std::process::Command::new("winetricks");
            p.env("WINEPREFIX", &g.prefix);
            p
        }
        "folder" => {
            let mut p = std::process::Command::new("xdg-open");
            p.arg(Path::new(&g.exe).parent().unwrap_or(Path::new("/")));
            p
        }
        _ => return Err(format!("unealtă necunoscută: {tool}")),
    };
    let mut ch = p.stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().map_err(|e| format!("{tool}: {e}"))?;
    std::thread::spawn(move || {
        let _ = ch.wait();
    });
    Ok(())
}

/// Last `n` lines of a file ("" if unreadable).
pub fn tail(p: &Path, n: usize) -> String {
    let s = std::fs::read_to_string(p).unwrap_or_default();
    let l: Vec<&str> = s.lines().collect();
    l[l.len().saturating_sub(n)..].join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    fn get<'a>(c: &'a Cmd, k: &str) -> Option<&'a str> {
        c.env.iter().rev().find(|(a, _)| a == k).map(|(_, v)| v.as_str())
    }
    #[test]
    fn prime_on() {
        let mut g = crate::game::sample();
        g.env.insert("GAMEID".into(), "umu-9".into());
        let c = build_command(&g, Path::new("/p/GE"));
        assert_eq!(c.program, "umu-run");
        assert_eq!(c.args, ["/g/t/t.exe", "-a"]);
        assert_eq!(c.cwd, PathBuf::from("/g/t"));
        assert_eq!(get(&c, "PROTONPATH"), Some("/p/GE"));
        assert_eq!(get(&c, "__NV_PRIME_RENDER_OFFLOAD"), Some("1"));
        assert_eq!(get(&c, "WINEDLLOVERRIDES"), Some("d=n"));
        assert_eq!(get(&c, "GAMEID"), Some("umu-9")); // game.env wins (last)
    }
    #[test]
    fn prime_off() {
        let mut g = crate::game::sample();
        g.prime = false;
        g.dll_overrides = None;
        let c = build_command(&g, Path::new("/p/GE"));
        assert_eq!(get(&c, "__NV_PRIME_RENDER_OFFLOAD"), None);
        assert_eq!(get(&c, "WINEDLLOVERRIDES"), None);
        assert_eq!(get(&c, "WINEPREFIX"), Some("/g/p"));
    }
    #[test]
    fn mangohud_gamemode() {
        let mut g = crate::game::sample();
        g.mangohud = true;
        g.gamemode = true;
        let c = build_command(&g, Path::new("/p/GE"));
        assert_eq!((c.program.as_str(), get(&c, "MANGOHUD")), ("gamemoderun", Some("1")));
        assert_eq!(c.args, ["umu-run", "/g/t/t.exe", "-a"]);
        g.gamemode = false;
        assert_eq!(build_command(&g, Path::new("/p/GE")).program, "umu-run");
    }
    fn info(s: &str) -> Option<(String, String)> {
        let p = match s { "a" | "b" => "/p/x/", "c" => "/p/y", _ => return None };
        Some((s.to_uppercase(), p.into()))
    }
    #[test]
    fn start_conflicts() {
        let r = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(check_can_start("a", &r(&["a"]), info), Err("jocul rulează deja".into()));
        assert_eq!(check_can_start("b", &r(&["c", "a"]), info), Err("rulează deja A (prefix comun)".into()));
        assert_eq!(check_can_start("b", &r(&["c"]), info), Ok(()));
        assert_eq!(check_can_start("b", &[], info), Ok(()));
    }
    #[test]
    fn adopts_and_books() {
        let d = std::env::temp_dir().join(format!("lpz-adopt-{}", std::process::id()));
        std::fs::create_dir_all(d.join("running")).unwrap();
        let start = crate::state::now() - 100;
        for s in ["ad-live", "ad-dead"] {
            std::fs::write(d.join("running").join(s), format!("{start} /x.log")).unwrap();
        }
        let up = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
        let (up2, (tx, rx)) = (up.clone(), std::sync::mpsc::channel());
        adopt(
            &d,
            |s| Some(format!("/pre/{s}")),
            move |p| p.ends_with("live") && up2.load(std::sync::atomic::Ordering::SeqCst),
            move |s, secs| tx.send((s.to_string(), secs)).unwrap(),
            std::time::Duration::from_millis(10),
        );
        assert_eq!(running(), [("ad-live".to_string(), start)]);
        assert!(is_running("ad-live") && !is_running("ad-dead"));
        up.store(false, std::sync::atomic::Ordering::SeqCst);
        let (s, secs) = rx.recv_timeout(std::time::Duration::from_secs(5)).unwrap();
        assert_eq!((s.as_str(), (100..103).contains(&secs)), ("ad-live", true));
        std::thread::sleep(std::time::Duration::from_millis(50));
        assert!(!is_running("ad-live") && !d.join("running/ad-live").exists());
        assert!(d.join("running/ad-dead").exists());
        assert_eq!(crate::state::load(&d)["ad-live"].sessions[0].0, start);
        std::fs::remove_dir_all(&d).ok();
    }
    #[test]
    fn tilde_expanded() {
        let mut g = crate::game::sample();
        (g.prefix, g.exe) = ("~/p".into(), "~/g/t.exe".into());
        let c = build_command(&g, Path::new("/p/GE"));
        let h = crate::game::home().display().to_string();
        assert_eq!((get(&c, "WINEPREFIX"), c.args[0].as_str()), (Some(format!("{h}/p").as_str()), format!("{h}/g/t.exe").as_str()));
    }
    #[test]
    fn tail_lines() {
        let p = std::env::temp_dir().join(format!("lpz-tail-{}", std::process::id()));
        std::fs::write(&p, "a\nb\nc\n").unwrap();
        assert_eq!(tail(&p, 2), "b\nc");
        std::fs::remove_file(p).ok();
    }
}
