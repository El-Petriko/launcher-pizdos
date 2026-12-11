use crate::game::{self, Game};
use std::collections::BTreeMap;
use std::collections::{HashMap, HashSet};
use std::io::{Read, Write};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, OnceLock};

const CANCELLED: &str = "Instalare anulată";
/// slug -> process group of the tool it is running now; slugs asked to cancel.
static PGIDS: Mutex<Option<HashMap<String, i32>>> = Mutex::new(None);
static CANCEL: Mutex<Option<HashSet<String>>> = Mutex::new(None);
/// Set by the GUI: receives (slug, last useful output line).
static PROGRESS: OnceLock<Box<dyn Fn(&str, &str) + Send + Sync>> = OnceLock::new();

pub fn set_progress(f: impl Fn(&str, &str) + Send + Sync + 'static) {
    let _ = PROGRESS.set(Box::new(f));
}

pub fn is_cancelled(slug: &str) -> bool {
    cancelled(slug)
}

fn cancelled(slug: &str) -> bool {
    CANCEL.lock().unwrap().get_or_insert_default().contains(slug)
}

/// Kills the tool the install of `slug` is running (whole process group) and makes the install fail with "Instalare anulată".
pub fn cancel(slug: &str) {
    CANCEL.lock().unwrap().get_or_insert_default().insert(slug.into());
    if let Some(g) = PGIDS.lock().unwrap().get_or_insert_default().get(slug) {
        unsafe { libc::killpg(*g, libc::SIGKILL) };
    }
}

/// App exit: no tool of any install outlives us.
pub fn kill_all() {
    for g in PGIDS.lock().unwrap().get_or_insert_default().values() {
        unsafe { libc::killpg(*g, libc::SIGKILL) };
    }
}

/// Runs `cmd` in its own process group (so `cancel` can kill it and its children), stdout+stderr merged into
/// `log` and, throttled, into the progress event. `echo`: also to our stdout (CLI).
pub fn run_tracked(slug: &str, cmd: &mut Command, mut log: Option<std::fs::File>, echo: bool) -> Result<std::process::ExitStatus, String> {
    if cancelled(slug) {
        return Err(CANCELLED.into());
    }
    let (mut rd, wr) = std::io::pipe().map_err(|e| e.to_string())?;
    cmd.process_group(0).stdin(Stdio::null()).stdout(wr.try_clone().map_err(|e| e.to_string())?).stderr(wr);
    let spawned = cmd.spawn();
    cmd.stdout(Stdio::null()).stderr(Stdio::null()); // drops our copies of the pipe's write end, else the read below never ends
    let mut ch = spawned.map_err(|e| format!("{:?}: {e}", cmd.get_program()))?;
    let pgid = ch.id() as i32;
    PGIDS.lock().unwrap().get_or_insert_default().insert(slug.into(), pgid);
    if cancelled(slug) {
        unsafe { libc::killpg(pgid, libc::SIGKILL) };
    }
    let (mut buf, mut line, mut pending, mut last) = ([0u8; 4096], vec![], String::new(), std::time::Instant::now() - std::time::Duration::from_secs(1));
    while let Ok(n @ 1..) = rd.read(&mut buf) {
        if let Some(l) = log.as_mut() { let _ = l.write_all(&buf[..n]); }
        if echo { let _ = std::io::stdout().write_all(&buf[..n]); let _ = std::io::stdout().flush(); }
        for &b in &buf[..n] {
            if b == b'\n' || b == b'\r' {
                let t = String::from_utf8_lossy(&line).trim().to_string();
                if !t.is_empty() { pending = t; }
                line.clear();
            } else {
                line.push(b);
            }
        }
        if !pending.is_empty() && last.elapsed() >= std::time::Duration::from_millis(250) {
            if let Some(f) = PROGRESS.get() { f(slug, &pending.chars().take(200).collect::<String>()); }
            pending.clear();
            last = std::time::Instant::now();
        }
    }
    let st = ch.wait().map_err(|e| e.to_string());
    PGIDS.lock().unwrap().get_or_insert_default().remove(slug);
    if cancelled(slug) {
        return Err(CANCELLED.into());
    }
    st
}

/// Tells the UI the current step (same event as the tool output).
fn step(slug: &str, text: &str) {
    if let Some(f) = PROGRESS.get() { f(slug, text); }
}

#[derive(Debug, PartialEq)]
pub enum Kind {
    Dodi(Vec<PathBuf>),
    /// First part of an archive (or the single archive file): extracted with 7z/bsdtar.
    Archive(PathBuf),
    /// Installer to run under Proton (FitGirl `fg-*.bin`, non-Inno setup, .msi).
    Setup(PathBuf),
    /// Inno installer that innoextract can unpack directly (GOG `setup_*.exe`, plain `setup.exe` + `setup-N.bin`).
    Inno(PathBuf),
    Iso(PathBuf),
}

fn files(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_file()).collect();
    v.sort();
    v
}

fn ext(p: &Path) -> String {
    p.extension().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default()
}

fn lname(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default()
}

fn digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

/// First part of the archive `p` belongs to (itself for single archives and first parts); None if `p` is no archive.
/// Handles `x.partN.rar`, `x.7z.NNN`, `x.zip.NNN`, `x.rar` + `x.rNN`.
fn first_part(p: &Path) -> Option<PathBuf> {
    let n = p.file_name()?.to_str()?;
    let (stem, e) = n.rsplit_once('.')?;
    let (sl, el) = (stem.to_ascii_lowercase(), e.to_ascii_lowercase());
    let one = |d: &str| format!("{:0>w$}", 1, w = d.len());
    let name = match el.as_str() {
        "rar" => match sl.rfind(".part") {
            Some(i) if digits(&sl[i + 5..]) => format!("{}.part{}.{e}", &stem[..i], one(&sl[i + 5..])),
            _ => n.into(),
        },
        "zip" | "7z" => n.into(),
        _ if digits(&el) && (sl.ends_with(".7z") || sl.ends_with(".zip")) => format!("{stem}.{}", one(&el)),
        _ if el.len() == 3 && el.starts_with('r') && digits(&el[1..]) => format!("{stem}.{}", if e.starts_with('R') { "RAR" } else { "rar" }),
        _ => return None,
    };
    Some(p.with_file_name(name))
}

/// `setup.exe` or GOG's `setup_*.exe`.
fn find_setup(f: &[PathBuf]) -> Option<PathBuf> {
    f.iter().find(|p| lname(p) == "setup.exe")
        .or_else(|| f.iter().find(|p| { let n = lname(p); n.starts_with("setup_") && n.ends_with(".exe") }))
        .cloned()
}

/// True if innoextract can read the installer (so no Wine is needed).
fn inno_probe(exe: &Path) -> bool {
    Command::new("innoextract").arg("-l").arg(exe).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
}

/// Pure classification of a source; `inno_ok` tells whether innoextract accepts an installer exe.
pub fn classify(src: &Path, inno_ok: &dyn Fn(&Path) -> bool) -> Result<Kind, String> {
    let unknown = || "tip de sursă necunoscut".to_string();
    if src.is_file() {
        return match ext(src).as_str() {
            "iso" => Ok(Kind::Iso(src.into())),
            "msi" => Ok(Kind::Setup(src.into())),
            "exe" => {
                let dir = src.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new("."));
                let fg = files(dir).iter().any(|p| lname(p).starts_with("fg-") && lname(p).ends_with(".bin"));
                Ok(if !fg && inno_ok(src) { Kind::Inno(src.into()) } else { Kind::Setup(src.into()) })
            }
            _ => first_part(src).map(Kind::Archive).ok_or_else(unknown),
        };
    }
    let f = files(src);
    if let Some(setup) = find_setup(&f) {
        let n = lname(&setup);
        let stem = n.strip_suffix(".exe").unwrap_or(&n).to_string();
        let bin = |p: &PathBuf| lname(p).ends_with(".bin");
        // FitGirl ships fg-NN.bin: needs the installer UI, not unarc
        if f.iter().any(|p| bin(p) && lname(p).starts_with("fg-")) {
            return Ok(Kind::Setup(setup));
        }
        // DODI: data*.doi/.dd or .bin files that are not the exe's own parts
        let arcs: Vec<PathBuf> = f.iter().filter(|p| {
            let n = lname(p);
            (n.starts_with("data") && (n.ends_with(".doi") || n.ends_with(".dd"))) || (bin(p) && !n.starts_with(&stem))
        }).cloned().collect();
        if !arcs.is_empty() {
            return Ok(Kind::Dodi(arcs));
        }
        if inno_ok(&setup) {
            return Ok(Kind::Inno(setup));
        }
        // own .bin parts but innoextract refuses: real installer under Proton. Bare setup.exe: maybe an installed game's tool
        if f.iter().any(|p| bin(p) && lname(p).starts_with(&stem)) {
            return Ok(Kind::Setup(setup));
        }
    }
    let mut firsts: Vec<PathBuf> = f.iter().filter_map(|p| first_part(p)).collect();
    firsts.sort();
    firsts.dedup();
    match &firsts[..] {
        [a] => Ok(Kind::Archive(a.clone())),
        _ => Err(unknown()),
    }
}

pub fn detect(src: &Path) -> Result<Kind, String> {
    classify(src, &inno_probe)
}

/// Spinner text for the route `auto`/`run` will take for `src` (no extraction; may call `innoextract -l`).
pub fn route_label(src: &str) -> String {
    match detect(Path::new(&game::expand_tilde(src))) {
        Ok(Kind::Setup(_)) => "Rulez installerul sub Proton…",
        Ok(Kind::Inno(_)) => "Extrag cu innoextract…",
        Ok(Kind::Dodi(_)) => "Dezarhivez repack-ul DODI…",
        Ok(Kind::Archive(_)) => "Extrag arhiva cu 7z…",
        Ok(Kind::Iso(_)) => "Extrag imaginea ISO…",
        Err(_) => "Adaug jocul instalat…",
    }.into()
}

struct Job<'a> {
    config: &'a Path,
    slug: &'a str,
    dest: &'a Path,
    name: Option<String>,
    proton: String,
    exe: Option<String>,
    sd: PathBuf,
}

impl Job<'_> {
    /// Scratch dir next to `dest` (same filesystem: moving out of it is a rename).
    fn tmp(&self) -> PathBuf {
        self.dest.parent().unwrap_or(Path::new(".")).join(format!(".lpz-tmp-{}", self.slug))
    }
}

/// Picks the route for any source and runs it (GUI `auto` and CLI `run`): installers return the exe choice
/// (Some), extracted repacks/archives are saved at once (None).
fn execute(j: &Job, src: &Path) -> Result<Option<crate::setup::Prep>, String> {
    CANCEL.lock().unwrap().get_or_insert_default().remove(j.slug);
    let prefix = game::home().join("Games/prefixes").join(j.slug);
    let (had_dest, had_prefix) = (j.dest.exists(), prefix.exists());
    let r = route(j, src, false);
    let _ = std::fs::remove_dir_all(j.sd.join("install-tmp").join(j.slug)); // installers have finished by now (prep_setup waits)
    let _ = std::fs::remove_dir_all(j.tmp());
    let r = if cancelled(j.slug) && r.is_err() { Err(CANCELLED.into()) } else { r };
    if r.is_err() {
        // only what this run created
        if !had_dest { let _ = std::fs::remove_dir_all(j.dest); }
        if !had_prefix { let _ = std::fs::remove_dir_all(&prefix); }
    }
    CANCEL.lock().unwrap().get_or_insert_default().remove(j.slug);
    r
}

fn route(j: &Job, src: &Path, in_iso: bool) -> Result<Option<crate::setup::Prep>, String> {
    let (c, s, p) = (j.config, j.slug, Some(j.proton.clone()));
    let kind = match classify(src, &inno_probe) {
        Err(_) if in_iso && find_setup(&files(src)).is_some() => Kind::Setup(find_setup(&files(src)).unwrap()), // retail CD: installer under Proton
        Err(_) if in_iso => {
            move_dir(src, j.dest)?;
            return crate::setup::prep_add(c, s, &j.dest.to_string_lossy(), j.name.clone(), p).map(Some);
        }
        Err(_) if src.is_dir() => return crate::setup::prep_add(c, s, &src.to_string_lossy(), j.name.clone(), p).map(Some),
        Err(e) => return Err(e),
        Ok(k) => k,
    };
    match kind {
        Kind::Setup(exe) => crate::setup::prep_setup(c, s, &exe.to_string_lossy(), j.name.clone(), p).map(Some),
        Kind::Inno(exe) => {
            let tmp = j.tmp().join("inno"); // own subdir: the ISO route keeps its files in <tmp>/iso
            std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
            step(s, "Extrag cu innoextract…");
            let (log, logp) = open_log(&j.sd, s)?;
            sh_log(s, Command::new("innoextract").arg("-d").arg(&tmp).arg(&exe), log, &logp)?;
            let app = tmp.join("app");
            move_dir(if app.is_dir() { &app } else { &tmp }, j.dest)?;
            crate::setup::prep_add(c, s, &j.dest.to_string_lossy(), j.name.clone(), p).map(Some)
        }
        Kind::Dodi(arcs) => {
            extract_dodi(s, src, &arcs, j.dest, &j.sd)?;
            save_extracted(j).map(|_| None)
        }
        Kind::Archive(a) => {
            extract_archive(&a, j.dest, &j.sd, s)?;
            save_extracted(j).map(|_| None)
        }
        Kind::Iso(i) => {
            let d = j.tmp().join("iso");
            std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
            let (log, logp) = open_log(&j.sd, s)?;
            sh_log(s, Command::new("7z").arg("x").arg(format!("-o{}", d.display())).arg("-y").arg(&i), log, &logp)?;
            route(j, &d, true)
        }
    }
}

/// Picks the exe in the extracted `dest` and saves the entry.
fn save_extracted(j: &Job) -> Result<(), String> {
    let (dest, slug) = (j.dest, j.slug);
    let rel = match &j.exe {
        Some(e) => e.clone(),
        None => pick_exe(dest).ok_or("niciun .exe potrivit găsit; dă --exe")?,
    };
    println!("exe: {rel}");
    let g = Game {
        name: j.name.clone().unwrap_or_else(|| dest.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or(slug.into())),
        exe: dest.join(&rel).display().to_string(),
        cwd: None,
        prefix: game::home().join("Games/prefixes").join(slug).display().to_string(),
        proton: j.proton.clone(),
        game_id: "umu-0".into(),
        args: vec![],
        env: BTreeMap::new(),
        prime: true,
        dll_overrides: None,
        sgdb_id: None,
        mangohud: false,
        gamemode: false,
        exe_alts: vec![],
        logo_scale: 1.0,
    };
    game::save(j.config, slug, &g).map_err(|e| e.to_string())?;
    let _ = crate::setup::rescan(j.config, slug);
    Ok(())
}

/// Renames `from` to `to`; across filesystems (or onto a non-empty dir) falls back to copying.
fn move_dir(from: &Path, to: &Path) -> Result<(), String> {
    if let Some(p) = to.parent() {
        std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
    }
    if std::fs::rename(from, to).is_ok() {
        return Ok(());
    }
    copy_dir(from, to).map_err(|e| format!("mutare {} -> {}: {e}", from.display(), to.display()))?;
    let _ = std::fs::remove_dir_all(from);
    Ok(())
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)?.flatten() {
        let (p, t) = (e.path(), to.join(e.file_name()));
        if e.file_type()?.is_dir() {
            copy_dir(&p, &t)?;
        } else {
            std::fs::copy(&p, &t)?;
        }
    }
    Ok(())
}

/// Install log `logs/<slug>/install-<ts>.log` (append: several steps of one install share it).
fn open_log(sd: &Path, slug: &str) -> Result<(std::fs::File, PathBuf), String> {
    let logd = sd.join("logs").join(slug);
    std::fs::create_dir_all(&logd).map_err(|e| e.to_string())?;
    static TS: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    let ts = TS.get_or_init(|| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0));
    let logp = logd.join(format!("install-{ts}.log"));
    let f = std::fs::OpenOptions::new().create(true).append(true).open(&logp).map_err(|e| e.to_string())?;
    Ok((f, logp))
}

/// Runs `cmd` with stdout+stderr going to the install log.
fn sh_log(slug: &str, cmd: &mut Command, log: std::fs::File, logp: &Path) -> Result<(), String> {
    let st = run_tracked(slug, cmd, Some(log), false)?;
    st.success().then_some(()).ok_or(format!("{:?} a eșuat ({st}); log: {}", cmd.get_program(), logp.display()))
}

/// Picks the route for any source (GUI install), see `execute`.
pub fn auto(config: &Path, slug: &str, src: &str, dest: &str, name: Option<String>) -> Result<Option<crate::setup::Prep>, String> {
    let (src, dest) = (game::expand_tilde(src), game::expand_tilde(dest));
    let proton = newest_proton().ok_or("niciun GE-Proton găsit")?;
    execute(&Job { config, slug, dest: Path::new(&dest), name, proton, exe: None, sd: game::state_dir() }, Path::new(&src))
}

pub fn win_path(p: &Path) -> String {
    format!("Z:{}", p.display().to_string().replace('/', "\\"))
}

fn skip_name(n: &str) -> bool {
    let n = n.to_lowercase();
    n.starts_with("unins") || n.starts_with("vc_") || n.starts_with("dxsetup") || n.starts_with("unarc")
        || ["setup", "redist", "launcher", "crash"].iter().any(|s| n.contains(s))
}

/// Largest .exe in the top two levels of `dest` (top level preferred), relative path.
pub fn pick_exe(dest: &Path) -> Option<String> {
    let mut best: Option<((bool, u64), String)> = None;
    let mut dirs = vec![(dest.to_path_buf(), String::new(), 0)];
    while let Some((d, rel, depth)) = dirs.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            let r = format!("{rel}{n}");
            let Ok(md) = e.metadata() else { continue };
            if md.is_dir() && depth < 1 {
                dirs.push((e.path(), format!("{r}/"), depth + 1));
            } else if md.is_file() && n.to_lowercase().ends_with(".exe") && !skip_name(&n) {
                let k = (depth == 0, md.len()); // top level wins over subdirs (localization copies etc.)
                if best.as_ref().is_none_or(|b| k > b.0) {
                    best = Some((k, r));
                }
            }
        }
    }
    best.map(|b| b.1)
}

pub fn newest_proton() -> Option<String> {
    crate::proton::list().into_iter().filter(|n| n.starts_with("GE-Proton")).max_by_key(|n| crate::proton::version_key(n))
}

fn sh(slug: &str, cmd: &mut Command) -> Result<(), String> {
    let st = run_tracked(slug, cmd, None, false)?;
    st.success().then_some(()).ok_or(format!("{:?} a eșuat ({st})", cmd.get_program()))
}

fn find_unarc(d: &Path) -> Option<PathBuf> {
    for e in std::fs::read_dir(d).ok()?.flatten() {
        let p = e.path();
        if p.is_dir() {
            if let Some(x) = find_unarc(&p) {
                return Some(x);
            }
        } else if e.file_name().to_string_lossy().to_lowercase() == "unarc.dll" {
            return Some(d.into());
        }
    }
    None
}

/// `files/bin/wine` of the newest GE-Proton, else the Lutris wine-ge as fallback.
fn wine_bin() -> Result<PathBuf, String> {
    newest_proton().and_then(|n| crate::proton::resolve(&n).ok()).map(|p| p.join("files/bin/wine")).filter(|w| w.is_file())
        .or_else(|| Some(game::home().join(".local/share/lutris/runners/wine/wine-ge-8-26-x86_64/bin/wine")).filter(|w| w.is_file()))
        .ok_or("niciun Wine găsit (nici GE-Proton în Steam/compatibilitytools.d, nici wine-ge din Lutris); instalează un GE-Proton".into())
}

fn extract_dodi(slug: &str, src: &Path, arcs: &[PathBuf], dest: &Path, sd: &Path) -> Result<(), String> {
    let home = game::home();
    let setup = find_setup(&files(src)).ok_or("setup.exe negăsit")?;
    let wine = wine_bin()?;
    let tools = sd.join("install-tmp").join(slug).join("tools");
    if !tools.exists() {
        std::fs::create_dir_all(&tools).map_err(|e| e.to_string())?;
        println!("innoextract Setup.exe...");
        sh(slug, Command::new("innoextract").arg("-q").arg("-d").arg(&tools).arg(&setup))?;
    }
    let td = find_unarc(&tools).ok_or("unarc.dll negăsit în Setup.exe")?;
    let exe = include_bytes!("../unpack/unpack.exe");
    std::fs::write(td.join("unpack.exe"), exe).map_err(|e| e.to_string())?;
    let pfx = home.join("Games/prefixes/lpz-unpack");
    let envs = [("WINEPREFIX", pfx.display().to_string()), ("WINEDEBUG", "-all".into()), ("WINEDLLOVERRIDES", "mscoree,mshtml=".into())];
    if !pfx.join("drive_c").is_dir() {
        println!("creez prefixul de dezarhivare (o dată)...");
        std::fs::create_dir_all(&pfx).map_err(|e| e.to_string())?;
        sh(slug, Command::new(&wine).args(["wineboot", "-i"]).envs(envs.clone()))?; // GE-Proton has no standalone wineboot
    }
    std::fs::create_dir_all(dest).map_err(|e| e.to_string())?;
    let (log, logp) = open_log(sd, slug)?;
    let arcs = arcs.iter().map(|a| win_path(a)).collect::<Vec<_>>().join("|");
    let mut cmd = Command::new(wine);
    cmd.arg("unpack.exe").current_dir(&td).envs(envs).env("OUTDIR", win_path(dest)).env("ARCHIVES", arcs);
    let st = run_tracked(slug, &mut cmd, Some(log), PROGRESS.get().is_none())?;
    if !st.success() {
        return Err(format!("dezarhivarea a eșuat ({st}); log: {}", logp.display()));
    }
    Ok(())
}

/// zip/7z via bsdtar when present; everything else (rar, multi-volume parts) via 7z, logged.
fn extract_archive(a: &Path, dest: &Path, sd: &Path, slug: &str) -> Result<(), String> {
    std::fs::create_dir_all(dest).map_err(|e| e.to_string())?;
    if matches!(ext(a).as_str(), "zip" | "7z") && Command::new("sh").args(["-c", "command -v bsdtar"]).stdout(Stdio::null()).status().is_ok_and(|s| s.success()) {
        sh(slug, Command::new("bsdtar").arg("-xf").arg(a).arg("-C").arg(dest))
    } else {
        let (log, logp) = open_log(sd, slug)?;
        sh_log(slug, Command::new("7z").arg("x").arg(format!("-o{}", dest.display())).arg("-y").arg(a), log, &logp)
    }
}

pub fn run(config: &Path, args: &[&str]) -> Result<(), String> {
    let (mut pos, mut exe, mut name, mut proton) = (vec![], None, None, None);
    let mut it = args.iter();
    while let Some(&a) = it.next() {
        match a {
            "--exe" | "--name" | "--proton" => {
                let v = it.next().ok_or(format!("{a} cere o valoare"))?.to_string();
                match a { "--exe" => exe = Some(v), "--name" => name = Some(v), _ => proton = Some(v) }
            }
            _ => pos.push(a),
        }
    }
    let [slug, src, dest] = pos[..] else { return Err("folosire: launcher-pizdos install <slug> <sursă> <dest> [--exe E] [--name N] [--proton V]".into()) };
    if config.join("games").join(format!("{slug}.toml")).exists() {
        return Err(format!("jocul '{slug}' există deja"));
    }
    let dest = PathBuf::from(game::expand_tilde(dest));
    let proton = proton.or_else(newest_proton).ok_or("niciun GE-Proton găsit; dă --proton")?;
    let t0 = std::time::Instant::now();
    println!("{}", route_label(src));
    match execute(&Job { config, slug, dest: &dest, name, proton, exe, sd: game::state_dir() }, Path::new(&game::expand_tilde(src)))? {
        Some(p) => crate::setup::finish(config, slug, p)?,
        None => println!("{slug}: instalat în {}s", t0.elapsed().as_secs()),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn tmp(n: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("lpz-inst-{n}-{}", std::process::id()));
        std::fs::remove_dir_all(&d).ok();
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    fn put(d: &Path, p: &str, n: usize) {
        let f = d.join(p);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, vec![0; n]).unwrap();
    }
    #[test]
    fn pick() {
        let d = tmp("pick");
        put(&d, "unins000.exe", 900);
        put(&d, "Setup.exe", 800);
        put(&d, "sub/gta3.exe", 500);
        put(&d, "sub/Launcher.exe", 700);
        put(&d, "small.exe", 10);
        put(&d, "a/b/huge.exe", 9999);
        put(&d, "sub/bigger.exe", 5000);
        assert_eq!(pick_exe(&d).as_deref(), Some("small.exe"));
        std::fs::remove_dir_all(&d).ok();
    }
    fn cls(d: &Path, inno: bool) -> Result<Kind, String> {
        classify(d, &|_| inno)
    }
    #[test]
    fn kinds() {
        let d = tmp("kind");
        assert!(cls(&d, true).is_err());
        put(&d, "Setup.exe", 1);
        put(&d, "data2.doi", 1);
        put(&d, "data1.doi", 1);
        assert_eq!(cls(&d, true), Ok(Kind::Dodi(vec![d.join("data1.doi"), d.join("data2.doi")])));
        let dd = tmp("dodibin");
        put(&dd, "setup.exe", 1);
        put(&dd, "records.bin", 1);
        assert_eq!(cls(&dd, true), Ok(Kind::Dodi(vec![dd.join("records.bin")])));
        let z = tmp("zip");
        put(&z, "g.zip", 1);
        assert_eq!(cls(&z, false), Ok(Kind::Archive(z.join("g.zip"))));
        put(&z, "h.7z", 1);
        assert!(cls(&z, false).is_err());
        let fg = tmp("fitgirl");
        put(&fg, "setup.exe", 1);
        put(&fg, "fg-01.bin", 1);
        put(&fg, "fg-optional-bonus.bin", 1);
        assert_eq!(cls(&fg, true), Ok(Kind::Setup(fg.join("setup.exe")))); // even if innoextract would read it
        let jr = tmp("inno");
        put(&jr, "Setup.exe", 1);
        put(&jr, "Setup-1.bin", 1);
        assert_eq!(cls(&jr, true), Ok(Kind::Inno(jr.join("Setup.exe"))));
        assert_eq!(cls(&jr, false), Ok(Kind::Setup(jr.join("Setup.exe"))));
        let gog = tmp("gog");
        put(&gog, "setup_game_1.0-1.bin", 1);
        put(&gog, "setup_game_1.0.exe", 1);
        assert_eq!(cls(&gog, true), Ok(Kind::Inno(gog.join("setup_game_1.0.exe"))));
        assert_eq!(cls(&gog, false), Ok(Kind::Setup(gog.join("setup_game_1.0.exe"))));
        let bare = tmp("bare"); // installed game with a setup tool: not an installer unless innoextract says so
        put(&bare, "setup.exe", 1);
        assert!(cls(&bare, false).is_err());
        assert_eq!(cls(&bare, true), Ok(Kind::Inno(bare.join("setup.exe"))));
        // file sources
        assert_eq!(cls(&gog.join("setup_game_1.0.exe"), true), Ok(Kind::Inno(gog.join("setup_game_1.0.exe"))));
        assert_eq!(cls(&fg.join("setup.exe"), true), Ok(Kind::Setup(fg.join("setup.exe"))));
        put(&bare, "x.msi", 1);
        assert_eq!(cls(&bare.join("x.msi"), true), Ok(Kind::Setup(bare.join("x.msi"))));
        for p in [&d, &dd, &z, &fg, &jr, &gog, &bare] {
            std::fs::remove_dir_all(p).ok();
        }
    }
    #[test]
    fn parts() {
        let first = |n: &str| first_part(Path::new("/x").join(n).as_path()).map(|p| p.file_name().unwrap().to_string_lossy().into_owned());
        for (n, f) in [
            ("g.part1.rar", "g.part1.rar"), ("g.part3.rar", "g.part1.rar"), ("g.part02.rar", "g.part01.rar"), ("G.Part010.RAR", "G.part001.RAR"),
            ("g.7z.001", "g.7z.001"), ("g.7z.007", "g.7z.001"), ("g.zip.002", "g.zip.001"),
            ("g.r00", "g.rar"), ("g.r12", "g.rar"), ("g.rar", "g.rar"), ("g.zip", "g.zip"),
        ] {
            assert_eq!(first(n).as_deref(), Some(f), "{n}");
        }
        assert_eq!(first("g.bin"), None);
        assert_eq!(first("g.001"), None);
        // a folder with all parts of one archive is one archive; any part as source gives the first
        for names in [&["a.part1.rar", "a.part2.rar", "a.part3.rar"][..], &["a.7z.001", "a.7z.002"], &["a.zip.001", "a.zip.002"], &["a.rar", "a.r00", "a.r01"]] {
            let d = tmp("parts");
            names.iter().for_each(|n| put(&d, n, 1));
            let want = Ok(Kind::Archive(d.join(names[0])));
            assert_eq!(cls(&d, false), want);
            assert_eq!(cls(&d.join(names[names.len() - 1]), false), want);
            std::fs::remove_dir_all(&d).ok();
        }
    }
    #[test]
    fn iso_and_labels() {
        let d = tmp("iso");
        put(&d, "Game.ISO", 1);
        assert_eq!(cls(&d.join("Game.ISO"), false), Ok(Kind::Iso(d.join("Game.ISO"))));
        assert_eq!(route_label(&d.join("Game.ISO").to_string_lossy()), "Extrag imaginea ISO…");
        assert_eq!(route_label(&d.to_string_lossy()), "Adaug jocul instalat…");
        std::fs::remove_dir_all(&d).ok();
    }
    #[test]
    fn copy_fallback() {
        let d = tmp("copy");
        put(&d, "a/x/f.bin", 5);
        copy_dir(&d.join("a"), &d.join("b")).unwrap();
        assert_eq!(std::fs::read(d.join("b/x/f.bin")).unwrap().len(), 5);
        move_dir(&d.join("b"), &d.join("c/d")).unwrap();
        assert!(d.join("c/d/x/f.bin").is_file() && !d.join("b").exists());
        std::fs::remove_dir_all(&d).ok();
    }
    #[test]
    fn real_multivolume_7z() {
        let d = tmp("vol");
        let src = d.join("src");
        std::fs::create_dir_all(&src).unwrap();
        let mut data = vec![0u8; 5000];
        std::io::Read::read_exact(&mut std::fs::File::open("/dev/urandom").unwrap(), &mut data).unwrap();
        std::fs::write(src.join("game.exe"), &data).unwrap();
        let vols = d.join("vols");
        std::fs::create_dir_all(&vols).unwrap();
        let st = Command::new("7z").current_dir(&vols).args(["a", "-v1k", "-mx0", "g.7z"]).arg(src.join("game.exe")).stdout(Stdio::null()).status().unwrap();
        assert!(st.success() && vols.join("g.7z.002").is_file());
        let k = cls(&vols.join("g.7z.003"), false).unwrap();
        assert_eq!(k, Kind::Archive(vols.join("g.7z.001")));
        assert_eq!(cls(&vols, false).unwrap(), k);
        let Kind::Archive(a) = k else { unreachable!() };
        extract_archive(&a, &d.join("out"), &d.join("state"), "g").unwrap();
        assert_eq!(std::fs::read(d.join("out/game.exe")).unwrap(), data);
        assert_eq!(pick_exe(&d.join("out")).as_deref(), Some("game.exe"));
        assert!(std::fs::read_dir(d.join("state/logs/g")).unwrap().count() == 1);
        std::fs::remove_dir_all(&d).ok();
    }
    #[test]
    fn failure_cleans_only_what_it_made() {
        let d = tmp("fail");
        put(&d, "src/g.zip", 1);
        let home = std::env::var_os("HOME").unwrap();
        std::env::set_var("HOME", &d); // prefix path ~/Games/prefixes/<slug>
        let (cfg, sd) = (d.join("cfg"), d.join("state"));
        let job = |dest: &'static str| Job { config: &cfg, slug: "fail-t", dest: Box::leak(d.join(dest).into_boxed_path()), name: None, proton: "GE-Proton1".into(), exe: None, sd: sd.clone() };
        // dest did not exist: created by the (failing: invalid zip) extraction, so removed; tmp dir gone too
        std::fs::write(d.join("src/g.zip"), "not a zip").unwrap();
        let j = job("games/new");
        std::fs::create_dir_all(j.tmp()).unwrap();
        assert!(execute(&j, &d.join("src/g.zip")).is_err());
        assert!(!j.dest.exists() && !j.tmp().exists());
        // dest existed: kept, with its files
        put(&d, "games/old/keep.txt", 3);
        assert!(execute(&job("games/old"), &d.join("src/g.zip")).is_err());
        assert!(d.join("games/old/keep.txt").is_file());
        // cancelled before start of a tool: fails as cancelled and cleans
        cancel("fail-t");
        let r = run_tracked("fail-t", Command::new("sleep").arg("5"), None, false);
        assert_eq!(r.unwrap_err(), CANCELLED);
        CANCEL.lock().unwrap().get_or_insert_default().remove("fail-t");
        std::env::set_var("HOME", home);
        std::fs::remove_dir_all(&d).ok();
    }
    #[test]
    fn cancel_kills_group() {
        let t = std::thread::spawn(|| run_tracked("kill-t", Command::new("sh").args(["-c", "sleep 30 & sleep 30"]), None, false));
        std::thread::sleep(std::time::Duration::from_millis(500));
        let t0 = std::time::Instant::now();
        cancel("kill-t");
        assert_eq!(t.join().unwrap().unwrap_err(), CANCELLED);
        assert!(t0.elapsed().as_secs() < 5);
        CANCEL.lock().unwrap().get_or_insert_default().remove("kill-t");
    }
    #[test]
    fn winpath() {
        assert_eq!(win_path(Path::new("/home/a b/x")), "Z:\\home\\a b\\x");
    }
}
