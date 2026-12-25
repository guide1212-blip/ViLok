use std::env;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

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

fn wasm_path(root: &Path) -> PathBuf {
    root.join("target")
        .join("wasm32-unknown-unknown")
        .join("release")
        .join("vilok.wasm")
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
            let wasm = wasm_path(&root);
            if !wasm.is_file() {
                return Err(format!(
                    "Missing WebAssembly binary at {}\nBuild it first with:\n  cargo rustc --lib --crate-type cdylib --target wasm32-unknown-unknown --release --locked",
                    wasm.display()
                ));
            }
            let stats =
                site::build_playground(&root, &root.join("playground").join("dist"), &wasm)?;
            println!(
                "Built playground/dist/ ({} bytes total, vilok.wasm: {} bytes)",
                stats.total_bytes, stats.wasm_bytes
            );
            Ok(())
        }
        Some("playground-test") => {
            let size = verify::verify_playground_dist(&root.join("playground").join("dist"))?;
            println!("Playground dist artifacts verified (vilok.wasm: {size} bytes).");
            Ok(())
        }
        Some("playground-serve") => {
            let port = port_from_env(4173)?;
            server::serve(&root.join("playground").join("dist"), port, false)
        }
        Some("website-build") => {
            let dist = root.join("website").join("dist");
            let wasm = wasm_path(&root);
            let wasm_opt = wasm.is_file().then_some(wasm.as_path());
            let stats = site::build_site(&root, &dist, wasm_opt)?;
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
