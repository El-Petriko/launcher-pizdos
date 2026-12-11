use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Game {
    pub name: String,
    pub exe: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cwd: Option<String>,
    pub prefix: String,
    pub proton: String,
    #[serde(default = "default_id")]
    pub game_id: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    #[serde(default = "yes")]
    pub prime: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dll_overrides: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sgdb_id: Option<u64>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub mangohud: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub gamemode: bool,
    /// Other exes found next to the game (absolute paths, without `exe`), max 15; see `setup::rescan`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exe_alts: Vec<String>,
    /// Logo size step in the UI (0.75 / 1 / 1.25 / 1.5), on top of the automatic same-area sizing.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub logo_scale: f32,
}

fn one() -> f32 {
    1.0
}
fn is_one(v: &f32) -> bool {
    *v == 1.0
}

fn default_id() -> String {
    "umu-0".into()
}
fn yes() -> bool {
    true
}

pub fn home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default())
}
pub fn config_dir() -> PathBuf {
    std::env::var_os("LPZ_CONFIG_DIR").map(PathBuf::from).unwrap_or_else(|| home().join(".config/launcher-pizdos"))
}
pub fn cache_dir() -> PathBuf {
    std::env::var_os("LPZ_CACHE_DIR").map(PathBuf::from).unwrap_or_else(|| home().join(".cache/launcher-pizdos"))
}
pub fn state_dir() -> PathBuf {
    std::env::var_os("LPZ_STATE_DIR").map(PathBuf::from).unwrap_or_else(|| home().join(".local/state/launcher-pizdos"))
}

/// `~` and `~/x` -> $HOME; `~user` is left alone.
pub fn expand_tilde(p: &str) -> String {
    match p.strip_prefix('~') {
        Some(r) if r.is_empty() || r.starts_with('/') => format!("{}{r}", home().display()),
        _ => p.to_string(),
    }
}

impl Game {
    pub fn cwd(&self) -> PathBuf {
        match &self.cwd {
            Some(c) => c.into(),
            None => PathBuf::from(&self.exe).parent().map(|p| p.to_path_buf()).unwrap_or_default(),
        }
    }
}

/// All games in `<config>/games`, sorted by name. Unparsable files are skipped and reported in `state::problems()`.
pub fn load_all(config: &std::path::Path) -> Vec<(String, Game)> {
    let mut v = vec![];
    crate::state::set_problem(&format!("game:{}/", config.join("games").display()), None); // forget old ones, rescan
    if let Ok(rd) = std::fs::read_dir(config.join("games")) {
        for e in rd.flatten() {
            let p = e.path();
            if p.extension().is_some_and(|x| x == "toml") {
                let fname = p.file_name().unwrap().to_string_lossy().into_owned();
                let key = format!("game:{}", p.display());
                match std::fs::read_to_string(&p).map_err(|e| e.to_string()).and_then(|s| toml::from_str::<Game>(&s).map_err(|e| e.message().to_string())) {
                    Ok(g) => {
                        v.push((p.file_stem().unwrap().to_string_lossy().into_owned(), g));
                    }
                    Err(e) => crate::state::set_problem(&key, Some(format!("Jocul din {fname} nu se poate citi: {e}"))),
                }
            }
        }
    }
    v.sort_by_key(|(_, g)| g.name.to_lowercase());
    v
}

const COVER_EXT: [&str; 4] = ["png", "jpg", "jpeg", "webp"];

fn art_path(config: &std::path::Path, dir: &str, slug: &str) -> Option<PathBuf> {
    COVER_EXT.iter().map(|e| config.join(dir).join(format!("{slug}.{e}"))).find(|p| p.exists())
}

/// First existing `<config>/covers/<slug>.{png,jpg,jpeg,webp}`.
pub fn cover_path(config: &std::path::Path, slug: &str) -> Option<PathBuf> {
    art_path(config, "covers", slug)
}

/// First existing wide hero image `<config>/heroes/<slug>.*` (full-screen background).
pub fn hero_path(config: &std::path::Path, slug: &str) -> Option<PathBuf> {
    art_path(config, "heroes", slug)
}

/// First existing `<config>/logos/<slug>.*` (transparent title image).
pub fn logo_path(config: &std::path::Path, slug: &str) -> Option<PathBuf> {
    art_path(config, "logos", slug)
}

pub fn set_cover(config: &std::path::Path, slug: &str, img: &std::path::Path) -> Result<(), String> {
    set_art(config, "covers", slug, img)
}

/// Logo: transparent border cropped (`art::trim_alpha`), saved as `logos/<slug>.png`; undecodable files are copied as is.
pub fn set_logo(config: &std::path::Path, slug: &str, img: &std::path::Path) -> Result<(), String> {
    let Ok(i) = image::open(img) else { return set_art(config, "logos", slug, img) };
    let d = config.join("logos");
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    let out = d.join(format!("{slug}.png.tmp"));
    crate::art::trim_alpha(i).save_with_format(&out, image::ImageFormat::Png).map_err(|e| e.to_string())?;
    for e in COVER_EXT {
        let _ = std::fs::remove_file(d.join(format!("{slug}.{e}")));
    }
    std::fs::rename(&out, d.join(format!("{slug}.png"))).map_err(|e| e.to_string())
}

/// Trimmed copy of a logo for the picker preview: `<cache>/logo-prev/<n>.png` (older previews are removed).
pub fn logo_preview(img: &std::path::Path) -> Result<PathBuf, String> {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let d = cache_dir().join("logo-prev");
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(600);
    for f in std::fs::read_dir(&d).into_iter().flatten().flatten() {
        if f.metadata().and_then(|m| m.modified()).is_ok_and(|t| t < old) {
            let _ = std::fs::remove_file(f.path());
        }
    }
    let i = image::open(img).map_err(|e| format!("{}: {e}", img.display()))?;
    let out = d.join(format!("{}-{}.png", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    crate::art::trim_alpha(i).save_with_format(&out, image::ImageFormat::Png).map_err(|e| e.to_string())?;
    Ok(out)
}

/// Like a cover, but an image wider than 1920 px is resized to 1920 wide and saved as `heroes/<slug>.jpg` (q90).
pub fn set_hero(config: &std::path::Path, slug: &str, img: &std::path::Path) -> Result<(), String> {
    match image::open(img) {
        Ok(i) if i.width() > 1920 => {
            let h = (i.height() as u64 * 1920 / i.width() as u64).max(1) as u32;
            let rgb = i.resize_exact(1920, h, image::imageops::FilterType::Lanczos3).to_rgb8();
            let d = config.join("heroes");
            std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
            let mut buf = vec![];
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buf, 90).encode_image(&rgb).map_err(|e| e.to_string())?;
            for e in COVER_EXT {
                let _ = std::fs::remove_file(d.join(format!("{slug}.{e}")));
            }
            std::fs::write(d.join(format!("{slug}.jpg")), buf).map_err(|e| e.to_string())
        }
        _ => set_art(config, "heroes", slug, img), // small or undecodable: copied as is
    }
}

/// Copies `img` to `<config>/<dir>/<slug>.<ext>`, removing the other extensions.
fn set_art(config: &std::path::Path, dir: &str, slug: &str, img: &std::path::Path) -> Result<(), String> {
    let ext = img.extension().and_then(|e| e.to_str()).map(str::to_lowercase).filter(|e| COVER_EXT.contains(&e.as_str())).ok_or("imaginea trebuie să fie png, jpg, jpeg sau webp")?;
    let d = config.join(dir);
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    for e in COVER_EXT {
        let _ = std::fs::remove_file(d.join(format!("{slug}.{e}")));
    }
    std::fs::copy(img, d.join(format!("{slug}.{ext}"))).map_err(|e| format!("{}: {e}", img.display()))?;
    Ok(())
}

/// Old layout: `covers/<x>-hero.<ext>` -> `heroes/<x>.<ext>`, only when `games/<x>.toml` exists,
/// `games/<x>-hero.toml` does not and `heroes/<x>.*` is missing (so a game really called `<x>-hero` keeps its cover).
pub fn migrate_art(config: &std::path::Path) {
    let Ok(rd) = std::fs::read_dir(config.join("covers")) else { return };
    for f in rd.flatten().map(|e| e.path()) {
        let (Some(stem), Some(ext)) = (f.file_stem().and_then(|s| s.to_str()), f.extension().and_then(|e| e.to_str())) else { continue };
        let Some(x) = stem.strip_suffix("-hero") else { continue };
        let toml = |s: &str| config.join("games").join(format!("{s}.toml"));
        if COVER_EXT.contains(&ext) && toml(x).exists() && !toml(stem).exists() && hero_path(config, x).is_none() {
            let _ = std::fs::create_dir_all(config.join("heroes"));
            let _ = std::fs::rename(&f, config.join("heroes").join(format!("{x}.{ext}")));
        }
    }
}

pub fn save(config: &std::path::Path, slug: &str, g: &Game) -> std::io::Result<()> {
    let d = config.join("games");
    std::fs::create_dir_all(&d)?;
    let txt = toml::to_string_pretty(g).map_err(std::io::Error::other)?;
    std::fs::write(d.join(format!("{slug}.toml")), format!("schema_version = 1\n{txt}"))
}

#[cfg(test)]
pub fn sample() -> Game {
    Game {
        name: "Test".into(),
        exe: "/g/t/t.exe".into(),
        cwd: None,
        prefix: "/g/p".into(),
        proton: "GE".into(),
        game_id: "umu-1".into(),
        args: vec!["-a".into()],
        env: BTreeMap::new(),
        prime: true,
        dll_overrides: Some("d=n".into()),
        sgdb_id: None,
        mangohud: false,
        gamemode: false,
        exe_alts: vec![],
        logo_scale: 1.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::GenericImageView;
    #[test]
    fn tilde() {
        let h = home().display().to_string();
        assert_eq!(expand_tilde("~/Games/x"), format!("{h}/Games/x"));
        assert_eq!(expand_tilde("~"), h);
        assert_eq!(expand_tilde("~u/x"), "~u/x");
        assert_eq!(expand_tilde("/a/~"), "/a/~");
    }
    #[test]
    fn roundtrip() {
        let d = std::env::temp_dir().join(format!("lpz-game-{}", std::process::id()));
        let mut g = sample();
        g.env.insert("A".into(), "1".into());
        save(&d, "t", &g).unwrap();
        let all = load_all(&d);
        std::fs::remove_dir_all(&d).ok();
        assert_eq!(all, vec![("t".to_string(), g)]);
    }
    #[test]
    fn broken_toml_reported_not_fatal() {
        let d = std::env::temp_dir().join(format!("lpz-broken-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        save(&d, "ok", &sample()).unwrap();
        assert!(std::fs::read_to_string(d.join("games/ok.toml")).unwrap().starts_with("schema_version = 1\n"));
        std::fs::write(d.join("games/zz-bad.toml"), "name = \n").unwrap();
        assert_eq!(load_all(&d).len(), 1);
        assert!(crate::state::problems().iter().any(|p| p.contains("zz-bad.toml")));
        std::fs::remove_file(d.join("games/zz-bad.toml")).unwrap();
        load_all(&d);
        assert!(!crate::state::problems().iter().any(|p| p.contains("zz-bad.toml")));
        std::fs::remove_dir_all(&d).ok();
    }
    #[test]
    fn covers() {
        let d = std::env::temp_dir().join(format!("lpz-cover-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        assert_eq!(cover_path(&d, "a"), None);
        let (p, j) = (d.join("x.png"), d.join("y.jpg"));
        std::fs::write(&p, "1").unwrap();
        std::fs::write(&j, "2").unwrap();
        set_cover(&d, "a", &p).unwrap();
        assert_eq!(cover_path(&d, "a"), Some(d.join("covers/a.png")));
        set_cover(&d, "a", &j).unwrap();
        assert_eq!(cover_path(&d, "a"), Some(d.join("covers/a.jpg")));
        assert!(!d.join("covers/a.png").exists());
        assert!(set_cover(&d, "a", &d.join("z.txt")).is_err());
        assert_eq!(hero_path(&d, "a"), None);
        set_hero(&d, "a", &p).unwrap();
        assert_eq!(hero_path(&d, "a"), Some(d.join("heroes/a.png")));
        assert_eq!(cover_path(&d, "a"), Some(d.join("covers/a.jpg"))); // hero does not leak into cover
        set_hero(&d, "a", &j).unwrap();
        assert_eq!(hero_path(&d, "a"), Some(d.join("heroes/a.jpg")));
        assert_eq!(logo_path(&d, "a"), None);
        set_logo(&d, "a", &p).unwrap();
        assert_eq!(logo_path(&d, "a"), Some(d.join("logos/a.png")));
        std::fs::remove_dir_all(&d).ok();
    }
    #[test]
    fn migrates_old_heroes() {
        let d = std::env::temp_dir().join(format!("lpz-mig-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        for (s, g) in [("a", sample()), ("b", sample()), ("b-hero", sample()), ("c", sample())] {
            save(&d, s, &g).unwrap();
        }
        let w = |f: &str| {
            std::fs::create_dir_all(d.join("covers")).unwrap();
            std::fs::write(d.join("covers").join(f), "i").unwrap();
        };
        // a: moves; b: game "b-hero" exists -> stays; c: heroes/c.* already there -> stays; z: no game -> stays
        for f in ["a-hero.jpg", "b-hero.png", "c-hero.png", "z-hero.png", "a.png"] {
            w(f);
        }
        std::fs::create_dir_all(d.join("heroes")).unwrap();
        std::fs::write(d.join("heroes/c.webp"), "h").unwrap();
        migrate_art(&d);
        assert!(d.join("heroes/a.jpg").exists() && !d.join("covers/a-hero.jpg").exists());
        for f in ["b-hero.png", "c-hero.png", "z-hero.png", "a.png"] {
            assert!(d.join("covers").join(f).exists(), "{f}");
        }
        assert!(!d.join("heroes/b.png").exists() && !d.join("heroes/c.png").exists());
        migrate_art(&d); // idempotent
        assert_eq!(hero_path(&d, "a"), Some(d.join("heroes/a.jpg")));
        std::fs::remove_dir_all(&d).ok();
    }
    #[test]
    fn hero_downscaled() {
        let d = std::env::temp_dir().join(format!("lpz-hero-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("big.png");
        image::RgbaImage::new(3000, 900).save(&p).unwrap();
        set_hero(&d, "a", &p).unwrap();
        let out = hero_path(&d, "a").unwrap();
        assert_eq!(out, d.join("heroes/a.jpg"));
        assert_eq!(image::open(out).unwrap().dimensions(), (1920, 576));
        std::fs::remove_dir_all(&d).ok();
    }
}
