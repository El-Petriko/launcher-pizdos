//! Găsește exe-ul principal al unui joc după setup (scurtături .lnk + exe-uri noi) și le ordonează.
use std::collections::HashSet;
use std::path::{Path, PathBuf};

const MAX_DEPTH: usize = 6;

pub struct Cand {
    pub path: PathBuf,
    pub why: &'static str,
}

/// Directoare de prefix fără interes (drive_c/windows, ProgramData/Microsoft, Temp, dosdevices).
fn skip_dir(p: &Path) -> bool {
    let c: Vec<String> = p.components().map(|c| c.as_os_str().to_string_lossy().to_lowercase()).collect();
    if c.last().is_some_and(|l| l == "dosdevices") {
        return true;
    }
    let Some(i) = c.iter().position(|x| x == "drive_c") else { return false };
    let r: Vec<&str> = c[i + 1..].iter().map(|s| s.as_str()).collect();
    matches!(r.as_slice(), ["windows"] | ["programdata", "microsoft"] | ["users", _, "appdata", "local", "temp"])
}

fn walk(dir: &Path, depth: usize, ext: &str, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let Ok(t) = e.file_type() else { continue };
        let p = e.path();
        if t.is_dir() {
            if depth < MAX_DEPTH && !skip_dir(&p) {
                walk(&p, depth + 1, ext, out);
            }
        } else if t.is_file() && p.extension().is_some_and(|x| x.to_string_lossy().eq_ignore_ascii_case(ext)) {
            out.push(p);
        }
    }
}

/// Toate .exe sub `root` (recursiv, adâncime max 6, fără symlink-uri de directoare).
pub fn exes(root: &Path) -> Vec<PathBuf> {
    let mut v = vec![];
    walk(root, 0, "exe", &mut v);
    v
}

fn u16_at(b: &[u8], o: usize) -> Option<usize> {
    Some(u16::from_le_bytes(b.get(o..o + 2)?.try_into().ok()?) as usize)
}
fn u32_at(b: &[u8], o: usize) -> Option<usize> {
    Some(u32::from_le_bytes(b.get(o..o + 4)?.try_into().ok()?) as usize)
}

fn cstr(b: &[u8], o: usize) -> Option<String> {
    let s = b.get(o..)?;
    let n = s.iter().position(|&c| c == 0)?;
    Some(String::from_utf8_lossy(&s[..n]).into_owned())
}
fn wstr(b: &[u8], o: usize) -> Option<String> {
    let u: Vec<u16> = b.get(o..)?.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&c| c != 0).collect();
    Some(String::from_utf16_lossy(&u))
}

/// Calea Windows a țintei dintr-un .lnk (MS-SHLLINK: LocalBasePath + CommonPathSuffix).
fn lnk_win_path(b: &[u8]) -> Option<String> {
    let flags = u32_at(b, 0x14)?;
    let mut pos = 0x4C;
    if flags & 1 != 0 {
        pos += 2 + u16_at(b, pos)?;
    }
    if flags & 2 == 0 {
        return None;
    }
    let li = pos;
    let hdr = u32_at(b, li + 4)?;
    if u32_at(b, li + 8)? & 1 == 0 {
        return None; // fără cale locală
    }
    let (base, suf) = (u32_at(b, li + 16)?, u32_at(b, li + 24)?);
    let (ub, us) = if hdr >= 0x24 { (u32_at(b, li + 28)?, u32_at(b, li + 32).unwrap_or(0)) } else { (0, 0) };
    if ub != 0 {
        Some(wstr(b, li + ub)? + &if us != 0 { wstr(b, li + us)? } else { String::new() })
    } else {
        Some(cstr(b, li + base)? + &cstr(b, li + suf).unwrap_or_default())
    }
}

/// Fiecare componentă potrivită fără diferență de majuscule cu ce există pe disc.
fn win_to_linux(prefix: &Path, w: &str) -> Option<PathBuf> {
    let w = w.replace('\\', "/");
    let (drive, rest) = w.split_once(':')?;
    let mut p = match drive.to_ascii_lowercase().as_str() {
        "c" => prefix.join("drive_c"),
        "z" => PathBuf::from("/"),
        _ => return None,
    };
    for comp in rest.split('/').filter(|c| !c.is_empty()) {
        let exact = p.join(comp);
        p = if exact.exists() {
            exact
        } else {
            std::fs::read_dir(&p).ok()?.flatten().find(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case(comp))?.path()
        };
    }
    Some(p)
}

/// Ținte .exe existente ale scurtăturilor din Desktop și Start Menu.
pub fn lnk_targets(prefix: &Path) -> Vec<PathBuf> {
    let c = prefix.join("drive_c");
    let mut dirs = vec![c.join("ProgramData/Microsoft/Windows/Start Menu")];
    for u in std::fs::read_dir(c.join("users")).into_iter().flatten().flatten() {
        dirs.push(u.path().join("Desktop"));
        dirs.push(u.path().join("AppData/Roaming/Microsoft/Windows/Start Menu"));
    }
    let mut lnks = vec![];
    for d in dirs {
        // Start Menu din ProgramData e sub un dir "sărit" doar pentru exe-uri; aici mergem direct în el.
        walk_lnk(&d, 0, &mut lnks);
    }
    let mut out: Vec<PathBuf> = vec![];
    for l in lnks {
        let Ok(b) = std::fs::read(&l) else { continue };
        let Some(t) = lnk_win_path(&b).and_then(|w| win_to_linux(prefix, &w)) else { continue };
        let is_exe = t.extension().is_some_and(|x| x.to_string_lossy().eq_ignore_ascii_case("exe"));
        if is_exe && t.is_file() && !out.contains(&t) {
            out.push(t);
        }
    }
    out
}

fn walk_lnk(d: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
        let (Ok(t), p) = (e.file_type(), e.path()) else { continue };
        if t.is_dir() && depth < MAX_DEPTH {
            walk_lnk(&p, depth + 1, out);
        } else if t.is_file() && p.extension().is_some_and(|x| x.to_string_lossy().eq_ignore_ascii_case("lnk")) {
            out.push(p);
        }
    }
}

fn is_junk(p: &Path) -> bool {
    let n = p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    const START: [&str; 8] = ["unins", "vc_redist", "vcredist", "dxsetup", "dotnet", "ue4prereqsetup", "ueprereqsetup", "crashreport"];
    if START.iter().any(|s| n.starts_with(s)) || n.starts_with("crashpad_handler") {
        return true;
    }
    if ["setup", "redist", "installer"].iter().any(|s| n.contains(s)) {
        return true;
    }
    p.parent().into_iter().flat_map(|d| d.components()).any(|c| {
        matches!(c.as_os_str().to_string_lossy().to_lowercase().as_str(), "_commonredist" | "redist" | "directx" | "__installer")
    })
}

fn tokens(s: &str) -> HashSet<String> {
    s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|t| !t.is_empty()).map(String::from).collect()
}

/// Sortează: mai multe tokeni comuni cu `name`, apoi mai puțin adânc, apoi mai mare.
fn rank(v: &mut [PathBuf], name: &str) {
    let nt = tokens(name);
    v.sort_by_cached_key(|p| {
        let stem = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let score = tokens(&stem).intersection(&nt).count();
        let size = std::fs::metadata(p).map(|m| m.len()).unwrap_or(0);
        (std::cmp::Reverse(score), p.components().count(), std::cmp::Reverse(size))
    });
}

pub fn candidates(roots: &[PathBuf], prefix: Option<&Path>, before: &HashSet<PathBuf>, name: &str) -> Vec<Cand> {
    let mut lnk = prefix.map(lnk_targets).unwrap_or_default();
    lnk.retain(|p| !is_junk(p));
    rank(&mut lnk, name);
    let mut new: Vec<PathBuf> = roots.iter().flat_map(|r| exes(r)).filter(|p| !before.contains(p) && !is_junk(p)).collect();
    rank(&mut new, name);
    let why = if before.is_empty() { "găsit" } else { "nou" };
    let mut seen = HashSet::new();
    let all = lnk.into_iter().map(|p| (p, "scurtătură")).chain(new.into_iter().map(|p| (p, why)));
    all.filter(|(p, _)| seen.insert(p.clone())).take(15).map(|(path, why)| Cand { path, why }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn tmp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("findexe_{tag}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }
    fn put(p: &Path, n: usize) {
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, vec![0u8; n]).unwrap();
    }

    #[test]
    fn game_first_junk_dropped_before_excluded() {
        let d = tmp("rank");
        let g = d.join("drive_c/Games/Cool Game");
        put(&d.join("drive_c/windows/notepad.exe"), 10);
        put(&g.join("unins000.exe"), 99);
        put(&g.join("_CommonRedist/x/foo.exe"), 99);
        put(&g.join("helper.exe"), 5);
        put(&g.join("CoolGame.exe"), 50);
        put(&g.join("cool game.EXE"), 500);
        let all = exes(&d);
        assert!(!all.iter().any(|p| p.ends_with("notepad.exe")));
        let c = candidates(&[d.join("drive_c")], None, &HashSet::new(), "Cool Game");
        assert_eq!(c[0].path, g.join("cool game.EXE"));
        assert_eq!(c[0].why, "găsit");
        assert!(c.iter().all(|x| !x.path.ends_with("unins000.exe") && !x.path.ends_with("foo.exe")));
        assert_eq!(c.len(), 3);
        let before: HashSet<PathBuf> = [g.join("cool game.EXE"), g.join("helper.exe")].into();
        let c = candidates(&[d.join("drive_c")], None, &before, "Cool Game");
        assert_eq!(c.len(), 1);
        assert_eq!((c[0].path.clone(), c[0].why), (g.join("CoolGame.exe"), "nou"));
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn lnk_case_insensitive() {
        let d = tmp("lnk");
        put(&d.join("drive_c/Games/Test/test.exe"), 10);
        let target = b"C:\\Games\\Test\\TEST.EXE\0";
        let mut li = vec![0u8; 28];
        li[4..8].copy_from_slice(&28u32.to_le_bytes()); // header size
        li[8..12].copy_from_slice(&1u32.to_le_bytes()); // VolumeIDAndLocalBasePath
        li[16..20].copy_from_slice(&28u32.to_le_bytes()); // LocalBasePathOffset
        li[24..28].copy_from_slice(&(28 + target.len() as u32).to_le_bytes()); // suffix -> "\0"
        li.extend_from_slice(target);
        li.push(0);
        let size = li.len() as u32;
        li[0..4].copy_from_slice(&size.to_le_bytes());
        let mut b = vec![0u8; 0x4C];
        b[0..4].copy_from_slice(&0x4Cu32.to_le_bytes());
        b[0x14..0x18].copy_from_slice(&2u32.to_le_bytes()); // HasLinkInfo
        b.extend(li);
        put(&d.join("drive_c/users/steamuser/Desktop/Test.lnk"), 0);
        fs::write(d.join("drive_c/users/steamuser/Desktop/Test.lnk"), b).unwrap();
        assert_eq!(lnk_targets(&d), vec![d.join("drive_c/Games/Test/test.exe")]);
        let c = candidates(&[], Some(&d), &HashSet::new(), "Test");
        assert_eq!(c[0].why, "scurtătură");
        fs::remove_dir_all(&d).unwrap();
    }
}
