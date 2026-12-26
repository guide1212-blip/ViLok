use super::*;

fn run(source: &str, input: &str) -> String {
    let mut out = Vec::new();
    check(source)
        .unwrap()
        .run(&mut input.as_bytes(), &mut out)
        .unwrap();
    String::from_utf8(out).unwrap()
}

fn rejects(source: &str, message: &str) {
    let error = check(source).err().expect(source);
    assert!(
        error.contains(message) && error.contains("No steps ran"),
        "{source}: {error}"
    );
}

#[test]
fn misplaced_otherwise_keeps_line_number_across_blank_crlf_lines() {
    rejects(
        "show \"before\"\r\n\r\nask for text as name\r\notherwise\r\n",
        "Line 4: Check the matching 'if', 'repeat' or 'for each'",
    );
}

#[test]
fn missing_end_if_inside_repeat_points_to_if() {
    rejects(
        "repeat 1 times\n if 1 is 1\n ask for text as name\nend repeat",
        "Line 2: Close this 'if' with 'end if'",
    );
}

#[test]
fn nested_value_set_on_only_one_path_is_rejected() {
    rejects(
        "if 1 is 1\nif 1 is 2\nset result to 1\notherwise\nshow \"no\"\nend if\notherwise\nshow \"outer no\"\nend if\nshow result",
        "Line 10: 'result' might have no value here",
    );
}

#[test]
fn nested_blocks_accept_blank_lines_and_crlf() {
    let source = "set n to 1\r\n\r\nrepeat n times\r\n    if n is 1\r\n        show \"nested\"\r\n    end if\r\nend repeat\r\n";
    assert_eq!(run(source, ""), "nested\n");
}

#[test]
fn repeat_accepts_checked_numeric_expressions() {
    let source = "repeat 1 + (1 + 1) times\nshow \"tick\"\nend repeat";
    assert_eq!(run(source, ""), "tick\ntick\ntick\n");

    let program = check("repeat 1 / 2 times\nshow \"tick\"\nend repeat").unwrap();
    let error = program.run(&mut &b""[..], &mut Vec::new()).unwrap_err();
    assert!(error.contains("Line 1: Use a whole number as the repeat count."));
}

#[test]
fn source_tasks_return_checked_values_in_private_frames() {
    let source = "set original to 4\n\
set doubled to double using original + 1\n\
show doubled\n\
show original\n\
task double using amount as number\n\
set amount to amount * 2\n\
give back amount\n\
end task";
    assert_eq!(run(source, ""), "10\n4\n");

    rejects(
        "set result to double using \"four\"\ntask double using amount as number\ngive back amount\nend task",
        "Input 'amount' for task 'double' must be numbers, not text.",
    );
    rejects(
        "set result to double using\ntask double using amount as number\ngive back amount\nend task",
        "Task 'double' needs 1 input, but this call supplies 0 inputs.",
    );
    rejects(
        "task double using amount as number\nshow amount\nend task",
        "End a task with 'give back value' to return its result.",
    );
    rejects(
        "task outer using amount as number\nset result to inner using amount\ngive back result\nend task\n\
task inner using value as number\ngive back value\nend task",
        "A task cannot call another task in this draft.",
    );

    let failing = check(
        "set result to inverse using 0\n\
task inverse using amount as number\n\
give back 1 / amount\n\
end task",
    )
    .unwrap();
    let error = failing.run(&mut &b""[..], &mut Vec::new()).unwrap_err();
    assert!(error.contains("Line 3: You cannot divide by zero."));
}

#[test]
fn source_tasks_accept_typed_inputs_and_boolean_results() {
    let source = "set greeting to greet using \"Maya\", 2\n\
set welcome as boolean to can_enter using 18, yes\n\
show greeting\n\
if welcome\n\
show \"welcome\"\n\
end if\n\
task greet using name as text, copies as number\n\
give back \"Hello\" with name\n\
end task\n\
task can_enter using age as number, ready as boolean\n\
give back age is at least 18 and ready\n\
end task";
    assert_eq!(run(source, ""), "Hello Maya\nwelcome\n");

    let nested_argument = "set total to sum using (smaller of 7, 3), 4\n\
show total\n\
task sum using left as number, right as number\n\
give back left + right\n\
end task";
    assert_eq!(run(nested_argument, ""), "7\n");

    let no_inputs = "set greeting to hello\n\
show greeting\n\
task hello\n\
give back \"Hello\"\n\
end task";
    assert_eq!(run(no_inputs, ""), "Hello\n");
}

#[test]
fn task_keywords_remain_available_as_names_outside_task_syntax() {
    let source = "set task to 1\n\
set using to task + 2\n\
set give to using + 1\n\
set back to give + 1\n\
show back";
    assert_eq!(run(source, ""), "5\n");
}

#[test]
fn price_example() {
    assert_eq!(run(include_str!("../../examples/price.vilok"), ""), "25\n");
}

#[test]
fn previous_values_and_windows_text() {
    let source = "\u{feff}set a to 1 + 2\r\n\r\n set b to a\r\nset a to a + b\r\nshow a\r\nshow b";
    assert_eq!(run(source, ""), "6\n3\n");
}

#[test]
fn rejects_invalid_lines_before_running() {
    for bad in [
        "set a is 1",
        "set 1 to 2",
        "set b to b + 1",
        "set a to 1 +",
        "set a to 1 + 2 * 3",
        "set a to 2 x 3",
        "set a to 9223372036854775808",
        "set a to \"hi\"",
        "set a to (1 + 2",
        "set a to 1 + 2)",
        "set a to ()",
        "set a to - 3",
        "show 1 note",
        "allow reading files",
        "show",
        "set a to 2 extra",
        "show \"open",
        "show \"x\"y",
        "show \"\x1b[31m\"",
        "run shell",
        "end if",
        "otherwise",
        "ask for name",
    ] {
        rejects(&format!("set a to 1\n\n{bad}"), "Line 3");
    }
}

#[test]
fn check_does_not_execute_addition_or_overflow() {
    let program = check("set a to 9223372036854775807\nset a to a + 1").unwrap();
    let error = program.run(&mut &b""[..], &mut Vec::new()).unwrap_err();
    assert!(error.contains("Line 2"));
    assert!(error.contains("Steps completed: 1"));
    assert!(error.contains("The result is too large."));
}

#[test]
fn quoted_text_preserves_spaces_and_unicode() {
    assert_eq!(
        run("set a to \" Hi  +  বন্ধু \"\nshow a\nshow \"\"", ""),
        " Hi  +  বন্ধু \n\n"
    );
}

#[test]
fn smart_delimiters_suggest_straight_quotes_before_running() {
    for bad in [
        "show “Hello world”",
        "show “Hello\"",
        "show \"Hello”",
        "set greeting to ”Hello“",
        "if name is “Ada”",
        "show \"Hi” + 2",
    ] {
        let source = format!("ask for text as name\n\n{bad}");
        rejects(
            &source,
            "Line 3: Use straight double quotes, like \"Hello\".",
        );
    }
    rejects("show \"unfinished", "Close the text");
}

#[test]
fn smart_quotes_inside_text_are_preserved() {
    let source =
        "set reply to \"She said “yes”\"\nif reply is \"She said “yes”\"\nshow reply\nend if";
    assert_eq!(run(source, ""), "She said “yes”\n");
}

#[test]
fn retries_numbers_and_accepts_zero() {
    let output = run("ask for a number as age\nshow age", "2.50\n");
    assert_eq!(output.matches("age: ").count(), 1);
    assert!(output.ends_with("age: 2.5\n"));
}

#[test]
fn retries_invalid_answers_and_accepts_zero() {
    let output = run("ask for a number as age\nshow age", "no\n0\r\n");
    assert_eq!(output.matches("age: ").count(), 2);
    assert!(output.ends_with("age: 0\n"));
    assert!(output.contains("Enter a number, like 5, -3 or 2.50."));
}

#[test]
fn accepts_negative_number_input() {
    assert_eq!(
        run("ask for a number as age\nshow age", "-4\n"),
        "age: -4\n"
    );
    assert_eq!(
        run(
            "ask for a number as age\nshow age",
            "-9223372036854775808\r\n"
        ),
        "age: -9223372036854775808\n"
    );
    let retried = run(
        "ask for a number as age\nshow age",
        "-9223372036854775809\n5\n",
    );
    assert_eq!(retried.matches("age: ").count(), 2);
    assert!(retried.ends_with("age: 5\n"));
}

#[test]
fn input_ending_stops_the_script() {
    let program = check("ask for text as name\nshow \"should never run\"").unwrap();
    let mut output = Vec::new();
    let error = program.run(&mut &b""[..], &mut output).unwrap_err();
    assert!(error.contains("Input ended"));
    assert_eq!(output, b"name: ");
}

#[test]
fn shopping_with_and_without_items() {
    let source = include_str!("../../examples/shopping.vilok");
    assert!(run(source, "Ada Lovelace\n2\n10\n5\n").ends_with("Total in dollars: 15\n"));
    assert!(run(source, "Lin\n0\n").ends_with("Your basket is empty.\n"));
}

#[test]
fn discount_example_uses_new_syntax() {
    let source = include_str!("../../examples/discount.vilok");
    assert_eq!(
        run(source, "60\n2\n"),
        "What is the price?\nprice: How many items?\nquantity: Subtotal: 120\nDiscount: 10\nTotal: 110\n"
    );
    assert_eq!(
        run(source, "10\n1\n"),
        "What is the price?\nprice: How many items?\nquantity: Subtotal: 10\nNo discount.\n"
    );
}

#[test]
fn both_paths_define_the_result() {
    let source = "ask for text as answer\nif answer is \"yes\"\nset n to 1\notherwise\nset n to 2\nend if\nshow n";
    assert_eq!(run(source, "yes\n"), "answer: 1\n");
    assert_eq!(run(source, "no\n"), "answer: 2\n");
}

#[test]
fn nested_blocks_and_repeat_count_taken_once() {
    let source = "set n to 2\nrepeat n times\nset n to 0\nrepeat 3 times\nif n is 0\nshow 1\nend if\nend repeat\nend repeat";
    assert_eq!(run(source, ""), "1\n".repeat(6));
}

#[test]
fn checks_all_paths() {
    rejects("repeat 0 times\nset a to 2\nend repeat\nshow a", "Line 4");
    rejects("if 1 is 1\nset a to 2\nend if\nshow a", "Line 4");
    rejects(
        "if 1 is 1\nshow 1\notherwise\nshow missing\nend if",
        "Line 4",
    );
    rejects("if 1 is \"1\"\nend if", "Compare");
    rejects("repeat \"3\" times\nend repeat", "whole number");
    rejects("show \"1\" + 1", "Only numbers");
}

#[test]
fn explains_unmatched_blocks() {
    rejects("if 1 is 1\nshow 2", "end if");
    rejects("repeat 3 times\nend if", "end repeat");
    rejects("if 1 is 1\notherwise\notherwise\nend if", "end if");
    rejects(&"repeat 1 times\n".repeat(33), "32 levels");
}

#[test]
fn limits_even_empty_loops() {
    let program = check("repeat 9223372036854775807 times\nend repeat").unwrap();
    assert!(
        program
            .run(&mut &b""[..], &mut Vec::new())
            .unwrap_err()
            .contains("one million")
    );
}

#[test]
fn names_the_right_word_for_common_slips() {
    rejects("Show \"hi\"", "Commands are lowercase. Write 'show'.");
    rejects(
        "if 1 is 1\nshow 1\nelse\nshow 2\nend if",
        "Line 3: Use 'otherwise'",
    );
    rejects(
        "if 1 is 1\nshow 1\nend",
        "Line 3: Write 'end if', 'end repeat' or 'end for'.",
    );
    rejects(
        "repeat 2 times\nendrepeat",
        "Write 'end repeat' as two words.",
    );
    rejects("# add prices", "Write 'note' at the start of a note.");
    rejects("print \"hi\"", "Use 'show'");
    rejects("set my name to \"Sam\"", "Try 'my_name'.");
    rejects("ask for a number as my age", "Try 'my_age'.");
    rejects(
        "set x to 5\nif x > 3\nend if",
        "Use words to compare: 'is not', 'is more than', 'is less than', 'is at least' or 'is at most'.",
    );
    rejects("set x to 5\nif x == 5\nend if", "Use 'is' to compare");
    rejects("set x to 2 x 3", "Use * to multiply.");
    rejects(
        "set x to 1 + 2 * 3",
        "Add brackets to show which part comes first",
    );
    rejects(
        "show \"Total \" + 1",
        "Only numbers can be used with +, -, or *. Use 'with' to join text.",
    );
}

#[test]
fn accepts_one_million_steps_and_stops_before_the_next() {
    let accepted = check("repeat 1000000 times\nend repeat").unwrap();
    assert!(accepted.run(&mut &b""[..], &mut Vec::new()).is_ok());

    let rejected = check("repeat 1000001 times\nend repeat").unwrap();
    assert!(
        rejected
            .run(&mut &b""[..], &mut Vec::new())
            .unwrap_err()
            .contains("one million")
    );
}

#[test]
fn accepts_exactly_32_nested_blocks() {
    let mut source = "repeat 0 times\n".repeat(32);
    source.push_str(&"end repeat\n".repeat(32));
    assert_eq!(run(&source, ""), "");
}

#[test]
fn addition_handles_zero_and_the_largest_number() {
    assert_eq!(
        run(
            "show 0 + 0\nset largest to 9223372036854775807\nshow largest + 0",
            ""
        ),
        "0\n9223372036854775807\n"
    );
}

#[test]
fn nested_choices_preserve_values_set_on_every_path() {
    let source = "set flag to 1\nif flag is 1\nif flag is 1\nset kept to 2\notherwise\nset kept to 3\nend if\notherwise\nset kept to 4\nend if\nshow kept";
    assert_eq!(run(source, ""), "2\n");
}

#[test]
fn closed_output_writer_returns_an_error_instead_of_panicking() {
    struct ClosedOutput;

    impl std::io::Write for ClosedOutput {
        fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
            Err(std::io::ErrorKind::BrokenPipe.into())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Err(std::io::ErrorKind::BrokenPipe.into())
        }
    }

    let error = check("show \"hello\"")
        .unwrap()
        .run(&mut &b""[..], &mut ClosedOutput)
        .unwrap_err();
    assert!(error.contains("Line 1"));
    assert!(error.contains("Could not show the result"));
}

#[test]
fn failures_inside_branches_and_later_loop_iterations_count_only_completed_steps() {
    let branch = check(
        "set total to 9223372036854775807\nif total is 9223372036854775807\nset total to total + 1\nend if\nshow \"after\"",
    )
    .unwrap();
    let error = branch.run(&mut &b""[..], &mut Vec::new()).unwrap_err();
    assert!(error.contains("Line 3:"));
    assert!(error.contains("Steps completed: 1."));
    assert!(!error.contains("after"));

    let looped = check(
        "set total to 9223372036854775806\nrepeat 2 times\nset total to total + 1\nend repeat\nshow \"after\"",
    )
    .unwrap();
    let error = looped.run(&mut &b""[..], &mut Vec::new()).unwrap_err();
    assert!(error.contains("Line 3:"));
    assert!(error.contains("Steps completed: 2."));
    assert!(!error.contains("after"));
}

#[test]
fn empty_text_input_is_distinct_from_eof_and_invalid_number_eof() {
    let mut output = Vec::new();
    check("ask for text as answer\nshow answer")
        .unwrap()
        .run(&mut &b"\n"[..], &mut output)
        .unwrap();
    assert_eq!(output, b"answer: \n");

    let mut output = Vec::new();
    let error = check("ask for a number as answer")
        .unwrap()
        .run(&mut &b"wrong\n"[..], &mut output)
        .unwrap_err();
    assert!(error.contains("Line 1: Input ended."));
    assert!(error.contains("Steps completed: 0."));
    let output = String::from_utf8(output).unwrap();
    assert!(output.contains("Enter a number"));
    assert_eq!(output.matches("answer: ").count(), 2);
}

#[test]
fn failed_input_read_reports_an_error_after_flushing_the_prompt() {
    use std::cell::Cell;
    use std::io::{self, BufRead, Read};

    struct FailedInput(Cell<usize>);

    impl Read for FailedInput {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            Err(io::Error::other("read failed"))
        }
    }

    impl BufRead for FailedInput {
        fn fill_buf(&mut self) -> io::Result<&[u8]> {
            self.0.set(self.0.get() + 1);
            Err(io::Error::other("read failed"))
        }

        fn consume(&mut self, _: usize) {}
    }

    let mut input = FailedInput(Cell::new(0));
    let mut output = Vec::new();
    let error = check("ask for text as name\nshow name")
        .unwrap()
        .run(&mut input, &mut output)
        .unwrap_err();
    assert_eq!(input.0.get(), 1);
    assert_eq!(output, b"name: ");
    assert!(error.contains("Line 1: Could not read the answer."));
    assert!(error.contains("Steps completed: 0."));
}

#[test]
fn failed_prompt_flush_does_not_attempt_to_read_input() {
    use std::cell::Cell;
    use std::io::{self, BufRead, Read, Write};

    struct TrackedInput {
        reads: Cell<usize>,
    }

    impl Read for TrackedInput {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            self.reads.set(self.reads.get() + 1);
            Ok(0)
        }
    }

    impl BufRead for TrackedInput {
        fn fill_buf(&mut self) -> io::Result<&[u8]> {
            self.reads.set(self.reads.get() + 1);
            Ok(&[])
        }

        fn consume(&mut self, _: usize) {}
    }

    struct FlushFailure(Vec<u8>);

    impl Write for FlushFailure {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0.extend_from_slice(bytes);
            Ok(bytes.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Err(io::Error::new(io::ErrorKind::BrokenPipe, "flush failed"))
        }
    }

    let mut input = TrackedInput {
        reads: Cell::new(0),
    };
    let mut output = FlushFailure(Vec::new());
    let error = check("ask for text as name")
        .unwrap()
        .run(&mut input, &mut output)
        .unwrap_err();
    assert_eq!(input.reads.get(), 0);
    assert_eq!(output.0, b"name: ");
    assert!(error.contains("Line 1: Could not show the result."));
}

#[test]
fn output_failure_after_a_successful_step_prevents_the_next_input_request() {
    use std::cell::Cell;
    use std::io::{self, BufRead, Read, Write};

    struct NoRead(Cell<usize>);

    impl Read for NoRead {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            self.0.set(self.0.get() + 1);
            Ok(0)
        }
    }

    impl BufRead for NoRead {
        fn fill_buf(&mut self) -> io::Result<&[u8]> {
            self.0.set(self.0.get() + 1);
            Ok(&[])
        }

        fn consume(&mut self, _: usize) {}
    }

    struct FailsAfterPrefix {
        bytes: Vec<u8>,
        remaining: usize,
    }

    impl Write for FailsAfterPrefix {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            if self.remaining == 0 {
                return Err(io::Error::new(io::ErrorKind::BrokenPipe, "closed"));
            }
            let written = bytes.len().min(self.remaining);
            self.bytes.extend_from_slice(&bytes[..written]);
            self.remaining -= written;
            Ok(written)
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    let mut input = NoRead(Cell::new(0));
    let mut output = FailsAfterPrefix {
        bytes: Vec::new(),
        remaining: 7,
    };
    let error = check("show \"before\"\nask for text as name\nshow \"after\"")
        .unwrap()
        .run(&mut input, &mut output)
        .unwrap_err();
    assert_eq!(output.bytes, b"before\n");
    assert_eq!(input.0.get(), 0);
    assert!(error.contains("Line 2: Could not show the result."));
    assert!(error.contains("Steps completed: 1."));
}

#[test]
fn snake_case_names_work_and_invalid_names_fail() {
    assert_eq!(
        run(
            "set item_price to 12\nset my_name to \"Ada\"\nshow item_price\nshow my_name\nset a to 8\nshow a",
            ""
        ),
        "12\nAda\n8\n"
    );
    for name in [
        "Price",
        "_price",
        "price_",
        "unit__price",
        "price2",
        "set",
        "show",
        "ask",
        "for",
        "text",
        "number",
        "as",
        "if",
        "otherwise",
        "end",
        "repeat",
        "times",
        "not",
        "more",
        "less",
        "than",
        "at",
        "least",
        "most",
        "and",
        "or",
        "with",
        "note",
        "is",
        "to",
    ] {
        rejects(&format!("set {name} to 1"), "No steps ran.");
    }
    rejects("set Price to 1", "Use lowercase letters in names");
    rejects("set price2 to 1", "not digits");
    rejects("set unit__price to 1", "with '_' only between them");
    rejects(
        "set show to 1",
        "'show' is a reserved word. Choose a name like 'my_name'.",
    );
    rejects("set my name to \"Sam\"", "Try 'my_name'.");
}

#[test]
fn notes_are_skipped_without_changing_line_numbers() {
    assert_eq!(run("note a \"broken quote\nshow \"ok\"", ""), "ok\n");
    assert_eq!(run("note\nshow 1", ""), "1\n");
    assert_eq!(
        run(
            "repeat 2 times\nnote this is skipped\nshow 3\nend repeat",
            ""
        ),
        "3\n3\n"
    );
    assert_eq!(run("note\ttab indented note\nshow 2", ""), "2\n");
    assert_eq!(run("show \"note the date\"", ""), "note the date\n");
    rejects("note ignored\nshow missing", "Line 2:");
    rejects("show 1 note", "Write 'note' at the start of a note.");
    rejects("set a to 1 note", "Write 'note' at the start of a note.");
    rejects("# add prices", "Write 'note' at the start of a note.");
}

#[test]
fn subtraction_multiplication_and_chains() {
    assert_eq!(
        run(
            "show -3\nshow 10 - 3\nshow 2 * -3\nshow 1 + 2 + 3\nshow 10 - 3 - 2\nshow 2 * 3 * 4",
            ""
        ),
        "-3\n7\n-6\n6\n5\n24\n"
    );
    assert_eq!(
        run("show 1 + (2 * (3 + 1))\nshow 10 - (3 - 2)", ""),
        "9\n9\n"
    );
    assert_eq!(
        run("show 9223372036854775807\nshow -9223372036854775808", ""),
        "9223372036854775807\n-9223372036854775808\n"
    );
}

#[test]
fn brackets_need_values_and_mixed_signs_ask_for_brackets() {
    rejects(
        "show 1 + 2 * 3",
        "Add brackets to show which part comes first, like a + (b - c).",
    );
    rejects("show ()", "Brackets need a value inside");
    rejects("show (1 + 2", "Close this '(' with ')'.");
    rejects("show 1 + 2)", "Remove the extra ')'");
    rejects("show - 3", "Expected a value before '-'");
    rejects(
        "show 1 + (2 * 3) - 4",
        "Add brackets to show which part comes first",
    );
    rejects("show 9223372036854775808", "too large");

    let nested = format!("show {}1{}", "(".repeat(33), ")".repeat(33));
    rejects(&nested, "Too many brackets inside each other");
    let accepted = format!("show {}1{}", "(".repeat(32), ")".repeat(32));
    assert_eq!(run(&accepted, ""), "1\n");
}

#[test]
fn checked_math_reports_overflow_both_ways() {
    for (source, message) in [
        ("show 9223372036854775807 + 1", "The result is too large."),
        ("show -9223372036854775808 - 1", "The result is too small."),
        ("show 9223372036854775807 * 2", "The result is too large."),
        ("show -9223372036854775808 * 2", "The result is too small."),
        ("show -9223372036854775808 * -1", "The result is too large."),
        ("show -2 - 9223372036854775807", "The result is too small."),
    ] {
        let program = check(source).unwrap();
        let error = program.run(&mut &b""[..], &mut Vec::new()).unwrap_err();
        assert!(
            error.contains("Line 1:") && error.contains(message),
            "{source}: {error}"
        );
    }
    assert_eq!(
        run(
            "set smallest to -9223372036854775808\nshow smallest + 1",
            ""
        ),
        "-9223372036854775807\n"
    );
}

#[test]
fn division_and_x_give_specific_hints() {
    assert_eq!(run("show 7 / 2", ""), "3.5\n");
    assert_eq!(run("show 2 / 3", ""), "0.6666666667\n");
    rejects("show 2 x 3", "Use * to multiply.");
    rejects("show 2 * * 3", "Expected a value before the sign.");
    rejects("show + 3", "Expected a value before the sign.");
}

#[test]
fn with_joins_values_into_text() {
    assert_eq!(
        run(
            "show \"Total:\" with 25\nshow \"a\" with \"b\"\nshow \"a\" with \"b\" with 3\nset label to \"Total:\" with 25\nshow label\nshow \"go with me\"",
            ""
        ),
        "Total: 25\na b\na b 3\nTotal: 25\ngo with me\n"
    );
    rejects("show \"a\" with", "Expected a value after the sign.");
    rejects(
        "show \"a\" with 1 + 2",
        "Add brackets to show which part comes first, like a + (b - c).",
    );
    rejects(
        "set total to 1\nset total to \"A\" with 5",
        "'total' cannot switch between text and numbers. Use a different name.",
    );
    rejects(
        "show \"Total:\" + 1",
        "Only numbers can be used with +, -, or *. Use 'with' to join text.",
    );
}

#[test]
fn comparisons_cover_every_word_and_edge() {
    fn decide(condition: &str) -> String {
        run(
            &format!("if {condition}\nshow \"yes\"\notherwise\nshow \"no\"\nend if"),
            "",
        )
    }
    for (condition, expected) in [
        ("2 is 2", "yes"),
        ("2 is 3", "no"),
        ("2 is not 3", "yes"),
        ("2 is not 2", "no"),
        ("3 is more than 2", "yes"),
        ("2 is more than 2", "no"),
        ("2 is more than 3", "no"),
        ("2 is less than 3", "yes"),
        ("2 is less than 2", "no"),
        ("3 is less than 2", "no"),
        ("3 is at least 3", "yes"),
        ("4 is at least 3", "yes"),
        ("2 is at least 3", "no"),
        ("3 is at most 3", "yes"),
        ("2 is at most 3", "yes"),
        ("4 is at most 3", "no"),
        ("\"a\" is \"a\"", "yes"),
        ("\"a\" is \"b\"", "no"),
        ("\"a\" is not \"b\"", "yes"),
        ("\"a\" is not \"a\"", "no"),
        ("yes is yes", "yes"),
        ("yes is no", "no"),
        ("no is not yes", "yes"),
    ] {
        assert_eq!(decide(condition), format!("{expected}\n"), "{condition}");
    }
    rejects(
        "if \"a\" is more than \"b\"\nend if",
        "Only numbers can be more or less than each other. Use 'is' or 'is not' for text or yes/no values.",
    );
    rejects(
        "if 1 is not \"1\"\nend if",
        "This check compares numbers with text.",
    );
    rejects(
        "if yes is more than no\nend if",
        "Only numbers can be more or less than each other.",
    );
    rejects(
        "if 1 > 0\nend if",
        "Use words to compare: 'is not', 'is more than', 'is less than', 'is at least' or 'is at most'.",
    );
    rejects("if 1 == 1\nend if", "Use 'is' to compare");
}

#[test]
fn comparisons_evaluate_full_numeric_expressions_and_short_circuit() {
    assert_eq!(
        run(
            "if (2 + 3) is at least (6 - 1)\nshow \"matched\"\nend if\n\
if no and 1 / 0 is 0\nshow \"unreachable\"\nend if\n\
if yes or 1 / 0 is 0\nshow \"short-circuited\"\nend if",
            ""
        ),
        "matched\nshort-circuited\n"
    );
    let error = check("if 1 / 0 is 0\nshow \"unreachable\"\nend if").unwrap();
    assert!(
        error
            .run(&mut &b""[..], &mut Vec::new())
            .unwrap_err()
            .contains("You cannot divide by zero.")
    );
}

#[test]
fn and_or_conditions_check_full_comparisons() {
    fn decide(condition: &str) -> String {
        run(
            &format!("if {condition}\nshow \"yes\"\notherwise\nshow \"no\"\nend if"),
            "",
        )
    }
    for (condition, expected) in [
        ("1 is 1 and 2 is 2", "yes"),
        ("1 is 2 and 2 is 2", "no"),
        ("1 is 1 and 2 is 2 and 3 is 3", "yes"),
        ("1 is 2 or 2 is 2", "yes"),
        ("1 is 2 or 2 is 3", "no"),
        ("1 is 2 or 2 is 3 or 3 is 3", "yes"),
    ] {
        assert_eq!(decide(condition), format!("{expected}\n"), "{condition}");
    }
    rejects(
        "if 1 is 1 or 2\nshow 1\nend if",
        "Write the whole check on both sides, like 'age is 13 or age is 14'.",
    );
    rejects(
        "if 1 is 1 and 2 is 2 or 3 is 3\nshow 1\nend if",
        "Use either 'and' or 'or' in one 'if'. Put the other choice in an 'if' inside it.",
    );
    rejects(
        "if 1 is 1 and\nshow 1\nend if",
        "Write the whole check on both sides",
    );
}

#[test]
fn yes_no_values_are_assignable_displayable_and_usable_as_checks() {
    let source = "set ready to yes\n\
set complete to no\n\
set age to 20\n\
set adult to age is at least 18\n\
set allowed to ready and adult and not complete\n\
set confirmed to allowed is yes\n\
show allowed\n\
show \"Confirmed:\" with confirmed\n\
if confirmed\n\
show \"welcome\"\n\
otherwise\n\
show \"try again\"\n\
end if";
    assert_eq!(run(source, ""), "yes\nConfirmed: yes\nwelcome\n");
    assert_eq!(run("show yes\nshow no", ""), "yes\nno\n");
    rejects(
        "set ready to yes\nset ready to 1",
        "cannot change from yes or no values to numbers",
    );
    rejects(
        "set ready to yes\nset result to ready + 1",
        "Only numbers can be used with +, -, or *.",
    );
    rejects(
        "set ready to yes\nif ready is \"yes\"\nend if",
        "This check compares yes or no values with text.",
    );
    rejects("set yes to no", "'yes' is a reserved word.");
}

#[test]
fn boolean_expressions_allow_grouping_but_keep_and_or_separate() {
    assert_eq!(
        run(
            "set allowed to yes and (no and yes)\nshow \"Allowed:\" with (yes and not no)\nshow allowed",
            ""
        ),
        "Allowed: yes\nno\n"
    );
    rejects(
        "set allowed to yes and (no or yes)",
        "Use either 'and' or 'or' in one 'if'.",
    );
}

#[test]
fn explicit_scalar_type_declarations_check_values_without_replacing_inference() {
    let source = "set name as text to \"Maya\"\n\
set age as number to 18\n\
set adult as boolean to age is at least 18\n\
set adult as boolean to no\n\
show name\n\
show age\n\
show adult";
    assert_eq!(run(source, ""), "Maya\n18\nno\n");
    assert_eq!(run("set inferred to yes\nshow inferred", ""), "yes\n");
    rejects(
        "set total as number to \"5\"",
        "'total' is declared as number, but the value is text.",
    );
    rejects(
        "set ready as boolean to 1",
        "'ready' is declared as boolean, but the value is numbers.",
    );
    rejects(
        "set value as decimal to 1",
        "Choose 'text', 'number' or 'boolean' after 'as'.",
    );
    rejects(
        "set value as number",
        "Add 'to' and a value, like 'set value as number to 18'.",
    );
    rejects("set value as number to", "Add a value after 'to'");
}

#[test]
fn yes_no_values_work_with_bounded_lists() {
    let source = "set flags to list of yes, no\n\
add yes to flags\n\
replace item 2 of flags with yes\n\
show flags\n\
show item 2 of flags\n\
for each flag in flags\n\
show flag\n\
end for";
    assert_eq!(run(source, ""), "yes, yes, yes\nyes\nyes\nyes\nyes\n");
    rejects(
        "set flags to list of yes, no\nadd 1 to flags",
        "This list holds yes or no values only, so it cannot also hold numbers",
    );
}

#[test]
fn records_can_store_and_update_yes_no_fields() {
    let source = "set preferences to record\n\
active: yes\n\
end record\n\
set active of preferences to no\n\
show active of preferences\n\
show preferences";
    assert_eq!(run(source, ""), "no\nactive=no\n");
}

#[test]
fn negative_repeat_count_stops_at_run() {
    let program = check("repeat -1 times\n    show \"never\"\nend repeat").unwrap();
    let mut output = Vec::new();
    let error = program.run(&mut &b""[..], &mut output).unwrap_err();
    assert!(error.contains("Line 1:"));
    assert!(error.contains("The repeat count cannot be negative. Use 0 or a positive number."));
    assert!(output.is_empty());
}

#[test]
fn conditions_define_names_only_when_both_paths_do() {
    assert_eq!(
        run(
            "if 1 is at least 1\nset result to 7\notherwise\nset result to 8\nend if\nshow result",
            ""
        ),
        "7\n"
    );
    rejects(
        "if 1 is at least 1\nset result to 7\nend if\nshow result",
        "'result' might have no value here",
    );
    assert_eq!(
        run(
            "set age to 15\nif age is at least 13 and age is at most 19\nshow \"teen\"\notherwise\nshow \"other\"\nend if",
            ""
        ),
        "teen\n"
    );
}

#[test]
fn explains_decimals_and_commas_in_numbers() {
    assert_eq!(run("set price to 2.50\nshow price", ""), "2.5\n");
    assert_eq!(run("set price to -0.5\nshow price", ""), "-0.5\n");
    assert_eq!(run("show 1 + 2.5", ""), "3.5\n");
    rejects(
        "set total to 1,000",
        "Write numbers without commas, like 1000.",
    );
}

#[test]
fn exact_decimal_arithmetic_and_rounding_run_in_source() {
    assert_eq!(run("show 0.1 + 0.2", ""), "0.3\n");
    assert_eq!(run("show 10 - 2.25", ""), "7.75\n");
    assert_eq!(run("show 1.25 * 4", ""), "5\n");
    assert_eq!(run("show 7 / 2", ""), "3.5\n");
    assert_eq!(
        run(
            "set total to 10\nset share to round (total / 3) to 2 places\nshow share",
            ""
        ),
        "3.33\n"
    );
    assert_eq!(run("show round 1.005 to 2 places", ""), "1.01\n");
    assert_eq!(run("show round -1.005 to 2 places", ""), "-1.01\n");
    let division_by_zero = check("set people to 0\nset share to 10 / people").unwrap();
    let error = division_by_zero
        .run(&mut &b""[..], &mut Vec::new())
        .unwrap_err();
    assert!(error.contains("You cannot divide by zero"));
    rejects("repeat 3.5 times\nend repeat", "whole number");
    rejects("set price2 to 1", "not digits");
    rejects("set price to 2.", "digits on both sides");
}

#[test]
fn numeric_helpers_and_exact_text_conversions_run_in_source() {
    let source = "set amount to -7.5\n\
set magnitude to absolute value of amount\n\
set leftover to remainder of amount divided by 2\n\
set low to smaller of (magnitude + 2), 10\n\
set high to larger of low, 6\n\
set parsed to number from \" 12.50 \"\n\
set printed to text from parsed\n\
show magnitude\n\
show leftover\n\
show low\n\
show high\n\
show parsed\n\
show printed";
    assert_eq!(run(source, ""), "7.5\n-1.5\n9.5\n9.5\n12.5\n12.5\n");
    assert_eq!(run("show remainder of 8 divided by 3", ""), "2\n");
    assert_eq!(run("show absolute value of -5", ""), "5\n");
    assert_eq!(
        run(
            "set absolute to 1\nset remainder to 2\nset smaller to 3\nset larger to 4\nshow absolute\nshow remainder\nshow smaller\nshow larger",
            ""
        ),
        "1\n2\n3\n4\n"
    );
    rejects(
        "set amount to \"ten\"\nset result to remainder of amount divided by 2",
        "Use numbers with",
    );
    rejects(
        "set value to smaller of 1, \"two\"",
        "Use numbers with 'smaller of' or 'larger of'.",
    );
    rejects("set value to number from 3", "'number from' needs text");
    rejects("set value to text from \"3\"", "'text from' needs a number");
    rejects(
        "show absolute value of",
        "Add a number after 'absolute value of'",
    );
    rejects(
        "show remainder of 8 divided by",
        "Add a number after 'divided by'",
    );
    rejects("show smaller of 1,", "Add a number after the comma");
    rejects("show number from", "Add text after 'number from'");

    let program = check("set value to number from \"ten\"").unwrap();
    let error = program.run(&mut &b""[..], &mut Vec::new()).unwrap_err();
    assert!(error.contains("This text is not a supported number."));
    let program = check("show remainder of 5 divided by 0").unwrap();
    let error = program.run(&mut &b""[..], &mut Vec::new()).unwrap_err();
    assert!(error.contains("You cannot find a remainder after dividing by zero."));
    let program = check("show absolute value of -9223372036854775808").unwrap();
    let error = program.run(&mut &b""[..], &mut Vec::new()).unwrap_err();
    assert!(error.contains("The result is too large."));
    let program = check("show number from \"1e3\"").unwrap();
    let error = program.run(&mut &b""[..], &mut Vec::new()).unwrap_err();
    assert!(error.contains("exponent notation"));
    let long_text = "1".repeat(65);
    let source = format!("show number from \"{long_text}\"");
    let program = check(&source).unwrap();
    let error = program.run(&mut &b""[..], &mut Vec::new()).unwrap_err();
    assert!(error.contains("64 bytes or fewer"));
}

#[test]
fn list_literals_length_indexing_and_updates_run_in_source() {
    let source = "set fruits to list of \"apple\", \"banana\", \"mango\"\n\
show length of fruits\n\
show item 1 of fruits\n\
set place to 2\n\
show item place of fruits\n\
add \"orange\" to fruits\n\
remove item place from fruits\n\
replace item 1 of fruits with \"pear\"\n\
show fruits\n\
show length of fruits\n\
set scores to list of 80, 91.5, 75\n\
show item 2 of scores\n\
replace item 1 of scores with 95\n\
show scores\n\
set compact to list of 1,2,3\n\
show compact";
    assert_eq!(
        run(source, ""),
        "3\napple\nbanana\npear, mango, orange\n3\n91.5\n95, 91.5, 75\n1, 2, 3\n"
    );
}

#[test]
fn for_each_reads_list_items_in_order_and_keeps_the_item_name_local() {
    let source = "set scores to list of 2.5, 3, 4.5\n\
set total to 0\n\
set copied_scores to list of 0\n\
remove item 1 from copied_scores\n\
for each score in scores\n\
set total to total + score\n\
add score to copied_scores\n\
end for\n\
show total\n\
show copied_scores\n\
set fruits to list of \"pear\", \"plum\"\n\
for each fruit in fruits\n\
show fruit\n\
end for\n\
set fruits to list of \"pear\"\n\
remove item 1 from fruits\n\
for each fruit in fruits\n\
show fruit\n\
end for\n\
show \"finished\"";
    assert_eq!(run(source, ""), "10\n2.5, 3, 4.5\npear\nplum\nfinished\n");
    rejects(
        "set fruits to list of \"pear\"\nfor each fruit in fruits\nend for\nshow fruit",
        "Line 4",
    );
    rejects(
        "set fruits to list of \"pear\"\nfor each fruit in fruits\nend repeat",
        "Close this 'for' with 'end for'",
    );
    rejects(
        "for each fruit in missing\nend for",
        "might have no value here",
    );
}

#[test]
fn for_each_propagates_body_failures_and_uses_the_shared_iteration_budget() {
    let program = check(
        "set scores to list of 1, 2\n\
for each score in scores\n\
show 10 / (score - 1)\n\
end for",
    )
    .unwrap();
    let error = program.run(&mut &b""[..], &mut Vec::new()).unwrap_err();
    assert!(error.contains("Line 3: You cannot divide by zero"));
    assert!(error.contains("Steps completed: 1."));

    let values = (0..1_000)
        .map(|number| number.to_string())
        .collect::<Vec<_>>()
        .join(", ");
    let source = format!(
        "set numbers to list of {values}\n\
for each first in numbers\n\
for each second in numbers\n\
end for\n\
end for"
    );
    let error = check(&source)
        .unwrap()
        .run(&mut &b""[..], &mut Vec::new())
        .unwrap_err();
    assert!(error.contains("limit of 1000000 list steps"));
}

#[test]
fn for_each_rejects_reused_item_names_and_changes_to_the_active_list() {
    rejects(
        "set fruits to list of \"pear\"\nset fruit to \"old\"\nfor each fruit in fruits\nend for",
        "Choose a new name",
    );
    rejects(
        "set fruits to list of \"pear\"\nfor each fruit in fruits\nadd \"plum\" to fruits\nend for",
        "Do not change 'fruits'",
    );
    rejects(
        "set fruits to list of \"pear\"\nfor each fruit in fruits\nremove item 1 from fruits\nend for",
        "Do not change 'fruits'",
    );
    rejects(
        "set fruits to list of \"pear\"\nfor each fruit in fruits\nreplace item 1 of fruits with \"plum\"\nend for",
        "Do not change 'fruits'",
    );
    rejects(
        "set fruits to list of \"pear\"\nfor each fruit in fruits\nset fruits to list of \"plum\"\nend for",
        "Do not replace 'fruits'",
    );
    rejects(
        "set fruits to list of \"pear\"\nset other to list of \"plum\"\nfor each fruit in fruits\nfor each plum in other\nadd \"apple\" to fruits\nend for\nend for",
        "Do not change 'fruits'",
    );
}

#[test]
fn list_syntax_words_remain_available_as_variable_names() {
    let source = "set item to 1\n\
set list to 2\n\
set length to 3\n\
set of to 4\n\
show item + list + length + of\n\
set fruits to list of \"apple\"\n\
show length of fruits\n\
show item 1 of fruits";
    assert_eq!(run(source, ""), "10\n1\napple\n");
}

#[test]
fn list_checking_rejects_mixed_nested_and_aliased_values() {
    rejects(
        "set mixed to list of \"apple\", 2",
        "This list holds text only, so it cannot also hold numbers",
    );
    rejects(
        "set fruits to list of \"apple\"\nset nested to list of fruits",
        "Lists cannot contain other lists",
    );
    rejects(
        "set fruits to list of \"apple\"\nset copied to fruits",
        "A list name cannot be copied yet",
    );
    rejects(
        "set fruits to list of \"apple\"\nadd 2 to fruits",
        "This list holds text only, so it cannot also hold numbers",
    );
    rejects(
        "set scores to list of 1, 2\nreplace item 1 of scores with \"one\"",
        "This list holds numbers only, so it cannot also hold text",
    );
    rejects(
        "set empty to list of",
        "Add at least one item after 'list of'",
    );
}

#[test]
fn list_indices_are_one_based_and_out_of_range_is_a_runtime_error() {
    let out_of_range = check("set fruits to list of \"apple\"\nshow item 2 of fruits").unwrap();
    let error = out_of_range
        .run(&mut &b""[..], &mut Vec::new())
        .unwrap_err();
    assert!(error.contains("Line 2: Item number 2 does not exist"));
    assert!(error.contains("Item numbers start at 1."));
    assert!(error.contains("Steps completed: 1."));

    let zero = check("set fruits to list of \"apple\"\nremove item 0 from fruits").unwrap();
    let error = zero.run(&mut &b""[..], &mut Vec::new()).unwrap_err();
    assert!(error.contains("Item numbers start at 1."));

    let invalid_replacement =
        check("set scores to list of 1\nreplace item 2 of scores with 1 / 0").unwrap();
    let error = invalid_replacement
        .run(&mut &b""[..], &mut Vec::new())
        .unwrap_err();
    assert!(error.contains("Item number 2 does not exist"));
    assert!(!error.contains("divide by zero"));

    rejects(
        "set fruits to list of \"apple\"\nif fruits is fruits\nend if",
        "Lists cannot be compared yet",
    );
}

#[test]
fn record_literals_field_access_and_updates_run_in_source() {
    let source = "set product to record\n\
    name: \"Notebook\"\n\
    quantity: 12\n\
    unit_price: 2.50\n\
end record\n\
set quantity of product to 15\n\
set inventory_value to (quantity of product) * (unit_price of product)\n\
show name of product\n\
show \"Stock value:\" with inventory_value\n\
show product";
    assert_eq!(
        run(source, ""),
        "Notebook\nStock value: 37.5\nname=\"Notebook\", quantity=15, unit_price=2.5\n"
    );
}

#[test]
fn record_keyword_stays_contextual_for_existing_variable_names() {
    assert_eq!(
        run(
            "set record to \"plain text\"\nset label to record\nshow label",
            ""
        ),
        "plain text\n"
    );
}

#[test]
fn record_fields_after_a_choice_must_match_on_both_paths() {
    let source = "set choice to 1\n\
if choice is 1\n\
    set student to record\n\
        name: \"Maya\"\n\
        score: 85\n\
    end record\n\
otherwise\n\
    set student to record\n\
        name: \"Asha\"\n\
    end record\n\
end if\n\
show name of student";
    assert_eq!(run(source, ""), "Maya\n");
    let missing_field = source.replace("show name", "show score");
    rejects(&missing_field, "does not have a field named 'score'");
}

#[test]
fn record_checking_rejects_invalid_fields_and_implicit_aliases() {
    rejects(
        "set student to record\nname: \"Maya\"\nname: \"Asha\"\nend record",
        "The field 'name' appears more than once",
    );
    rejects(
        "set student to record\nname: \"Maya\"\nend record\nset name of student to 85",
        "This field holds text, so it cannot be changed to numbers",
    );
    rejects(
        "set student to record\nname: \"Maya\"\nend record\nshow grade of student",
        "does not have a field named 'grade'",
    );
    rejects(
        "set student to record\nname: \"Maya\"\nend record\nset grade of student to 85",
        "does not have a field named 'grade'",
    );
    rejects(
        "set student to record\nname: \"Maya\"\nend record\nset other to student",
        "Record names cannot be copied yet",
    );
    rejects(
        "set outer to record\ninner: list of 1\nend record",
        "Record fields can hold text, numbers or yes/no values for now",
    );
    rejects("set empty to record\nend record", "Add at least one field");
}
