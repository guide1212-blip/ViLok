use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

struct TempProgram {
    path: PathBuf,
}

impl TempProgram {
    fn new(name: &str, bytes: &[u8]) -> Self {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "vilok-{name}-{}-{unique}.vilok",
            std::process::id()
        ));
        fs::write(&path, bytes).unwrap();
        Self { path }
    }
}

impl Drop for TempProgram {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

fn vilok(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_vilok"))
        .args(args)
        .output()
        .unwrap()
}

fn run_with_input(path: &PathBuf, input: Vec<u8>) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_vilok"))
        .arg("run")
        .arg(path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    // The child may stop reading early and close its end of the pipe.
    let writer = std::thread::spawn(move || {
        let _ = stdin.write_all(&input);
    });
    let output = child.wait_with_output().unwrap();
    writer.join().unwrap();
    output
}

#[test]
fn cli_rejects_oversized_program_and_runs_nothing() {
    let limit = 1024 * 1024;
    let mut exact = b"show \"ran\"\n".to_vec();
    exact.resize(limit, b' ');
    let at_limit = TempProgram::new("exact", &exact);
    let checked = vilok(&["check", at_limit.path.to_str().unwrap()]);
    assert!(checked.status.success());
    assert_eq!(checked.stdout, b"Check passed. No steps ran.\n");
    let ran = vilok(&["run", at_limit.path.to_str().unwrap()]);
    assert!(ran.status.success());
    assert_eq!(ran.stdout, b"ran\n");

    let mut over = exact.clone();
    over.push(b' ');
    let over_limit = TempProgram::new("over", &over);
    for command in ["check", "run"] {
        let output = vilok(&[command, over_limit.path.to_str().unwrap()]);
        assert!(!output.status.success());
        let error = String::from_utf8(output.stderr).unwrap();
        assert!(error.contains("larger than 1 MiB"), "{error}");
        assert!(error.contains("No steps ran."), "{error}");
        assert!(output.stdout.is_empty(), "{command} still wrote output");
    }
}

#[test]
fn cli_rejects_invalid_utf8_within_the_budget() {
    let program = TempProgram::new("bad-utf8", b"show \"ok\"\n\xFF\n");
    let output = vilok(&["check", program.path.to_str().unwrap()]);
    assert!(!output.status.success());
    let error = String::from_utf8(output.stderr).unwrap();
    assert!(error.contains("Could not read this program."), "{error}");
    assert!(error.contains("UTF-8"), "{error}");
    assert!(output.stdout.is_empty());
}

#[test]
fn cli_stops_on_an_oversized_answer_without_echoing_or_running_later_steps() {
    let program = TempProgram::new("long-answer", b"ask for text as name\nshow \"after\"\n");
    let mut input = b"SECRET".repeat(20_000);
    input.push(b'\n');
    let output = run_with_input(&program.path, input);
    assert!(!output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("Line 1: This answer is longer than 64 KiB."),
        "{stderr}"
    );
    assert!(stderr.contains("Steps completed: 0."), "{stderr}");
    assert_eq!(stdout, "name: ");
    assert!(!stdout.contains("SECRET"));
    assert!(!stderr.contains("SECRET"));
    assert!(!stdout.contains("after"));
}

#[test]
fn cli_stops_when_invalid_retries_exhaust_the_total_budget() {
    let program = TempProgram::new("retry-total", b"ask for a number as age\nshow \"after\"\n");
    // Long invalid lines trigger many retries with small output per input byte.
    let input = format!("{}\n", "wrong".repeat(200)).repeat(1100);
    let output = run_with_input(&program.path, input.into_bytes());
    assert!(!output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("Answers used more than 1 MiB in this run."),
        "{stderr}"
    );
    assert!(!stdout.contains("after"));
    assert!(!stderr.contains("wrong"));
}
