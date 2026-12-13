//! Builds the Svelte UI with Vite into OUT_DIR; `web.rs` compiles the result into the binary.
use std::{env, fs, path::Path, path::PathBuf, process::Command};

fn npm(ui: &Path, args: &[&str], out: &Path) {
    let exe = if cfg!(windows) { "npm.cmd" } else { "npm" };
    let status = Command::new(exe).args(args).current_dir(ui).env("UI_OUT_DIR", out).status()
        .unwrap_or_else(|e| panic!("could not run npm ({e}). Building the web UI needs Node.js 22+: https://nodejs.org"));
    assert!(status.success(), "`npm {}` failed in ui/", args.join(" "));
}

fn modified(p: &Path) -> Option<std::time::SystemTime> {
    fs::metadata(p).and_then(|m| m.modified()).ok()
}

fn main() {
    for p in ["build.rs", "ui/src", "ui/index.html", "ui/package.json", "ui/package-lock.json", "ui/vite.config.ts", "ui/svelte.config.js", "ui/tsconfig.json"] {
        println!("cargo:rerun-if-changed={p}");
    }
    let ui = Path::new("ui");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("ui");
    // install when there are no modules yet, or the lockfile changed since the last install
    let installed = modified(&ui.join("node_modules/.package-lock.json"));
    if installed.is_none() || installed < modified(&ui.join("package-lock.json")) {
        npm(ui, &["ci", "--no-audit", "--no-fund"], &out);
    }
    npm(ui, &["run", "build"], &out);
}
