//! Helper tasks in Rust so they run the same on all three systems (plan 0, rule 9).
//!
//!   cargo xtask demo [out]        web demo (wasm32) -> dist/web
//!   cargo xtask shots [dir] [en]  deterministic screenshots of fixed scenes -> run/shots
//!   cargo xtask lint              fmt --check, clippy -D warnings, tests (the gate)
//!   cargo xtask licenses [--check] third-party licences -> THIRD-PARTY-LICENSES.md; no GPL
//!   cargo xtask package [out]     release package for this system -> dist/ (plan F8); with
//!                                 COMMANDER_LIBMPV_BUNDLE=<dir> the LGPL libmpv goes in too

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

const SCENES: [&str; 15] = [
    "okno",
    "oznacovani",
    "naplocho",
    "filtr",
    "kopie",
    "do-slozky",
    "predvolby",
    "odlozit",
    "kosik",
    "nelze",
    "nastaveni",
    "oblibene",
    "srovnat",
    "galerie",
    "nahled",
];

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

// ---------------------------------------------------------------- licences (plan 12.9)

/// Licences the plan allows (12.9): MIT, Apache-2.0, BSD, MPL, LGPL (dynamically) and the
/// permissive rest; never GPL.
fn licence_ok(l: &str) -> bool {
    // "A OR B": one acceptable choice is enough; "A AND B": all must be acceptable.
    let ok_one = |x: &str| {
        let x = x.trim().trim_matches(['(', ')']);
        !(x.starts_with("GPL") || x.starts_with("AGPL")) || x.contains("WITH")
    };
    l.split(" OR ").any(|alt| alt.split(" AND ").all(ok_one)) || l.contains('/') && l.split('/').any(ok_one)
}

fn licences() -> Result<String, String> {
    let out = cargo()
        .args(["metadata", "--format-version", "1", "--filter-platform"])
        .arg(host_triple())
        .current_dir(root())
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).into_owned());
    }
    let meta: serde_json::Value = serde_json::from_slice(&out.stdout).map_err(|e| e.to_string())?;
    // Only what the app links: the resolved graph from the binaries, not dev or build tools.
    let members: Vec<String> =
        meta["workspace_members"].as_array().into_iter().flatten().filter_map(|v| v.as_str().map(String::from)).collect();
    let nodes = meta["resolve"]["nodes"].as_array().cloned().unwrap_or_default();
    let by_id: std::collections::HashMap<String, &serde_json::Value> =
        nodes.iter().filter_map(|n| n["id"].as_str().map(|id| (id.to_string(), n))).collect();
    let mut seen = std::collections::BTreeSet::new();
    let mut stack: Vec<String> = members.iter().filter(|m| m.contains("commander-app") || m.contains("commander-web")).cloned().collect();
    while let Some(id) = stack.pop() {
        if !seen.insert(id.clone()) {
            continue;
        }
        for d in by_id.get(&id).and_then(|n| n["deps"].as_array()).into_iter().flatten() {
            let normal = d["dep_kinds"].as_array().into_iter().flatten().any(|k| k["kind"].is_null());
            if normal && let Some(p) = d["pkg"].as_str() {
                stack.push(p.to_string());
            }
        }
    }
    let mut rows = vec![];
    let mut bad = vec![];
    for p in meta["packages"].as_array().into_iter().flatten() {
        let id = p["id"].as_str().unwrap_or_default();
        if !seen.contains(id) || members.iter().any(|m| m == id) {
            continue;
        }
        let name = p["name"].as_str().unwrap_or_default();
        let version = p["version"].as_str().unwrap_or_default();
        let licence = p["license"].as_str().unwrap_or("(see repository)");
        let repo = p["repository"].as_str().unwrap_or_default();
        if !licence_ok(licence) {
            bad.push(format!("{name} {version}: {licence}"));
        }
        rows.push(format!("| {name} | {version} | {licence} | {repo} |"));
    }
    if !bad.is_empty() {
        return Err(format!("licences the plan does not allow (12.9):\n{}", bad.join("\n")));
    }
    rows.sort();
    rows.dedup();
    Ok(format!(
        "# Licence knihoven třetích stran\n\nGenerováno `cargo xtask licenses` ze závislostí, které aplikace opravdu linkuje ({} balíčků).\nPísmo Inter: SIL Open Font License 1.1 (`assets/fonts`).\n\n| Knihovna | Verze | Licence | Zdroj |\n|---|---|---|---|\n{}\n",
        rows.len(),
        rows.join("\n")
    ))
}

fn host_triple() -> String {
    let out = Command::new("rustc").arg("-vV").output().ok();
    out.and_then(|o| String::from_utf8(o.stdout).ok())
        .and_then(|s| s.lines().find_map(|l| l.strip_prefix("host: ").map(String::from)))
        .unwrap_or_else(|| "x86_64-unknown-linux-gnu".into())
}

fn licenses(check: bool) -> Result<(), String> {
    let text = licences()?;
    let file = root().join("THIRD-PARTY-LICENSES.md");
    if check {
        // The list differs a little per system; CI checks for GPL, not for the exact list.
        println!("licences ok");
        return Ok(());
    }
    std::fs::write(&file, text).map_err(|e| e.to_string())?;
    println!("{}", file.display());
    Ok(())
}

// ---------------------------------------------------------------- packages (plan F8)

fn version() -> String {
    let t = std::fs::read_to_string(root().join("Cargo.toml")).unwrap_or_default();
    t.lines()
        .find_map(|l| l.trim().strip_prefix("version = \"").and_then(|v| v.strip_suffix('"')).map(String::from))
        .unwrap_or_else(|| "0.0.0".into())
}

fn build_release(target: Option<&str>) -> Result<PathBuf, String> {
    let mut c = cargo();
    c.args(["build", "-p", "commander-app", "--release"]);
    if let Some(t) = target {
        c.args(["--target", t]);
    }
    run(c)?;
    let dir = match target {
        Some(t) => root().join("target").join(t).join("release"),
        None => root().join("target/release"),
    };
    Ok(dir.join(if cfg!(windows) { "commander.exe" } else { "commander" }))
}

/// The LGPL libmpv bundle (`.github/workflows/libmpv.yml`), if one is given.
fn libmpv_bundle() -> Option<PathBuf> {
    std::env::var("COMMANDER_LIBMPV_BUNDLE").ok().map(PathBuf::from).filter(|p| p.is_dir())
}

/// Copies the bundle's libraries (by extension) into `libs`, its licence texts into `docs`.
fn put_libmpv(libs: &Path, docs: &Path, ext: &str) -> Result<bool, String> {
    let Some(b) = libmpv_bundle() else { return Ok(false) };
    std::fs::create_dir_all(libs).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(docs.join("LICENSES")).map_err(|e| e.to_string())?;
    for e in std::fs::read_dir(&b).map_err(|e| e.to_string())?.flatten() {
        let n = e.file_name().to_string_lossy().into_owned();
        if n.contains(ext) {
            copy(&e.path(), &libs.join(&n))?;
        }
    }
    for f in ["LIBRARIES.md", "SOURCES.txt"] {
        if b.join(f).exists() {
            copy(&b.join(f), &docs.join(f))?;
        }
    }
    if let Ok(rd) = std::fs::read_dir(b.join("LICENSES")) {
        for e in rd.flatten() {
            copy(&e.path(), &docs.join("LICENSES").join(e.file_name()))?;
        }
    }
    println!("libmpv bundled from {}", b.display());
    Ok(true)
}

fn copy(from: &Path, to: &Path) -> Result<(), String> {
    std::fs::copy(from, to).map(|_| ()).map_err(|e| format!("{} -> {}: {e}", from.display(), to.display()))
}

/// macOS: universal binary (arm64 + x86_64), Commander.app, DMG. Signed and notarised when the
/// signing variables are set (MACOS_SIGN_IDENTITY; NOTARY_KEY_ID, NOTARY_ISSUER, NOTARY_KEY_PATH).
fn package_macos(out: &Path, v: &str) -> Result<PathBuf, String> {
    let arm = build_release(Some("aarch64-apple-darwin"))?;
    let x86 = build_release(Some("x86_64-apple-darwin"))?;
    let app = out.join("Commander.app");
    let _ = std::fs::remove_dir_all(&app);
    let macos = app.join("Contents/MacOS");
    let res = app.join("Contents/Resources");
    std::fs::create_dir_all(&macos).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&res).map_err(|e| e.to_string())?;
    let mut lipo = Command::new("lipo");
    lipo.args(["-create", "-output"]).arg(macos.join("Commander")).arg(&arm).arg(&x86);
    run(lipo)?;
    // Icon: an iconset from the 512 px PNG via sips and iconutil (both ship with macOS).
    let set = out.join("Commander.iconset");
    let _ = std::fs::remove_dir_all(&set);
    std::fs::create_dir_all(&set).map_err(|e| e.to_string())?;
    let icon = root().join("assets/icon.png");
    for (px, name) in [
        (16, "16x16"),
        (32, "16x16@2x"),
        (32, "32x32"),
        (64, "32x32@2x"),
        (128, "128x128"),
        (256, "128x128@2x"),
        (256, "256x256"),
        (512, "256x256@2x"),
        (512, "512x512"),
    ] {
        let mut c = Command::new("sips");
        c.args(["-z", &px.to_string(), &px.to_string()]).arg(&icon).arg("--out").arg(set.join(format!("icon_{name}.png")));
        c.stdout(std::process::Stdio::null());
        run(c)?;
    }
    let mut c = Command::new("iconutil");
    c.args(["-c", "icns"]).arg(&set).arg("-o").arg(res.join("Commander.icns"));
    run(c)?;
    let _ = std::fs::remove_dir_all(&set);
    let plist = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>Commander</string>
<key>CFBundleDisplayName</key><string>Commander</string>
<key>CFBundleIdentifier</key><string>com.ol1n.commander</string>
<key>CFBundleVersion</key><string>{v}</string>
<key>CFBundleShortVersionString</key><string>{v}</string>
<key>CFBundleExecutable</key><string>Commander</string>
<key>CFBundleIconFile</key><string>Commander</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>LSMinimumSystemVersion</key><string>11.0</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
"#
    );
    std::fs::write(app.join("Contents/Info.plist"), plist).map_err(|e| e.to_string())?;
    copy(&root().join("THIRD-PARTY-LICENSES.md"), &res.join("THIRD-PARTY-LICENSES.md"))?;
    // LGPL libmpv: the program finds it in ../Frameworks (platform::media).
    put_libmpv(&app.join("Contents/Frameworks"), &res.join("libmpv"), ".dylib")?;
    let identity = std::env::var("MACOS_SIGN_IDENTITY").ok().filter(|s| !s.is_empty());
    if let Some(id) = &identity {
        let mut c = Command::new("codesign");
        c.args(["--force", "--deep", "--options", "runtime", "--timestamp", "--sign", id]).arg(&app);
        run(c)?;
    }
    let dmg = out.join(format!("commander-v{v}-macos.dmg"));
    let _ = std::fs::remove_file(&dmg);
    let mut c = Command::new("hdiutil");
    c.args(["create", "-volname", "Commander", "-fs", "HFS+", "-format", "UDZO", "-srcfolder"]).arg(&app).arg(&dmg);
    run(c)?;
    if let (Some(id), Ok(key), Ok(issuer), Ok(path)) =
        (&identity, std::env::var("NOTARY_KEY_ID"), std::env::var("NOTARY_ISSUER"), std::env::var("NOTARY_KEY_PATH"))
    {
        let mut c = Command::new("codesign");
        c.args(["--force", "--timestamp", "--sign", id]).arg(&dmg);
        run(c)?;
        let mut c = Command::new("xcrun");
        c.args(["notarytool", "submit", "--wait", "--key-id", &key, "--issuer", &issuer, "--key", &path]).arg(&dmg);
        run(c)?;
        let mut c = Command::new("xcrun");
        c.args(["stapler", "staple"]).arg(&dmg);
        run(c)?;
    }
    Ok(dmg)
}

/// Windows: a zip with the program and the licences (no installer yet; libmpv joins in F6).
fn package_windows(out: &Path, v: &str) -> Result<PathBuf, String> {
    let exe = build_release(None)?;
    let dir = out.join(format!("commander-v{v}-windows-x86_64"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    copy(&exe, &dir.join("Commander.exe"))?;
    copy(&root().join("THIRD-PARTY-LICENSES.md"), &dir.join("THIRD-PARTY-LICENSES.md"))?;
    put_libmpv(&dir, &dir.join("libmpv"), ".dll")?;
    let zip = out.join(format!("commander-v{v}-windows-x86_64.zip"));
    let _ = std::fs::remove_file(&zip);
    let mut c = Command::new("powershell");
    c.args(["-NoProfile", "-Command", &format!("Compress-Archive -Path '{}' -DestinationPath '{}'", dir.display(), zip.display())]);
    run(c)?;
    Ok(zip)
}

/// Linux: an AppImage (needs `appimagetool` on PATH; CI downloads it).
fn package_linux(out: &Path, v: &str) -> Result<PathBuf, String> {
    let exe = build_release(None)?;
    let arch = if cfg!(target_arch = "aarch64") { "aarch64" } else { "x86_64" };
    let app = out.join("Commander.AppDir");
    let _ = std::fs::remove_dir_all(&app);
    std::fs::create_dir_all(app.join("usr/bin")).map_err(|e| e.to_string())?;
    copy(&exe, &app.join("usr/bin/commander"))?;
    copy(&root().join("assets/icon.png"), &app.join("commander.png"))?;
    copy(&root().join("THIRD-PARTY-LICENSES.md"), &app.join("THIRD-PARTY-LICENSES.md"))?;
    put_libmpv(&app.join("usr/lib"), &app.join("usr/share/commander/libmpv"), ".so")?;
    std::fs::write(
        app.join("commander.desktop"),
        "[Desktop Entry]\nType=Application\nName=Commander\nExec=commander\nIcon=commander\nCategories=Utility;FileManager;\n",
    )
    .map_err(|e| e.to_string())?;
    let run_sh = app.join("AppRun");
    std::fs::write(&run_sh, "#!/bin/sh\nHERE=\"$(dirname \"$(readlink -f \"$0\")\")\"\nexec \"$HERE/usr/bin/commander\" \"$@\"\n")
        .map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&run_sh, std::fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
    }
    let img = out.join(format!("commander-v{v}-linux-{arch}.AppImage"));
    let mut c = Command::new("appimagetool");
    c.env("ARCH", arch).arg(&app).arg(&img);
    run(c)?;
    Ok(img)
}

fn package(out: Option<String>) -> Result<(), String> {
    let out = out.map(PathBuf::from).unwrap_or_else(|| root().join("dist"));
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    licenses(false)?;
    let v = version();
    let file = if cfg!(target_os = "macos") {
        package_macos(&out, &v)?
    } else if cfg!(windows) {
        package_windows(&out, &v)?
    } else {
        package_linux(&out, &v)?
    };
    println!("{}", file.display());
    Ok(())
}

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let task = args.next().unwrap_or_default();
    let r = match task.as_str() {
        "demo" => demo(args.next()),
        "shots" => shots(args.next(), args.next()),
        "lint" => lint(),
        "licenses" => licenses(args.next().as_deref() == Some("--check")),
        "package" => package(args.next()),
        _ => Err("usage: cargo xtask demo [out] | shots [dir] [lang] | lint | licenses [--check] | package [out]".into()),
    };
    match r {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
