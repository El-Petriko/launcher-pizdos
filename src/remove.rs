//! Removing a game: sizes shown in the confirm dialog and the deletion itself (pure, paths passed in).
use crate::{game, state};
use std::path::{Path, PathBuf};

#[derive(serde::Serialize, Debug, PartialEq)]
pub struct Sizes {
    /// Path deleted by the checkbox; None = not deletable, see `*_why`.
    pub prefix: Option<String>,
    pub prefix_bytes: u64,
    pub prefix_why: Option<String>,
    pub folder: Option<String>,
    pub folder_bytes: u64,
    pub folder_why: Option<String>,
}

fn dir_size(p: &Path) -> u64 {
    let Ok(m) = std::fs::symlink_metadata(p) else { return 0 };
    if m.is_dir() {
        std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| dir_size(&e.path())).sum()
    } else {
        m.len()
    }
}

/// Candidate install folders, widest first: `~/Games/<X>`, `~/Games/<X>/<Y>`, … down to the exe's dir
/// (exe outside `~/Games`: only its dir).
fn candidates(exe: &Path, home: &Path) -> Vec<PathBuf> {
    let (games, Some(parent)) = (home.join("Games"), exe.parent()) else { return vec![] };
    match parent.strip_prefix(&games) {
        Ok(r) if r.components().count() > 0 => r.components().scan(games.clone(), |p, c| Some(p.join(c)).inspect(|n| *p = n.clone())).collect(),
        _ => vec![parent.to_path_buf()],
    }
}

/// Dirs that must never be deleted: XDG user dirs (from `user-dirs.dirs`, plus the standard names), `~/.config`, `~/.local`.
fn protected(home: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = ["Desktop", "Documents", "Downloads", "Music", "Pictures", "Videos", "Public", "Templates", ".config", ".local"].iter().map(|n| home.join(n)).collect();
    let rc = std::fs::read_to_string(home.join(".config/user-dirs.dirs")).unwrap_or_default();
    for l in rc.lines().filter(|l| l.starts_with("XDG_")) {
        if let Some(d) = l.split_once('=').map(|x| x.1.trim().trim_matches('"')).and_then(|d| d.strip_prefix("$HOME/")) {
            v.push(home.join(d));
        }
    }
    v
}

/// True if `p` is a mount point (its device differs from its parent's).
fn is_mount(p: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    match (std::fs::metadata(p), p.parent().map(std::fs::metadata)) {
        (Ok(a), Some(Ok(b))) => a.dev() != b.dev(),
        _ => false,
    }
}

fn forbidden(p: &Path, home: &Path) -> bool {
    let prot = protected(home);
    let bad = |p: &Path| home.starts_with(p) || p == home.join("Games") || p == home.join("Games/prefixes") || prot.iter().any(|d| d == p);
    bad(p) || is_mount(p) || p.canonicalize().is_ok_and(|c| bad(&c) || c.parent().is_none())
}

/// Widest install folder of `slug` that holds no other game (exe or prefix), is not inside another
/// game's exe dir and does not hold its own prefix; Err = why none is safe.
fn folder_pick(config: &Path, home: &Path, slug: &str) -> Result<PathBuf, String> {
    let all = game::load_all(config);
    let g = &all.iter().find(|(s, _)| s == slug).ok_or("jocul nu există")?.1;
    let exe = Path::new(&g.exe);
    if !exe.exists() {
        return Err(format!("exe-ul lipsește: {}", g.exe));
    }
    let others: Vec<_> = all.iter().filter(|(s, _)| s != slug).map(|(_, o)| o).collect();
    let mut why = String::from("folder interzis");
    for f in candidates(exe, home) {
        let hit = others.iter().find(|o| {
            Path::new(&o.exe).starts_with(&f) || Path::new(&o.prefix).starts_with(&f) || Path::new(&o.exe).parent().is_some_and(|d| !forbidden(d, home) && f.starts_with(d)) || f.starts_with(&o.prefix)
        });
        why = match hit {
            Some(o) => format!("{} e folosit și de {}", f.display(), o.name),
            None if Path::new(&g.prefix).starts_with(&f) => format!("{} conține prefixul jocului", f.display()),
            None if forbidden(&f, home) => format!("{} e un folder interzis", f.display()),
            None => return Ok(f),
        };
    }
    Err(why)
}

/// Prefix dir of `slug` if it exists and no other game shares it; Err = why not.
fn prefix_pick(config: &Path, home: &Path, slug: &str) -> Result<PathBuf, String> {
    let all = game::load_all(config);
    let p = PathBuf::from(&all.iter().find(|(s, _)| s == slug).ok_or("jocul nu există")?.1.prefix);
    let shared: Vec<&str> = all.iter().filter(|(s, o)| s != slug && Path::new(&o.prefix) == p).map(|(_, o)| o.name.as_str()).collect();
    if !shared.is_empty() {
        return Err(format!("{} e folosit și de {}", p.display(), shared.join(", ")));
    }
    if !p.exists() {
        return Err(format!("{} nu există", p.display()));
    }
    match forbidden(&p, home) {
        true => Err(format!("{} e un folder interzis", p.display())),
        false => Ok(p),
    }
}

pub fn folder_of(config: &Path, home: &Path, slug: &str) -> Option<PathBuf> {
    folder_pick(config, home, slug).ok()
}

pub fn prefix_of(config: &Path, home: &Path, slug: &str) -> Option<PathBuf> {
    prefix_pick(config, home, slug).ok()
}

pub fn sizes(config: &Path, home: &Path, slug: &str) -> Sizes {
    let (p, f) = (prefix_pick(config, home, slug), folder_pick(config, home, slug));
    Sizes {
        prefix_bytes: p.as_deref().map_or(0, dir_size),
        folder_bytes: f.as_deref().map_or(0, dir_size),
        prefix_why: p.as_ref().err().cloned(),
        folder_why: f.as_ref().err().cloned(),
        prefix: p.ok().map(|p| p.display().to_string()),
        folder: f.ok().map(|p| p.display().to_string()),
    }
}

fn rm(p: &Path) -> Result<(), String> {
    let r = match std::fs::symlink_metadata(p) {
        Ok(m) if m.is_dir() => std::fs::remove_dir_all(p),
        Ok(_) => std::fs::remove_file(p),
        Err(_) => return Ok(()), // already gone
    };
    r.map_err(|e| format!("{}: {e}", p.display()))
}

/// Order: prefix, folder, covers/logs/running/state, toml last.
pub fn remove(config: &Path, state_dir: &Path, home: &Path, slug: &str, prefix: bool, folder: bool) -> Result<(), String> {
    let toml = config.join("games").join(format!("{slug}.toml"));
    if !toml.exists() {
        return Err(format!("{}: jocul nu există", toml.display()));
    }
    let p = if prefix { Some(prefix_of(config, home, slug).ok_or("prefixul nu poate fi șters în siguranță")?) } else { None };
    let f = if folder { Some(folder_of(config, home, slug).ok_or("folderul nu poate fi șters în siguranță")?) } else { None };
    for d in p.iter().chain(&f) {
        rm(d)?;
    }
    for dir in ["covers", "heroes", "logos"] {
        for e in ["png", "jpg", "jpeg", "webp"] {
            rm(&config.join(dir).join(format!("{slug}.{e}")))?;
        }
    }
    rm(&state_dir.join("logs").join(slug))?;
    rm(&state_dir.join("running").join(slug))?;
    let mut st = state::load(state_dir);
    if st.remove(slug).is_some() {
        let path = state_dir.join("state.toml");
        std::fs::write(&path, toml::to_string(&st).map_err(|e| e.to_string())?).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    rm(&toml)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn mk(name: &str) -> (PathBuf, PathBuf, PathBuf, PathBuf) {
        let root = std::env::temp_dir().join(format!("lpz-rm-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let (cfg, st, home) = (root.join("cfg"), root.join("st"), root.join("home"));
        fs::create_dir_all(&home).unwrap();
        (root, cfg, st, home)
    }
    fn add(cfg: &Path, slug: &str, exe: &Path, prefix: &Path) {
        fs::create_dir_all(exe.parent().unwrap()).unwrap();
        fs::write(exe, "xx").unwrap();
        fs::create_dir_all(prefix).unwrap();
        fs::write(prefix.join("f"), "yyy").unwrap();
        let mut g = game::sample();
        g.exe = exe.display().to_string();
        g.prefix = prefix.display().to_string();
        game::save(cfg, slug, &g).unwrap();
    }

    #[test]
    fn folder_rule() {
        let (root, cfg, st, home) = mk("rule");
        let _ = &st;
        // under Games -> ~/Games/<X>
        add(&cfg, "a", &home.join("Games/A/bin/a.exe"), &home.join("Games/prefixes/a"));
        assert_eq!(folder_of(&cfg, &home, "a"), Some(home.join("Games/A")));
        assert_eq!(sizes(&cfg, &home, "a").folder_bytes, 2);
        assert_eq!(sizes(&cfg, &home, "a").prefix_bytes, 3);
        // outside Games -> parent dir
        add(&cfg, "b", &home.join("elsewhere/b/b.exe"), &home.join("Games/prefixes/b"));
        assert_eq!(folder_of(&cfg, &home, "b"), Some(home.join("elsewhere/b")));
        // shared prefix -> prefix None
        add(&cfg, "c", &home.join("Games/C/c.exe"), &home.join("Games/prefixes/a"));
        assert_eq!(prefix_of(&cfg, &home, "a"), None);
        assert_eq!(prefix_of(&cfg, &home, "b"), Some(home.join("Games/prefixes/b")));
        // exe directly in home -> folder is home -> None
        add(&cfg, "h", &home.join("h.exe"), &home.join("Games/prefixes/h"));
        assert_eq!(folder_of(&cfg, &home, "h"), None);
        // exe directly in ~/Games -> None
        add(&cfg, "g", &home.join("Games/g.exe"), &home.join("Games/prefixes/g"));
        assert_eq!(folder_of(&cfg, &home, "g"), None);
        // nested in another game's folder -> None
        add(&cfg, "n", &home.join("elsewhere/b/sub/n.exe"), &home.join("Games/prefixes/n"));
        assert_eq!(folder_of(&cfg, &home, "n"), None);
        assert_eq!(folder_of(&cfg, &home, "b"), None);
        // folder contains own prefix -> None
        add(&cfg, "p", &home.join("P/p.exe"), &home.join("P/pfx"));
        assert_eq!(folder_of(&cfg, &home, "p"), None);
        // copies side by side under one folder, shared prefix -> each copy's own dir, prefix kept
        add(&cfg, "s1", &home.join("Games/S/modded/s.exe"), &home.join("Games/prefixes/s"));
        add(&cfg, "s2", &home.join("Games/S/clean/s.exe"), &home.join("Games/prefixes/s"));
        assert_eq!(folder_of(&cfg, &home, "s2"), Some(home.join("Games/S/clean")));
        let sz = sizes(&cfg, &home, "s2");
        assert!(sz.prefix.is_none() && sz.prefix_why.unwrap().contains("folosit și de"));
        assert!(sz.folder_why.is_none());
        assert!(sizes(&cfg, &home, "n").folder_why.unwrap().contains("folosit și de"));
        // missing exe -> None
        fs::remove_file(home.join("Games/A/bin/a.exe")).unwrap();
        assert_eq!(folder_of(&cfg, &home, "a"), None);
        assert!(sizes(&cfg, &home, "a").folder_why.unwrap().starts_with("exe-ul lipsește"));
        assert!(remove(&cfg, &st, &home, "h", false, true).is_err());
        fs::remove_dir_all(root).ok();
    }

    #[test]
    fn protected_dirs() {
        let (root, cfg, _, home) = mk("prot");
        fs::create_dir_all(home.join(".config")).unwrap();
        fs::write(home.join(".config/user-dirs.dirs"), "XDG_DOWNLOAD_DIR=\"$HOME/Descarcari\"\nXDG_MUSIC_DIR=\"$HOME/Muzica\"\n").unwrap();
        for d in ["Desktop", "Documents", "Downloads", "Music", "Pictures", "Videos", "Public", "Templates", ".config", ".local", "Descarcari", "Muzica"] {
            assert!(forbidden(&home.join(d), &home), "{d}");
        }
        for d in ["/", "/home", "/proc", "/dev"] {
            assert!(forbidden(Path::new(d), &home), "{d}");
        }
        assert!(is_mount(Path::new("/proc")) && !is_mount(&home));
        assert!(!forbidden(&home.join("Games/A"), &home) && !forbidden(&home.join("Descarcari/g"), &home));
        // a game whose only candidate folder is a protected dir is refused
        add(&cfg, "d", &home.join("Downloads/d.exe"), &home.join("Games/prefixes/d"));
        assert_eq!(folder_of(&cfg, &home, "d"), None);
        add(&cfg, "e", &home.join("Descarcari/e.exe"), &home.join("Descarcari"));
        assert_eq!(prefix_of(&cfg, &home, "e"), None);
        fs::remove_dir_all(root).ok();
    }

    #[test]
    fn remove_cleans_one_game() {
        let (root, cfg, st, home) = mk("rm");
        add(&cfg, "a", &home.join("Games/A/a.exe"), &home.join("Games/prefixes/a"));
        add(&cfg, "b", &home.join("Games/B/b.exe"), &home.join("Games/prefixes/b"));
        for f in ["covers/a.png", "heroes/a.jpg", "logos/a.png", "covers/b.png", "logos/b.png"] {
            fs::create_dir_all(cfg.join(f).parent().unwrap()).unwrap();
            fs::write(cfg.join(f), "i").unwrap();
        }
        fs::create_dir_all(st.join("logs/a")).unwrap();
        fs::write(st.join("logs/a/1.log"), "l").unwrap();
        fs::create_dir_all(st.join("running")).unwrap();
        fs::write(st.join("running/a"), "1 x").unwrap();
        state::add_session(&st, "a", 10).unwrap();
        state::add_session(&st, "b", 20).unwrap();

        remove(&cfg, &st, &home, "a", true, true).unwrap();
        assert!(!cfg.join("games/a.toml").exists() && !cfg.join("covers/a.png").exists() && !cfg.join("heroes/a.jpg").exists() && !cfg.join("logos/a.png").exists());
        assert!(!home.join("Games/A").exists() && !home.join("Games/prefixes/a").exists());
        assert!(!st.join("logs/a").exists() && !st.join("running/a").exists());
        let s = state::load(&st);
        assert!(!s.contains_key("a") && s.contains_key("b"));
        assert!(cfg.join("games/b.toml").exists() && cfg.join("covers/b.png").exists() && cfg.join("logos/b.png").exists() && home.join("Games/B/b.exe").exists());
        assert!(home.join("Games/prefixes/b/f").exists());
        fs::remove_dir_all(root).ok();
    }
}
