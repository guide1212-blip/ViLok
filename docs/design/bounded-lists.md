# Bounded lists: options, measurements and open choices

**Status: the first list slice is approved and wired into the normal
interpreter.** The decision is recorded in
[decisions.md](../decisions.md#bounded-list-source-syntax). The parser and
checker accept literals, length, one-based indexing, append, remove-by-index
and replace-by-index. The runner uses the bounded list core. Empty lists,
insertion, equality and iteration remain proposals. The implementation uses
the existing exact-decimal module and adds no dependency or host capability.
The separate `work/boolean-values-draft` proposal extends source lists to
yes/no items; that extension is not approved.

## Active source syntax

| Job | ViLok |
| --- | --- |
| make a list | `set basket to list of "milk", "bread"` |
| count items | `length of basket` |
| read an item | `item 1 of basket` |
| add an item | `add "eggs" to basket` |
| remove an item | `remove item 2 from basket` |
| replace an item | `replace item 1 of basket with "oat milk"` |

```text
set basket to list of "milk", "bread"
add "eggs" to basket
replace item 1 of basket with "oat milk"
remove item 2 from basket
show "Items:" with length of basket
show basket
```

The interpreter prints `Items: 2` and `oat milk, eggs`. Item numbers start at
1; indexes outside the list fail instead of wrapping. Lists are homogeneous,
ordered, allow duplicates and cannot contain other lists. List names cannot
be assigned to another name, so there is no implicit shared alias.

## What the bounded core provides

The source interpreter uses the bounded core through its internal Rust API
(`pub mod list`). It uses checked length and UTF-8 text-byte accounting, one
bounded `Vec` per list and no `unsafe`, no binary floating point, no new
dependency and no file, shell, network, secret or FFI capability.

| Detail | Provisional implementation |
| --- | --- |
| Container | One `Vec<T>` per list, `T: ListItem` (clonable, comparable, displayable, budgetable) |
| Element kinds | Text (`Rc<str>`), whole number (`i64`), exact decimal (`crate::decimal::Decimal`) and draft yes/no values; `ListElement` bundles them. A list records the kind of its first item and refuses a second kind before any mutation |
| Nested lists | Not allowed; `Vec` does not implement `ListItem`, so a list cannot hold a list |
| Empty lists | Supported internally; `len` is 0, display is the empty string; source syntax is still undecided |
| Duplicates | Allowed; `remove` takes the first match; the kind rule is per item value, not per position |
| Ordering | Insertion order is the stored order; display and loops use it |
| Removal and replacement | Core operations remove by item or index and replace by index; source `remove` and `replace` use one-based item numbers. A failure changes nothing |
| Iteration | Rust `for_each` visits stored order live; `snapshot` copies items up front. Neither is exposed as ViLok syntax |
| Mutation during iteration | Changing the list a loop reads is impossible at the type level: `for_each` borrows the list, so the same list cannot be `add`ed or `remove`d while its loop is live. A different list that shares the run budget may be changed while a loop over the first runs |
| Per-list caps | 10,000 items and 256 KiB of UTF-8 text bytes, checked before the mutation |
| Run caps | 50,000 live elements, 1 MiB live text bytes, 1,000,000 loop steps, shared by every list and loop in a run through one `RunBudget`; cloned handles share the counters, so more lists cannot escape the allowance |
| Accounting | Elements and text bytes are *live* counts: they fall when an item is removed or a list is dropped, so a long run is not charged for memory it gave back. Steps are cumulative and never fall |
| Display | Items joined with comma and space, text without quotes, empty list as nothing; `display_within` refuses to build a string past a byte limit |
| Errors | Plain-English `ListError` variants carrying the cap that was hit: full list, list text too long, run full, run text too long, too many steps, mixed kinds, missing item, out-of-range index, control characters, display limit, out of memory |

The core has 29 tests: 28 that pass in CI (deterministic boundary cases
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

## Remaining design questions

The initial syntax and rules are decided. Still open: a source form for empty
lists; `for each` wording, variable scope and mutation behavior; list equality;
and whether the provisional list/run caps should change. Empty-list creation
and list comparison are unavailable. Iteration exists only as the unapproved
draft below.

### Draft `for each` source proposal

This syntax is implemented on a draft branch for maintainer review. It is not
part of the approved language or the one-page guide:

```text
for each score in scores
    show score
end for
```

The draft checker and runner use these proposed rules:

- Visit the existing list's items in insertion order. If earlier commands
  have removed every item, the loop runs zero times.
- The item name must be new at the loop line and is available only inside its
  body. It holds a scalar copy of the current item; changing that name does
  not change the list.
- While a loop is active, its source list cannot be reassigned, appended to,
  shortened or changed. This also applies inside nested choices and loops.
  Other lists may be changed.
- A loop reads the list value it started with and does not make a snapshot.
  Each visit charges the shared list-iteration budget; statements in the body
  also charge the normal execution budget.

The main alternative is snapshot iteration, which would allow changing the
source list but would copy its items and require a separate memory-accounting
rule. Another scope choice is to let the item name reuse an existing variable,
which would require deciding whether its previous value is restored or left
as the final item. The spelling, item-name scope, and mutation rule remain
open; this implementation is a proposal, not a decision.

## Runnable beginner example

```text
set basket to list of "milk", "bread", "eggs"
show "Items:" with length of basket
show item 1 of basket
add "orange" to basket
replace item 2 of basket with "oat bread"
remove item 3 from basket
show basket
```

```text
Items: 3
milk
milk, oat bread, orange
```

The maintained executable sample is
[`examples/list-basics.vilok`](../../examples/list-basics.vilok).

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
| Parser and check-time type validation for the approved syntax | yes | `src/engine/parser.rs` |
| Runner, terminal and WebAssembly exposure | yes, through the shared interpreter | `src/engine.rs`, `src/wasm.rs` |
| Runnable example and guide | yes | `examples/list-basics.vilok`, `docs/guide.md` |
| Candidate `for each name in list` parser, checker and runner | yes, on a draft branch; not approved | `src/engine/parser.rs`, `src/engine.rs` |
| Approved list iteration and empty-list syntax | no, awaiting a separate decision | — |
| List/run caps | current bounded-core defaults; still provisional | `src/list.rs` |

## Core verification record

The measurements and Windows results below document the earlier bounded-core
implementation; they predate source-language integration and are not
verification of this branch. Current language behavior is covered by
`cargo test --locked`, and the active source integration is summarized above.

The original core checks were run from the repository root:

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

Three review passes were done before these core-only checks:

1. **Correctness and boundaries:** the caps are exact (one under passes, at the cap it is refused); failed operations leave the list and every counter untouched, proven by a 2,000-step seeded property test; a 4,000-step seeded property test matches an independent `Vec`-based reference model on every add, remove, count, kind and display; an empty-rendering item still keeps its display separator; duplicate removal takes the first match; interrupted loops charge exactly the visits made.
2. **Security and bounded work:** the module has no `unsafe`, no binary floating point, no new dependency, no recursion and no file, shell, network, secret or FFI capability; every counter is checked arithmetic; allocation goes through `Vec::try_reserve` with the cap bounds, and a failed allocation gives the claimed room back; the shared run budget releases live counts on drop, so a run cannot charge itself for memory it released; the step counter is the only cumulative one.
3. **Compatibility and style:** at that time, the parser, checker, runner, terminal commands, WebAssembly exports, examples and guide were untouched, which is why the 72 acceptance cases still passed. Source-language integration has since changed the parser, runner, examples and guide. The original core compiled on `x86_64-pc-windows-msvc` and `wasm32-unknown-unknown`.

Windows was verified locally. macOS and Linux were not run locally and rely on the repository's CI platform checks.

## Limitations and risks

- The active source slice exposes literals, length, one-based lookup, append, indexed removal and indexed replacement. Empty-list construction, list insertion, equality and iteration remain unexposed.
- The list and run caps, the core's whole-number-versus-decimal kinds, text display and exact error wording remain provisional. The source-level list syntax and its one-kind, one-based behavior are approved.
- The live counters are shared through an `Rc<RefCell>` handle, which keeps the module single-threaded by construction; a multi-threaded host would need a different shared counter before any wiring.
- The 2,000- and 4,000-step seeded property tests are deterministic and fast but not long-running fuzzing; the caps and counters deserve fuzz coverage once the module is wired.
- The layout and byte measurements come from one Windows machine; re-measure on other hardware before quoting them in a release note.
