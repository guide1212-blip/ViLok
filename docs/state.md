# Current state

Last checked against main at `8c93f92` on 2026-12-26. Replace old facts when the project changes.

## Shared work

Use the [ViLok board](https://github.com/users/sazid63/projects/2/views/1) and linked issues for current assignments and handoffs. Follow [CONTRIBUTING.md](../CONTRIBUTING.md) and [AGENTS.md](../AGENTS.md). The latest issue comment and pull request track ongoing work.

## Working now

- ViLok 0.2.0 is a terminal preview written in Rust. The source and project harness are on GitHub on main.
- Programs store text and non-negative whole numbers, add two numbers, show results, ask questions, compare for equality and repeat steps.
- The checker examines all paths before a program runs. Wrong number answers get another try. The runner stops on overflow or closed input.
- See [the current guide](guide.md), [the quiz](../examples/quiz.vilok) and [the shopping total](../examples/shopping.vilok). These examples run. The older Claude draft covers more features.
- The [playground](../playground/README.md) runs the same Rust interpreter as WebAssembly in a worker. Enter answers in **Input lines** before pressing Run. The browser caps output at 256 KiB.
- The [website](../website/README.md) builds locally with the playground embedded. The [installation guide](installation.md) covers Windows and Unix packaging. The [experimental editor extension](../editors/vscode/README.md) includes highlighting and 12 snippets. A merged build does not establish that a release or live site has been published.
- The merged Rust suite has 26 tests (20 engine and 6 terminal). GitHub Actions checks Rust on Windows, macOS and Linux. Run the [browser checks](../CONTRIBUTING.md#browser-checks) separately.
- [specification.md](specification.md) describes exactly what 0.2.0 does. Proposals for the rest of the language are in [design/](design/README.md).
- Scripts cannot access files, websites, secrets or the shell. Only the runner reads the program selected by the user.

- On branch `work/host-budget-permissions` (not merged), the host budget layer bounds source, one answer, all answers and output, and an isolated default-deny permission model is tested with a simulated file system. Real file commands remain disabled. See the [threat model](design/threat-model.md) and [security testing notes](security-testing.md).

## Waiting on Sajid

- The remaining version 1 wording, including site and secret permissions, file types and windows. The original [command draft](https://claude.ai/artifact/8jsLoR9ZGT3yhFmfWFFcMq) and four proposed programs are separate from this preview. The original draft files were stored in the Claude project under vilok-v1.
- Whether the file type check should be `if kind of photo is "picture"`.
- Language questions 10, 11 and 13 to 15 in [decisions-needed.md](design/decisions-needed.md). Questions 1 to 7 are for 0.3. Questions 8 and 9 are [decided for later](design/arithmetic.md).

## Work outside main

Check [open PRs](https://github.com/sazid63/ViLok/pulls) and the latest session handoff before starting overlapping work.

| Work | Reported base | Reported local head |
| --- | --- | --- |
| Starter kit, three examples, first steps and example tests | `0a3ac56` | `3505722` on `work/starter-kit` |
| Diagnostics, reading tracker, AI quickstart and tests | `2a0afd7` | `0b723b9` on `work/ai-learning-improvements` |

Copilot reported 50 passing tests in a combined Linux checkout. This includes unmerged work. Check for a newer combined patch before recovering the two components. Apply only one version of each change, then retest in a clean checkout. Verify the new guides and examples are tracked.

Website and playground QA has a separate worktree on `work/website-quality-and-polish`. Check its status before editing those areas. A static build does not verify an interactive browser session.

## Next

- Review pending engine patches before implementing the [approved 0.3 plan](design/build-0.3.md). Start with names and notes, then arithmetic and brackets, text joining with `with`, then comparisons and conditions. Update the guide and tests as each part lands.
- Measure the [input budget test profile](design/input-limits.md) before choosing runner defaults. No fixed language-wide input size was adopted.
- Before release, add the license text and Cargo metadata for the [recorded license choice](decisions.md#project-license). Follow the [release checklist](release-checklist.md).
- Try the quiz and shopping program with first-time users. Check whether they can change the question and fix a mistake using the error message.
- Settle decimal storage and formatting before implementing division after 0.3. Lists are still a proposal.
- Build and test the [five file permissions](design/permission-language.md) from question 12 before enabling file commands. Internet access also needs separate checks. Simple windows are still planned.

## Current limits

The number range, name rules, depth of 32 blocks and one million steps are temporary implementation limits. There are no decimals, lists, reusable functions, file commands or windows yet.
