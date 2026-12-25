# Exact decimals: options, measurements and open choices

**Status: proposal plus an experimental internal module.** Sajid approved the decimal arithmetic rules for a release after 0.3 in [decisions.md](../decisions.md#decimal-arithmetic). The storage range, maximum scale, display of trailing zeros, rounding-expression placement and dependency choice are still open. The new module in [`src/decimal.rs`](../../src/decimal.rs) and its tests do **not** change the parser, checker, runner, WebAssembly exports, terminal commands or active language syntax. The branch began from `b421f2d067c41e7827656237b82b6ff71c5be111` and is rebased onto `0d7de21`, current `origin/main` at review time, so the host-budget and permission modules merged there remain intact. Nothing in this document is decided unless it is recorded in [decisions.md](../decisions.md).

## Approved rules this module implements

- One number kind with exact base-ten literals and exact `+`, `-` and `*` within its supported range.
- `/` for division. Quotients round to at most ten decimal places by default; ties round away from zero.
- `round x to 2 places` for explicit rounding; ties round away from zero.
- Division by zero stops before changing the target or running later steps. No binary floating point. `1`, `1.0` and `1.00` are equal. Exact values beyond ten places are preserved by literals and by operations other than division.

## What the experimental module provides

The module is behind the library's internal Rust API (`pub mod decimal`); no ViLok program can reach it yet. It uses a checked native Rust representation with no dependency, no `unsafe`, no binary floating point, no recursion and no attacker-controlled allocation.

| Detail | Provisional implementation |
| --- | --- |
| Value | `coefficient: i128` and `scale: u8`; value is `coefficient / 10^scale` |
| Canonical form | Zero is `0`; trailing fractional zeros are removed; `1`, `1.0` and `1.00` are one value; negative zero is impossible |
| Value size | 32 bytes, fixed size on the stack |
| Literals | `-?digits(.digits)?`; no `+`, spaces, `.5`, `5.` or exponent notation; non-ASCII digits are rejected with a plain format message |
| Range | Provisional `[-9223372036854775808, 9223372036854775808)`, keeping the existing whole-number edges: largest positive `9223372036854775807.999999999999999999`, smallest `-9223372036854775808` |
| Maximum scale | Provisional 18 decimal places |
| Division | Exact remainder decides one half-away-from-zero rounding at the final result to at most 10 places; no double rounding |
| Arithmetic intermediates | 128-bit fast path for common values, exact 256-bit fallback when a coefficient product or scaled dividend needs more; a representable product is not rejected merely because a narrower intermediate overflows |
| Formatting | Shortest canonical base-ten form (`2.50` shows `2.5`, `7 / 2` shows `3.5`) |
| Errors | Plain-English static messages for empty input, format, exponent notation, too many places, out-of-range literals/results, zero divisor and invalid rounding places; wording is provisional until Sajid approves integration wording |
| Input bounds | Parsing scans the supplied slice once, rejects a too-large integer as soon as it passes the bound, rejects more than 18 significant fractional digits without allocating, and accepts arbitrarily long leading or trailing zeros in linear time |

The module has 15 passing tests, including 24 fixed operation vectors generated with Python's `decimal` module (fixed seed `20261226`, 80-digit precision, `ROUND_HALF_UP` for division ties) as an independent oracle. It also has a deterministic 500-case property test that checks commutativity, subtraction reversal, exact distributivity and associativity on generated values, comparison sign against subtraction, rounding error at most half a unit and ties away from zero by sign symmetry, division error at most half of `10^-10` times the divisor's magnitude, round-trip parsing, and no negative zero. Oversized inputs up to 100,000 digits are rejected without panicking, or normalized when they are only zeros.

### Required cases covered by internal tests

| Case | Internal evidence today | Active CLI evidence today |
| --- | --- | --- |
| `0.1 + 0.2` is exactly `0.3` | yes | not exposed yet |
| `7 / 2` is `3.5`, `2 / 3` repeating, `-2 / 3` negative | yes | not exposed yet |
| `1.005` and `-1.005` to 2 places | yes | not exposed yet |
| Zero divisor, including a value that becomes zero | yes | not exposed yet |
| Division by negative values, exact and repeating quotients | yes | not exposed yet |
| Scale extremes, oversized literal, overflow/underflow | yes | existing whole-number overflow CLI tests still pass |
| Negative zero and trailing-zero comparisons | yes | `1` vs `1.0` not exposed yet |
| Nested brackets, mixed operators, repeated arithmetic | property tests for repeated arithmetic; existing integer CLI cases for brackets and mixed operators | decimal CLI cases not exposed yet |
| Wrong number input, retry, end of input | existing whole-number behavior unchanged | decimal input not exposed yet |
| Failed assignment leaves target unchanged and keeps prior output | module leaves inputs unchanged; existing engine CLI tests pass | decimal CLI case not exposed yet |
| Checker errors before steps | existing behavior unchanged | decimal literal case not exposed yet |
| Unicode around invalid numeric input | non-ASCII digits rejected as format errors | not exposed yet |
| Existing integer programs | module is unused by the engine | **72/72** existing acceptance checks pass |

New black-box CLI decimal examples cannot be added honestly until the grammar choices below are approved; adding them now would expose unapproved syntax.

## Options compared

### A. Native checked integer coefficient plus decimal scale (recommended)

The module described above. It owns exact semantics directly: a single half-away rounding step from the exact remainder at 10 places, canonical equality and display, explicit checked range, no negative zero, and bounded fixed-size values. It adds no dependency, license obligation, build script, network fetch, FFI or `unsafe` code to ViLok. Its portable Rust works on Windows, macOS, Linux and `wasm32-unknown-unknown`.

The trade-off is that ViLok owns the arithmetic code and its audit. The 256-bit fallback for unusually wide intermediates and exact division is hand-written and must stay covered by independent vectors, boundary tests and future fuzzing. The common path was optimized after the first measurement, reducing a representative arithmetic chain from about 1.8–2.5 microseconds to about 0.39–0.42 microseconds per iteration.

### B. Established fixed-precision crate: `rust_decimal` 1.43.0

`rust_decimal` is a well-known pure-Rust financial decimal crate (MIT). With `default-features = false` and only `std`, adding it to a probe project pulled three packages: `rust_decimal` 1.43.0, `arrayvec` 0.7.9 and `num-traits` 0.2.19. Default features also add `serde`, which ViLok does not need here. The crate's own source and build script contain no `unsafe`, but the transitive `arrayvec` source has 61 lines containing the word `unsafe` and `num-traits` has 1; this is a code-surface observation, not a vulnerability count.

Its built-in range and scale differ from ViLok's approvals: a 96-bit mantissa gives about 28 significant digits and scale up to 28, and `Display` keeps the stored scale (`1.50` prints as `1.50`). ViLok would still need a wrapper to restrict literals, enforce ViLok's range and canonical equality/display, reject non-ASCII inputs, map errors, and prove that rounding its division result to 10 places has no double-rounding difference from direct half-away rounding. Its `round_dp_with_strategy(2, RoundingStrategy::MidpointAwayFromZero)` handles explicit ties away from zero. It was about 1.3 times faster than the optimized native module on the measured chain. Under the project's dependency caution and the open dependency approval in [decisions-needed.md](decisions-needed.md), it needs Sajid's explicit yes.

### C. Arbitrary precision crate: `bigdecimal` 0.4.11

`bigdecimal` supports unbounded coefficients and scales, on the heap, and is licensed MIT/Apache-2.0. With default features disabled and only `std`, a probe pulled five packages: `bigdecimal`, `num-bigint`, `num-integer`, `num-traits` and `libm`. Its own source has no `unsafe`; transitive `libm` has 57 lines with `unsafe`, `num-bigint` has 12 and `num-traits` has 1. Its operator `/` panics on a zero divisor, its division uses its own precision context, and its documented default display and rounding behavior differ from ViLok's approved rules, so a checked wrapper and explicit limits would be required anyway. Without those limits, attacker-controlled decimal lengths or results could allocate unbounded memory. It was about 34 times slower than the native module and adds a much larger binary. Arbitrary precision has no requirement in the approved arithmetic rules and is not recommended.

### Measurements

Environment: Windows, 12th Gen Intel(R) Core(TM) i5-12450HX (8 cores, 12 logical processors), 15.7 GiB RAM, `rustc 1.99.1 (58cf8f9c3 2026-10-13)`, `cargo 1.99.1`, `x86_64-pc-windows-msvc`, default release profile, measured 2026-12-26. Timings are one process per sample, five inner samples per run, reported as median per iteration; three outer runs were taken. The machine had background load, so treat small differences (within about 10%) and timings on other hardware as approximate. Each microbenchmark iteration parses `12345.6789` and performs `(123.45 + 0.07) * 3 / 7` rounded to 2 places, then subtracts `0.07`. The whole-number baseline uses integer values (`123`, `7`, `3`, `7`) and no rounding, so it shows order of magnitude for the old `i64` path rather than an identical operation.

| Implementation | Range and scale out of the box | Median time per iteration (three runs) | Packages in host graph | Extra probe `.exe` over integer probe | Extra probe `.wasm` over integer probe |
| --- | --- | --- | ---: | ---: | ---: |
| ViLok whole-number baseline (`i64`) | existing 0.3 range | 16.2–16.8 ns in-repo; 11–18 ns probe | 1 | 171,520 bytes (reference) | 71,840 bytes (reference) |
| **A. Native module** | ViLok's provisional range, 18 places | **386.9, 402.5, 418.0 ns** in-repo; 311–412 ns probes | **1 (no dependencies)** | 182,272 bytes (**+10,752**, +6.3%) | 91,422 bytes (**+19,582**, +27.3%) |
| B. `rust_decimal` 1.43.0, `std` only | about 28 significant digits, scale ≤ 28 | 297.6–356.7 ns | 3 | 203,776 bytes (+32,256, +18.8%) | 130,587 bytes (+58,747, +81.8%) |
| C. `bigdecimal` 0.4.11, `std` only | arbitrary, heap-backed | 13,440–14,291 ns | 5 | 330,240 bytes (+158,720, +92.5%) | 215,535 bytes (+143,695, +200%) |

Single fresh-target probe build times (not a controlled benchmark, cache and machine load vary): native 1.86 s, integer baseline 2.84 s, `rust_decimal` 12.36 s, `bigdecimal` 24.17 s.

Memory behavior: the native value is 32 bytes on the stack and its parsing and arithmetic allocate nothing; only formatting the final answer builds a short string. `bigdecimal` keeps a heap `BigInt` per value and operation, so its memory use follows input size unless separately capped.

Repository footprint before wiring, measured against latest main `0d7de21`: the release `vilok.exe` changes from 266,752 to 267,264 bytes, a 512-byte (0.19%) difference on an otherwise byte-for-byte linked library. The release `vilok.wasm` is 171,320 bytes in both builds with the **same SHA-256 hash**. The WebAssembly export path strips the unused module today; the host difference is link/layout noise rather than engine arithmetic wiring. The probe deltas show the expected order of growth once the engine calls it; the exact wired increase must be measured after integration.

### Recommendation

**Choose A, the native checked module**, once the open choices below are settled. It matches every approved rule directly, keeps ViLok dependency-free and free of new `unsafe`/supply-chain surface, works on all supported targets including WebAssembly, stays small, and after the fast-path work is within about 1.3 times the speed of `rust_decimal` and about 34 times faster than `bigdecimal` on the measured workload. If Sajid prefers a maintained crate instead, **B (`rust_decimal`, pinned, minimal features)** is the better library choice; it would replace the module internals behind the same small checked API and require extra wrapper tests for literal rules, range, canonical display and division rounding. C is not recommended.

## Open decisions for Sajid

These must be approved in [decisions.md](../decisions.md) before any parser, engine, terminal or WebAssembly wiring.

### 1. Storage range

| Option | Exact range | Trade-off |
| --- | --- | --- |
| **A (recommended)** | `[-9223372036854775808, 9223372036854775808)` with up to 18 decimal places; largest `9223372036854775807.999999999999999999`, smallest `-9223372036854775808` | Keeps every existing whole-number edge and overflow lesson intact; plenty for money and measurements; already implemented |
| B | Full signed 128-bit coefficient at up to 18 places: about `±170141183460469231731.687303715884105727` | Bigger numbers, but existing overflow examples change threshold and the range is harder to explain; still exact and bounded |
| C | Simpler smaller limit such as `±1,000,000,000,000` (`10^12`) minus one unit at the last place | Easier for a child to picture, but breaks existing whole-number programs above the new limit and narrows a 0.3 promise; not recommended |

### 2. Maximum scale (decimal places stored)

| Option | What it allows | Trade-off |
| --- | --- | --- |
| **A (recommended)** | 18 decimal places | Keeps 10-place division results and up to 8 more exact places for literals and `+ - *`; coefficient bound `2^63 * 10^18` fits `i128` and intermediates fit `u128`/`U256`; `1.005` and `1.00000000005` are exact; trailing zeros do not consume the limit |
| B | 10 decimal places | Equals the division rule, but conflicts with the approved promise that literals and other operations preserve exact decimals beyond 10 places (for example `0.0000000001 * 0.0000000001` or an 11-place literal); choosing it means revising that promise |
| C | 28 decimal places | Matches `rust_decimal`'s usual maximum, but values in the whole-number range would need more than 128 bits to store (`2^63 * 10^28`), so representation, size and speed grow; not recommended unless arbitrary precision is chosen |

### 3. Display of trailing zeros

| Option | Example output | Trade-off |
| --- | --- | --- |
| **A (recommended)** | `set price to 2.50` then `show price` prints `2.5`; `1.00` prints `1`; `7 / 2` prints `3.5` | Matches the approved examples (`0.1 + 0.2` → `0.3`, `7 / 2` → `3.5`), keeps one canonical spelling, and matches the experimental module; `1`, `1.0`, `1.00` are equal and look the same |
| B | `2.50` prints `2.50`; computed results print shortest form | Keeps what the writer typed for literals, but needs separate display metadata and creates questions about what `2.50 + 0` or a moved value should print; more rules to learn and test |
| C | Always show fixed places, for example two places | Conflicts with approved `0.1 + 0.2` printing `0.3`; a per-variable money format can be proposed separately later |

### 4. Where a rounding expression may be used

Ties stay away from zero in every option. Places must be a whole-number literal from 0 to 18; an invalid place count is a checker error before steps run.

| Option | Example syntax | Trade-off |
| --- | --- | --- |
| **A (recommended)** | Whole right-hand side of `set` or `show`: `set share to round (total / 3) to 2 places`, `set fee to round price to 2 places`, `show round price to 2 places`. For more maths, assign first or round the whole bracketed expression: `set total to round (price * quantity) to 2 places` | Smallest grammar, no precedence surprises with `+ - * /`, matches the approved wording; a rounded value cannot be nested inside a longer expression yet |
| B | Rounding value usable anywhere a value is accepted, with brackets when combined: `set total to (round price to 2 places) * quantity` | More flexible, but needs extra parsing, bracket and error rules and interacts with the mixed-operator bracket rule |
| C | Its own line changing a variable: `round share to 2 places` after `set share to total / people` | Short to write, but changes a variable implicitly, cannot appear in `show`, and must still guarantee a failed rounding leaves the variable unchanged; not recommended |

### 5. Dependency choice

| Option | Choice | Summary |
| --- | --- | --- |
| **A (recommended)** | Native checked Rust module | No dependencies, no new `unsafe`, exact control of ViLok rounding and canonical values; smallest footprint; measured speed comparable to `rust_decimal`; ViLok maintains and audits the code |
| B | `rust_decimal` 1.43.0, pinned, `default-features = false`, `features = ["std"]` | Established MIT crate with no `unsafe` in its own source and 2 transitive packages; needs a ViLok wrapper for range, literals, display and division-rounding proof; adds about 32 KB native / 59 KB WebAssembly in the probe |
| C | `bigdecimal` 0.4.11, pinned, `std` only | Arbitrary precision not required; heap allocation, panic on division by zero, largest binary and about 34× slower on the measured chain; not recommended |

## After approval: wiring work (not started)

1. Replace `Value::Number(i64)` with `Value::Number(Decimal)` in the engine, keeping `i64` conversion edges for existing programs.
2. Update number literal recognition and errors in the parser, including the approved range, scale, negative-literal and no-space rules; keep the mixed-operator bracket rule and `/` activation together.
3. Update `ask for a number` to trim the answer, parse with the module, change the prompt message for decimals and keep the retry loop, end-of-input error and control-character behavior.
4. Add the approved rounding syntax in `set` and `show`; failed rounding must check before assigning and keep prior output and the completed-step count, like existing failures.
5. Map module errors to normal line-prefixed checker/runtime messages, keep the one-million-step limit, bracket depth limit, output limits and host input budgets (coordinate with the merged host-budget work on main).
6. Update [specification.md](../specification.md) and [guide.md](../guide.md) only after behavior is tested; add the black-box CLI examples listed above and rerun the existing 72 acceptance checks, full Cargo checks, release, WebAssembly and website/playground checks.
7. Re-measure the wired release executable, WebAssembly module, memory and arithmetic workload against this baseline.

## Verification run on Windows (2026-12-26)

All commands ran in the isolated `work/exact-decimal-core` worktree after rebasing onto `0d7de21`.

| Check | Result |
| --- | --- |
| `cargo fmt --check` | pass |
| `cargo clippy --locked --all-targets -- -D warnings` | pass |
| `cargo test --locked` | pass: 160 tests passed, 0 failed, 1 ignored manual benchmark (105 library, 12 budget, 6 terminal, 12 diagnostics, 9 examples, 4 security CLI, 12 web) |
| `cargo build --locked --release` | pass; `vilok.exe` 267,264 bytes, 512 bytes larger than latest-main base |
| `cargo rustc --locked --lib --crate-type cdylib --target wasm32-unknown-unknown --release` | pass; `vilok.wasm` 171,320 bytes, same SHA-256 as latest-main base |
| Browser-crate checks (`web-ui` `cargo fmt --check`, `cargo clippy --locked`, `cargo build --locked --release` for `wasm32-unknown-unknown`) | pass |
| Playground and website checks (`playground-build`, `cargo test --locked`, `website-build`, `website-test`) | pass; 28 required artifacts, 660 internal links, 28 search entries and 21 deep-links verified |
| `cargo run --locked -- check examples/shopping.vilok` | pass: `Check passed. No steps ran.` |
| Independent 72-case acceptance harness against release `vilok.exe` | pass: 72/72 (names-notes 21, integer-maths 22, text-joining 8, comparisons 21) |
| `git diff --check` | pass |
| Manual release benchmark, six runs before and after rebase | decimal 386.9–418.0 ns/iteration; whole-number baseline 16.2–16.8 ns/iteration (200,000 iterations × 5 samples each; digest matched every run) |
| Extra temporary differential probe against Python `decimal` (seed `20261226`, 614 mixed cases) | 559 expected successes matched exactly, 55 expected failures rejected, 0 mismatches (probe not committed) |

Three review passes were done before these checks:

1. **Correctness and boundaries:** fixed an early bug where any word containing `e` (such as `hello`) received the exponent message instead of the format message; added tests for fast and 256-bit fallback multiplication and division, boundary sums, negative zero, tie cases at 10 places, positive/negative rounding, scale limits and oversized literals; checked that intermediate overflow never produces a wrapped result or rejects a representable product.
2. **Security and bounded work:** module source has no `unsafe`, no floating point, no recursion and no dependency; parsing allocates nothing and scan time is linear in input length; oversized 100,000-digit inputs fail or normalize without panic; all internal loops have fixed or scale-bounded iteration counts; no file, shell, network, secret or FFI capability was added; host budgets and step/depth/output limits were not touched.
3. **User-visible behavior and release checks:** parser, checker, runner and WebAssembly exports were left unchanged; existing CLI, diagnostics, examples, website and 72 acceptance checks remain green; formatting, lint, release and WebAssembly builds pass; documentation separates approved rules, provisional choices and unimplemented syntax.

Windows was verified locally. macOS and Linux were not run locally and rely on the repository's CI platform checks.

## Limitations and risks

- The module is not reachable from ViLok programs; no user-visible behavior changes in this proposal.
- Final error wording, range, scale, display and rounding syntax are not approved yet.
- The 256-bit fallback and exact division are exercised by fixed vectors, boundary tests and deterministic property tests, but not yet by long-running fuzzing or a formal audit. Adopting the native module means keeping that coverage strong.
- Timings come from one Windows machine with background load; macOS and Linux behavior relies on CI once wired. The earlier benchmark notes live in [the 0.3 evaluation](../benchmarks/vilok-0.3-patch-evaluation/README.md).
- The dependency probes measured host binaries and `wasm32-unknown-unknown` probe binaries built for comparison only. They did not add any dependency to ViLok's `Cargo.toml` or `Cargo.lock`.
