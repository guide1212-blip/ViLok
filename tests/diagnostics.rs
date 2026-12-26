use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT_FILE: AtomicU64 = AtomicU64::new(0);

struct ScriptFile(PathBuf);

impl ScriptFile {
    fn new(source: &[u8]) -> Self {
        for _ in 0..100 {
            let serial = NEXT_FILE.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir()
                .join(format!("ViLok test {} {serial}.vilok", std::process::id()));
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(mut file) => {
                    let script = Self(path);
                    file.write_all(source).unwrap();
                    return script;
                }
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(error) => panic!("could not create test script: {error}"),
            }
        }
        panic!("could not choose a unique test script name");
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for ScriptFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn invoke(command: &str, path: &Path, input: &[u8]) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_vilok"))
        .arg(command)
        .arg(path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input).unwrap();
    child.wait_with_output().unwrap()
}

fn check_error(source: &[u8], line: usize, message: &str) {
    let script = ScriptFile::new(source);
    let output = invoke("check", script.path(), b"");
    assert!(!output.status.success(), "unexpected success");
    assert!(
        output.stdout.is_empty(),
        "unexpected output: {:?}",
        output.stdout
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains(&format!("Line {line}:")), "{stderr}");
    assert!(stderr.contains(message), "{stderr}");
    assert!(stderr.contains("No steps ran."), "{stderr}");
}

#[test]
fn actionable_errors_distinguish_missing_words_and_values() {
    for (source, message) in [
        (
            "set total to\n",
            "Add a value after 'to', like 'set price to 20'.",
        ),
        (
            "ask for text\n",
            "Add 'as' and a name, like 'ask for text as name'.",
        ),
        (
            "ask for text as\n",
            "Add a name after 'as', like 'ask for text as name'.",
        ),
        (
            "ask for a number\n",
            "Add 'as' and a name, like 'ask for a number as age'.",
        ),
        (
            "ask for a number as\n",
            "Add a name after 'as', like 'ask for a number as age'.",
        ),
        (
            "if age\n",
            "Set 'age' to yes or no first, or compare it like 'if age is 18'.",
        ),
        (
            "if age is\n",
            "Add a value after 'is', like 'if age is 18'.",
        ),
        (
            "repeat\n",
            "Add a whole-number count and 'times', like 'repeat 3 times'.",
        ),
        (
            "repeat 3\n",
            "Add 'times' after the count, like 'repeat 3 times'.",
        ),
        (
            "repeat times\n",
            "Add a whole-number count before 'times', like 'repeat 3 times'.",
        ),
    ] {
        check_error(source.as_bytes(), 1, message);
    }
}

#[test]
fn typo_and_capitalized_commands_get_only_unambiguous_spelling_help() {
    check_error(
        b"shwo \"Hello\"\n",
        1,
        "Did you mean 'show'? Commands are lowercase.",
    );
    check_error(
        b"Show \"Hello\"\n",
        1,
        "Commands are lowercase. Write 'show'.",
    );
    check_error(b"print \"Hello\"\n", 1, "Use 'show' to display something");
}

#[test]
fn missing_quotes_and_markdown_fences_get_specific_help() {
    check_error(
        b"show Hello there\n",
        1,
        "Put multi-word text in double quotes, like 'show \"Hello there\"'.",
    );
    check_error(
        b"set message to Hello there\n",
        1,
        "Put text in double quotes, like 'set message to \"Hello there\"'.",
    );
    check_error(
        b"show \"Hello\" extra\n",
        1,
        "The closing quote ends the text. Remove extra words or put them inside the quotes",
    );
    check_error(
        b"```vilok\nshow \"Hello\"\n```\n",
        1,
        "Copy only the ViLok code between the Markdown fences; do not include the fences.",
    );
}

#[test]
fn otherwise_errors_point_to_the_unexpected_word_and_show_a_valid_context() {
    check_error(
        b"otherwise\n",
        1,
        "Check the matching 'if', 'repeat' or 'for each' above this line. Use 'otherwise' inside an 'if', like 'if age is 18'.",
    );
    check_error(
        b"if 1 is 1\nshow \"yes\"\notherwise\nshow \"no\"\notherwise\nend if\n",
        5,
        "Use 'otherwise' only once in an 'if'; close the block with 'end if'.",
    );
}

#[test]
fn useful_existing_errors_and_curly_quote_behavior_remain() {
    check_error(
        b"show \"unfinished\n",
        1,
        "Close the text with a double quote (\").",
    );
    check_error(
        "show “Hello”\n".as_bytes(),
        1,
        "Use straight double quotes, like \"Hello\".",
    );
    check_error(b"show 1+2\n", 1, "Leave spaces around '+'.");
    check_error(
        b"set total is 1\n",
        1,
        "Try 'set price to 20'. Use 'is' only for comparisons.",
    );

    let script = ScriptFile::new("show \"Hello, 世界 😊 “yes”\"\nshow \"\"\n".as_bytes());
    let output = invoke("run", script.path(), b"");
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Hello, 世界 😊 “yes”"));
    assert!(stdout.ends_with("\n\n"));
}

#[test]
fn diagnostics_do_not_echo_long_names_or_terminal_controls() {
    let long_name = "a".repeat(10_000);
    let source = format!("show {long_name}\n");
    let script = ScriptFile::new(source.as_bytes());
    let output = invoke("check", script.path(), b"");
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.len() < 256);
    assert!(!stderr.contains(&long_name));

    let source = format!("set {long_name} to 1\nset {long_name} to \"text\"\n");
    let script = ScriptFile::new(source.as_bytes());
    let output = invoke("check", script.path(), b"");
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.len() < 256);
    assert!(!stderr.contains(&long_name));

    let script = ScriptFile::new(b"show \"hello\x1b[31m\"\n");
    let output = invoke("check", script.path(), b"");
    assert!(!output.status.success());
    assert!(!output.stderr.contains(&0x1b));

    let script = ScriptFile::new(b"ask for text as name\nshow name\n");
    let output = invoke("run", script.path(), b"\x1b[31m\nAda\n");
    assert!(output.status.success());
    assert!(!output.stdout.contains(&0x1b));
    assert!(String::from_utf8_lossy(&output.stdout).contains("control characters"));
}

#[test]
fn failed_checks_never_print_or_prompt_even_after_earlier_steps() {
    let source = b"show \"before\"\nask for text as name\notherwise\n";
    for command in ["check", "run"] {
        let script = ScriptFile::new(source);
        let output = invoke(command, script.path(), b"");
        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains("Line 3:"));
        assert!(stderr.contains("No steps ran."));
        assert!(!stderr.contains("name:"));
        assert!(!stderr.contains("before"));
    }
}

#[test]
fn check_does_not_run_overflow_and_run_stops_before_later_output() {
    let script =
        ScriptFile::new(b"show \"before\"\nset total to 9223372036854775807 + 1\nshow \"after\"\n");
    let checked = invoke("check", script.path(), b"");
    assert!(checked.status.success());
    assert!(String::from_utf8_lossy(&checked.stdout).contains("Check passed."));

    let run = invoke("run", script.path(), b"");
    assert!(!run.status.success());
    assert_eq!(run.stdout, b"before\n");
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(stderr.contains("Line 2:"));
    assert!(stderr.contains("The result is too large."));
    assert!(stderr.contains("Steps completed: 1."));
    assert!(!stderr.contains("after"));
}

#[test]
fn source_loading_errors_do_not_echo_local_paths_and_utf8_is_checked() {
    let missing = ScriptFile::new(b"show \"temporary\"\n");
    let missing_path = missing.path().to_owned();
    drop(missing);
    let output = invoke("check", &missing_path, b"");
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("Could not find that program."));
    assert!(!stderr.contains(&missing_path.to_string_lossy().to_string()));

    let invalid_utf8 = ScriptFile::new(b"show \xff\n");
    let output = invoke("check", invalid_utf8.path(), b"");
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("Could not read this program."));
    assert!(stderr.contains("UTF-8"));
    assert!(!stderr.contains(&invalid_utf8.path().to_string_lossy().to_string()));
}

#[test]
fn eof_fails_without_printing_a_success_result() {
    let script = ScriptFile::new(b"ask for a number as answer\nshow \"success\"\n");
    let output = invoke("run", script.path(), b"");
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("answer: "));
    assert!(String::from_utf8_lossy(&output.stderr).contains("Input ended."));
    assert!(!String::from_utf8_lossy(&output.stdout).contains("success"));
}

#[test]
fn reading_example_matches_two_sessions_and_zero_sessions() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/reading.vilok");
    let two_sessions = invoke("run", &path, b"2\n12\n18\n");
    assert!(two_sessions.status.success());
    let stdout = String::from_utf8_lossy(&two_sessions.stdout);
    assert!(stdout.contains("Reading minutes today:"));
    assert!(stdout.ends_with("30\n"));

    let no_sessions = invoke("run", &path, b"0\n");
    assert!(no_sessions.status.success());
    let stdout = String::from_utf8_lossy(&no_sessions.stdout);
    assert!(!stdout.contains("Minutes in session:"));
    assert!(stdout.contains("Reading minutes today:"));
    assert!(stdout.ends_with("0\n"));
}

#[test]
fn ai_quickstart_error_example_is_verified_and_correctable() {
    check_error(
        b"show Good morning\n",
        1,
        "Put multi-word text in double quotes, like 'show \"Hello there\"'.",
    );

    let script = ScriptFile::new(b"show \"Good morning\"\n");
    let output = invoke("run", script.path(), b"");
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("Good morning"));
}
