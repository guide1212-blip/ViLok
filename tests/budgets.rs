use std::io::Cursor;

use vilok::budget::Budgets;
use vilok::engine;

fn budgeted(
    source_bytes: usize,
    answer_bytes: usize,
    total_input_bytes: usize,
    output_bytes: usize,
) -> Budgets {
    Budgets {
        source_bytes,
        answer_bytes,
        total_input_bytes,
        output_bytes,
        value_bytes: 1024,
    }
}

fn run_with(source: &str, input: &str, budgets: &Budgets) -> (String, Result<(), String>) {
    let program = engine::check_with_budgets(source, budgets).unwrap();
    let mut output = Vec::new();
    let result = program.run_with_budgets(&mut Cursor::new(input), &mut output, budgets);
    (String::from_utf8(output).unwrap(), result)
}

#[test]
fn oversized_source_is_rejected_at_check_and_never_parsed_or_run() {
    let mut source = String::from("show \"ran\"\n");
    source.push_str(&" ".repeat(4096));
    let limits = budgeted(1024, 64, 1024, 1024);
    let error = engine::check_with_budgets(&source, &limits)
        .err()
        .expect("oversized source must fail");
    assert!(error.contains("larger than 1 KiB"), "{error}");
    assert!(error.contains("No steps ran."), "{error}");

    // The trusted host can raise the source budget for the same program.
    let larger = budgeted(source.len(), 64, 1024, 1024);
    let program = engine::check_with_budgets(&source, &larger).unwrap();
    let mut output = Vec::new();
    program
        .run_with_budgets(&mut Cursor::new(""), &mut output, &larger)
        .unwrap();
    assert_eq!(output, b"ran\n");
}

#[test]
fn default_check_rejects_more_than_one_mib_and_accepts_the_exact_limit() {
    let base = "show \"ok\"\n";
    let mut exact = String::from(base);
    exact.push_str(&" ".repeat(Budgets::default().source_bytes - exact.len()));
    assert_eq!(exact.len(), Budgets::default().source_bytes);
    let program = engine::check(&exact).unwrap();
    let mut output = Vec::new();
    program.run(&mut Cursor::new(""), &mut output).unwrap();
    assert_eq!(output, b"ok\n");

    exact.push(' ');
    let error = engine::check(&exact)
        .err()
        .expect("oversized source must fail");
    assert!(error.contains("larger than 1 MiB"), "{error}");
    assert!(error.contains("No steps ran."), "{error}");
}

#[test]
fn final_answer_without_newline_is_accepted_and_eof_without_answer_is_clear() {
    let limits = budgeted(1024, 16, 64, 1024);
    let (output, result) = run_with("ask for text as name\nshow name", "Ada", &limits);
    assert!(result.is_ok(), "{result:?}");
    assert_eq!(output, "name: Ada\n");

    let (output, result) = run_with("ask for text as name\nshow name", "", &limits);
    assert!(result.unwrap_err().contains("Input ended"));
    assert_eq!(output, "name: ");
}

#[test]
fn oversized_answer_fails_without_committing_or_running_later_steps() {
    let limits = budgeted(1024, 4, 64, 1024);
    let (output, result) = run_with("ask for text as name\nshow \"after\"", "abcde\n", &limits);
    let error = result.unwrap_err();
    assert!(error.contains("Line 1"), "{error}");
    assert!(error.contains("longer than 4 bytes"), "{error}");
    assert!(error.contains("Steps completed: 0."), "{error}");
    assert_eq!(output, "name: ");
}

#[test]
fn answer_limit_excludes_one_lf_or_crlf_but_counts_utf8_bytes() {
    let limits = budgeted(1024, 5, 64, 1024);
    for (input, ok) in [
        ("12345\n", true),
        ("12345\r\n", true),
        ("12345", true),
        ("123456\n", false),
        ("123456\r\n", false),
    ] {
        let (_, result) = run_with("ask for a number as n\nshow n", input, &limits);
        assert_eq!(result.is_ok(), ok, "{input:?}: {result:?}");
    }

    let limits = budgeted(1024, 4, 64, 1024);
    let (_, result) = run_with("ask for text as name\nshow name", "éé\n", &limits);
    assert!(result.is_ok(), "{result:?}");
    let (_, result) = run_with("ask for text as name\nshow name", "ééa\n", &limits);
    assert!(result.unwrap_err().contains("longer than 4 bytes"));
}

#[test]
fn default_answer_profile_handles_split_multibyte_and_crlf() {
    let limits = Budgets::default();
    let mut exact = "é".repeat(32_768);
    exact.push_str("\r\n");
    let (output, result) = run_with("ask for text as name\nshow \"ok\"", &exact, &limits);
    assert!(result.is_ok(), "{result:?}");
    assert!(output.ends_with("ok\n"));

    let mut over = "é".repeat(32_768);
    over.push_str("a\r\n");
    let (output, result) = run_with("ask for text as name\nshow \"after\"", &over, &limits);
    assert!(
        result
            .unwrap_err()
            .contains("This answer is longer than 64 KiB.")
    );
    assert_eq!(output, "name: ");
}

#[test]
fn total_budget_counts_blank_answers_crlf_and_retries_without_echo() {
    let limits = budgeted(1024, 4, 4, 1024);
    let (output, result) = run_with(
        "ask for a number as age\nshow \"after\"",
        "x\n\n5\n",
        &limits,
    );
    let error = result.unwrap_err();
    assert!(error.contains("Line 1"), "{error}");
    assert!(
        error.contains("Answers used more than 4 bytes in this run."),
        "{error}"
    );
    assert!(error.contains("Steps completed: 0."), "{error}");
    assert!(!output.contains("after"));
    assert!(!error.contains('x'));
    assert!(!error.contains('5'));
}

#[test]
fn repeated_invalid_numbers_stop_at_the_total_budget() {
    let limits = budgeted(1024, 4, 12, 1024);
    let (output, result) = run_with(
        "ask for a number as age\nshow age",
        "bad\nbad\nbad\n1\n",
        &limits,
    );
    let error = result.unwrap_err();
    assert!(
        error.contains("Answers used more than 12 bytes in this run."),
        "{error}"
    );
    assert!(error.contains("Steps completed: 0."));
    assert!(!error.contains("bad"));
    assert!(!output.contains("1\n"));
}

#[test]
fn sixteen_maximal_answers_fill_the_default_total_and_one_more_fails() {
    let line = format!("{}\n", "a".repeat(65_535));
    let batch = line.repeat(16);
    assert_eq!(batch.len(), Budgets::default().total_input_bytes);
    let source = "repeat 16 times\nask for text as answer\nend repeat\nshow \"ok\"";

    let (output, result) = run_with(source, &batch, &Budgets::default());
    assert!(result.is_ok(), "{result:?}");
    assert!(output.ends_with("ok\n"));

    let with_blank = format!("{batch}\n");
    let source = "repeat 17 times\nask for text as answer\nend repeat\nshow \"after\"";
    let (output, result) = run_with(source, &with_blank, &Budgets::default());
    let error = result.unwrap_err();
    assert!(
        error.contains("Answers used more than 1 MiB in this run."),
        "{error}"
    );
    assert!(error.contains("Line 2"), "{error}");
    assert!(!output.contains("after"));
}

#[test]
fn counters_reset_for_each_new_run() {
    let limits = budgeted(1024, 4, 5, 1024);
    let source = "ask for text as name\nshow \"ok\"";
    let program = engine::check_with_budgets(source, &limits).unwrap();
    for _ in 0..2 {
        let mut output = Vec::new();
        program
            .run_with_budgets(&mut Cursor::new("abcd\n"), &mut output, &limits)
            .unwrap();
        assert!(String::from_utf8(output).unwrap().ends_with("ok\n"));
    }
}

#[test]
fn malformed_and_excessive_programs_fail_check_before_running() {
    let long_expression = format!("show {}", vec!["1"; 500].join(" + "));
    let long_condition = format!("if 1 is 1 {} \nend if", vec!["and 1 is 1"; 200].join(" "));
    let deep = format!("{}end repeat\n", "repeat 1 times\n".repeat(33));
    let cases = [
        "show \"unmatched".to_string(),
        "show 9223372036854775808".to_string(),
        "show \"bad\x07text\"".to_string(),
        deep,
    ];
    for source in cases {
        let error = engine::check(&source)
            .err()
            .expect("malformed program must fail check");
        assert!(error.contains("No steps ran."), "{error}");
    }
    // Flat chains are valid 0.3 syntax and remain bounded by the source budget.
    assert!(engine::check(&long_expression).is_ok());
    assert!(engine::check(&long_condition).is_ok());
    // Signed repeat counts are valid syntax in 0.3, but negative counts fail at runtime.
    let (output, result) = run_with("repeat -1 times\nend repeat", "", &Budgets::default());
    assert!(output.is_empty());
    assert!(result.is_err());
}

#[test]
fn joined_text_stops_at_the_host_value_limit_and_can_be_raised() {
    let source = "set total to \"abcdefgh\"\nrepeat 6 times\nset total to total with total\nend repeat\nshow total";
    let limits = Budgets {
        value_bytes: 64,
        ..budgeted(1024, 64, 1024, 4096)
    };
    let (output, result) = run_with(source, "", &limits);
    let error = result.unwrap_err();
    assert!(error.contains("joined text is too large"), "{error}");
    assert!(error.contains("Steps completed: 3."), "{error}");
    assert!(!output.contains("abcdefgh"));

    let larger = Budgets {
        value_bytes: 1024,
        ..budgeted(1024, 64, 1024, 4096)
    };
    let (output, result) = run_with(source, "", &larger);
    assert!(result.is_ok(), "{result:?}");
    assert_eq!(output.len(), 575 + 1);
}

#[test]
fn output_amplification_stops_at_the_host_limit() {
    let source = "repeat 100 times\nshow \"0123456789\"\nend repeat";
    let limits = budgeted(1024, 64, 1024, 100);
    let (output, result) = run_with(source, "", &limits);
    let error = result.unwrap_err();
    assert!(
        error.contains("showed more than 100 bytes of output"),
        "{error}"
    );
    assert!(output.len() <= 100);

    let larger = budgeted(1024, 64, 1024, 4096);
    let (output, result) = run_with(source, "", &larger);
    assert!(result.is_ok(), "{result:?}");
    assert_eq!(output.len(), 1100);
}
