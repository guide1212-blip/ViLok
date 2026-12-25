# ViLok design documents

Everything in this folder is a **proposal** waiting for Sajid, except what [decisions.md](../decisions.md) records as approved (including the 0.3 wording and later arithmetic). What's decided lives only in [decisions.md](../decisions.md). What works today is in [specification.md](../specification.md) and the one-page [guide](../guide.md).

## Start here

1. [Decisions needed](decisions-needed.md): the 15 questions to answer first.
2. [Roadmap](language-roadmap.md): what belongs in version 1 and what waits.

## Documents

| Document | What it covers |
| --- | --- |
| [Language consistency](language-consistency.md) | Where today's wording and earlier proposals disagree, and fixes |
| [Input sizes](input-limits.md) | Configurable budgets, UTF-8 and oversized answers |
| [Threat model](threat-model.md) | Assets, trust boundaries, enforced limits and path safety before file commands |
| [Arithmetic](arithmetic.md) | Approved operations, rounding, money and zero divisors |
| [Exact decimals](exact-decimals.md) | Experimental decimal module, options, measurements and open choices |
| [Data model](data-model.md) | Numbers, text, yes/no, lists, records |
| [Bounded records](bounded-records.md) | Experimental internal record API, fixed and flexible layouts, resource limits |
| [Program structure](program-structure.md) | Notes, tasks, private names, several files, add-ons |
| [Error handling](error-handling.md) | Message shape, `try` / `otherwise`, when to retry |
| [Structured failure](structured-failure.md) | Failure classes, `try`/`otherwise` semantics and the engine-integration path |
| [Permission language](permission-language.md) | `allow` lines, approval screens, risky steps |
| [Read-only capability proof](read-only-capability-proof.md) | Strengthened policy, threat matrix, native Windows evidence, comparison and go/no-go criteria |
| [Desktop apps](desktop-apps.md) | Windows, boxes, buttons, `when` |
| [AI generation rules](ai-generation-rules.md) | Rules, common mistakes and evaluation tasks for AI-written ViLok |
| [Roadmap](language-roadmap.md) | Feature scores and build order |
| [Decisions needed](decisions-needed.md) | Questions and recorded outcomes |
| [Build plan for 0.3](build-0.3.md) | Exact grammar, rules, messages and tests if decisions 1 to 7 are approved |

Earlier work: [beginner review](../beginner-review.md) and [language proposals](../language-proposals.md). Where these documents differ, the newer one in this folder wins: `with` replaces the review's `show ... and ...`, and names may use `_`.

## Shared vocabulary

Every document uses these words. Each has one meaning.

| Word | Meaning |
| --- | --- |
| `set ... to` | Store a value (decided) |
| `is` | Check, only in conditions (decided) |
| `otherwise` | The other path, in `if` and `try` |
| `end ...` | Close a block (decided) |
| `with` | Join values into text |
| `of` | A part of a value: `count of`, `kind of`, `amount of` |
| `using` | Inputs to a task |
| `add` / `remove` | List items only |
| `allow` | A permission line, only at the top |
| `note` | A line ViLok skips |

## Checks done on this package

- Every example of current behavior was run on the 0.2.0 interpreter. Proposed syntax was not run, because it doesn't exist yet.
- No proposal changes a decided rule. Where the decided sketch's wording is replaced (`the file`, `is a picture`), the sketch is itself marked "not final wording".
- Proposed features are never described as working.
