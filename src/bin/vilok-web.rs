use std::env;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use vilok::web::server;
use vilok::web::site;
use vilok::web::verify;

const USAGE: &str = "Commands:
  playground-build   Assemble playground/dist/
  playground-test    Verify playground/dist/ artifacts
  playground-serve   Serve playground/dist/ on 127.0.0.1 (PORT env, default 4173)
  website-build      Generate website/dist/ from docs and playground
  website-test       Verify generated website/dist/
  website-serve      Serve website/dist/ on 127.0.0.1 (PORT env, default 4174)";

const BINDGEN_VERSION: &str = "0.2.131";

fn run_checked(command: &mut Command, task: &str) -> Result<(), String> {
    let status = command
        .status()
        .map_err(|err| format!("Could not start {task}: {err}"))?;
    if !status.success() {
        return Err(format!("{task} failed ({status})."));
    }
    Ok(())
}

fn build_browser_ui(root: &Path) -> Result<PathBuf, String> {
    let bindgen = env::var_os("WASM_BINDGEN").unwrap_or_else(|| "wasm-bindgen".into());
    let version = Command::new(&bindgen).arg("--version").output().map_err(|_| {
        format!("Install wasm-bindgen-cli {BINDGEN_VERSION} (cargo install wasm-bindgen-cli --version {BINDGEN_VERSION} --locked) or set WASM_BINDGEN to the pinned CLI.")
    })?;
    if !version.status.success()
        || String::from_utf8_lossy(&version.stdout).trim()
            != format!("wasm-bindgen {BINDGEN_VERSION}")
    {
        return Err(format!(
            "Expected wasm-bindgen {BINDGEN_VERSION}; use the same version as web-ui/Cargo.toml."
        ));
    }
    let manifest = root.join("web-ui/Cargo.toml");
    let target = root.join("web-ui/target");
    let bundle = root.join("target/web-ui-bindings");
    run_checked(
        Command::new(env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
            .args([
                "build",
                "--release",
                "--locked",
                "--target",
                "wasm32-unknown-unknown",
                "--manifest-path",
            ])
            .arg(manifest)
            .arg("--target-dir")
            .arg(&target),
        "Rust browser UI build",
    )?;
    std::fs::create_dir_all(&bundle)
        .map_err(|err| format!("Could not create browser binding directory: {err}"))?;
    let wasm = target.join("wasm32-unknown-unknown/release/vilok_web_ui.wasm");
    run_checked(
        Command::new(bindgen)
            .arg(wasm)
            .args([
                "--target",
                "web",
                "--out-name",
                "vilok_ui",
                "--no-typescript",
                "--out-dir",
            ])
            .arg(&bundle),
        "wasm-bindgen",
    )?;
    // These two generated bootstraps only instantiate the binding-generated module.
    // All interactive UI and worker behavior is Rust in web-ui/src.
    std::fs::write(bundle.join("ui-page.js"), "import init from './vilok_ui.js';\ninit().catch(error => { const status = document.getElementById('engineStatus'); if (status) status.textContent = 'WASM failed to load'; console.error(error); });\n")
        .map_err(|err|format!("Could not write page bootstrap: {err}"))?;
    std::fs::write(bundle.join("ui-worker.js"), "import init from './vilok_ui.js';\ninit().catch(error => self.postMessage({action:'init',ok:false,message:String(error)}));\n")
        .map_err(|err|format!("Could not write worker bootstrap: {err}"))?;
    Ok(bundle)
}

fn port_from_env(default: u16) -> Result<u16, String> {
    match env::var("PORT") {
        Ok(value) => value.parse::<u16>().map_err(|_| {
            format!("PORT must be a whole number between 0 and 65535, got '{value}'.")
        }),
        Err(_) => Ok(default),
    }
}

fn run() -> Result<(), String> {
    let root = site::default_root();
    let args: Vec<String> = env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("playground-build") => {
            let wasm = build_browser_ui(&root)?;
            let stats =
                site::build_playground(&root, &root.join("playground").join("dist"), &wasm)?;
            println!(
                "Built playground/dist/ ({} bytes total, UI WebAssembly: {} bytes)",
                stats.total_bytes, stats.wasm_bytes
            );
            Ok(())
        }
        Some("playground-test") => {
            let size = verify::verify_playground_dist(&root.join("playground").join("dist"))?;
            println!("Playground dist artifacts verified (UI WebAssembly: {size} bytes).");
            Ok(())
        }
        Some("playground-serve") => {
            let port = port_from_env(4173)?;
            server::serve(&root.join("playground").join("dist"), port, false)
        }
        Some("website-build") => {
            let dist = root.join("website").join("dist");
            let wasm = build_browser_ui(&root)?;
            let stats = site::build_site(&root, &dist, Some(&wasm))?;
            println!(
                "Built website/dist/ ({} routes, {} bytes total, playground WASM included: {})",
                stats.routes, stats.total_bytes, stats.has_wasm
            );
            Ok(())
        }
        Some("website-test") => {
            let dist = root.join("website").join("dist");
            let stats = verify::verify_site(&dist)?;
            println!(
                "All {} required build artifacts exist.",
                stats.required_artifacts
            );
            println!(
                "Verified {} internal links across {} HTML pages.",
                stats.checked_links, stats.html_pages
            );
            println!("Search index verified ({} entries).", stats.search_entries);
            println!("Verified {} Playground deep-links.", stats.query_links);
            println!("All website QA tests passed.");
            Ok(())
        }
        Some("website-serve") => {
            let port = port_from_env(4174)?;
            server::serve(&root.join("website").join("dist"), port, true)
        }
        Some("--help" | "-h") => {
            println!("ViLok web tooling\n{USAGE}");
            Ok(())
        }
        Some(other) => Err(format!("Unknown command '{other}'.\n{USAGE}")),
        None => Err(USAGE.into()),
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}
