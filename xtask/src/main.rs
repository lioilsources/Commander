//! Helper tasks in Rust so they run the same on all three systems (plan 0, rule 9).
//!
//!   cargo xtask demo [out]        web demo (wasm32) -> dist/web
//!   cargo xtask shots [dir] [en]  deterministic screenshots of fixed scenes -> run/shots
//!   cargo xtask lint              fmt --check, clippy -D warnings, tests (the gate)

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

const SCENES: [&str; 12] =
    ["okno", "oznacovani", "naplocho", "filtr", "kopie", "do-slozky", "predvolby", "odlozit", "kosik", "nelze", "nastaveni", "oblibene"];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("workspace").to_path_buf()
}

fn cargo() -> Command {
    Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()))
}

fn run(mut c: Command) -> Result<(), String> {
    let desc = format!("{c:?}");
    let st = c.current_dir(root()).status().map_err(|e| format!("{desc}: {e}"))?;
    if st.success() { Ok(()) } else { Err(format!("{desc} failed: {st}")) }
}

const INDEX: &str = r#"<!doctype html>
<html lang="cs">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Commander — cvičná verze</title>
<style>
  html, body { margin: 0; height: 100%; background: #00aaaa; overflow: hidden; }
  canvas { display: block; width: 100vw; height: 100vh; touch-action: none; }
  #loading { position: absolute; inset: 0; display: flex; align-items: center; justify-content: center;
    font: 18px -apple-system, "Segoe UI", Roboto, sans-serif; color: #000; }
</style>
</head>
<body>
<canvas id="commander"></canvas>
<div id="loading">Commander se načítá… · Loading…</div>
<script type="module">
  import init from "./commander_web.js";
  init().then(() => document.getElementById("loading").remove());
</script>
</body>
</html>
"#;

fn demo(out: Option<String>) -> Result<(), String> {
    let out = out.map(PathBuf::from).unwrap_or_else(|| root().join("dist/web"));
    let mut c = cargo();
    c.args(["build", "-p", "commander-web", "--release", "--target", "wasm32-unknown-unknown"]);
    run(c)?;
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let wasm = root().join("target/wasm32-unknown-unknown/release/commander_web.wasm");
    let mut b = Command::new("wasm-bindgen");
    b.arg(&wasm).args(["--target", "web", "--no-typescript", "--out-dir"]).arg(&out);
    run(b).map_err(|e| format!("{e}\n(install with: cargo install wasm-bindgen-cli --version 0.2.130)"))?;
    std::fs::write(out.join("index.html"), INDEX).map_err(|e| e.to_string())?;
    std::fs::write(out.join(".nojekyll"), "").map_err(|e| e.to_string())?;
    println!("web demo in {}", out.display());
    Ok(())
}

fn shots(dir: Option<String>, lang: Option<String>) -> Result<(), String> {
    let dir = dir.map(PathBuf::from).unwrap_or_else(|| root().join("run/shots"));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let mut c = cargo();
    c.args(["build", "-p", "commander-app", "--release"]);
    run(c)?;
    let exe = root().join("target/release").join(if cfg!(windows) { "commander.exe" } else { "commander" });
    let lang = lang.unwrap_or_else(|| "cs".into());
    for s in SCENES {
        let out = dir.join(format!("{s}-{lang}.png"));
        let mut c = Command::new(&exe);
        c.args(["--shot", s]).arg(&out).args(["--lang", &lang]);
        run(c)?;
        println!("{}", out.display());
    }
    Ok(())
}

fn lint() -> Result<(), String> {
    let mut c = cargo();
    c.args(["fmt", "--all", "--check"]);
    run(c)?;
    let mut c = cargo();
    c.args(["clippy", "--workspace", "--all-targets", "--", "-D", "warnings"]);
    run(c)?;
    let mut c = cargo();
    c.args(["test", "--workspace"]);
    run(c)
}

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let task = args.next().unwrap_or_default();
    let r = match task.as_str() {
        "demo" => demo(args.next()),
        "shots" => shots(args.next(), args.next()),
        "lint" => lint(),
        _ => Err("usage: cargo xtask demo [out] | shots [dir] [lang] | lint".into()),
    };
    match r {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
