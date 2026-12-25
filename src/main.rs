use vilok::engine;

use std::{env, fs, io, path::Path, process::ExitCode};

const USAGE: &str =
    "Commands: 'vilok demo', 'vilok check price.vilok' and 'vilok run price.vilok'.";

fn read_source(path: &Path) -> Result<String, String> {
    // The caller grants access to this one source file on the command line.
    // No path from within the script can reach this function.
    if path.extension().is_none_or(|ext| ext != "vilok") {
        return Err("Choose a program file ending in .vilok.".into());
    }
    fs::read_to_string(path).map_err(|error| {
        if error.kind() == io::ErrorKind::NotFound {
            "Could not find that program. Check the file name and folder.".into()
        } else {
            format!(
                "Could not read this program. Check that you can open it and that it is saved as UTF-8 text. ({error})"
            )
        }
    })
}

fn cli() -> Result<(), String> {
    let mut args = env::args_os().skip(1);
    let command = args.next();
    let run = match command.as_deref().and_then(|s| s.to_str()) {
        Some("run") => true,
        Some("check") => false,
        Some("demo") if args.len() == 0 => {
            return engine::check(include_str!("../examples/quiz.vilok"))?
                .run(&mut io::stdin().lock(), &mut io::stdout().lock());
        }
        Some("demo") => return Err(USAGE.into()),
        Some("--help" | "-h") => {
            println!(
                "ViLok {}\nCommands:\n  demo\n  check <file.vilok>\n  run <file.vilok>",
                env!("CARGO_PKG_VERSION")
            );
            return Ok(());
        }
        Some("chek") => {
            let file = args.next();
            if args.next().is_some() {
                return Err(USAGE.into());
            }
            // Only suggest a command that can safely be pasted into a shell.
            let example = file
                .as_deref()
                .and_then(|s| s.to_str())
                .filter(|s| {
                    s.ends_with(".vilok")
                        && s.bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b"._-/".contains(&b))
                })
                .unwrap_or("file.vilok");
            return Err(format!(
                "Unknown command 'chek'. Try 'vilok check {example}'."
            ));
        }
        Some(_) => return Err(format!("Unknown command. {USAGE}")),
        _ => return Err(USAGE.into()),
    };
    let file = args.next().ok_or(USAGE)?;
    if args.next().is_some() {
        return Err(USAGE.into());
    }
    let source = read_source(Path::new(&file))?;
    let program = engine::check(&source)?;
    if run {
        program.run(&mut io::stdin().lock(), &mut io::stdout().lock())?;
    } else {
        println!("Check passed. No steps ran.");
    }
    Ok(())
}

fn main() -> ExitCode {
    match cli() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}
