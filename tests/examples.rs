use std::{
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
};

fn script(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("examples")
        .join(name)
}

fn run(name: &str, input: &[u8]) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_vilok"))
        .arg("run")
        .arg(script(name))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input).unwrap();
    child.wait_with_output().unwrap()
}

fn check(name: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_vilok"))
        .arg("check")
        .arg(script(name))
        .output()
        .unwrap()
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn last_line(output: &str) -> Option<&str> {
    output.lines().last().map(str::trim)
}

fn assert_success(output: &Output) {
    assert!(
        output.status.success(),
        "command failed: {}",
        text(&output.stderr)
    );
}

#[test]
fn every_example_checks_without_prompting() {
    for name in [
        "price.vilok",
        "quiz.vilok",
        "shopping.vilok",
        "savings.vilok",
        "packing.vilok",
        "practice.vilok",
        "discount.vilok",
        "decimal.vilok",
        "list-basics.vilok",
        "record-basics.vilok",
    ] {
        let output = check(name);
        assert_success(&output);
        let stdout = text(&output.stdout);
        assert!(stdout.contains("Check passed."), "{name}: {stdout}");
        assert!(!stdout.contains(": "), "{name} prompted: {stdout}");
    }
}

#[test]
fn original_examples_run() {
    let price = run("price.vilok", b"");
    assert_success(&price);
    assert_eq!(last_line(&text(&price.stdout)), Some("25"));

    let quiz = run("quiz.vilok", b"15\n");
    assert_success(&quiz);
    assert!(text(&quiz.stdout).contains("Correct!"));

    let shopping = run("shopping.vilok", b"Ada\n2\n10\n5\n");
    assert_success(&shopping);
    assert!(text(&shopping.stdout).contains("Total in dollars: 15"));
}

#[test]
fn discount_example_runs() {
    let discounted = run("discount.vilok", b"60\n2\n");
    assert_success(&discounted);
    let stdout = text(&discounted.stdout);
    assert!(stdout.contains("Subtotal: 120"));
    assert!(stdout.contains("Discount: 10"));
    assert_eq!(last_line(&stdout), Some("Total: 110"));

    let full_price = run("discount.vilok", b"10\n1\n");
    assert_success(&full_price);
    let stdout = text(&full_price.stdout);
    assert!(stdout.contains("Subtotal: 10"));
    assert!(stdout.contains("No discount."));
}

#[test]
fn decimal_example_runs() {
    let decimal = run("decimal.vilok", b"");
    assert_success(&decimal);
    let stdout = text(&decimal.stdout);
    assert_eq!(
        stdout.lines().collect::<Vec<_>>(),
        vec!["Total: 59.97", "Average: 19.99"]
    );
}

#[test]
fn list_example_runs() {
    let lists = run("list-basics.vilok", b"");
    assert_success(&lists);
    assert_eq!(
        text(&lists.stdout).lines().collect::<Vec<_>>(),
        vec!["Items: 3", "First: milk", "milk, wholegrain bread, apples"]
    );
}

#[test]
fn record_example_runs() {
    let records = run("record-basics.vilok", b"");
    assert_success(&records);
    assert_eq!(
        text(&records.stdout).lines().collect::<Vec<_>>(),
        vec![
            "Notebook",
            "Stock value: 37.5",
            "name=\"Notebook\", quantity=15, unit_price=2.5"
        ]
    );
}

#[test]
fn savings_adds_deposits_and_retries_invalid_numbers() {
    let output = run("savings.vilok", b"not a number\n2\n15\n20\n");
    assert_success(&output);
    let stdout = text(&output.stdout);
    assert!(stdout.contains("Enter a number, like 5, -3 or 2.50."));
    assert!(stdout.contains("Savings in whole dollars:"));
    assert_eq!(last_line(&stdout), Some("35"));
}

#[test]
fn zero_weeks_skip_savings_prompts() {
    let output = run("savings.vilok", b"0\n");
    assert_success(&output);
    let stdout = text(&output.stdout);
    assert!(!stdout.contains("Enter this week's deposit"));
    assert!(stdout.contains("Savings in whole dollars:"));
    assert_eq!(last_line(&stdout), Some("0"));
}

#[test]
fn packing_counts_no_answers_and_handles_unexpected_text() {
    let output = run("packing.vilok", b"3\nmaybe\nno\nyes\n");
    assert_success(&output);
    let stdout = text(&output.stdout);
    assert!(stdout.contains("not counted as packed or missed"));
    assert!(stdout.contains("Remember to pack it."));
    assert!(stdout.contains("Packed."));
    assert!(stdout.contains("Items to pack:"));
    assert_eq!(last_line(&stdout), Some("1"));
}

#[test]
fn zero_packing_items_skip_the_checklist() {
    let output = run("packing.vilok", b"0\n");
    assert_success(&output);
    let stdout = text(&output.stdout);
    assert!(!stdout.contains("Check item number"));
    assert!(stdout.contains("Items to pack:"));
    assert_eq!(last_line(&stdout), Some("0"));
}

#[test]
fn practice_gives_feedback_and_scores_three_answers() {
    let output = run("practice.vilok", b"5\n0\n7\n");
    assert_success(&output);
    let stdout = text(&output.stdout);
    assert_eq!(stdout.matches("Correct!").count(), 2);
    assert!(stdout.contains("Not quite. The answer is 6."));
    assert!(stdout.contains("Your score out of 3:"));
    assert_eq!(last_line(&stdout), Some("2"));
}

#[test]
fn practice_stops_at_eof_without_showing_a_score() {
    let output = run("practice.vilok", b"5\n6\n");
    assert!(!output.status.success());
    assert!(text(&output.stderr).contains("Input ended."));
    assert!(!text(&output.stdout).contains("Your score out of 3:"));
}
