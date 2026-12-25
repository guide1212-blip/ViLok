# Oversized programs and answers

Design for [issue #5](https://github.com/sazid63/ViLok/issues/5). Sajid chose to keep input sizes out of the language rules. The [runner policy](../decisions.md#input-size-policy) below is design work only.

## Where memory goes today

- [The terminal](../../src/main.rs) uses `fs::read_to_string` before checking. A file can grow between checking its metadata and reading its contents. The [checker](../../src/engine/parser.rs) also holds words, steps and copies of name tables for nested choices.
- [The runner](../../src/engine.rs) calls `read_line` into a new string for each attempt. One long line can allocate memory before validation. Accepted text can live on in shared strings. Repeated bad numbers cause more reads without advancing the step counter.
- [The Rust browser ingress](../../web-ui/src/ingress.rs) now measures host string UTF-8 bytes before allocating a Rust string, with shared host-budget defaults and a separate worker-side check. [The legacy raw WASM entry point](../../src/wasm.rs) also checks input lengths. The browser retains its 256 KiB output cap. Neither the 32-level nesting guard nor the step limit alone bounds input memory.

## Configurable runner budgets

The host chooses budgets for the environment. A trusted operator can provide a larger budget for a large project without changing the program. A script cannot raise its own budget. Keep existing step, nesting and browser output protections. If no safe allocation is possible, fail clearly instead of accepting partial data.

The following is a **proposed test profile**, not a universal limit or an approved default. Measure typical workloads on the terminal and in the playground before choosing defaults.

| Applies to | Inclusive limit | What counts |
| --- | ---: | --- |
| Source in both check and run | 1,048,576 bytes | Complete UTF-8 file including any byte order mark and line endings |
| One answer | 65,536 bytes | UTF-8 content before trimming spaces, excluding one LF or CRLF terminator |
| All answers in one run | 1,048,576 bytes | Raw bytes including line endings, blank answers and rejected attempts |

These leave room for long beginner programs and pasted text. Counting retries and line endings keeps empty or invalid answers from bypassing the total. These are input budgets. A separate review should measure parser memory and output growth before setting other limits.

## Handling input

1. Read source through a bounded reader with one extra byte to detect excess. Reject excess before decoding or parsing. Check length again at the shared checker entry. Never run a prefix.
2. For each answer read in bounded chunks up to the remaining total plus one byte, also allowing at most the per-answer limit plus CRLF and one detection byte. Stop at the first LF or EOF. Keep a split CRLF together. Count bytes before conversion or numeric parsing. Preserve a final valid answer without a newline. Empty input at EOF keeps its existing error.
3. Stop on excess. Do not drain an unlimited stream, retry a partial line or feed its tail to the next prompt. Keep earlier output, leave the target unchanged and skip later steps. Normal invalid numbers still prompt again within budget.
4. Validate complete UTF-8 sequences. A detection byte may split a character. Report excess before any decoding error in that case. Never silently replace or truncate characters. Do not echo answers in errors.
5. In the playground bound UTF-8 encoding before allocating the WebAssembly buffers, then check lengths again before Rust copies. Reject a preloaded answer batch over the total before running. Enforce each answer limit as it is consumed. Check mode ignores answers. Reset counters for each new run.

## Messages and acceptance checks

Use the active budget in the message. These examples use the test profile. A trusted operator can also choose a larger profile.

- Oversized source should say “This program is larger than 1 MiB. Shorten it and try again. No steps ran.”
- An oversized answer should say “Line 4: This answer is longer than 64 KiB. Run again with a shorter answer.” Include the normal progress report.
- An exhausted total should say “Line 6: Answers used more than 1 MiB in this run. Use fewer or shorter answers.” Report the line only if execution started.

Test one byte below, exactly at and one byte above each limit. Include a growing file, a source ending in a split multibyte character, invalid UTF-8 within budget, 32,768 copies of é followed by CRLF, one more ASCII byte, an answer without a newline, and a reader that returns one byte at a time. Sixteen answers of 65,535 ASCII bytes plus LF each exactly fill the total. Verify a further blank line fails, retries count, the next run starts fresh, and no invalid script prompts. Repeat equivalent cases in the browser.
