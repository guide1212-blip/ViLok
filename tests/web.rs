use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use vilok::engine;
use vilok::web::content::{self, EXAMPLES, LESSONS};
use vilok::web::highlight::{highlight_html, tokenize_line, tokenize_line_json};
use vilok::web::markdown::render_markdown;
use vilok::web::play::{self, PLAYGROUND_OUTPUT_LIMIT, PLAYGROUND_OUTPUT_LIMIT_MESSAGE};
use vilok::web::site;
use vilok::web::verify;

fn run(source: &str, input: &str) -> play::PlayResult {
    play::run(source, input, PLAYGROUND_OUTPUT_LIMIT)
}

fn temp_dir(name: &str) -> PathBuf {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "vilok-web-test-{name}-{}-{stamp}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn cleanup(dir: &Path) {
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn gallery_examples_pass_check_and_run_with_expected_output() {
    for example in EXAMPLES {
        assert!(
            engine::check(example.code).is_ok(),
            "example '{}' failed check",
            example.id
        );
        let result = run(example.code, example.default_input);
        assert!(
            result.ok,
            "example '{}' failed run: {}",
            example.id, result.message
        );
    }

    let greeting = run(
        EXAMPLES.iter().find(|e| e.id == "greeting").unwrap().code,
        "Sam",
    );
    let greeting_text = String::from_utf8(greeting.output).unwrap();
    assert!(greeting_text.contains("What is your name?\n"));
    assert!(greeting_text.contains("Welcome! Sam\n"));

    let shopping = run(
        EXAMPLES.iter().find(|e| e.id == "shopping").unwrap().code,
        "Sam\n2\n10\n15",
    );
    let shopping_text = String::from_utf8(shopping.output).unwrap();
    assert!(shopping_text.contains("Total in dollars: 25\n"));

    let discount = run(
        EXAMPLES.iter().find(|e| e.id == "discount").unwrap().code,
        "120\n2",
    );
    let discount_text = String::from_utf8(discount.output).unwrap();
    assert!(discount_text.contains("Subtotal: 240\n"));
    assert!(discount_text.contains("Discount: 10\n"));
    assert!(discount_text.contains("Total: 230\n"));
    let no_discount = run(
        EXAMPLES.iter().find(|e| e.id == "discount").unwrap().code,
        "120\n1",
    );
    assert!(
        String::from_utf8(no_discount.output)
            .unwrap()
            .contains("No discount.")
    );

    let lists = run(EXAMPLES.iter().find(|e| e.id == "lists").unwrap().code, "");
    assert!(lists.ok, "{}", lists.message);
    assert_eq!(
        String::from_utf8(lists.output).unwrap(),
        "Items: 3\nFirst: milk\nmilk, wholegrain bread, apples\n"
    );
}

#[test]
fn lessons_verify_with_intentional_error_in_lesson_nine() {
    assert_eq!(LESSONS.len(), 10);
    for lesson in LESSONS {
        let checked = engine::check(lesson.code);
        if lesson.id == 9 {
            let message = checked.err().expect("lesson 9 should start with an error");
            assert!(message.contains("end if"), "{message}");
        } else {
            if let Err(message) = checked {
                panic!("lesson {} failed check: {message}", lesson.id);
            }
            let result = run(lesson.code, lesson.default_input);
            assert!(
                result.ok,
                "lesson {} failed run: {}",
                lesson.id, result.message
            );
        }
    }
}

#[test]
fn playground_behaviour_cases_match_browser_contract() {
    // Invalid numeric input retries.
    let quiz = EXAMPLES.iter().find(|e| e.id == "quiz").unwrap();
    let retry = run(quiz.code, "abc\n15\n");
    assert!(retry.ok, "{}", retry.message);
    let retry_text = String::from_utf8(retry.output).unwrap();
    assert!(retry_text.contains("Enter a number, like 5, -3 or 2.50."));
    assert!(retry_text.contains("Correct!"));

    // Unicode output and HTML-like text remain literal bytes.
    let uni = run("show \"Hello — বাংলা <script>alert(1)</script>\"", "");
    assert!(uni.ok);
    assert_eq!(
        String::from_utf8(uni.output).unwrap().trim(),
        "Hello — বাংলা <script>alert(1)</script>"
    );

    // Smart quotes diagnostic.
    let smart = run("show “hi”", "");
    assert!(!smart.ok);
    assert!(smart.message.contains("straight double quotes"));

    // Empty program.
    let empty_check = run("", "");
    assert!(empty_check.ok);
    assert!(empty_check.output.is_empty());

    // Undefined variable.
    let undefined = run("show missingvar", "");
    assert!(!undefined.ok);
    assert!(undefined.message.contains("missingvar"));

    // Nested conditions and zero repeats.
    let nested = run(
        "set a to 1\nset b to 2\nif a is 1\n    if b is 2\n        show \"nested ok\"\n    end if\nend if\nrepeat 0 times\n    show \"never\"\nend repeat",
        "",
    );
    assert!(nested.ok);
    assert_eq!(
        String::from_utf8(nested.output).unwrap().trim(),
        "nested ok"
    );

    // Unexpected end of input.
    let eof = run("ask for text as name", "");
    assert!(!eof.ok);
    assert!(eof.message.contains("Input ended"));

    // Overflow does not corrupt later runs.
    let overflow = run("set big to 9223372036854775807\nset boom to big + 1", "");
    assert!(!overflow.ok);
    assert!(overflow.message.contains("too large"));
    let recovered = run("show \"recovered\"", "");
    assert!(recovered.ok);
    assert_eq!(
        String::from_utf8(recovered.output).unwrap().trim(),
        "recovered"
    );

    // 256 KiB output cap and recovery.
    let big = run(
        "repeat 30000 times\n    show \"0123456789\"\nend repeat",
        "",
    );
    assert!(!big.ok);
    assert!(big.message.contains("256 KB"), "{}", big.message);
    assert_eq!(big.message, PLAYGROUND_OUTPUT_LIMIT_MESSAGE);
    let after_big = run("show \"clean\"", "");
    assert!(after_big.ok);
    assert_eq!(String::from_utf8(after_big.output).unwrap().trim(), "clean");

    // CRLF line endings.
    let crlf = run("set x to 10\r\nset x to x + 5\r\nshow x\r\n", "");
    assert!(crlf.ok);
    assert_eq!(String::from_utf8(crlf.output).unwrap().trim(), "15");
}

#[test]
fn playground_joined_text_budget_stops_doubling() {
    let source = "set total to \"abcdefgh\"\nrepeat 17 times\nset total to total with total\nend repeat\nshow total";
    let result = run(source, "");
    assert!(!result.ok);
    assert!(result.output.is_empty());
    assert!(
        result.message.contains("joined text is too large"),
        "{}",
        result.message
    );
}

#[test]
fn highlighter_is_declarative_and_string_safe() {
    let tokens = tokenize_line("show \"if repeat end if otherwise\"");
    assert_eq!(tokens[0].kind, "cmd");
    assert_eq!(tokens[1].kind, "plain");
    assert_eq!(tokens[2].kind, "string");
    assert_eq!(tokens[2].text, "\"if repeat end if otherwise\"");

    let note = tokenize_line("    note buy milk");
    assert_eq!(note[0].kind, "plain");
    assert_eq!(note[1].kind, "comment");
    assert_eq!(note[1].text, "note buy milk");

    let if_line = tokenize_line("if subtotal is at least 100 and quantity is more than 1");
    assert_eq!(if_line[0].kind, "block");
    assert!(if_line.iter().any(|t| t.kind == "op" && t.text == "and"));
    assert!(if_line.iter().any(|t| t.kind == "op" && t.text == "at"));
    assert!(if_line.iter().any(|t| t.kind == "op" && t.text == "least"));
    assert!(if_line.iter().any(|t| t.kind == "num" && t.text == "100"));

    let closing = tokenize_line("end repeat");
    assert_eq!(closing.len(), 1);
    assert_eq!(closing[0].kind, "block");
    assert_eq!(closing[0].text, "end repeat");

    let record = tokenize_line("set product to record");
    assert!(
        record
            .iter()
            .any(|token| token.kind == "kw" && token.text == "record")
    );
    let record_close = tokenize_line("end record");
    assert_eq!(record_close.len(), 1);
    assert_eq!(record_close[0].kind, "block");

    let negative = tokenize_line("set total to a * -2");
    assert!(negative.iter().any(|t| t.kind == "op" && t.text == "*"));
    assert!(negative.iter().any(|t| t.kind == "num" && t.text == "-2"));

    let list = tokenize_line("set scores to list of 80, 91.5\n");
    assert!(list.iter().any(|t| t.kind == "kw" && t.text == "list"));
    assert!(list.iter().any(|t| t.kind == "kw" && t.text == "of"));
    assert!(list.iter().any(|t| t.kind == "num" && t.text == "91.5"));
    let update = tokenize_line("replace item 1 of scores with 95");
    assert!(
        update
            .iter()
            .any(|t| t.kind == "cmd" && t.text == "replace")
    );

    let html = highlight_html("note <tag> \"x\"\nshow \"<b>\"");
    assert!(html.contains("<span class=\"tok-comment\">note &lt;tag&gt; &quot;x&quot;</span>"));
    assert!(html.contains("<span class=\"tok-cmd\">show</span>"));
    assert!(html.contains("<span class=\"tok-str\">&quot;&lt;b&gt;&quot;</span>"));
    assert!(!html.contains("<tag>"));
    assert!(!html.contains("<b>"));
    assert!(!html.contains("<span class=\"tok-blk\">note</span>"));

    let json = tokenize_line_json("show \"x\"");
    assert_eq!(
        json,
        "[[\"cmd\",\"show\"],[\"plain\",\" \"],[\"string\",\"\\\"x\\\"\"]]"
    );
}

#[test]
fn indent_helper_handles_zero_point_three_blocks() {
    assert!(content::should_indent_after(
        "if a is at least 13 and a is at most 19"
    ));
    assert!(content::should_indent_after("    if x is 1"));
    assert!(content::should_indent_after("otherwise"));
    assert!(content::should_indent_after("  otherwise  "));
    assert!(content::should_indent_after("repeat 5 times"));
    assert!(content::should_indent_after("repeat count times"));
    assert!(!content::should_indent_after("repeat times"));
    assert!(!content::should_indent_after("repeat 5"));
    assert!(!content::should_indent_after("if"));
    assert!(!content::should_indent_after("end if"));
    assert!(!content::should_indent_after("show \"if a is b\""));
    assert!(!content::should_indent_after("note if this is only a note"));
}

#[test]
fn playground_json_contains_all_examples_lessons_and_prompt() {
    let raw = content::playground_json();
    assert!(raw.starts_with("{\"examples\":["));
    assert!(raw.ends_with("]}"));
    assert!(raw.contains("\"aiPrompt\":"));
    assert!(raw.contains("\"aiTips\":["));
    for example in EXAMPLES {
        assert!(raw.contains(&format!("\"id\":\"{}\"", example.id)));
        assert!(raw.contains(&format!(
            "\"defaultInput\":{}",
            json_like(example.default_input)
        )));
    }
    for lesson in LESSONS {
        assert!(raw.contains(&format!("\"id\":{}", lesson.id)));
        assert!(raw.contains(&format!("\"title\":{}", json_like(lesson.title))));
    }
    assert!(raw.contains("\\n"));
}

fn json_like(value: &str) -> String {
    let mut out = String::from("\"");
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            other => out.push(other),
        }
    }
    out.push('"');
    out
}

#[test]
fn engine_errors_still_pass_through_plain_runner() {
    assert!(engine::check("show \"ok\"").is_ok());
    let result = run("show missingvar", "");
    assert!(!result.ok);
    assert!(result.message.contains("No steps ran"));
    let runtime = run(
        "repeat 0 times\n    show \"never\"\nend repeat\nask for a number as x",
        "",
    );
    assert!(!runtime.ok);
    assert!(runtime.message.contains("Input ended"));
}

#[test]
fn markdown_renderer_escapes_html_and_builds_docs() {
    let rendered = render_markdown(
        "# Title\n\n## Getting started\n\nUse `<b>code</b>` and **bold** and *italic*.\n\n- one\n- [Guide](./guide.md)\n\n1. first\n2. second\n\n> quote\n\n---\n\n| A | B |\n| --- | --- |\n| 1 | 2 |\n\n```vilok\nshow \"<hello>\"\n```\n\n<script>alert(1)</script>\n",
    );
    assert!(rendered.html.contains("<h1 id=\"title\">Title"));
    assert!(
        rendered
            .html
            .contains("<h2 id=\"getting-started\">Getting started")
    );
    assert!(rendered.html.contains("&lt;b&gt;code&lt;/b&gt;"));
    assert!(rendered.html.contains("<strong>bold</strong>"));
    assert!(rendered.html.contains("<em>italic</em>"));
    assert!(rendered.html.contains("<a href=\"/docs/guide/\">Guide</a>"));
    assert!(rendered.html.contains("<ul>"));
    assert!(rendered.html.contains("<ol>"));
    assert!(rendered.html.contains("<blockquote>quote</blockquote>"));
    assert!(rendered.html.contains("<hr>"));
    assert!(rendered.html.contains("<table>"));
    assert!(rendered.html.contains("data-lang=\"vilok\""));
    assert!(rendered.html.contains("show &quot;&lt;hello&gt;&quot;"));
    assert!(
        rendered
            .html
            .contains("&lt;script&gt;alert(1)&lt;/script&gt;")
    );
    assert!(!rendered.html.contains("<script>alert(1)</script>"));
    assert_eq!(rendered.toc.len(), 1);
    assert_eq!(rendered.toc[0].id, "getting-started");
    assert_eq!(rendered.toc[0].level, 2);
}

#[test]
fn markdown_links_rewrite_and_external_links_get_safe_attributes() {
    let rendered = render_markdown(
        "[guide](guide.md) [contrib](../CONTRIBUTING.md) [site](https://example.com/a?b=1&c=2) [quiz](../examples/quiz.vilok) [other](notes.md)",
    );
    assert!(rendered.html.contains("<a href=\"/docs/guide/\">guide</a>"));
    assert!(
        rendered
            .html
            .contains("<a href=\"/contribute/\">contrib</a>")
    );
    assert!(rendered.html.contains(
        "<a href=\"https://example.com/a?b=1&amp;c=2\" target=\"_blank\" rel=\"noopener noreferrer\">site</a>"
    ));
    assert!(
        rendered
            .html
            .contains("<a href=\"/examples/#quiz\">quiz</a>")
    );
    assert!(
        rendered
            .html
            .contains("https://github.com/sazid63/ViLok/blob/main/docs/notes.md")
    );
}

#[test]
fn site_and_playground_build_and_verify_in_fresh_directories() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let work = temp_dir("site");
    let dist = work.join("dist");
    let wasm = work.join("ui-bundle");
    fs::create_dir_all(&wasm).unwrap();
    fs::write(wasm.join("vilok_ui_bg.wasm"), b"\0asm-test").unwrap();
    for file in ["vilok_ui.js", "ui-page.js", "ui-worker.js"] {
        fs::write(
            wasm.join(file),
            "// fixture; actual bindings are tested by browser build",
        )
        .unwrap();
    }

    let playground_dist = work.join("playground-dist");
    let stats = site::build_playground(&root, &playground_dist, &wasm).unwrap();
    assert!(stats.wasm_bytes > 0);
    assert_eq!(
        verify::verify_playground_dist(&playground_dist).unwrap(),
        stats.wasm_bytes
    );

    let built = site::build_site(&root, &dist, Some(&wasm)).unwrap();
    assert!(built.has_wasm);
    assert_eq!(built.routes, 20);
    assert!(built.total_bytes > 0);
    let checked = verify::verify_site(&dist).unwrap();
    assert_eq!(checked.required_artifacts, 28);
    assert_eq!(checked.search_entries, 30);
    assert_eq!(checked.query_links, 23);
    assert!(checked.checked_links > 600);

    let home = fs::read_to_string(dist.join("index.html")).unwrap();
    assert!(home.contains("note Ask and greet"));
    assert!(home.contains("tok-comment"));
    assert!(home.contains("&quot;Welcome!&quot;"));
    assert!(home.contains("approved 0.3 language rules"));
    assert!(!home.contains("content.js"));
    assert!(!home.contains("highlighter.js"));

    let docs_state = fs::read_to_string(dist.join("docs/state/index.html")).unwrap();
    assert!(docs_state.contains("approved 0.3 language rules"));
    assert!(!docs_state.contains("node website/build.mjs"));

    let examples = fs::read_to_string(dist.join("examples/index.html")).unwrap();
    assert!(examples.contains("id=\"discount\""));
    assert!(examples.contains("/playground/?example=discount"));
    assert!(examples.contains("data-download-code data-filename=\"discount.vilok\""));

    let playground_page = fs::read_to_string(dist.join("playground/index.html")).unwrap();
    assert!(playground_page.contains("/playground-app/index.html"));

    let dist_no_wasm = work.join("dist-no-wasm");
    let built_without_wasm = site::build_site(&root, &dist_no_wasm, None).unwrap();
    assert!(!built_without_wasm.has_wasm);
    assert!(
        !dist_no_wasm
            .join("playground-app/src/vilok_ui_bg.wasm")
            .exists()
    );
    let page_without_wasm = fs::read_to_string(dist_no_wasm.join("playground/index.html")).unwrap();
    assert!(page_without_wasm.contains("cargo run --bin vilok-web -- website-build"));
    assert!(!page_without_wasm.contains("node website/build.mjs"));

    cleanup(&work);
}

#[test]
fn site_verifier_rejects_broken_links_trackers_and_non_playground_wasm() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let work = temp_dir("verify");
    let wasm = work.join("ui-bundle");
    fs::create_dir_all(&wasm).unwrap();
    fs::write(wasm.join("vilok_ui_bg.wasm"), b"\0asm-test").unwrap();
    for file in ["vilok_ui.js", "ui-page.js", "ui-worker.js"] {
        fs::write(
            wasm.join(file),
            "// fixture; actual bindings are tested by browser build",
        )
        .unwrap();
    }

    let dist = work.join("dist-a");
    site::build_site(&root, &dist, Some(&wasm)).unwrap();
    let faq_path = dist.join("faq/index.html");
    let mut faq = fs::read_to_string(&faq_path).unwrap();
    faq = faq.replace("</main>", "<a href=\"/missing-page/\">bad</a></main>");
    fs::write(&faq_path, faq).unwrap();
    let error = verify::verify_site(&dist).unwrap_err();
    assert!(error.contains("Broken internal link"), "{error}");

    let dist_b = work.join("dist-b");
    site::build_site(&root, &dist_b, Some(&wasm)).unwrap();
    let faq_path = dist_b.join("faq/index.html");
    let faq = fs::read_to_string(&faq_path).unwrap();
    fs::write(
        &faq_path,
        faq.replace("</main>", "<!-- google-analytics --></main>"),
    )
    .unwrap();
    let error = verify::verify_site(&dist_b).unwrap_err();
    assert!(error.contains("Tracker pattern"), "{error}");

    let dist_c = work.join("dist-c");
    site::build_site(&root, &dist_c, Some(&wasm)).unwrap();
    let faq_path = dist_c.join("faq/index.html");
    let faq = fs::read_to_string(&faq_path).unwrap();
    fs::write(
        &faq_path,
        faq.replace("</main>", "<script src=\"/vilok.wasm\"></script></main>"),
    )
    .unwrap();
    let error = verify::verify_site(&dist_c).unwrap_err();
    assert!(error.contains("Unexpected WASM reference"), "{error}");

    cleanup(&work);
}

#[test]
fn playground_host_budgets_reject_oversized_batches_and_recover() {
    use vilok::budget::Budgets;

    let budgets = Budgets::default();
    assert_eq!(budgets.source_bytes, 1_048_576);
    assert_eq!(budgets.answer_bytes, 65_536);
    assert_eq!(budgets.total_input_bytes, 1_048_576);
    let source = "show \"ok\"";
    let too_large = " ".repeat(budgets.source_bytes + 1);
    let result = run(&too_large, "");
    assert!(!result.ok);
    assert!(result.output.is_empty());
    assert!(result.message.contains("larger than 1 MiB"));
    assert!(result.message.contains("No steps ran"));

    let batch = "a".repeat(budgets.total_input_bytes + 1);
    let result = run(source, &batch);
    assert!(!result.ok);
    assert!(result.output.is_empty());
    assert!(
        result
            .message
            .contains("Answers are larger than 1 MiB in total")
    );

    let too_long = format!("{}\n", "a".repeat(budgets.answer_bytes + 1));
    let result = run("ask for text as name\nshow \"after\"", &too_long);
    assert!(!result.ok);
    assert_eq!(result.output, b"name: ");
    assert!(result.message.contains("This answer is longer than 64 KiB"));

    let exact = format!("{}\r\n", "\u{e9}".repeat(budgets.answer_bytes / 2));
    let result = run("ask for text as name\nshow \"ok\"", &exact);
    assert!(result.ok, "{}", result.message);
    assert!(String::from_utf8(result.output).unwrap().ends_with("ok\n"));

    let result = run(source, "");
    assert!(result.ok);
    assert_eq!(result.output, b"ok\n");
}
