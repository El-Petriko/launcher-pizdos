// `cargo build` also builds the web UI (ui/dist); needs node + npm (PKGBUILD prepare() runs `npm ci`).
fn main() {
    println!("cargo:rerun-if-changed=ui/src");
    println!("cargo:rerun-if-changed=ui/index.html");
    println!("cargo:rerun-if-changed=ui/package.json");
    let npm = |args: &[&str]| {
        let ok = std::process::Command::new("npm").args(["--prefix", "ui"]).args(args).status().is_ok_and(|s| s.success());
        assert!(ok, "npm {} în ui/ a eșuat (lipsește node/npm? pacman -S nodejs npm)", args.join(" "));
    };
    println!("cargo:rerun-if-env-changed=LPZ_SKIP_UI");
    // LPZ_SKIP_UI=1: Rust-only work while the UI is being edited elsewhere (keeps the existing ui/dist)
    if std::env::var_os("LPZ_SKIP_UI").is_some() && std::path::Path::new("ui/dist").exists() {
        return tauri_build::build();
    }
    if !std::path::Path::new("ui/node_modules").exists() {
        npm(&["ci"]);
    }
    npm(&["run", "build"]);
    tauri_build::build()
}
