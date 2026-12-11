use std::path::Path;

/// Rulează installerul în prefix; așteaptă și procesele rămase în prefix.
pub fn run_setup(slug: &str, prefix: &Path, proton: &Path, setup_exe: &Path, state: &Path) -> Result<(), String> {
    std::fs::create_dir_all(prefix).map_err(|e| e.to_string())?;
    let ld = state.join("logs").join(slug);
    std::fs::create_dir_all(&ld).map_err(|e| e.to_string())?;
    let log = std::fs::File::create(ld.join(format!("setup-{}.log", crate::state::now()))).map_err(|e| e.to_string())?;
    let mut cmd = std::process::Command::new("umu-run");
    cmd.arg(setup_exe).env("WINEPREFIX", prefix).env("PROTONPATH", proton).env("GAMEID", "umu-0");
    if let Some(d) = setup_exe.parent() {
        cmd.current_dir(d);
    }
    crate::install::run_tracked(slug, &mut cmd, Some(log), false)?;
    let mut told = false;
    while prefix_busy(prefix) {
        if !told {
            println!("aștept să se închidă procesele din prefix...");
            told = true;
        }
        if crate::install::is_cancelled(slug) {
            return Err("Instalare anulată".into());
        }
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
    Ok(())
}

/// True dacă vreun proces (altul decât noi) are WINEPREFIX=prefix în environ.
pub fn prefix_busy(prefix: &Path) -> bool {
    let want = prefix.to_string_lossy();
    let want = want.trim_end_matches('/');
    let me = std::process::id().to_string();
    let Ok(rd) = std::fs::read_dir("/proc") else { return false };
    rd.flatten().any(|e| {
        let name = e.file_name();
        let Some(n) = name.to_str().filter(|n| n.bytes().all(|b| b.is_ascii_digit()) && *n != me) else { return false };
        std::fs::read(format!("/proc/{n}/environ")).is_ok_and(|b| {
            b.split(|&c| c == 0)
                .any(|kv| kv.strip_prefix(b"WINEPREFIX=").is_some_and(|v| v.strip_suffix(b"/").unwrap_or(v) == want.as_bytes()))
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn busy_while_child_runs() {
        let base = std::env::temp_dir().join(format!("setup-test-{}", std::process::id()));
        let mine = base.join("a");
        let mut child = std::process::Command::new("sleep").arg("3").env("WINEPREFIX", &mine).spawn().unwrap();
        // Until the child execs, its /proc environ is still ours (no WINEPREFIX): wait for it.
        let t = std::time::Instant::now();
        while !prefix_busy(&mine) && t.elapsed().as_millis() < 1000 {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(prefix_busy(&mine));
        assert!(prefix_busy(Path::new(&format!("{}/", mine.display()))));
        assert!(!prefix_busy(&base.join("b")));
        child.kill().unwrap();
        child.wait().unwrap();
        assert!(!prefix_busy(&mine));
    }
}

/// Parses `<slug> <path> [--name N] [--proton V]`.
fn args<'a>(a: &[&'a str], usage: &str) -> Result<(&'a str, &'a str, Option<String>, Option<String>), String> {
    let (mut pos, mut name, mut proton) = (vec![], None, None);
    let mut it = a.iter();
    while let Some(&x) = it.next() {
        match x {
            "--name" | "--proton" => {
                let v = it.next().ok_or(format!("{x} cere o valoare"))?.to_string();
                if x == "--name" { name = Some(v) } else { proton = Some(v) }
            }
            _ => pos.push(x),
        }
    }
    let [slug, p] = pos[..] else { return Err(format!("folosire: {usage}")) };
    Ok((slug, p, name, proton))
}

/// Everything needed to create an entry once the user has picked the game's exe from `cands`.
pub struct Prep {
    pub name: String,
    pub prefix: std::path::PathBuf,
    pub proton: String,
    pub cands: Vec<crate::findexe::Cand>,
}

/// `setup <slug> <setup.exe|.msi>`: runs any installer in a fresh prefix, then asks which exe is the game.
pub fn setup_cmd(config: &Path, a: &[&str]) -> Result<(), String> {
    let (slug, exe, name, proton) = args(a, "launcher-pizdos setup <slug> <setup.exe> [--name N] [--proton V]")?;
    println!("pornesc installerul; treci prin el ca pe Windows (lasă calea implicită C:\\... dacă nu ai motiv)");
    finish(config, slug, prep_setup(config, slug, exe, name, proton)?)
}

/// Runs the installer under Proton in `~/Games/prefixes/<slug>` and lists the exes it left behind.
pub fn prep_setup(config: &Path, slug: &str, exe: &str, name: Option<String>, proton: Option<String>) -> Result<Prep, String> {
    no_entry(config, slug)?;
    let exe = std::fs::canonicalize(exe).map_err(|e| format!("{exe}: {e}"))?;
    let proton = proton.or_else(crate::install::newest_proton).ok_or("niciun GE-Proton găsit; dă --proton")?;
    let prefix = crate::game::home().join("Games/prefixes").join(slug);
    let before: std::collections::HashSet<_> = crate::findexe::exes(&prefix).into_iter().collect();
    run_setup(slug, &prefix, &crate::proton::resolve(&proton)?, &exe, &crate::game::state_dir())?;
    let name = name.unwrap_or_else(|| slug.to_string());
    let cands = crate::findexe::candidates(&[prefix.join("drive_c")], Some(&prefix), &before, &name);
    Ok(Prep { name, prefix, proton, cands })
}

/// `add <slug> <folder>`: entry for a game that is already installed (in a prefix or anywhere).
pub fn add_cmd(config: &Path, a: &[&str]) -> Result<(), String> {
    let (slug, dir, name, proton) = args(a, "launcher-pizdos add <slug> <folder> [--name N] [--proton V]")?;
    finish(config, slug, prep_add(config, slug, dir, name, proton)?)
}

pub fn prep_add(config: &Path, slug: &str, dir: &str, name: Option<String>, proton: Option<String>) -> Result<Prep, String> {
    no_entry(config, slug)?;
    let dir = std::fs::canonicalize(dir).map_err(|e| format!("{dir}: {e}"))?;
    let proton = proton.or_else(crate::install::newest_proton).ok_or("niciun GE-Proton găsit; dă --proton")?;
    // inside an existing prefix (…/drive_c/…): reuse it, else a new one for the game
    let prefix = dir.ancestors().find(|p| p.join("drive_c").is_dir()).map(Path::to_path_buf).unwrap_or_else(|| crate::game::home().join("Games/prefixes").join(slug));
    let name = name.unwrap_or_else(|| dir.file_name().map_or(slug.to_string(), |n| n.to_string_lossy().into_owned()));
    let cands = crate::findexe::candidates(&[dir], Some(&prefix), &Default::default(), &name);
    Ok(Prep { name, prefix, proton, cands })
}

fn no_entry(config: &Path, slug: &str) -> Result<(), String> {
    match config.join("games").join(format!("{slug}.toml")).exists() {
        true => Err(format!("jocul '{slug}' există deja")),
        false => Ok(()),
    }
}

/// Lets the user pick the exe (Enter = first), saves the entry, fetches artwork.
pub(crate) fn finish(config: &Path, slug: &str, p: Prep) -> Result<(), String> {
    let c = &p.cands;
    if c.is_empty() {
        return Err("niciun .exe găsit; adaugă jocul cu `add <slug> <folder>` după ce știi unde e".into());
    }
    println!("\nexecutabile găsite:");
    for (i, x) in c.iter().enumerate() {
        println!("  {}. {}  ({})", i + 1, x.path.display(), x.why);
    }
    let i = loop {
        print!("care e jocul? [1] ");
        let _ = std::io::Write::flush(&mut std::io::stdout());
        let mut s = String::new();
        std::io::stdin().read_line(&mut s).map_err(|e| e.to_string())?;
        match s.trim() {
            "" => break 0,
            t => match t.parse::<usize>() {
                Ok(n) if (1..=c.len()).contains(&n) => break n - 1,
                _ => println!("scrie un număr între 1 și {}", c.len()),
            },
        }
    };
    println!("{slug}: adăugat ({})", c[i].path.display());
    println!("coperți: {}", create(config, slug, &p.name, &p.prefix, &p.proton, &c[i].path)?);
    Ok(())
}

/// Recomputes `exe_alts` of a saved game (roots: its install folder, else the exe's dir; plus the prefix shortcuts),
/// saves the entry and returns the list.
pub fn rescan(config: &Path, slug: &str) -> Result<Vec<String>, String> {
    let (_, mut g) = crate::game::load_all(config).into_iter().find(|(s, _)| s == slug).ok_or(format!("joc necunoscut: {slug}"))?;
    let exe = std::path::PathBuf::from(&g.exe);
    let root = crate::remove::folder_of(config, &crate::game::home(), slug).or_else(|| exe.parent().map(Path::to_path_buf)).unwrap_or_default();
    let all = crate::findexe::candidates(&[root], Some(Path::new(&g.prefix)), &Default::default(), &g.name);
    g.exe_alts = all.into_iter().map(|c| c.path).filter(|p| *p != exe).map(|p| p.display().to_string()).collect();
    crate::game::save(config, slug, &g).map_err(|e| e.to_string())?;
    Ok(g.exe_alts)
}

/// Saves a fresh entry, then tries SteamGridDB; returns the artwork outcome (an error there is not fatal).
pub fn create(config: &Path, slug: &str, name: &str, prefix: &Path, proton: &str, exe: &Path) -> Result<String, String> {
    let g = crate::game::Game {
        name: name.into(),
        exe: exe.display().to_string(),
        cwd: None,
        prefix: prefix.display().to_string(),
        proton: proton.into(),
        game_id: "umu-0".into(),
        args: vec![],
        env: Default::default(),
        prime: true,
        dll_overrides: None,
        sgdb_id: None,
        mangohud: false,
        gamemode: false,
        exe_alts: vec![],
        logo_scale: 1.0,
    };
    crate::game::save(config, slug, &g).map_err(|e| e.to_string())?;
    let _ = rescan(config, slug);
    Ok(crate::sgdb::one_slug(config, slug).unwrap_or_else(|e| e))
}

#[cfg(test)]
mod alts_tests {
    #[test]
    fn rescan_excludes_current_exe() {
        let d = std::env::temp_dir().join(format!("lpz-alts-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let dir = d.join("elsewhere/g");
        std::fs::create_dir_all(&dir).unwrap();
        for f in ["game.exe", "game_dx9.exe", "editor.exe"] {
            std::fs::write(dir.join(f), vec![0u8; 100]).unwrap();
        }
        let mut g = crate::game::sample();
        g.exe = dir.join("game.exe").display().to_string();
        g.prefix = d.join("pfx").display().to_string();
        crate::game::save(&d, "g", &g).unwrap();
        let alts = super::rescan(&d, "g").unwrap();
        assert_eq!(alts.len(), 2, "{alts:?}");
        assert!(!alts.contains(&g.exe) && alts.iter().all(|a| a.ends_with(".exe")));
        assert_eq!(crate::game::load_all(&d)[0].1.exe_alts, alts); // saved
        std::fs::remove_dir_all(&d).ok();
    }
}
