//! `launcher-pizdos art [slug...]`: downloads cover (600x900 grid), hero and logo from SteamGridDB via curl.
use crate::game;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const API: &str = "https://www.steamgriddb.com/api/v2";

fn api_key(config: &Path) -> Result<String, String> {
    let f = config.join("steamgriddb.key");
    let k = std::env::var("SGDB_KEY").ok().or_else(|| std::fs::read_to_string(&f).ok()).map(|k| k.trim().to_string()).filter(|k| !k.is_empty());
    k.ok_or(format!("lipsește cheia SteamGridDB: pune-o în {} (sau în variabila SGDB_KEY)", f.display()))
}

/// Percent-encodes everything except unreserved characters.
fn urlencode(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// `data[0].<field>` of a SteamGridDB response.
fn first(json: &str, field: &str) -> Option<serde_json::Value> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    if v["success"] != true {
        return None;
    }
    v["data"].get(0)?.get(field).cloned()
}

fn first_id(json: &str) -> Option<u64> {
    first(json, "id")?.as_u64()
}

fn first_url(json: &str) -> Option<String> {
    first(json, "url")?.as_str().map(Into::into)
}

/// Lowercase extension of the URL path (query ignored) if it is png/jpg/jpeg/webp.
fn url_ext(url: &str) -> Option<String> {
    let path = url.split(['?', '#']).next()?;
    let e = path.rsplit_once('.')?.1.to_lowercase();
    ["png", "jpg", "jpeg", "webp"].contains(&e.as_str()).then_some(e)
}

/// curl with the auth header on stdin (not in argv); empty `key` = no header (the CDN answers 401 to one).
/// `out` = file to save to, otherwise returns the body.
fn curl(key: &str, url: &str, out: Option<&Path>) -> Result<String, String> {
    let mut c = Command::new("curl");
    c.args(["-fsSL", "--proto", "=https"]);
    if !key.is_empty() {
        c.args(["-H", "@-"]);
    }
    if let Some(o) = out {
        c.arg("-o").arg(o);
    }
    let mut ch = c.arg("--").arg(url).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| format!("curl: {e}"))?;
    let i = ch.stdin.take();
    if !key.is_empty() {
        let _ = i.map(|mut i| writeln!(i, "Authorization: Bearer {key}"));
    }
    let o = ch.wait_with_output().map_err(|e| e.to_string())?;
    if !o.status.success() {
        return Err(format!("curl: {}", String::from_utf8_lossy(&o.stderr).trim()));
    }
    Ok(String::from_utf8_lossy(&o.stdout).into_owned())
}

fn download(url: &str, slug: &str, kind: &str) -> Result<PathBuf, String> {
    let ext = url_ext(url).ok_or(format!("extensie necunoscută: {url}"))?;
    let d = std::env::var_os("LPZ_CACHE_DIR").map(PathBuf::from).unwrap_or_else(|| game::home().join(".cache/launcher-pizdos")).join("sgdb");
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    let p = d.join(format!("{slug}-{kind}.{ext}"));
    curl("", url, Some(&p))?;
    Ok(p)
}

/// Ok(true) = set, Ok(false) = nothing found.
fn fetch(key: &str, config: &Path, slug: &str, id: u64, kind: &str) -> Result<bool, String> {
    let path = match kind {
        "hero" => format!("heroes/game/{id}"),
        "logo" => format!("logos/game/{id}"),
        _ => format!("grids/game/{id}?dimensions=600x900"),
    };
    let Some(url) = first_url(&curl(key, &format!("{API}/{path}"), None)?) else { return Ok(false) };
    set_from_url(config, slug, kind, &url)?;
    Ok(true)
}

fn mark(r: Result<bool, String>) -> String {
    match r {
        Ok(true) => "✓".into(),
        Ok(false) => "— (nimic găsit)".into(),
        Err(e) => format!("— ({e})"),
    }
}

fn one(key: &str, config: &Path, slug: &str, g: &game::Game) -> Result<String, String> {
    let id = match g.sgdb_id {
        Some(id) => id,
        None => first_id(&curl(key, &format!("{API}/search/autocomplete/{}", urlencode(&g.name)), None)?).ok_or("joc negăsit pe SteamGridDB")?,
    };
    Ok(format!("copertă {}  hero {}  logo {}", mark(fetch(key, config, slug, id, "cover")), mark(fetch(key, config, slug, id, "hero")), mark(fetch(key, config, slug, id, "logo"))))
}

#[derive(serde::Serialize, Debug, PartialEq)]
pub struct Hit {
    pub id: u64,
    pub name: String,
    pub year: Option<i64>,
}

#[derive(serde::Serialize, Debug, PartialEq)]
pub struct Img {
    pub url: String,
    pub thumb: String,
    pub width: u64,
    pub height: u64,
    pub style: String,
    pub score: i64,
}

fn data(json: &str) -> Result<Vec<serde_json::Value>, String> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|e| format!("răspuns SteamGridDB invalid: {e}"))?;
    match v["success"] == true {
        true => Ok(v["data"].as_array().cloned().unwrap_or_default()),
        false => Err(format!("SteamGridDB: {}", v["errors"][0].as_str().unwrap_or("eroare"))),
    }
}

fn parse_hits(json: &str) -> Result<Vec<Hit>, String> {
    Ok(data(json)?
        .iter()
        .filter_map(|d| {
            // ponytail: mean-year arithmetic, can be off by one within ~2 days of Jan 1
            let year = d["release_date"].as_i64().map(|t| 1970 + t.div_euclid(31_556_952));
            Some(Hit { id: d["id"].as_u64()?, name: d["name"].as_str()?.into(), year })
        })
        .collect())
}

fn parse_imgs(json: &str) -> Result<Vec<Img>, String> {
    let mut v: Vec<Img> = data(json)?
        .iter()
        .filter_map(|d| {
            let url: String = d["url"].as_str()?.into();
            Some(Img {
                thumb: d["thumb"].as_str().map(Into::into).unwrap_or_else(|| url.clone()),
                url,
                width: d["width"].as_u64()?,
                height: d["height"].as_u64()?,
                style: d["style"].as_str().unwrap_or_default().into(),
                score: d["score"].as_i64().unwrap_or(0),
            })
        })
        .collect();
    v.sort_by_key(|i| std::cmp::Reverse(i.score));
    Ok(v)
}

pub fn search(config: &Path, query: &str) -> Result<Vec<Hit>, String> {
    parse_hits(&curl(&api_key(config)?, &format!("{API}/search/autocomplete/{}", urlencode(query.trim())), None)?)
}

/// `kind` = "cover" | "hero" | "logo".
pub fn images(config: &Path, id: u64, kind: &str) -> Result<Vec<Img>, String> {
    let q = "nsfw=false&humor=false";
    let u = match kind {
        "cover" => format!("{API}/grids/game/{id}?dimensions=600x900,342x482,660x930&{q}"),
        "hero" => format!("{API}/heroes/game/{id}?{q}"),
        "logo" => format!("{API}/logos/game/{id}?{q}"),
        _ => return Err(format!("tip necunoscut: {kind}")),
    };
    parse_imgs(&curl(&api_key(config)?, &u, None)?)
}

/// Downloads `url` and sets it as the game's cover/hero/logo (`kind` = "cover" | "hero" | "logo").
pub fn set_from_url(config: &Path, slug: &str, kind: &str, url: &str) -> Result<(), String> {
    let f = download(url, slug, kind)?;
    let r = match kind {
        "hero" => game::set_hero(config, slug, &f),
        "logo" => game::set_logo(config, slug, &f),
        _ => game::set_cover(config, slug, &f),
    };
    let _ = std::fs::remove_file(&f);
    r
}

/// Cover + hero + logo for one game; Ok = "copertă ✓  hero ✓  logo ✗"-style summary.
pub fn one_slug(config: &Path, slug: &str) -> Result<String, String> {
    let key = api_key(config)?;
    let (_, g) = game::load_all(config).into_iter().find(|(s, _)| s == slug).ok_or(format!("joc necunoscut: {slug}"))?;
    one(&key, config, slug, &g)
}

pub fn run(config: &Path, slugs: &[&str]) -> Result<(), String> {
    let key = api_key(config)?;
    let all = game::load_all(config);
    if let Some(s) = slugs.iter().find(|s| !all.iter().any(|(a, _)| a == *s)) {
        return Err(format!("joc necunoscut: {s}"));
    }
    for (slug, g) in all.iter().filter(|(s, _)| slugs.is_empty() || slugs.contains(&s.as_str())) {
        match one(&key, config, slug, g) {
            Ok(l) => println!("{slug}: {l}"),
            Err(e) => println!("{slug}: eroare — {e}"),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_id_and_url() {
        assert_eq!(first_id(r#"{"success":true,"data":[{"id":42,"name":"x"},{"id":7}]}"#), Some(42));
        assert_eq!(first_id(r#"{"success":true,"data":[]}"#), None);
        assert_eq!(first_id(r#"{"success":false,"errors":["x"]}"#), None);
        assert_eq!(first_url(r#"{"success":true,"data":[{"url":"https://cdn/a.png"}]}"#).as_deref(), Some("https://cdn/a.png"));
        assert_eq!(first_url("nu e json"), None);
    }

    #[test]
    fn parses_hits_and_images() {
        let h = parse_hits(r#"{"success":true,"data":[{"id":1,"name":"GTA","release_date":1099094400,"verified":true},{"id":2,"name":"X"}]}"#).unwrap();
        assert_eq!(h, vec![Hit { id: 1, name: "GTA".into(), year: Some(2004) }, Hit { id: 2, name: "X".into(), year: None }]);
        assert!(parse_hits(r#"{"success":false,"errors":["bad key"]}"#).unwrap_err().contains("bad key"));
        let i = parse_imgs(r#"{"success":true,"data":[{"url":"u1","thumb":"t1","width":600,"height":900,"style":"alternate","score":1},{"url":"u2","width":342,"height":482,"score":9}]}"#).unwrap();
        assert_eq!(i[0], Img { url: "u2".into(), thumb: "u2".into(), width: 342, height: 482, style: "".into(), score: 9 });
        assert_eq!(i[1].thumb, "t1");
    }

    #[test]
    #[ignore] // needs a real key: cargo test -- --ignored --nocapture
    fn live_smoke() {
        let c = game::config_dir();
        let h = search(&c, "Grand Theft Auto San Andreas").unwrap();
        let im = images(&c, h[0].id, "cover").unwrap();
        println!("hits {} first {:?}; covers {}", h.len(), h[0], im.len());
    }

    #[test]
    fn encodes_names() {
        assert_eq!(urlencode("Grand Theft Auto: III"), "Grand%20Theft%20Auto%3A%20III");
        assert_eq!(urlencode("a-b_c.d~e"), "a-b_c.d~e");
    }

    #[test]
    fn extension_from_url() {
        assert_eq!(url_ext("https://cdn.x/grid/a.PNG").as_deref(), Some("png"));
        assert_eq!(url_ext("https://cdn.x/a.webp?x=1.gif").as_deref(), Some("webp"));
        assert_eq!(url_ext("https://cdn.x/a.gif"), None);
        assert_eq!(url_ext("https://cdn.x/noext"), None);
    }
}
