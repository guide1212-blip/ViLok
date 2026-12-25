# Security and performance testing notes

These notes record what was measured and tested on the merged host budget layer and its joined-text update (branch `work/joined-text-budget`, based on current main). Measurements from the original 0.2 branch are marked as historical. They are from one real Windows machine, not invented, not copied from another runtime, and not a comparison with Python or Rust.

## What the tests cover

| Area | Where |
| --- | --- |
| Source budget, growing reader, detection byte, BOM/CRLF, invalid UTF-8, split multibyte, one-byte reader, host override | `src/budget/tests.rs`, `tests/budgets.rs`, `tests/security_cli.rs` |
| One-byte answer reading, LF/CRLF/EOF, byte counting, split CRLF, retry and blank totals, exact 16-answer total, reset per run, output cap, joined-text growth and override | `src/budget/tests.rs`, `tests/budgets.rs` |
| Failed check executes no part of the program; oversized source and answer leave no output or later steps | `tests/budgets.rs`, `tests/security_cli.rs`, existing `tests/diagnostics.rs` |
| Host budget boundaries, joined-text cap and recovery in the browser runner | `tests/web.rs`, `src/web/play.rs`, `web-ui/src/ingress.rs` and the WASM entry points in `src/wasm.rs` |
| Default deny, typed operations, create versus overwrite, both ends of moves, per-action approval and same-scope batches, approval expiry, unattended refusal, script input cannot approve, path traversal, sibling prefix, case and Unicode, Windows device/UNC/ADS names, symlinks, junctions, links loops, directory swap and file change races, refusal keeps files | `src/permission/tests.rs` |
| Malformed source, unmatched quotes, mixed signs, deep blocks and brackets, overflow, negative repeat, output growth and retry exits | existing `src/engine/tests.rs`, `tests/diagnostics.rs`, plus budget tests above |

## Isolated read-only capability proof

The proof is separate from the public interpreter and does not change its language, host budgets or dependencies. The root `cargo test --locked` run passed **166 tests** with **1 ignored manual benchmark** (109 library, 13 budgets, 6 CLI, 12 diagnostics, 9 examples, 4 security CLI and 13 web). The isolated proof package passed **14 tests**: 5 protocol-model, 1 cap-std capability-directory, and 8 Linux-native tests.

Native file-system evidence is from Linux x86_64, kernel `6.12.121-adc.1`, Rust `1.100.1`. Only disposable temporary roots and synthetic sentinel files were accessed. The native tests include positive in-root reads, sibling-prefix rejection, path-form rejection, symlink and hard-link refusal, and barrier-coordinated root/descendant replacement. No native Windows/macOS or real mount fixture ran; those are **unverified**, not passed. The proof's read limit is local to the prototype and does not change ViLok's host budget defaults.

The pinned cap-std 4.0.3 comparison built release examples at 508,280 bytes versus 476,600 bytes for the minimal Linux openat2 example (+31,680 bytes, 6.6%). The lock includes 21 external crates across targets (14 active on Linux x86_64); the minimal proof's normal dependency graph has zero external crates. The candidate follows in-root symlinks and is not a drop-in match for ViLok's stricter policy. No Rust advisory scanner or GitHub advisory-database tool was available, so dependency advisories remain **unverified**.

Additional requested checks passed: release build, WASM check and release build, and the frozen CLI acceptance suite (**72/72**: names/notes 21, integer maths 22, text joining 8, comparisons 21). The full design, limitations and read-first go/no-go criteria are in [read-only capability proof](design/read-only-capability-proof.md).

The permission tests use only an in-memory `SimFs`. They do not touch real files, secrets, the network, the shell or production data.

## Original 0.2 branch measurements (Windows, 2026-12-26)

Machine: Windows 10 build 26300, AMD64, 12 logical CPUs, Rust 1.99.1, Node 24.19.0, 0 third-party Cargo dependencies (`cargo tree --locked` shows only `vilok`).

| Check | Command | Result |
| --- | --- | --- |
| Format | `cargo fmt --check` | Pass |
| Lint | `cargo clippy --locked --all-targets -- -D warnings` | Pass |
| Rust tests | `cargo test --locked` | Pass: 117 tests (75 library, 12 `budgets`, 6 `cli`, 12 `diagnostics`, 8 `examples`, 4 `security_cli`) |
| Release build | `cargo build --locked --release` | Pass |
| WASM build | `cargo rustc --lib --crate-type cdylib --target wasm32-unknown-unknown --release --locked` | Pass |
| Playground build and tests | `node playground/build.mjs`, `node playground/tests/playground.test.mjs` | Pass; 21 test groups, all examples and lessons |
| Website build and tests | `node website/build.mjs`, `node website/tests/website.test.mjs` | Pass; 23 artifacts, 659 links, 27 search entries, 20 deep links |
| CLI examples | Release binary with `examples/price.vilok`, `examples/shopping.vilok` check, and `examples/quiz.vilok` with answer `10` | Pass: `25`, check passed, quiz hint printed |

After integrating the 0.3 grammar and Rust web builder, the original benchmark rows above are historical, not measurements of this merged version. The joined-text update on `work/joined-text-budget` passed 147 Rust tests (90 library, 13 budgets, 6 CLI, 12 diagnostics, 9 examples, 4 security CLI, 13 web), format and Clippy (native and WASM). Rust web build and test commands passed, as described in the PR checks. No interactive browser run was performed.

The production interpreter still has no OS file backend. The separate Linux proof is limited to its disposable test roots; Windows and macOS native behavior is unverified. The permission model has platform-specific simulated tests for all three systems.

## Performance measurements

Method: release binary `target/release/vilok.exe`, subprocess wall time in Python 3.11.9, `perf_counter` around the whole process (includes startup). Peak working set was sampled about every 0.2–0.5 ms with `psutil` `peak_wset`; peaks for very short processes may be slightly low. Temporary programs were created in the system temp folder and deleted.

| Workload | Result |
| --- | --- |
| Cold start: `check examples/price.vilok`, 30 runs | Median 21.38 ms, min 16.09 ms, max 3747.93 ms (one large system pause) |
| Loop through interpreter: 250,000 rounds of `set total to total + 1`, 7 runs | Median 39.13 ms, min 29.99 ms, max 55.46 ms; about 6.39 million loop rounds per second, about 12.78 million counted steps per second; output `250000` |
| Check exact 1 MiB source (valid program padded with spaces), 9 runs | Median 29.80 ms |
| Check 1 MiB + 1 byte source, 9 runs | Median 26.79 ms, rejected with “larger than 1 MiB. Shorten it and try again. No steps ran.” |
| Peak memory: `run examples/price.vilok` | 5.11 MiB |
| Peak memory: 250,000-round loop run | 5.11 MiB |
| Peak memory: exact 1 MiB source check | 9.60 MiB |
| Peak memory: 1 MiB + 1 byte source check | 9.60 MiB |
| Peak memory: 2,000,000-byte single answer fed to `ask for text` | 5.14 MiB, same as a small answer (5.14 MiB); the reader stops at the 64 KiB answer limit, exit code 1 |
| Peak memory: 1 MiB source of about 90,000 short `show` lines, checked and run | 25.45 MiB, about 385 ms; parser stores all steps, so parser memory grows faster than input size |
| Release binary size | 245,760 bytes (240 KiB) |
| WASM binary size | 123,570 bytes; playground `dist/` total 187,999 bytes |
| Dependencies | 0 third-party crates |

## Reading the results

- The typical small script uses about 5 MiB peak working set and starts in about 20 ms on this machine.
- The measured test profile (1 MiB source, 64 KiB one answer, 1 MiB all answers, 8 MiB output) leaves room for typical beginner programs and pasted answers. It looks reasonable as a starting host default for discussion, but parser memory still needs its own review and the defaults stay host-configurable.
- Bounded answer reading keeps a 2 MB answer at the same peak memory as a small answer. That is the main memory guarantee added by this branch.
- A 1 MiB source still costs about 25 MiB while checked when it contains many separate steps. Source size alone does not bound parser memory; this is why parser and value limits remain separate future work.
- Output amplification is real: a stream of long invalid number replies produced more than 8 MiB of retry messages before the 1 MiB input total was reached. The 8 MiB output budget stopped it. That budget is host-controlled and measured as a test profile, not a language rule.
- Process timing includes OS startup and filesystem cache effects. One cold-start outlier (about 3.7 s) was kept in the range instead of hidden.
- No speed comparison with Python, Rust, or another interpreter was made.

## Limitations and next steps

- Only Windows was tested locally. macOS and Linux real OS behavior is unverified.
- The permission module is a simulation. Real path checks need operating-system anchored handles (for example directory-relative opens), junction and mount checks, and independent tests on all three platforms before file commands are enabled.
- There is no wall-clock run timer, list or total-memory budget, module recursion limit or call-depth limit yet. Single joined text values now have a host budget. These are recorded in the [threat model](design/threat-model.md).
- The browser worker bounds input before encoding and Rust borrows answer bytes directly instead of copying them twice. Browser interactive tests were not run; only Node tests against the real WASM module and the built static files were run.
