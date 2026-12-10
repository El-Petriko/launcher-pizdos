#![allow(clippy::type_complexity)] // a few one-off statics/tuples; type aliases would add names, not clarity
mod art;
mod game;
mod gui;
mod install;
mod launch;
mod proton;
mod remove;
mod sgdb;
mod findexe;
mod setup;
mod state;

const HELP: &str = "launcher-pizdos - launcher de jocuri Windows (umu-run + GE-Proton)

Folosire: launcher-pizdos [comandă]

  (fără comandă)                 deschide fereastra
  list                           listează jocurile
  run <slug>                     pornește un joc
  install <slug> <sursă> <dest> [--exe E] [--name N] [--proton V]
                                 instalează un repack DODI sau o arhivă zip/7z/rar
  setup <slug> <setup.exe> [--name N] [--proton V]
                                 rulează un installer sub Proton, apoi alegi exe-ul jocului
  add <slug> <folder> [--name N] [--proton V]
                                 adaugă un joc deja instalat
  cover <slug> <imagine>         setează coperta (png/jpg/jpeg/webp)
  hero <slug> <imagine>          setează imaginea lată de fundal (de ex. 1920x1080)
  art [slug...]                  descarcă copertă, hero și logo de la SteamGridDB
                                 (cheia în ~/.config/launcher-pizdos/steamgriddb.key sau SGDB_KEY)
  help, -h, --help               acest text
  --version                      versiunea

Slug: doar a-z, 0-9 și -.";

/// Slugs name files under the config dir: keep them to [a-z0-9-] (same rule as gui.rs).
fn check_slug(slug: &str) -> Result<(), String> {
    match !slug.is_empty() && slug.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-') {
        true => Ok(()),
        false => Err(format!("slug invalid: „{slug}” (doar a-z, 0-9, -)")),
    }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let v: Vec<&str> = a.iter().map(String::as_str).collect();
    match v.as_slice() {
        ["help"] | ["-h"] | ["--help"] => return println!("{HELP}"),
        ["--version"] => return println!("launcher-pizdos {}", env!("CARGO_PKG_VERSION")),
        _ => {}
    }
    let usage = |why: &str| -> ! {
        eprintln!("{why}\n\n{HELP}");
        std::process::exit(2)
    };
    let known = matches!(
        v.as_slice(),
        [] | ["list"] | ["art", ..] | ["run", _] | ["cover", _, _] | ["hero", _, _] | ["install", _, _, _, ..] | ["setup", _, _, ..] | ["add", _, _, ..]
    );
    if !known {
        usage("argumente necunoscute sau lipsă");
    }
    let slugs: &[&str] = match v.as_slice() {
        ["art", s @ ..] => s,
        ["run" | "cover" | "hero" | "install" | "setup" | "add", _, ..] => &v[1..2],
        _ => &[],
    };
    if let Some(e) = slugs.iter().find_map(|s| check_slug(s).err()) {
        eprintln!("eroare: {e}");
        std::process::exit(2);
    }
    game::migrate_art(&game::config_dir());
    let r = match v.as_slice() {
        [] => gui::run(),
        ["list"] => list(),
        ["run", slug] => run(slug),
        ["cover", slug, img] => game::set_cover(&game::config_dir(), slug, std::path::Path::new(img)),
        ["hero", slug, img] => game::set_hero(&game::config_dir(), slug, std::path::Path::new(img)),
        ["install", rest @ ..] => install::run(&game::config_dir(), rest),
        ["setup", rest @ ..] => setup::setup_cmd(&game::config_dir(), rest),
        ["add", rest @ ..] => setup::add_cmd(&game::config_dir(), rest),
        ["art", rest @ ..] => sgdb::run(&game::config_dir(), rest),
        _ => unreachable!(),
    };
    if let Err(e) = r {
        eprintln!("eroare: {e}");
        std::process::exit(1);
    }
}

fn list() -> Result<(), String> {
    let st = state::load(&game::state_dir());
    for (slug, g) in game::load_all(&game::config_dir()) {
        let e = st.get(&slug).cloned().unwrap_or_default();
        println!("{slug:<12} {:<28} {:>8}  {}", g.name, state::fmt_playtime(e.playtime_secs), state::fmt_date(e.last_played));
    }
    Ok(())
}

/// Returns seconds played and the session log.
pub fn run_game(slug: &str) -> Result<(u64, std::path::PathBuf), String> {
    let (_, g) = game::load_all(&game::config_dir()).into_iter().find(|(s, _)| s == slug).ok_or(format!("joc necunoscut: {slug}"))?;
    let sd = game::state_dir();
    state::recover(&sd);
    launch::run(slug, &g, &sd)
}

fn run(slug: &str) -> Result<(), String> {
    let (s, _) = run_game(slug)?;
    println!("Jucat {}", state::fmt_playtime(s));
    Ok(())
}
