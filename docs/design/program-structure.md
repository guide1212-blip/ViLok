# Program structure and reuse

Proposal, not decided. Builds on the `task` idea in [language-proposals.md](../language-proposals.md#4-reusable-instructions). Uses lowercase names with `_` from the [consistency review](language-consistency.md).

## How a program grows

**10 lines.** Straight steps, as today. Nothing new to learn.

**50 lines.** Notes and tasks. Notes say why; tasks give a group of steps a name.

```text
note Works out the bill for a table and splits it.
show "How much was the bill?"
ask for a number as bill
show "How many people?"
ask for a number as people
set per_person to split_bill using bill and people
show "Each person pays" with per_person

task split_bill using total and people
    note Add a 10 percent tip before splitting.
    set tipped to total * 1.10
    set share to tipped / people
    round share to 2 places
    give back share
end task
```

**A few hundred lines.** Several files, each holding related tasks (later, see below).

## Notes

`note` followed by any words. ViLok skips the line. One word, verb-like, starts the line like every other command. `#` stays an error with the hint "Write 'note' at the start of a note." Notes can't go at the end of another line, so a note never hides part of a command.

## Tasks

### Beginner examples (proposals only)

These examples illustrate possible wording; they are **not approved ViLok
syntax**. The smaller source-level draft below is connected to the interpreter
for review.

```text
set doubled to double using 4
show doubled

task double using number
    set answer to number * 2
    give back answer
end task
```

```text
set greeting to greet using "Sam"
show greeting

task greet using name
    give back "Hello" with name
end task
```

### Source-level draft slice (not approved)

The `work/task-source-draft` branch connects a small, provisional task form to
the normal interpreter:

```text
set doubled to double using 4
show doubled

task double using amount as number
    give back amount * 2
end task
```

Inputs, when present, have explicit `text`, `number` or `boolean` kinds; a
task must end with a `give back` value of one of those scalar kinds.
Definitions go after the main steps, but calls can appear before a definition.
The checker validates task names, input count and kinds, return values, and
private task scopes before execution. Calls are assignments, not general
subexpressions. A task cannot call another task in this first slice; zero-input
tasks are supported, but no-result `do` calls, collections as inputs/results,
and recursion are not supported. Task-local values are discarded after return.
Each call, statement and return consumes the ordinary one-million-step run
budget, with at most 32 inputs and 256 values in a task frame.

These boundaries are implementation choices for review, not approved language
rules. The interpreter keeps caller values private; only the task's returned
scalar is assigned to the caller. Existing `show` and `ask` statements still
use the run's normal bounded input and output.

| Part | Wording |
| --- | --- |
| Define | `task name using a and b` ... `end task` |
| No inputs | `task say_hello` ... `end task` |
| Give a result | `give back value` as the last line |
| Use a result | `set x to name using 1 and 2` |
| Run without a result | `do name using "Sam"` |

Rules:

- **Top level only.** A task can't be inside `if`, `repeat` or another task.
- **Main steps first, tasks after.** The checker reads the whole file, so a task can be used above where it's written. The guide shows this order so the program opens with what it does.
- **Inputs are copies.** Changing an input inside a task doesn't change the caller's value.
- **Private names.** A task sees only its inputs and the names it sets. The program can't see a task's names, and a task can't see or change the program's names. What a task changes is always visible at the line that uses it.
- **One way out.** `give back` is the last line. A task either always gives back or never does, and the checker matches that to `set` or `do`.
- **No calling itself.** A task can't use itself, directly or through other tasks. The checker finds the loop and names the tasks involved. This rules out runaway recursion without a depth limit, and beginners rarely need recursion. Lists and `for each` cover the usual cases.
- **Kinds stay fixed.** Each input's kind comes from how the task uses it. A call with the wrong kind is a check-time error.

### Experimental Rust foundation (not language behavior)

[`src/task.rs`](../../src/task.rs) provides an in-memory API only. It does not
parse or run the examples above. Rust-backed task definitions declare typed
parameters and a return kind; each invocation gets its own read-only inputs
and private locals. Calls return one value, and a child cannot read or change
its caller's locals. A failed child call discards that child's locals and
leaves the caller's locals unchanged. Work already charged remains charged.
Repeated calls with the same pure in-memory body and inputs produce the same
value.

The host supplies a maximum active call depth, work-unit budget and values per
frame. Entering any task costs one work unit; a task implementation explicitly
charges additional units for its work. This Rust API cannot meter arbitrary
work inside a host callback; a future interpreter must charge each instruction
and iteration, and the API is not a sandbox for untrusted Rust code. Argument
arity and kinds are checked before entering a frame. The API allows recursive
calls only up to its runtime depth limit; whether the language checker should
instead reject recursion is still open. Text/number/decimal values are
supported by the Rust API, not approved task syntax.

### Experimental static checker (not language behavior)

[`src/checker.rs`](../../src/checker.rs) checks a typed in-memory program
representation, including private scopes, task signatures, calls, return
kinds and bounded call-graph traversal. Nested-block shadowing and the optional
non-recursive graph check are explicit experiments; neither decides the
language rule. It is not wired to the parser or interpreter and does not
replace the runtime checks in `src/task.rs`. Its design, beginner-facing
diagnostic examples, limits and possible interpreter connection are in
[static-semantic-checker.md](static-semantic-checker.md).

Open decisions for Sajid:

- Should the language reject recursive task graphs, or allow recursion under
  a host-selected depth limit?
- Should task inputs be immutable, and are locals allowed to reuse an input's
  name?
- Should calls accept only positional inputs, or also named inputs?
- Must every task return a value, or should tasks without a result be allowed?
- Should the checker prove parameter and return kinds before execution, with
  runtime checks retained as a safety boundary?
- What counts as one work unit, and what are the host defaults for call depth,
  work and frame values?
- Which value kinds are allowed for task inputs, locals and results?
- On failure, should a caller be allowed to handle a failed task call? The
  experimental API permits a Rust-backed caller to inspect the error; charged
  work is never refunded.

## Names that can't clash

- A task name can't match a command word, another task or a name in the main steps.
- Inside a task, a name can match one outside it. They are separate, and the checker says so only if it causes an error.

## Several files (after version 1)

```text
use tasks from "money.vilok"
```

- The file must sit next to the program or in a folder under it. No `..`, no full paths, no web addresses.
- A used file may contain only tasks and notes. No main steps, no `allow` lines and no `use` lines of its own in the first version, so there's no chain of files to follow.
- Tasks from it get no permissions of their own. A task that touches files can only do what the main program's `allow` lines granted ([permissions](permission-language.md)).
- Two files with the same task name is an error naming both files.
- `vilok check` lists every used file, so a reader knows what else runs.

## Trusted add-ons

Add-ons are other people's files of tasks, written in ViLok and taken only from Sajid's reviewed list (**decided**). They load with the same `use` line, plus the approved name: `use tasks from addon "dates"`. They follow the same rules as local files and show up on the approval screen.

## Version 1 or later

| Feature | When |
| --- | --- |
| `note` | Version 1. Tiny, and AI-written code needs it |
| Tasks with inputs and `give back` | Shortly after version 1. Windows work without them (see [desktop apps](desktop-apps.md)) |
| `use tasks from` | Later |
| Add-ons | Later, after `use` and permissions |
| Classes, inheritance, decorators, macros, generics | Excluded. Records and tasks cover what beginners build |
