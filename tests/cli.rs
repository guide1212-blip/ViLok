use std::process::{Command, Output};

fn vilok(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_vilok"))
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn check_and_run_price() {
    let checked = vilok(&["check", "examples/price.vilok"]);
    assert!(checked.status.success());
    assert!(String::from_utf8_lossy(&checked.stdout).contains("Check passed"));
    let ran = vilok(&["run", "examples/price.vilok"]);
    assert!(ran.status.success());
    assert_eq!(ran.stdout, b"25\n");
}

#[test]
fn run_executes_list_iteration_through_the_cli() {
    let path = std::env::temp_dir().join(format!(
        "vilok-for-each-{}-{}.vilok",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::write(
        &path,
        "set scores to list of 2, 3\n\
set total to 0\n\
for each score in scores\n\
set total to total + score\n\
end for\n\
show total",
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_vilok"))
        .arg("run")
        .arg(&path)
        .output()
        .unwrap();
    std::fs::remove_file(path).unwrap();
    assert!(output.status.success());
    assert_eq!(output.stdout, b"5\n");
}

#[test]
fn run_executes_first_class_yes_no_values_through_the_cli() {
    let path = std::env::temp_dir().join(format!(
        "vilok-yes-no-{}-{}.vilok",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::write(
        &path,
        "set age as number to 20\n\
set ready as boolean to yes\n\
set adult as boolean to age is at least 18\n\
set allowed as boolean to ready and adult\n\
if allowed\n\
show \"welcome\"\n\
end if",
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_vilok"))
        .arg("run")
        .arg(&path)
        .output()
        .unwrap();
    std::fs::remove_file(path).unwrap();
    assert!(output.status.success());
    assert_eq!(output.stdout, b"welcome\n");
}

#[test]
fn run_executes_numeric_helpers_and_expression_checks_through_the_cli() {
    let path = std::env::temp_dir().join(format!(
        "vilok-numeric-helpers-{}-{}.vilok",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::write(
        &path,
        "set price to number from \"19.99\"\n\
set tax to 0.075\n\
set total to price + (price * tax)\n\
if total is more than 20\n\
show text from total\n\
end if\n\
show remainder of 10 divided by 3\n\
show smaller of price, 20",
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_vilok"))
        .arg("run")
        .arg(&path)
        .output()
        .unwrap();
    std::fs::remove_file(path).unwrap();
    assert!(output.status.success());
    assert_eq!(output.stdout, b"21.48925\n1\n19.99\n");
}

#[test]
fn run_executes_a_repeat_count_expression_through_the_cli() {
    let path = std::env::temp_dir().join(format!(
        "vilok-repeat-expression-{}-{}.vilok",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::write(
        &path,
        "repeat 1 + (1 + 1) times\n\
show \"tick\"\n\
end repeat",
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_vilok"))
        .arg("run")
        .arg(&path)
        .output()
        .unwrap();
    std::fs::remove_file(path).unwrap();
    assert!(output.status.success());
    assert_eq!(output.stdout, b"tick\ntick\ntick\n");
}

#[test]
fn run_executes_a_source_task_through_the_cli() {
    let path = std::env::temp_dir().join(format!(
        "vilok-task-{}-{}.vilok",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::write(
        &path,
        "set result to double using 21\n\
set greeting to hello\n\
show result\n\
show greeting\n\
task double using amount as number\n\
give back amount * 2\n\
end task\n\
task hello\n\
give back \"Hello\"\n\
end task",
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_vilok"))
        .arg("run")
        .arg(&path)
        .output()
        .unwrap();
    std::fs::remove_file(path).unwrap();
    assert!(output.status.success());
    assert_eq!(output.stdout, b"42\nHello\n");
}

#[test]
fn bad_arguments_and_missing_files_fail() {
    for args in [
        vec![],
        vec!["run"],
        vec!["demo", "extra"],
        vec!["read", "examples/price.vilok"],
        vec!["check", "Cargo.toml"],
        vec!["run", "missing.vilok"],
        vec!["run", "examples/price.vilok", "extra"],
    ] {
        let output = vilok(&args);
        assert!(!output.status.success() && !output.stderr.is_empty());
    }
}

#[test]
fn help_lists_all_commands() {
    let output = vilok(&["--help"]);
    assert!(output.status.success());
    let help = String::from_utf8(output.stdout).unwrap();
    for command in ["demo", "check <file.vilok>", "run <file.vilok>"] {
        assert!(help.contains(command), "missing {command} from {help}");
    }
}

#[test]
fn misspelled_check_suggests_correct_command_without_opening_file() {
    for (file, example) in [
        ("missing.vilok", "missing.vilok"),
        ("a;echo.vilok", "file.vilok"),
    ] {
        let output = vilok(&["chek", file]);
        assert!(!output.status.success());
        assert_eq!(
            String::from_utf8(output.stderr).unwrap(),
            format!("Unknown command 'chek'. Try 'vilok check {example}'.\n")
        );
    }
}

#[test]
fn check_never_prompts_for_answers() {
    let out = vilok(&["check", "examples/shopping.vilok"]);
    assert!(out.status.success());
    assert_eq!(out.stdout, b"Check passed. No steps ran.\n");
}

#[test]
fn demo_runs_without_a_script_file() {
    use std::io::Write;
    use std::process::Stdio;
    let mut child = Command::new(env!("CARGO_BIN_EXE_vilok"))
        .arg("demo")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(b"15\n").unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    assert!(output.stdout.ends_with(b"Correct!\n"));
}
