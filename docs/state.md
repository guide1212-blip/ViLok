# Current state

Last checked on 2026-12-26 against the 0.3 integration branch. Replace old facts when the project changes.

## Shared work

Use the [ViLok board](https://github.com/users/sazid63/projects/2/views/1) and linked issues for current assignments and handoffs. Follow [CONTRIBUTING.md](../CONTRIBUTING.md) and [AGENTS.md](../AGENTS.md). The latest issue comment and pull request track ongoing work.

## Working now

- ViLok is a terminal preview written in Rust. The source and project harness are on GitHub. The approved 0.3 language rules are implemented: lowercase snake_case names and reserved words, `note` lines, signed checked `+`, `-` and `*` with brackets, text joining with `with`, and comparison words with `and`/`or`. The package version in `Cargo.toml` and editor metadata stays 0.2.0 until Sajid approves a release number.
- Programs store text and exact numbers, do checked `+`, `-`, `*` and `/`, round exact results with `round ... to ... places`, join values with `with`, show results, ask questions, compare with words, combine checks with `and` or `or`, and repeat steps. A line starting with `note` is skipped.
- The checker examines all paths before a program runs, keeps each name to one kind, and asks for brackets when signs mix. Wrong number answers get another try. The runner stops on overflow, a negative repeat count or closed input.
- See [the current guide](guide.md), [the quiz](../examples/quiz.vilok), [the shopping total](../examples/shopping.vilok) and [the discount example](../examples/discount.vilok). These examples run. The older Claude draft covers more features.
- The [playground](../playground/README.md) runs the same Rust interpreter as WebAssembly in a worker. Enter answers in **Input lines** before pressing Run. The browser caps output at 256 KiB. Lessons, examples, AI prompt, tokenization, auto-indent, and browser editor and worker logic live in Rust (`src/web/` and `web-ui/`). Generated JavaScript bindings and tiny initialization bootstraps are build output only; no hand-written JavaScript application source is tracked.
- The [website](../website/README.md) and playground build/test/serve tooling is written in Rust (`cargo run --bin vilok-web -- ...`) with no Node.js requirement. The [installation guide](installation.md) covers Windows and Unix packaging. The [experimental editor extension](../editors/vscode/README.md) includes highlighting and 12 snippets. A merged build does not establish that a release or live site has been published.
- The Rust suite includes engine, CLI, diagnostics, examples, web, host budget and simulated permission-policy tests. GitHub Actions checks Rust on Windows, macOS and Linux. Run the [browser checks](../CONTRIBUTING.md#browser-checks) separately.
- [specification.md](specification.md) describes exactly what the 0.3 rules do. Proposals for the rest of the language are in [design/](design/README.md).
- Scripts cannot access files, websites, secrets or the shell. Only the runner reads the program selected by the user.

- The merged host budget layer bounds source, one answer, all answers and output. A host limit for joined text values stops `with` from growing one value without bound. Exact decimals are connected to source syntax for literals, arithmetic, division, number input and `round`. The first bounded-list slice is now connected to the normal interpreter: comma-separated literals, length, one-based indexing, append, indexed removal and indexed replacement. The source path uses the existing shared list accounting; see the [bounded-lists RFC](design/bounded-lists.md). An isolated default-deny permission model remains a simulation; PR #41 adds an isolated [read-only capability proof](design/read-only-capability-proof.md) with reference-protocol tests and Linux-only native experiments. Real file commands remain disabled, and the public interpreter is not sandboxed for filesystem access. The experimental structured-failure core (`src/failure.rs`) and its RFC still do not change the parser or runner. See the [threat model](design/threat-model.md) and [security testing notes](security-testing.md).

- A candidate `for each name in list` source implementation is on the
  `work/list-iteration-draft` branch. Its syntax, loop-name scope, and
  no-mutation rule are proposals awaiting Sajid's decision; the current guide
  and specification do not present them as supported syntax.

- A candidate first-class yes/no implementation is on
  `work/boolean-values-draft`. It uses the data-model proposal's `yes`/`no`
  spelling and connects values to assignments, comparisons, checks, lists and
  record fields. The spelling, bare-`if` behavior and container support remain
  open; the guide and specification do not present it as supported syntax.

- A candidate for explicit `text`, `number` and `boolean` annotations is on
  `work/explicit-types-draft`. Inference remains the default; the annotation
  wording and whether to extend it to collections need maintainer approval.
  The guide and specification do not present it as supported syntax. See
  [Draft PR #7](https://github.com/guide1212-blip/ViLok/pull/7).

- A candidate numeric-operations slice is on
  `work/numeric-operations-draft`: remainder, absolute value, smaller/larger,
  numeric/text conversion and full numeric expressions in comparisons. Its
  wording and edge cases remain open; the guide and specification do not
  present these operations as supported syntax. See
  [Draft PR #8](https://github.com/guide1212-blip/ViLok/pull/8).

- A candidate source-level task slice is on `work/task-source-draft`. Typed
  scalar inputs, private frames, return expressions and assignment calls are
  connected to the interpreter. Calls between tasks, zero-input tasks,
  procedures, collection inputs/results and recursion remain out of scope for
  this draft. See [the proposal](design/program-structure.md#source-level-draft-slice-not-approved).
  See also [Draft PR #10](https://github.com/guide1212-blip/ViLok/pull/10).

- Full numeric expressions are accepted as `repeat` counts on
  `work/repeat-expression-counts-draft`. They are evaluated once when the loop
  starts and must result in a whole number. This is a proposal, not yet part of
  the approved guide or specification. See
  [Draft PR #9](https://github.com/guide1212-blip/ViLok/pull/9).

- The bounded record foundation from PR #44 is still experimental. PR #52
  connected fixed-schema records to the parser and runner with proposed
  syntax, but the syntax is not approved language behavior. Its scope, limits,
  and open syntax questions are in [bounded-records.md](design/bounded-records.md).
- A parser-free, dependency-free static semantic checker prototype is on
  `work/static-semantic-checker`. It checks an in-memory typed representation
  only; its scope, type, result and recursion rules remain proposals. See
  [static-semantic-checker.md](design/static-semantic-checker.md).

## Waiting on Sajid

- The remaining version 1 wording, including site and secret permissions, file types and windows. The original [command draft](https://claude.ai/artifact/8jsLoR9ZGT3yhFmfWFFcMq) and four proposed programs are separate from this preview. The original draft files were stored in the Claude project under vilok-v1.
- Whether the file type check should be `if kind of photo is "picture"`.
- Whether yes/no literals should be `yes`/`no` or `true`/`false`, whether a
  bare boolean check such as `if ready` is accepted, and whether boolean
  list/record values are in scope. The draft implementation is documented in
  [data-model.md](design/data-model.md#yes-no-values-and-expressions-open-proposal).
- Whether optional scalar type annotations should use `set name as type to
  value`, and whether the first version should annotate lists or records.
- List iteration and empty-list construction remain undecided, as do language questions 11 and 13 to 15 in [decisions-needed.md](design/decisions-needed.md). Questions 1 to 7 are built as 0.3. Questions 8, 9, 10's initial list slice and 12 are decided in [decisions.md](decisions.md).
- Whether to bump the package version from 0.2.0 to 0.3 and publish a release.

## Work outside main

Check [open PRs](https://github.com/sazid63/ViLok/pulls) and the latest session handoff before starting overlapping work. The previously reported starter-kit, diagnostics, website and playground branches are merged. Website and playground QA is part of main; check open PRs before editing those areas.

## Next

- Review the draft `for each` syntax and its loop-variable scope and list-mutation rules in [bounded-lists.md](design/bounded-lists.md). The source syntax is not approved.
- Review the yes/no syntax and semantics in [data-model.md](design/data-model.md#yes-no-values-and-expressions-open-proposal) before treating it as stable.
- Measure the [input budget test profile](design/input-limits.md) before choosing runner defaults. No fixed language-wide input size was adopted.
- Before release, verify that the [license text](../LICENSE) and Cargo metadata are included in release packages. Follow the [release checklist](release-checklist.md).
- Try the quiz and shopping program with first-time users. Check whether they can change the question and fix a mistake using the error message.
- Add `for each` after its scope and mutation rules are approved. Build and test the [five file permissions](design/permission-language.md) from question 12 before enabling file commands. Internet access also needs separate checks. Simple windows are still planned.

## Current limits

The number range, lowercase name rules, list caps, depth of 32 blocks and 32 brackets, and one million steps are current implementation limits. There are no list loops, reusable functions, file commands or windows yet.

## Language feature status

| Feature | Syntax | Normal interpreter | Native/WASM | PR |
| --- | --- | --- | --- | --- |
| Bounded lists: literal, length, read, append, remove, replace | `list of`, `length of`, `item N of`, `add`, `remove item N`, `replace item N` | Implemented | Shared Rust engine; native and WASM | [sazid63/ViLok#51](https://github.com/sazid63/ViLok/pull/51) |
| Bounded records | Proposal: `set product to record`, `field of product`, `set field of product to value` | Experimental source integration in main; syntax not approved | Shared Rust engine; native and WASM builds pass | [sazid63/ViLok#52](https://github.com/sazid63/ViLok/pull/52) |
| List iteration | Proposal: `for each name in list`, `end for` | Implemented on draft branch; syntax and mutation rules not approved | Shared Rust engine; native tests and WASM/browser builds pass | [Draft PR #4](https://github.com/guide1212-blip/ViLok/pull/4), stacked on record PR #3 |
| Yes/no values and expressions | Proposal: `yes`/`no`, `not`, `and`, `or` | Implemented on draft branch; literal spelling, bare checks and container scope remain open | Shared Rust engine; native/WASM validation passes | [Draft PR #6](https://github.com/guide1212-blip/ViLok/pull/6), stacked on PR #4 |
| Explicit scalar types | Proposal: `set name as text/number/boolean to value` | Implemented on draft branch; optional annotation scope remains open | Shared Rust engine; native/WASM validation passes | [Draft PR #7](https://github.com/guide1212-blip/ViLok/pull/7) |
| Numeric operations | Proposal: `remainder of`, `absolute value of`, `smaller/larger of`, `number/text from` | Implemented on draft branch; wording and edge cases need review | Shared Rust decimal core; native/WASM validation passes | [Draft PR #8](https://github.com/guide1212-blip/ViLok/pull/8) |
| Repeat-count expressions | Proposal: `repeat numeric_expression times` | Implemented on draft branch; extension needs review | Shared Rust engine; native/WASM validation passes | [Draft PR #9](https://github.com/guide1212-blip/ViLok/pull/9) |
| Bounded tasks and returns | Proposal: typed scalar inputs, `give back`, and `set result to task using inputs` | Source-level draft implemented; semantics and scope need review | Shared Rust engine; native/WASM validation passes | [Draft PR #10](https://github.com/guide1212-blip/ViLok/pull/10) |
| Structured failures | None approved | Internal Rust foundation only | Not exposed | #43 |
