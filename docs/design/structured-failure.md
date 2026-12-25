# Structured runtime failure: options and open choices

**Status: proposal plus an experimental internal module.** The `try` /
`otherwise` feature is not approved. Sajid's open question 11 in
[decisions-needed.md](decisions-needed.md#11-handling-a-failure) and the
proposal in [error-handling.md](error-handling.md) remain proposals. The new
module in [`src/failure.rs`](../../src/failure.rs) and
[`src/failure/tests.rs`](../../src/failure/tests.rs) do **not** change the
parser, checker, runner, WebAssembly exports, terminal commands, the host
input/output budgets, the bounded list core in `src/list.rs`, the permission
proof in `src/permission.rs`, or the active 0.3 language syntax. The branch
`work/structured-failure-core-v2` began from `c560027`, current `origin/main`
at branch time, which carries the merged host-budget, permission-policy, web
UI, exact-decimal and bounded-list work. Nothing in this document is decided
unless it is recorded in [decisions.md](../decisions.md).

## Why this module exists before any syntax

The roadmap puts failures in 0.4 ([language-roadmap.md](language-roadmap.md)).
The blocker is not the keywords; it is that the engine today has no internal
shape for "a step failed, these steps are done, this class must not be
caught." `Run::block` in
[`src/engine.rs`](../../src/engine.rs) formats every runtime failure into one
`String` (`Line {line}: {why} Steps completed: {completed}.`) and returns it.
A string cannot be classified, cannot be handed to a handler without re-
parsing, and cannot tell the CLI, the playground and the future `try` apart.

This module gives that shape — failure classification, deterministic messages,
at-most-once handlers and checked budgets — as internal Rust, with no grammar
choice made. The keywords stay Sajid's decision; the semantics get proven
first.

## Proposed syntax, as documented so far

From [error-handling.md §Handling a failure on purpose](error-handling.md):

```text
try
    move file to "Pictures"
otherwise
    show "Skipped"
end try
```

That wording is a proposal. It is not a ViLok program today, and it is not run
by any example, test, WebAssembly export or terminal command in this branch.
The module has no parser hooks and adds no commands.

## The four failure classes

The module separates exactly what the issue names:

| Class | Meaning | Caught by `try`? | Module reasons (provisional) |
| --- | --- | --- | --- |
| `Recoverable` | an ordinary runtime failure | yes | `ValueTooLarge`, `ClosedInput`, `InvalidNumberAnswer`, `MissingItem`, `WebsiteUnreachable`, `FileMissing` |
| `Fatal` | a host budget is exhausted | never — stops the run | `StepBudgetExhausted`, `OutputBudgetExhausted`, `OutOfMemory` |
| `Malformed` | the program itself is wrong | never — caught at check time | `UnclosedBlock`, `UnknownName`, `BadSyntax` |
| `Denied` | the host refused permission | split: `RiskyStepRefused` yes, `PermissionNotGranted` no | the two sub-cases the proposal already states: a first-run refusal stops the run; a refused risky-step confirmation is a skippable failure |

Catchability is a property of the reason, one table, checked by tests — not
something a caller declares per failure, so an engine wiring mistake cannot
silently make a fatal error catchable.

## The recovery semantics, made testable

The four rules from the issue, and how the module enforces each:

| Rule | Enforcement | Test |
| --- | --- | --- |
| Completed pure operations stay completed | `run_step` records a step in the `RunContext` completed ledger only on success; the ledger and the caller's state survive every later failure in the same run | `completed_steps_survive_a_later_recovery`, `a_successful_step_persists_and_is_recorded` |
| A failed operation must not partially mutate state | `run_step` snapshots the state before the step and restores it exactly when the step reports a failure, even if the step already mutated half of it | `a_failing_step_leaves_state_unchanged` |
| Handlers run at most once | `run_try` invokes the handler once per caught failure and skips the rest of the block; the handler is a `FnOnce` and `RunContext::handlers_run()` counts every handler call for tests to pin | `a_catchable_failure_runs_the_handler_once_and_skips_the_rest`, `a_handler_opening_its_own_try_runs_that_handler_once` |
| Fatal errors propagate directly | an uncatchable failure returns `Err` from `run_try` without touching the handler; nested blocks propagate outward and no handler at any level runs | `a_fatal_failure_skips_the_handler_and_propagates`, `a_fatal_failure_inside_a_nested_try_propagates_out`, `a_malformed_failure_is_never_caught` |

Non-retry is not a flag to remember: there is no retry primitive at all. A
failed step is never re-run — the body stops at it — so the safe subset from
[error-handling.md §When to retry](error-handling.md) (reads safe, writes and
sends never) holds by construction. The tests assert the skipped steps never
execute.

Checked limits: `StepBudget` is a `u32` allowance that refuses at the cap and
leaves the counter unchanged (`step_budget_refuses_at_the_limit`,
`step_budget_zero_refuses_immediately`), and `checked_add`/`checked_sub`/
`checked_mul` report `ValueTooLarge` instead of wrapping
(`checked_arithmetic_reports_overflow_not_wrap`). Deterministic messages:
every reason owns one fixed sentence; `Failure::message` renders
`Line {n}: {sentence}` and carries no timestamp, pointer or host detail
(`messages_are_deterministic_and_named`,
`every_reason_has_a_unique_fixed_why`).

## Options compared

### Atomicity: per-step snapshot/restore (recommended)

`run_step` clones the run state before each step and restores it on failure.
This is the strongest guarantee the module can give on arbitrary state, and
the cost is one clone per step of a state the engine already keeps small. The
alternative, the `src/list.rs` discipline — check everything, then mutate —
stays available to each concrete operation and is cheaper per operation, but
a future operation that forgets it silently breaks rule 2. The snapshot makes
rule 2 hold even for a step that mutates and *then* discovers the failure.
Recommendation: keep the snapshot as the outer guarantee; engine operations
that can check-first should still do so.

### Atomicity: staged overlay

The other considered shape was a write overlay: a step writes to a journal
merged into state only on success. It avoids cloning the whole state, but it
changes every read path and gives the engine two places to keep values.
Rejected for a beginner project's internals: harder to read, and the state
here is small by the existing host budgets.

### Handler identity: one `FnOnce` per caught failure (recommended)

The handler runs once per caught failure, and a `try` inside an `otherwise`
block is a new block with its own handler — the proposal in
[error-handling.md](error-handling.md) allows nesting, and the tests pin the
behaviour both ways (fatal propagates out of nested blocks; recoverable
recovers at the innermost block only).

### Completed-steps ledger: line numbers (recommended for now)

The ledger records the source line of each completed step, which is enough to
render today's `Steps completed: N.` and tomorrow's `Done:` line skeleton.
Recording *what* changed ("Moved 3 of 10 files") needs the risky-step effect
names from the permission layer, which does not exist yet for real files. The
engine integration below shows where that lands.

## Where this later meets the engine

Nothing is wired; this is the path the next step takes once Sajid settles the
choices below.

| Today | Into the module | Where |
| --- | --- | --- |
| `Run::block`'s `fail` closure formats every runtime failure into one string | drive each statement through `failure::run_step`; a `try` node becomes one `failure::run_try` call | `src/engine.rs` `Run::block` |
| `Run::count`'s hardcoded one-million step cap | `StepBudget::charge` returning `StepBudgetExhausted` | `src/engine.rs` `Run::count` |
| `checked_math` returning `Result<i64, &'static str>` | `checked_add`/`checked_sub`/`checked_mul` returning `Reason::ValueTooLarge`; the sentences move from `engine.rs` into the one `why()` table | `src/engine.rs` `checked_math` |
| `AnswerError::EndOfInput` / closed input | `Reason::ClosedInput` (catchable or not: open choice 3) | `src/budget.rs`, `src/engine.rs` `Run::ask` |
| Other `AnswerError` stops (`TooLong`, `TotalExceeded`, `InvalidUtf8`) | `Fatal` class; the budget is a host stop, not a skippable step | `src/budget.rs` |
| `permission::RunVote` / `ActionVote` refusals | `Reason::PermissionNotGranted` (first-run) and `Reason::RiskyStepRefused` (per-step no) | `src/permission.rs` |
| `parser::check`'s `String` errors ending `No steps ran.` | `Malformed` reasons with the same sentence set | `src/engine/parser.rs` |
| `main.rs` and `src/web` printing | the four-line run-time message (What / Why / Done / Fix) composed from `Failure`, the ledger and a future `fix()` table | `src/main.rs`, `src/web/` |

## Open decisions

Each needs Sajid's approval before the parser, checker, runner, terminal or
WebAssembly exports touch failure handling. This branch contains only the
internal module, its tests and this document.

| # | Question | Options | Recommendation |
| --- | --- | --- | --- |
| 1 | Keywords | `try` / `otherwise` / `end try` (question 11); or the `… or skip` suffix | keep as open question 11; the module needs neither today |
| 2 | Is a number overflow catchable? | the engine today stops the run; the module classifies `ValueTooLarge` as recoverable | recoverable: "The result is too large" names the step, not the program, and a beginner's `try` around a big multiply should skip |
| 3 | Is a closed answer box catchable? | the engine today stops the run; `error-handling.md` says `Run the program again` | module classifies `ClosedInput` as recoverable so a `try` can skip the rest of a batch; Sajid confirms |
| 4 | Is a first-run permission refusal catchable? | proposed no; a risky-step "no" proposed yes | keep the split as modelled |
| 5 | The `why` sentences | the 14 fixed sentences in `Reason::why`, drafted from the target table in `error-handling.md` | Sajid reviews wording as part of that table; tests pin them so a wording change is a visible diff |
| 6 | The `Done:` line content | line-number ledger today; per-effect descriptions ("Moved 3 of 10 files") need real file steps | ship the count first, exactly matching today's `Steps completed: N.`; add effect names when file commands exist |
| 7 | Step cap placement | engine's 1,000,000 is hardcoded; `Budgets` already carries the other host limits | move the cap into `Budgets` during wiring; `StepBudget` takes any allowance |
| 8 | Failure names in `otherwise` | `show problem` inside `otherwise` (deferred in the proposal) | unchanged: the module's `Failure` is exactly the value such a name would hold; no decision needed until wiring |
| 9 | Handler failure | a step inside `otherwise` that itself fails | today's handler cannot fail; if the language ever lets it, the rule must be "propagate outward, never re-run this handler" — keep as the invariant |
| 10 | `otherwise` required | the proposal says the checker refuses a `try` with no `otherwise` (silent failure) | keep required; it is a checker rule, independent of this module |

## Verification

Checks to run from the repository root on `work/structured-failure-core-v2`:

| Check | Command |
| --- | --- |
| Format | `cargo fmt --check` |
| Lint, all targets | `cargo clippy --locked --all-targets -- -D warnings` |
| Test | `cargo test --locked` |
| Release build | `cargo build --locked --release` |
| Web crate | `cargo fmt --manifest-path web-ui/Cargo.toml --check`, `cargo clippy --manifest-path web-ui/Cargo.toml --target wasm32-unknown-unknown --locked -- -D warnings`, `cargo build --manifest-path web-ui/Cargo.toml --target wasm32-unknown-unknown --release --locked` |
| Playground and website | `cargo run --bin vilok-web -- playground-build`, `cargo run --bin vilok-web -- website-build`, `cargo run --bin vilok-web -- website-test` |
| Independent 72-case acceptance | `python docs/benchmarks/vilok-0.3-patch-evaluation/acceptance.py --binary target/debug/vilok.exe` |
| Whitespace | `git diff --check` |

### Verification run on Windows (2026-12-26)

All commands ran in the isolated `work/structured-failure-core-v2` worktree,
checked out from `c560027` (current `origin/main`, which carries the merged
host-budget, permission, web, exact-decimal and bounded-list work). No file,
shell, network or secret capability was used by the module or the checks.

| Check | Result |
| --- | --- |
| `cargo fmt --check` | pass |
| `cargo clippy --locked --all-targets -- -D warnings` | pass |
| `cargo test --locked` | pass: 208 passed, 0 failed, 2 ignored (151 library, including the 18 new `failure::` tests; 13 budget; 6 CLI; 12 diagnostics; 9 examples; 4 security CLI; 13 web) |
| `cargo build --locked --release` | pass |
| Web crate checks (`web-ui` fmt, clippy and release build for `wasm32-unknown-unknown`) | pass |
| `cargo run --bin vilok-web -- playground-build` | pass; `playground/dist/` 492,773 bytes total, UI WebAssembly 430,774 bytes |
| `cargo run --bin vilok-web -- website-build` | pass; 20 routes, 1,234,001 bytes, playground WASM included |
| `cargo run --bin vilok-web -- website-test` | pass; search index 28 entries, 21 deep links, all QA assertions green |
| Independent 72-case acceptance harness against `target/debug/vilok.exe` | pass: 72/72 (comparisons 21, integer-maths 22, names-notes 21, text-joining 8) |
| `git diff --check` | pass |

The 18 `failure::` tests cover the four required areas and more: the
class/catchability split of every reason; deterministic, unique messages;
checked step-budget and checked arithmetic; a failing step leaving state
unchanged; a catchable failure running the handler once and skipping the rest;
fatal and malformed failures skipping every handler and propagating; a fatal
failure inside a nested `try` propagating outward with no handler running at
any level; a catchable nested failure recovering inwards; a handler opening
its own `try`; and completed steps surviving a later recovery. No test
allocates more than a few bytes and nothing here depends on the host.

Windows was verified locally. macOS and Linux were not run locally and rely on
the repository's CI platform checks.

## Limitations and risks

- The module is not reachable from ViLok programs; no user-visible behavior
  changes in this proposal, and every existing test passes because nothing
  about them changed.
- All 14 cause sentences and the class split above are provisional wording,
  not grammar. Nothing here is approved unless [decisions.md](../decisions.md)
  records it.
- The per-step snapshot requires the engine's run state to be `Clone`. The
  current `Run` state is (values map, counters, reader, writer); the reader
  and writer must stay outside the snapshot, so the eventual wiring wraps the
  value state only. That design step belongs to the integration, not here.
- `Failure` carries no payloads (no file name, no item text) so it stays
  `Copy`, `Eq` and deterministic. Integration messages that name the exact
  thing (the proposal's `move "cat.jpg"`) will attach that text at render
  time; a payload-free core is what makes the wording table testable today.
- The completed ledger counts in-memory steps only. Real external effects
  (a file already moved) need the permission layer's effect names, which is
  why `Done:` wording is decision 6.
