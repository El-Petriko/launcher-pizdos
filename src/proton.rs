use std::path::PathBuf;

/// Proton install roots, in priority order.
fn roots() -> Vec<PathBuf> {
    let h = crate::game::home();
    vec![
        h.join(".local/share/Steam/compatibilitytools.d"),
        h.join(".steam/root/compatibilitytools.d"),
        h.join(".var/app/com.valvesoftware.Steam/data/Steam/compatibilitytools.d"),
        "/usr/share/steam/compatibilitytools.d".into(),
    ]
}

/// (name, dir) of every Proton under `roots`; the first root wins on duplicate names. Sorted by name.
fn find(roots: &[PathBuf]) -> Vec<(String, PathBuf)> {
    let mut v: Vec<(String, PathBuf)> = vec![];
    for r in roots {
        for e in std::fs::read_dir(r).into_iter().flatten().flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            if e.path().join("proton").is_file() && !v.iter().any(|(m, _)| *m == n) {
                v.push((n, e.path()));
            }
        }
    }
    v.sort();
    v
}

/// Digit runs of a name as numbers: "GE-Proton10-9" -> [10, 9].
pub fn version_key(s: &str) -> Vec<u64> {
    s.split(|c: char| !c.is_ascii_digit()).filter_map(|x| x.parse().ok()).collect()
}

pub fn list() -> Vec<String> {
    find(&roots()).into_iter().map(|(n, _)| n).collect()
}

/// `name` if installed, else the newest GE-Proton (also when `name` is empty), with a warning on stderr.
fn resolve_in(roots: &[PathBuf], name: &str) -> Result<PathBuf, String> {
    let all = find(roots);
    if let Some((_, p)) = all.iter().find(|(n, _)| n == name) {
        return Ok(p.clone());
    }
    let Some((n, p)) = all.into_iter().filter(|(n, _)| n.starts_with("GE-Proton")).max_by_key(|(n, _)| version_key(n)) else {
        return Err(if name.is_empty() { "niciun GE-Proton instalat".into() } else { format!("Proton '{name}' nu există și nu e instalat niciun GE-Proton") });
    };
    if !name.is_empty() {
        eprintln!("avertisment: Proton '{name}' lipsește, folosesc {n}");
    }
    Ok(p)
}

pub fn resolve(name: &str) -> Result<PathBuf, String> {
    resolve_in(&roots(), name)
}

/// True if `name` is an executable-looking entry in PATH.
pub fn which(name: &str) -> bool {
    which_in(&std::env::var_os("PATH").unwrap_or_default(), name)
}

fn which_in(path: &std::ffi::OsStr, name: &str) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::env::split_paths(path).any(|d| std::fs::metadata(d.join(name)).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;
    fn mk(d: &Path, names: &[&str]) {
        for n in names {
            std::fs::create_dir_all(d.join(n)).unwrap();
            std::fs::write(d.join(n).join("proton"), "").unwrap();
        }
    }
    #[test]
    fn natural_versions() {
        let mut v = vec!["GE-Proton10-9", "GE-Proton9-27", "GE-Proton10-25"];
        v.sort_by_key(|s| version_key(s));
        assert_eq!(v, ["GE-Proton9-27", "GE-Proton10-9", "GE-Proton10-25"]);
    }
    #[test]
    fn resolves() {
        let b = std::env::temp_dir().join(format!("lpz-proton-{}", std::process::id()));
        let (a, c, none) = (b.join("a"), b.join("c"), b.join("missing"));
        mk(&a, &["GE-Proton9-27", "GE-Proton10-9", "dup"]);
        mk(&c, &["GE-Proton10-25", "dup", "proton-cachyos"]);
        std::fs::create_dir_all(a.join("junk")).unwrap(); // no `proton` file
        let r = [a.clone(), none.clone(), c.clone()];
        assert_eq!(find(&r).len(), 5);
        assert_eq!(resolve_in(&r, "dup").unwrap(), a.join("dup")); // first root wins
        assert_eq!(resolve_in(&r, "proton-cachyos").unwrap(), c.join("proton-cachyos"));
        assert_eq!(resolve_in(&r, "GE-Proton1-1").unwrap(), c.join("GE-Proton10-25")); // fallback
        assert_eq!(resolve_in(&r, "").unwrap(), c.join("GE-Proton10-25"));
        assert!(resolve_in(&[none], "x").is_err());
        assert!(resolve_in(&[b.join("a/junk")], "").is_err());
        std::fs::remove_dir_all(&b).ok();
    }
    #[test]
    fn which_finds_executables() {
        let d = std::env::temp_dir().join(format!("lpz-which-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("x"), "").unwrap();
        assert!(!which_in(d.as_os_str(), "x")); // not executable
        std::fs::set_permissions(d.join("x"), std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        assert!(which_in(d.as_os_str(), "x") && !which_in(d.as_os_str(), "y"));
        std::fs::remove_dir_all(&d).ok();
    }
}
