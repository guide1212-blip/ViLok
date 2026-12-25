# ViLok Documentation

Find the right guide for what you are doing.

## Beginners
- [Browser playground](../playground/README.md) — run the Rust interpreter locally in a browser using WebAssembly.
- [One-page language guide](guide.md) — learn all current ViLok commands on one page.
- [Installation guide](installation.md) — download or build ViLok on Windows, macOS, and Linux.
- [Troubleshooting](troubleshooting.md) — plain-English fixes for common mistakes and errors.

## AI-assisted developers ("vibe coders")
- [One-page language guide](guide.md) — compact enough to paste into any AI prompt.
- [Troubleshooting](troubleshooting.md) — exact error messages and fixes for `vilok check`.
- [VS Code / Antigravity / Cursor extension](../editors/vscode/README.md) — syntax highlighting and 12 snippets.
- [AI generation rules](design/ai-generation-rules.md) — common AI mistakes, a prompt template and evaluation tasks.

## Experienced programmers
- [Design decisions](decisions.md) — agreed language philosophy, safety model, and open questions.
- [Current state](state.md) — what works today and what is waiting on Sajid.
- [Developer experience audit](developer-experience-audit.md) — friction review across five user groups.
- [Beginner review](beginner-review.md) — Claude's review of syntax friction for first-timers.
- [Language proposals](language-proposals.md) — draft ideas awaiting Sajid's decisions.
- [Specification](specification.md) — exactly what the 0.3 language rules do, with a grammar.
- [Design documents](design/README.md) — proposals for the rest of the language and the [decisions needed](design/decisions-needed.md).

## Contributors and release maintainers
- [Developer portal](../website/README.md) — generate the static website and preview the embedded playground.
- [Approved 0.3 build plan](design/build-0.3.md) — planned grammar and implementation order.
- [0.3 model patch diagnostic](benchmarks/vilok-0.3-patch-evaluation/README.md) - frozen baseline, acceptance harness, verified applicability results and limitations.
- [Contributor guide](../CONTRIBUTING.md) — local setup, checks, and pull request workflow.
- [Release checklist](release-checklist.md) — metrics, security review, packaging, and release notes template.
- [Security testing](security-testing.md) — budgets, permission policy tests, measured performance and limitations.
- [Threat model](design/threat-model.md) — what is protected now, trust boundaries and path safety rules.
- [Read-only capability proof](design/read-only-capability-proof.md) — isolated read-only policy proof, threat matrix and comparison.
- [AI contributor rules](../AGENTS.md) — shared workflow for coding assistants.

## Editor users
- [VS Code, Antigravity, and Cursor extension](../editors/vscode/README.md) — manual installation, testing, and snippet list.

## Building from source
- [Installation guide](installation.md) — Rust build commands and portable packaging scripts for Windows, Linux, and macOS.
