//! Tauri window: the web UI in ui/ talks to the core through these commands.
use crate::{art, game, remove, state};
use serde::Serialize;

#[derive(Serialize)]
struct GameView {
    slug: String,
    name: String,
    playtime_secs: u64,
    last_played: u64,
    favorite: bool,
    has_cover: bool,
    has_hero: bool,
    has_logo: bool,
    logo_scale: f32,
    exe_missing: bool,
    /// Dominant cover colour as #rrggbb (Oțel blue without a cover).
    accent: String,
    /// Seconds per day for the last 7 days and per week for the last 4 (oldest first).
    days: Vec<u64>,
    weeks: Vec<u64>,
    /// Seconds per day for the last 365 days (oldest first).
    history: Vec<u64>,
}

/// Cover accent by (path, mtime): reloads (every window focus) decode only new or changed covers.
fn accent_of(p: &std::path::Path) -> (u8, u8, u8) {
    static CACHE: std::sync::Mutex<Option<std::collections::HashMap<std::path::PathBuf, (std::time::SystemTime, (u8, u8, u8))>>> = std::sync::Mutex::new(None);
    let mt = std::fs::metadata(p).and_then(|m| m.modified()).ok();
    if let Some(mt) = mt {
        if let Some((t, c)) = CACHE.lock().unwrap().get_or_insert_default().get(p) {
            if *t == mt { return *c; }
        }
    }
    let c = image::open(p).ok().map(|i| art::accent(&i)).unwrap_or((0x6f, 0x8d, 0xff));
    if let Some(mt) = mt {
        CACHE.lock().unwrap().get_or_insert_default().insert(p.into(), (mt, c));
    }
    c
}

#[tauri::command]
async fn games() -> Result<Vec<GameView>, String> {
    blocking(|| Ok(games_now())).await
}

fn games_now() -> Vec<GameView> {
    let (cfg, st, now) = (game::config_dir(), state::load(&game::state_dir()), state::now());
    game::load_all(&cfg)
        .into_iter()
        .map(|(slug, g)| {
            let e = st.get(&slug).cloned().unwrap_or_default();
            GameView {
                accent: {
                    let (r, g, b) = game::cover_path(&cfg, &slug).map(|p| accent_of(&p)).unwrap_or((0x6f, 0x8d, 0xff));
                    format!("#{r:02x}{g:02x}{b:02x}")
                },
                has_cover: game::cover_path(&cfg, &slug).is_some(),
                has_hero: game::hero_path(&cfg, &slug).is_some(),
                has_logo: game::logo_path(&cfg, &slug).is_some(),
                logo_scale: g.logo_scale,
                exe_missing: !std::path::Path::new(&g.exe).exists(),
                days: state::per_day(std::iter::once(&e), now, 7),
                history: state::per_day(std::iter::once(&e), now, 365),
                weeks: state::per_week(std::iter::once(&e), now, 4),
                slug,
                name: g.name,
                playtime_secs: e.playtime_secs,
                last_played: e.last_played,
                favorite: e.favorite,
            }
        })
        .collect()
}

/// Broken game TOMLs and recovered/lost state.toml, in Romanian (filled by the last load).
#[tauri::command]
fn problems() -> Vec<String> {
    state::problems()
}

#[tauri::command]
fn toggle_favorite(slug: String) -> Result<bool, String> {
    state::toggle_favorite(&game::state_dir(), &slug).map_err(|e| e.to_string())
}

#[tauri::command]
async fn game_sizes(slug: String) -> Result<remove::Sizes, String> {
    check_slug(&slug)?;
    blocking(move || Ok(remove::sizes(&game::config_dir(), &game::home(), &slug))).await
}

#[tauri::command]
async fn remove_game(slug: String, prefix: bool, folder: bool) -> Result<(), String> {
    check_slug(&slug)?;
    if crate::launch::is_running(&slug) { return Err("jocul rulează: oprește-l întâi".into()); }
    blocking(move || remove::remove(&game::config_dir(), &game::state_dir(), &game::home(), &slug, prefix, folder)).await
}

#[derive(Serialize, Clone)]
struct Played {
    slug: String,
    secs: u64,
    error: Option<String>,
    /// Last 20 log lines when the game exited with a non-zero code.
    log_tail: Option<String>,
}

/// Starts the game on a thread and returns at once; the end comes as the `played` event.
#[tauri::command]
fn play(app: tauri::AppHandle, slug: String) -> Result<(), String> {
    use tauri::Emitter;
    check_slug(&slug)?;
    let cfg = game::config_dir();
    let all = game::load_all(&cfg);
    let run: Vec<String> = crate::launch::running().into_iter().map(|(s, _)| s).collect();
    crate::launch::check_can_start(&slug, &run, |s| all.iter().find(|(k, _)| k == s).map(|(_, g)| (g.name.clone(), g.prefix.clone())))?;
    std::thread::spawn(move || {
        let r = crate::run_game(&slug);
        let (secs, error, log_tail) = match r {
            Ok((s, log)) => (s, None, (crate::launch::last_exit(&slug).is_some_and(|c| c != 0)).then(|| crate::launch::tail(&log, 20))),
            Err(e) => (0, Some(e), None),
        };
        let _ = app.emit("played", Played { slug, secs, error, log_tail });
    });
    Ok(())
}

#[derive(Serialize)]
struct Running {
    slug: String,
    start: u64,
}

/// Every game running now (started here or adopted), with its start in unix seconds.
#[tauri::command]
fn running() -> Vec<Running> {
    crate::launch::running().into_iter().map(|(slug, start)| Running { slug, start }).collect()
}

/// Stops a running game (wineserver -k, then SIGTERM on its process group); `play`'s thread then emits `played`.
#[tauri::command]
fn stop(slug: String) -> Result<(), String> {
    check_slug(&slug)?;
    crate::launch::stop(&slug, &entry(slug.clone())?)
}

/// `tool` = winecfg | winetricks | folder, on the game's prefix; returns at once.
#[tauri::command]
fn prefix_tool(slug: String, tool: String) -> Result<(), String> {
    check_slug(&slug)?;
    crate::launch::prefix_tool(&entry(slug)?, &tool)
}

/// Slugs name files under the config dir: keep them to [a-z0-9-].
fn check_slug(slug: &str) -> Result<(), String> {
    match !slug.is_empty() && slug.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-') {
        true => Ok(()),
        false => Err(format!("slug invalid: „{slug}” (doar a-z, 0-9, -)")),
    }
}

/// Blocking core work off the UI thread.
async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())?
}

/// The full TOML entry (settings dialog = entry editor).
#[tauri::command]
fn entry(slug: String) -> Result<game::Game, String> {
    game::load_all(&game::config_dir()).into_iter().find(|(s, _)| *s == slug).map(|(_, g)| g).ok_or(format!("joc necunoscut: {slug}"))
}

#[tauri::command]
fn save_entry(slug: String, game: game::Game) -> Result<(), String> {
    check_slug(&slug)?;
    if game.name.trim().is_empty() || game.exe.trim().is_empty() {
        return Err("numele și exe-ul nu pot fi goale".into());
    }
    game::save(&game::config_dir(), &slug, &game).map_err(|e| e.to_string())
}

/// Recomputes and saves the game's other detected exes.
#[tauri::command]
async fn rescan_exes(slug: String) -> Result<Vec<String>, String> {
    check_slug(&slug)?;
    blocking(move || crate::setup::rescan(&game::config_dir(), &slug)).await
}

#[tauri::command]
fn protons() -> Vec<String> {
    crate::proton::list()
}

/// Cover + hero + logo from SteamGridDB.
#[tauri::command]
async fn fetch_art(slug: String) -> Result<String, String> {
    blocking(move || crate::sgdb::one_slug(&game::config_dir(), &slug)).await
}

#[tauri::command]
async fn sgdb_search(query: String) -> Result<Vec<crate::sgdb::Hit>, String> {
    blocking(move || crate::sgdb::search(&game::config_dir(), &query)).await
}

#[tauri::command]
async fn sgdb_images(id: u64, kind: String) -> Result<Vec<crate::sgdb::Img>, String> {
    blocking(move || crate::sgdb::images(&game::config_dir(), id, &kind)).await
}

fn check_kind(kind: &str) -> Result<(), String> {
    match kind {
        "cover" | "hero" | "logo" => Ok(()),
        _ => Err(format!("tip necunoscut: {kind}")),
    }
}

#[tauri::command]
async fn set_art_url(slug: String, kind: String, url: String) -> Result<(), String> {
    check_slug(&slug)?;
    check_kind(&kind)?;
    blocking(move || crate::sgdb::set_from_url(&game::config_dir(), &slug, &kind, &url)).await
}

#[tauri::command]
async fn set_art_file(slug: String, kind: String, path: String) -> Result<(), String> {
    check_slug(&slug)?;
    check_kind(&kind)?;
    blocking(move || {
        let p = std::path::PathBuf::from(game::expand_tilde(&path));
        match kind.as_str() {
            "hero" => game::set_hero(&game::config_dir(), &slug, &p),
            "logo" => game::set_logo(&game::config_dir(), &slug, &p),
            _ => game::set_cover(&game::config_dir(), &slug, &p),
        }
    })
    .await
}

/// Trimmed local copy of a logo (SteamGridDB `url` or local `path`) for the picker preview; returns its path.
#[tauri::command]
async fn logo_preview(slug: String, url: Option<String>, path: Option<String>) -> Result<String, String> {
    check_slug(&slug)?;
    blocking(move || {
        use std::hash::{Hash, Hasher};
        match (url, path) {
            (Some(u), _) => {
                let mut h = std::collections::hash_map::DefaultHasher::new();
                u.hash(&mut h); // one file per url: fast arrow-key browsing does not race on a shared download
                let src = crate::sgdb::download(&u, &slug, &format!("logo-src-{:x}", h.finish()))?;
                let r = game::logo_preview(&src);
                let _ = std::fs::remove_file(&src);
                r
            }
            (_, Some(p)) => game::logo_preview(std::path::Path::new(&game::expand_tilde(&p))),
            _ => Err("lipsește imaginea".into()),
        }
        .map(|p| p.display().to_string())
    })
    .await
}

/// The game's logo file as bytes, for the paint dialog (a canvas fed from cover:// would be tainted and unsaveable).
#[tauri::command]
fn logo_bytes(slug: String) -> Result<tauri::ipc::Response, String> {
    check_slug(&slug)?;
    let p = game::logo_path(&game::config_dir(), &slug).ok_or("jocul nu are logo")?;
    std::fs::read(&p).map(tauri::ipc::Response::new).map_err(|e| e.to_string())
}

/// Saves a PNG drawn in the paint dialog as the game's logo (trimmed like any logo).
#[tauri::command]
async fn save_logo_png(slug: String, png: Vec<u8>) -> Result<(), String> {
    check_slug(&slug)?;
    blocking(move || {
        let d = game::cache_dir();
        std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
        let tmp = d.join(format!("paint-{slug}.png"));
        std::fs::write(&tmp, png).map_err(|e| e.to_string())?;
        let r = game::set_logo(&game::config_dir(), &slug, &tmp);
        let _ = std::fs::remove_file(&tmp);
        r
    })
    .await
}

/// Saves only the logo size step of a game.
#[tauri::command]
fn set_logo_scale(slug: String, scale: f32) -> Result<(), String> {
    check_slug(&slug)?;
    if !(0.5..=2.0).contains(&scale) { return Err(format!("mărime invalidă: {scale}")); }
    let mut g = entry(slug.clone())?;
    g.logo_scale = scale;
    game::save(&game::config_dir(), &slug, &g).map_err(|e| e.to_string())
}

/// Native file dialog. kind = file | dir | exe | image; `start` opens it there (or in the nearest existing parent).
#[tauri::command]
async fn browse(app: tauri::AppHandle, kind: String, start: Option<String>) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    let mut d = app.dialog().file();
    let mut p = std::path::PathBuf::from(game::expand_tilde(start.as_deref().unwrap_or("").trim()));
    while !p.as_os_str().is_empty() && !p.is_dir() {
        p.pop();
    }
    if !p.as_os_str().is_empty() {
        d = d.set_directory(p);
    }
    match kind.as_str() {
        "exe" => d = d.add_filter("Executabile", &["exe", "msi", "bat"]),
        "image" => d = d.add_filter("Imagini", &["png", "jpg", "jpeg", "webp"]),
        _ => {}
    }
    blocking(move || {
        let r = if kind == "dir" { d.blocking_pick_folder() } else { d.blocking_pick_file() };
        Ok(r.and_then(|f| f.into_path().ok()).map(|p| p.display().to_string()))
    })
    .await
}

#[derive(Serialize)]
struct Pending {
    name: String,
    prefix: String,
    proton: String,
    exes: Vec<String>,
}

/// Installs or adds from any source (see install::auto). None = done; Some = the user picks the exe, then `create`.
#[tauri::command]
async fn install(slug: String, src: String, dest: String, name: String) -> Result<Option<Pending>, String> {
    check_slug(&slug)?;
    let name = Some(name.trim().to_string()).filter(|n| !n.is_empty());
    blocking(move || {
        let cfg = game::config_dir();
        let p = crate::install::auto(&cfg, &slug, &src, &dest, name)?;
        if p.is_none() {
            let _ = crate::sgdb::one_slug(&cfg, &slug); // artwork is a bonus; the entry is saved
        }
        Ok(p.map(|p| Pending {
            name: p.name,
            prefix: p.prefix.display().to_string(),
            proton: p.proton,
            exes: p.cands.iter().map(|c| c.path.display().to_string()).collect(),
        }))
    })
    .await
}

/// Kills the tools of the install of `slug`; its `install` call then fails with "Instalare anulată".
#[tauri::command]
fn cancel_install(slug: String) -> Result<(), String> {
    check_slug(&slug)?;
    crate::install::cancel(&slug);
    Ok(())
}

/// Spinner text for the route `install` will take.
#[tauri::command]
async fn install_route(src: String) -> String {
    blocking(move || Ok::<_, String>(crate::install::route_label(&src))).await.unwrap_or_default()
}

/// Saves the entry for the exe picked after `install`; returns the SteamGridDB outcome.
#[tauri::command]
async fn create(slug: String, name: String, prefix: String, proton: String, exe: String) -> Result<String, String> {
    check_slug(&slug)?;
    blocking(move || crate::setup::create(&game::config_dir(), &slug, &name, prefix.as_ref(), &proton, exe.as_ref())).await
}

/// The UI's exit dialog said yes.
#[tauri::command]
fn quit(app: tauri::AppHandle) {
    crate::install::kill_all();
    app.exit(0);
}

/// T0 probe: the UI reports its frame rate every 2 s.
#[tauri::command]
fn fps(n: u32) {
    eprintln!("fps {n}");
}

/// T0 probe: `LPZ_T0=nodrift,noblur,noglass` turns parts of the UI off to find what costs frames.
#[tauri::command]
fn probe() -> String {
    std::env::var("LPZ_T0").unwrap_or_default()
}

/// `cover://localhost/<slug>` -> cover image, `?hero` -> hero image, `?logo` -> logo (404 if missing).
fn cover(req: &tauri::http::Request<Vec<u8>>) -> tauri::http::Response<Vec<u8>> {
    let cfg = game::config_dir();
    let slug = req.uri().path().trim_start_matches('/');
    // `?hero&v=N`: v only busts the webview cache after new artwork
    let p = match req.uri().query() {
        // `/_file?path=<percent-encoded>`: preview of a local image picked in the UI (image extensions only)
        Some(q) if slug == "_file" => q.split('&').find_map(|x| x.strip_prefix("path=")).map(|v| std::path::PathBuf::from(percent_decode(v))).filter(|p| {
            p.extension().and_then(|e| e.to_str()).is_some_and(|e| ["png", "jpg", "jpeg", "webp"].contains(&e.to_lowercase().as_str()))
        }),
        Some(q) if q.split('&').any(|x| x == "hero") => game::hero_path(&cfg, slug),
        Some(q) if q.split('&').any(|x| x == "logo") => game::logo_path(&cfg, slug),
        _ => game::cover_path(&cfg, slug),
    };
    let b = tauri::http::Response::builder();
    match p.and_then(|p| std::fs::read(&p).ok().map(|d| (p, d))) {
        Some((p, d)) => {
            let mime = match p.extension().and_then(|e| e.to_str()) {
                Some("png") => "image/png",
                Some("webp") => "image/webp",
                _ => "image/jpeg",
            };
            b.header("Content-Type", mime).body(d).unwrap()
        }
        None => b.status(404).body(vec![]).unwrap(),
    }
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let (mut o, mut i) = (vec![], 0);
    while i < b.len() {
        match (b[i], b.get(i + 1..i + 3).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok())) {
            (b'%', Some(v)) => (o.push(v), i += 3),
            (c, _) => (o.push(c), i += 1),
        };
    }
    String::from_utf8_lossy(&o).into_owned()
}

pub fn run() -> Result<(), String> {
    state::recover(&game::state_dir());
    game::migrate_art(&game::config_dir());
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .register_uri_scheme_protocol("cover", |_, req| cover(&req))
        .setup(|app| {
            use tauri::Emitter;
            let h = app.handle().clone();
            let hp = h.clone();
            crate::install::set_progress(move |slug, line| {
                let _ = hp.emit("install-progress", serde_json::json!({ "slug": slug, "line": line }));
            });
            let cfg = game::config_dir();
            crate::launch::adopt(
                &game::state_dir(),
                |slug| game::load_all(&cfg).into_iter().find(|(s, _)| s == slug).map(|(_, g)| g.prefix),
                state::prefix_alive,
                move |slug, secs| {
                    let _ = h.emit("played", Played { slug: slug.into(), secs, error: None, log_tail: None });
                },
                std::time::Duration::from_secs(3),
            );
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![games, problems, toggle_favorite, play, running, quit, fps, probe, entry, stop, prefix_tool, save_entry, protons, fetch_art, install, install_route, create, game_sizes, remove_game, browse, sgdb_search, sgdb_images, set_art_url, set_art_file, logo_preview, set_logo_scale, logo_bytes, save_logo_png, rescan_exes, cancel_install])
        // Alt+F4, the X and the taskbar all arrive here: ask in the UI instead of closing.
        .on_window_event(|w, e| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = e {
                use tauri::Emitter;
                api.prevent_close();
                let _ = w.emit("close-requested", ());
            }
        })
        .build(tauri::generate_context!())
        .map_err(|e| e.to_string())?
        .run(|_, e| {
            if let tauri::RunEvent::Exit = e {
                crate::install::kill_all(); // no orphan 7z/wine after the window is gone
            }
        });
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn percent() {
        assert_eq!(super::percent_decode("%2Fhome%2Fp%20x%C8%99.png"), "/home/p xș.png");
        assert_eq!(super::percent_decode("a%zz%4"), "a%zz%4");
    }
    #[test]
    fn slugs() {
        assert!(super::check_slug("gta-3").is_ok());
        for bad in ["", "../x", "A", "a b", "a/b"] {
            assert!(super::check_slug(bad).is_err(), "{bad}");
        }
    }
}
