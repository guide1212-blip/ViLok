# Bounded lists: options, measurements and open choices

**Status: proposal plus an experimental internal module.** The list language
features are not approved yet. Sajid's open question 10 in
[decisions-needed.md](decisions-needed.md#10-should-vilok-have-lists-and-for-each-loops)
and the proposal in [language-proposals.md](../language-proposals.md#3-lists)
remain proposals. The new module in [`src/list.rs`](../../src/list.rs) and
[`src/list/tests.rs`](../../src/list/tests.rs) do **not** change the parser,
checker, runner, WebAssembly exports, terminal commands, the host input/output
budgets or the active language syntax. The experimental decimal module in
[`src/decimal.rs`](../../src/decimal.rs) is reused as-is and is unchanged.
The branch `work/bounded-lists-core` began from `432f557` and is rebased
onto `9bbcd26`, current `origin/main` at review time, which carries the merged host-budget, permission
policy, web UI and exact-decimal work. Nothing in this document is decided
unless it is recorded in [decisions.md](../decisions.md).

## Proposed syntax, as documented so far

From [language-proposals.md §3](../language-proposals.md#3-lists):

| Job | Proposed ViLok |
| --- | --- |
| make a list | `set basket to an empty list` |
| add an item | `add "milk" to basket` |
| remove an item | `remove "milk" from basket` |
| loop through it | `for each item in basket` … `end for` |
| count items | `count of basket`, used as a value |

```text
set basket to an empty list
add "milk" to basket
add "bread" to basket
for each item in basket
    show item
end for
show count of basket
```

That wording is a proposal. It is not a ViLok program today, and it is not
run by any example, test, WebAssembly export or terminal command in this
branch.

## What the experimental module provides

The module is behind the library's internal Rust API (`pub mod list`); no
ViLok program can reach it yet. It uses checked length, text-byte and step
accounting, one bounded `Vec` per list and no `unsafe`, no binary floating
point, no new dependency and no file, shell, network, secret or FFI
capability.

| Detail | Provisional implementation |
| --- | --- |
| Container | One `Vec<T>` per list, `T: ListItem` (clonable, comparable, displayable, budgetable) |
| Element kinds | Text (`Rc<str>`), whole number (`i64`) and exact decimal (`crate::decimal::Decimal`); `ListElement` bundles them. A list records the kind of its first item and refuses a second kind before any mutation |
| Nested lists | Not allowed; `Vec` does not implement `ListItem`, so a list cannot hold a list |
| Empty lists | Allowed; `len` is 0, display is the empty string; an empty loop runs zero times and charges zero steps |
| Duplicates | Allowed; `remove` takes the first match; the kind rule is per item value, not per position |
| Ordering | Insertion order is the stored order; display and loops use it |
| Removal | `remove` takes the first matching item and frees its run allowance; removing an absent item is an error that changes nothing |
| Iteration | `for_each` visits stored order live, charging one run step per visit before the visit; `snapshot` copies the list up front, charging one step per item, so a loop over the copy cannot be disturbed by later `add` and `remove` |
| Mutation during iteration | Changing the list a loop reads is impossible at the type level: `for_each` borrows the list, so the same list cannot be `add`ed or `remove`d while its loop is live. A different list that shares the run budget may be changed while a loop over the first runs |
| Per-list caps | 10,000 items and 256 KiB of UTF-8 text bytes, checked before the mutation |
| Run caps | 50,000 live elements, 1 MiB live text bytes, 1,000,000 loop steps, shared by every list and loop in a run through one `RunBudget`; cloned handles share the counters, so more lists cannot escape the allowance |
| Accounting | Elements and text bytes are *live* counts: they fall when an item is removed or a list is dropped, so a long run is not charged for memory it gave back. Steps are cumulative and never fall |
| Display | Items joined with comma and space, text without quotes, empty list as nothing; `display_within` refuses to build a string past a byte limit |
| Errors | Plain-English `ListError` variants carrying the cap that was hit: full list, list text too long, run full, run text too long, too many steps, mixed kinds, missing item, out-of-range index, control characters, display limit, out of memory |

The module has 28 tests: 27 that pass in CI (deterministic boundary cases
for every cap — the cap is exact, one under passes and at the cap it is
refused; Unicode and control-character cases; duplicate and absence cases;
interrupted loops; failed operations that leave counters untouched; drop
releasing room to the run; an empty-rendering item still keeping its
display separator; a 4,000-step seeded property test checked against an
independent `Vec`-based reference model; and a 2,000-step seeded property
test proving that failed adds are byte-for-byte no-ops) and one ignored
manual layout probe. No test allocates more than a few hundred kilobytes;
nothing here depends on the host.

## Options compared

### Iteration: live bounded reads plus a type-level mutation gate (recommended)

`for_each` reads the list live and charges the run's step budget per visit.
The mutation gate is the compiler, not a runtime check: because `for_each`
borrows the list, `basket.for_each(|_| basket.add(...))` does not type-check,
so "changing a list inside its own loop" is not a state the engine can ever
reach. The checker still implements the documented beginner rule ("changing a
list inside its own `for each` loop is an error") by rejecting the program
before it runs, which keeps the diagnostic friendly; the type-level gate is
the second line behind it.

The cost is that a loop over a large list keeps the list alive and reads it
in place. That is the cheaper of the two choices, and the step budget bounds
the work.

### Iteration: snapshot-based loops

`snapshot` copies the list up front, charging one step per item, and a loop
over the copy is unaffected by later `add` and `remove`. This matches the
alternative of letting a program change a list inside its own loop: the loop
sees only the items that were there when the loop started. The price is a
bounded copy (the copy itself counts against the run's live caps), so a loop
over a list near the caps can be refused because the copy has no room.

Both primitives ship in the module so the engine can use whichever rule
Sajid approves; `snapshot` exists as the implementation of a future
"loops see a frozen list" decision and is not required by the recommended
one.

### Element kinds: one concrete kind per list (recommended)

Each ViLok list name holds one Rust list type: `List<Rc<str>>` for a text
list, `List<i64>` for a whole-number list, `List<Decimal>` for a decimal
list. The kind is fixed by the type, so a second kind is impossible, not
merely refused. The engine maps list names to one of these three types after
the first `set … to an empty list` is typed by the item the first `add`
gives it.

`ListElement` (the `Text | Number | Decimal` enum with a runtime kind check)
is the fallback and the tool the checker's friendlier "put the 5 in quotes"
hint can use: it reports *both* kinds in one error. The module carries both
today; the engine would pick one.

### Accounting: shared live counters released on drop (recommended)

One `RunBudget` per run, cloned into every list. Live elements and live text
bytes fall when items are removed or lists are dropped, so `add` one
million times while removing keeps the run inside its caps; only the step
counter is cumulative. The alternative, per-list-only caps, lets a script
spread one list's allowance across many lists and grow total memory with
the number of names in the program; the shared caps make the whole run, not
each list, the bounded unit.

## Measurements

Measured 2026-12-26 on this machine: Windows, `x86_64-pc-windows-msvc`,
`rustc` at the pinned Cargo.lock version, release profile where noted.
These are layout and allocation measurements, not wall-clock performance
claims; rerun the ignored tests on other hardware before quoting them
anywhere.

| Quantity | Measured |
| --- | --- |
| `size_of::<List<ListElement>>()` | **88 bytes**, one heap allocation only when the list is non-empty |
| `ListElement` (largest item) | **48 bytes**; a `Decimal` is 32 bytes, an `Rc<str>` 16 |
| `RunBudget` handle cloned into each list | **32 bytes** (a pointer plus the shared limits) |
| Empty list allocation | `Vec::new` allocates nothing; a run with many empty lists costs one 88-byte struct per list |
| 1,000 `i64` items | one `Vec<i64>` whose capacity is the next power of two at least 1,000: 1,024 slots × 8 bytes = 8 KiB |

These numbers are printed by the ignored test `allocator_and_layout_assertions` (release build, this machine, 2026-12-26); rerun it on other hardware before quoting them anywhere.

## Open decisions

Each needs Sajid's approval before the parser, checker, runner, terminal,
WebAssembly exports, examples or guide touch a list. This branch contains
only the internal module, its tests and this document.

| # | Question | Options | Recommendation |
| --- | --- | --- | --- |
| 1 | Element typing | one concrete kind per list (type-level); `ListElement` with a runtime kind check | concrete kind per list, `ListElement` behind the checker hint |
| 2 | Empty lists | allowed, `count of` is 0, display is nothing | allowed, matching the empty-string display of no text |
| 3 | Duplicates | allowed (remove the first match) / refused at `add` | allowed; the shopping example adds the same item twice |
| 4 | Ordering | insertion order / sorted | insertion order, the only order a beginner can predict |
| 5 | Loop variable scope | the loop name lives only inside the loop | inside only, matching `repeat` loop bodies |
| 6 | Mutation during iteration | prohibited for the loop's own list (type gate + checker); snapshot loops as a later option | prohibit it, with the `snapshot` primitive kept for a future "frozen list" rule |
| 7 | Equality | lists compare by items and order; the language itself does not expose list equality yet | the module's `PartialEq` is the reference; language exposure waits for the comparison decision |
| 8 | Nested lists | never | never; a record is the later way to group different kinds |
| 9 | Cap numbers | per-list 10,000 items / 256 KiB, run 50,000 live items / 1 MiB / 1,000,000 steps; data-model.md floated 100,000 items per list | keep the shared run caps and lower per-list caps so the browser stays inside its memory budget; Sajid sets the final numbers |
| 10 | `add` for numbers | `add` only on lists; hint "To add numbers, write `set total to total + 5`" | as proposed in language-proposals.md |
| 11 | Wording | `an empty list`, `count of`, `for each … end for`, `remove` for lists and `delete` for files later | as proposed; `remove` never reads like a file step |

## Beginner example, proposed syntax (experimental, not runnable)

Clearly marked: this is the syntax under proposal, not a command ViLok can
run today.

```text
# ViLok list example - proposed, not active syntax yet.
set basket to an empty list
add "milk" to basket
add "bread" to basket
add "eggs" to basket
remove "eggs" from basket
for each item in basket
    show item
end for
show "Items in the basket:" with count of basket
```

```text
milk
bread
Items in the basket: 2
```

It uses only the five proposed commands, one text list, no nested lists and
no positions. The expected output follows the display rule in
[data-model.md](data-model.md): items joined with commas when shown as a
list, one item per line when shown inside `for each`.

## Implementation status matrix

| Piece | In this branch | Where |
| --- | --- | --- |
| Bounded container with checked accounting | yes | `src/list.rs` `List`, `ListLimits` |
| Shared run budget with live release on drop | yes | `src/list.rs` `RunBudget`, `RunLimits`, `Drop for List` |
| One-kind-per-list enforcement | yes | `src/list.rs` `ElementKind`, `List::add` |
| `ListElement` (text, whole number, decimal) | yes | `src/list.rs` `ListElement` |
| Live bounded loop (`for each`) | yes, as `for_each` with a step budget | `src/list.rs` `List::for_each` |
| Snapshot loop | yes, as `snapshot` | `src/list.rs` `List::snapshot` |
| `count of` | yes, as `len` | `src/list.rs` `List::len` |
| Display and display byte limit | yes | `src/list.rs` `display_within`, `Display` |
| Parser and checker wiring for list syntax | no, blocked on decisions 1–11 | — |
| Runner, terminal and WebAssembly exposure | no, blocked on decisions 1–11 | — |
| Examples, guide and website list pages | no, the only list example is this document's marked experimental one | — |
| Final cap numbers | proposed here, Sajid sets them | decision 9 |

## Verification

Checks to run from the repository root on `work/bounded-lists-core`:

| Check | Command |
| --- | --- |
| Format | `cargo fmt --check` |
| Lint, all targets | `cargo clippy --locked --all-targets -- -D warnings` |
| Test | `cargo test --locked` |
| Release build | `cargo build --locked --release` |
| Web crate | `cargo fmt --manifest-path web-ui/Cargo.toml --check`, `cargo clippy --manifest-path web-ui/Cargo.toml --target wasm32-unknown-unknown --locked -- -D warnings`, `cargo build --manifest-path web-ui/Cargo.toml --target wasm32-unknown-unknown --release --locked` |
| Playground and website | `cargo run --bin vilok-web -- playground-build`, `cargo run --bin vilok-web -- website-build`, `cargo run --bin vilok-web -- website-test` |
| Independent 72-case acceptance | `python docs/benchmarks/vilok-0.3-patch-evaluation/acceptance.py --binary target/debug/vilok.exe` |
| Layout measurements | `cargo test --release --locked --lib -- --ignored --nocapture list::` |

### Verification run on Windows (2026-12-26)

All commands ran in the isolated `work/bounded-lists-core` worktree after fast-forwarding the branch from `432f557` to `9bbcd26` (current `origin/main`, which carries the README refresh and the decimal/commas diagnostic work). No file, shell, network or secret capability was used by the module or the checks.

| Check | Result |
| --- | --- |
| `cargo fmt --check` | pass |
| `cargo clippy --locked --all-targets -- -D warnings` | pass |
| `cargo test --locked` | pass: 190 tests passed, 0 failed, 2 ignored (133 library, including 27 list tests, plus 13 budget, 6 CLI, 12 diagnostics, 9 examples, 4 security CLI, 13 web) |
| `cargo build --locked --release` | pass |
| Web crate checks (`web-ui` fmt, clippy and release build for `wasm32-unknown-unknown`) | pass |
| `cargo run --bin vilok-web -- playground-build` | pass; `playground/dist/` 492,773 bytes total, UI WebAssembly 430,774 bytes |
| `cargo run --bin vilok-web -- website-build` | pass; 20 routes, 1,233,982 bytes, playground WASM included |
| `cargo run --bin vilok-web -- website-test` | pass; 660 internal links across 22 pages, 28 search entries, 21 deep links |
| Independent 72-case acceptance harness against `target/debug/vilok.exe` | pass: 72/72 (names-notes 21, integer-maths 22, text-joining 8, comparisons 21) |
| `git diff --check` | pass |
| Layout probe (`cargo test --release --lib -- --ignored --nocapture list::`) | `List<ListElement>` 88 bytes, `ListElement` 48, `Decimal` 32, `Rc<str>` 16, `RunBudget` 32 |

Three review passes were done before these checks:

1. **Correctness and boundaries:** the caps are exact (one under passes, at the cap it is refused); failed operations leave the list and every counter untouched, proven by a 2,000-step seeded property test; a 4,000-step seeded property test matches an independent `Vec`-based reference model on every add, remove, count, kind and display; an empty-rendering item still keeps its display separator; duplicate removal takes the first match; interrupted loops charge exactly the visits made.
2. **Security and bounded work:** the module has no `unsafe`, no binary floating point, no new dependency, no recursion and no file, shell, network, secret or FFI capability; every counter is checked arithmetic; allocation goes through `Vec::try_reserve` with the cap bounds, and a failed allocation gives the claimed room back; the shared run budget releases live counts on drop, so a run cannot charge itself for memory it released; the step counter is the only cumulative one.
3. **Compatibility and style:** the parser, checker, runner, terminal commands, WebAssembly exports, examples and guide are untouched, which is why the 72 acceptance cases still pass; the new module compiles on `x86_64-pc-windows-msvc` and `wasm32-unknown-unknown`; wording, layout and diagnostics match the repository's plain-English style; `cargo fmt` and `cargo clippy -D warnings` are clean on every target.

Windows was verified locally. macOS and Linux were not run locally and rely on the repository's CI platform checks.

## Limitations and risks

- The module is not reachable from ViLok programs; no user-visible behavior changes in this proposal, and the 72 acceptance cases pass because nothing about them changed.
- The cap numbers (decision 9), the one-kind rule's treatment of numbers versus decimals (decision 1), the display of text items (with or without quotes), and every sentence of error wording are provisional until Sajid approves them.
- The live counters are shared through an `Rc<RefCell>` handle, which keeps the module single-threaded by construction; a multi-threaded host would need a different shared counter before any wiring.
- The 2,000- and 4,000-step seeded property tests are deterministic and fast but not long-running fuzzing; the caps and counters deserve fuzz coverage once the module is wired.
- The layout and byte measurements come from one Windows machine; re-measure on other hardware before quoting them in a release note.
