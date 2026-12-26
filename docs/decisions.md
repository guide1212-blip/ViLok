# Decisions

## How to use this file

- Read this file before any design or build work.
- Only Sajid settles an open question. Do not record a suggestion or an assumption as a decision.
- When Sajid makes a decision, add it under "Decided" using the entry template, and remove or narrow the matching open question.
- If Sajid changes a decision, add a new entry that says which earlier one it replaces.

## Decided

Sajid made the original 20 decisions on 2026-12-25. The write-up is at https://claude.ai/artifact/WsA1VVN2fan8WhqcLJUar9

### What it is for

- **Who writes it:** AI and beginners, equally. Every feature must be easy to read and easy to type.
- **What people build first:** scripts that automate chores and desktop apps with windows. Web apps and games are not included for now.
- **Version 1 scope:** scripts plus very simple windows with text, input boxes and buttons.
- **Main reason to pick ViLok over AI-written Python:** "You can read what AI wrote". Clarity wins, so a powerful but hard-to-read feature stays out.

### How the language looks

- **Wording:** the grammar is strict, with one exact way to say each thing. Errors suggest the right wording.
- **Blocks:** they end with closing words (`end if`, `end for`), not with spacing alone or curly brackets.
- **Storing values:** `set price to 20`, changed with `set price to price + 5`. Lines start with a verb, and `is` only checks.
- **Text and numbers:** a program says what it expects (`ask for a number`), ViLok asks again on bad input, and mixing text and numbers is an error.
- **When a step fails mid-run:** ViLok stops and explains in plain English what failed, what was already done and how to fix it. A program can opt in to skipping failures.

### How it keeps people safe

- **What "secure" means:** a program lists the files, sites and secrets it needs in plain English, and ViLok blocks everything else.
- **Permission prompts:** one approval screen before the first run, plus a second check before risky steps (deleting, overwriting, sending files out).
- **Many risky steps in one run:** ViLok asks each time, and the person can answer yes, no, or yes to all for this run.
- **Broad permissions:** "everywhere" is allowed, but with a loud red warning, and the person must type yes.
- **Who can add add-ons:** other people's add-ons are allowed only from a small list that Sajid has reviewed and approved.
- **What add-ons are written in:** only ViLok, so the same permission checks apply to them.

### How it works

- **Engine:** ViLok has its own engine (an interpreter, the program that reads and runs ViLok code), shipped as one download for Windows, macOS and Linux. Every file or internet request goes through its permission check.
- **Engine language:** Rust. ViLok stays its own language and users never see Rust.
- **Running programs in version 1:** from the terminal with any editor (`vilok run tidy.vilok` was the example). The optional [editor extension](../editors/vscode/README.md) and [browser playground](../playground/README.md) are also available in the repository.
- **Teaching AI:** AI learns ViLok from a one-page guide plus a check command it can run to find and fix its own mistakes. The language must stay small enough for one page.
- **Licence:** GPL. Others can reuse ViLok, but anyone who gives out a changed version must share its code.

### Sketch program (not final wording)

This sketch shows the decisions together. **The exact wording is not final**, so do not treat it as the specification.

```text
allow reading files in "Downloads"
allow moving files to "Pictures"

set moved to 0
for each file in "Downloads"
    if the file is a picture
        move the file to "Pictures"
        set moved to moved + 1
    end if
end for
show moved
```

### Start with the confirmed set commands

- Date: 2026-12-26
- Decision: Sajid approved building the confirmed subset now, starting with `set price to 20` and `set price to price + 5`.
- Why: These examples already have agreed wording.
- What was ruled out: Treating the rest of the draft as approved. The first build's limits on numbers and names are temporary.

### Interactive scripts, choices and repeats

- Date: 2026-12-26
- Decision: Sajid approved `show "Hello"`, `ask for text as name`, `ask for a number as age`, `if age is 18` with `otherwise` and `end if`, and `repeat 3 times` with `end repeat`.
- Why: Programs should read like plain English and be easy to pick up.
- What was ruled out: No decision was made on the other draft commands.

### Wording for ViLok 0.3

- Date: 2026-12-26
- Decision: Sajid approved the recommended answers to questions 1 to 7 in [decisions-needed.md](design/decisions-needed.md), as detailed in [build-0.3.md](design/build-0.3.md):
  1. Comparisons use words: `is not`, `is more than`, `is less than`, `is at least` and `is at most`. The ordering words work on numbers only.
  2. A condition joins full comparisons with `and` or with `or`, never both in one `if`.
  3. Maths uses `-` and `*` next to `+`. A line with different signs needs brackets, like `price + (price * tax)`. `/` waits for decimals.
  4. `-3` (minus touching the number) is a negative number. `ask for a number` accepts negatives.
  5. Names are lowercase letters with `_` only between letters, like `add_tax`. Command and joining words are reserved. `a` stays usable as a name.
  6. `with` joins values into text with one space, in `show` and `set`: `show "Total:" with total`.
  7. A line starting with `note` is a note that ViLok skips.
- Why: These are small wording choices with no new dependencies, and they unblock most beginner programs.
- What was ruled out: Symbol comparisons (`>`, `==`), mixing `and` with `or`, normal maths order without brackets, word maths (`minus`, `times`), `+` on text, `#` for notes, and capital letters in names.

### Input size policy

- Date: 2026-12-26
- Decision: Sajid declined fixed language-wide input limits. The [input design](design/input-limits.md) separates program size from host resources. The runner can set adjustable budgets for source, one answer and all answers. Stop on excess without truncation. Default values still need measurements.
- Why: A larger project should be able to move to a more capable host without rewriting its code.
- What was ruled out: A permanent 1 MiB program ceiling, silent truncation and allowing a script to override the host.

### Decimal arithmetic

- Date: 2026-12-26
- Decision: Sajid delegated questions 8 and 9. For a release after 0.3, use one number type with exact base-ten literals, addition, subtraction and multiplication within its supported range. Use `/` for division. Round quotients to at most ten decimal places by default. Use `round x to 2 places` for explicit rounding. Ties go away from zero in both operations. Division by zero stops before assigning the result.
- Why: This gives predictable money calculations and a useful answer to `7 / 2`. See [examples and trade-offs](design/arithmetic.md).
- What was ruled out: Silent whole-number division, binary floating point for money and adding decimal dependencies to 0.3. Storage choices and display formatting remain open.

### Bounded list source syntax

- Date: 2026-12-26
- Decision: Use comma-separated literals (`set fruits to list of "apple", "banana"`), `length of fruits`, one-based `item 1 of fruits`, `add "orange" to fruits`, `remove item 2 from fruits`, and `replace item 1 of fruits with "pear"`. Lists hold one kind of scalar value, cannot contain other lists, preserve insertion order and allow duplicates. An invalid index reports an error; it never wraps. A list variable cannot be copied to another name.
- Why: This exposes the existing bounded list foundation through ordinary source while keeping indexing consistent and list updates predictable.
- What was ruled out: The earlier `an empty list` / `count of` / remove-by-value wording is not part of this slice. Empty-list construction, insertion, iteration, list equality and mutable aliasing remain undecided and unavailable.

### File access

- Date: 2026-12-26
- Decision: Sajid delegated question 12. Adopt separate reading, creating, changing, moving and deleting grants. The first implementation will use per-run approval. Default to home subfolders and let the user explicitly choose another root. Enforce each grant on actual targets, including both ends of moves. Keep the existing separate warning for `everywhere`. Require trusted confirmation for risky actions and refuse those actions when unattended.
- Why: Moving and deleting have different consequences. Users can work on external drives without giving scripts access to unrelated folders.
- What was ruled out: Merging moves and deletes into “removing”, silent overwrites and approval through scripted input. [The permission flow](design/permission-language.md) must be tested before file commands are enabled.

### Project license

- Date: 2026-12-26
- Decision: The repository owner recorded `GPL-3.0-or-later` for ViLok in [issue #8](https://github.com/sazid63/ViLok/issues/8#issuecomment-8074646840). Programs written in ViLok belong to their authors.
- Why: This settles the version of the original GPL choice and distinguishes ViLok from the programs people create with it.
- Implementation: The [license text](../LICENSE) and Cargo package metadata record this choice. Verify that release packages carry the license before distribution.

## Open questions

- The full list of commands in version 1. A draft exists and is waiting for Sajid's approval: https://claude.ai/artifact/8jsLoR9ZGT3yhFmfWFFcMq
- Whether to approve the draft list-loop syntax, scope and mutation rules in [bounded-lists.md](design/bounded-lists.md#draft-for-each-source-proposal). The implementation remains a proposal until Sajid decides.
- The remaining permission details include saved grants, deletion recovery, websites and secrets.
- How a program describes a window and its buttons. A draft exists and is waiting for Sajid's approval.
- The remaining list iteration and empty-list choices, question 11 and questions 13–15 in [decisions needed](design/decisions-needed.md) are unresolved.
- Record construction, field access and mutation syntax are proposed in [bounded-records.md](design/bounded-records.md); the field-first `field of record` wording and fixed-schema rules need approval.
- Task semantics remain proposals. Open choices, including recursion, input mutability, returns, type checking and host-selected depth/work limits, are tracked in [program structure](design/program-structure.md#experimental-rust-foundation-not-language-behavior). The experimental Rust call-frame API and [static semantic checker](design/static-semantic-checker.md) are not approved language decisions.

## Weak spots to watch

These are Claude's observations, not Sajid's decisions.

- **The terminal may put off beginners.** Sajid wants anyone to pick ViLok up, but version 1 starts in a terminal. It needs a very gentle getting-started guide.
- **Broad access weakens the safety promise.** People may type yes without thinking. The warning should name what could go wrong, not just ask "are you sure".
- **Reviewing add-ons takes Sajid's time.** Every update needs checking too, not just the first version.
- **The GPL could worry users.** The README should say clearly that programs people write in ViLok belong to them.

## Entry template

```markdown
### Short title of the decision

- Date: YYYY-MM-DD
- Decision:
- Why:
- What was ruled out:
```
