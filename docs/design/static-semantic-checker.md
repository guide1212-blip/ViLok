# Static semantic checker: experimental Rust API

**Status: proposal plus an in-memory Rust prototype.** This does not approve
task, list, record or checker language behavior. `src/checker.rs` is not
connected to the parser, interpreter, terminal, WebAssembly, examples or active
syntax. It accepts only a synthetic Rust representation and does not read or
write files, start a process, use the network or access secrets.

## What it checks

The checker accepts a small typed program made from main statements, task
signatures, lexical blocks and typed expressions. It checks:

- duplicate task definitions, duplicate parameters and duplicate names in one
  scope;
- task-name conflicts with names declared in the main program;
- private task scopes and lexical name lookup inside nested blocks;
- undefined values and task calls;
- positional argument count and kind, assignment kind and return kind;
- whether a value-returning task has a final return, and whether a no-result
  task is used as a value;
- recursive task call cycles when the caller opts into the
  `RejectCyclesExperimentally` policy.

`ValueKind` distinguishes text, whole numbers, exact decimals, yes/no values,
lists by their item kind, and records by an in-memory layout ID. This is a
bridge shape for experiments, not a complete language type system: the
prototype does not validate record fields, list operations, arithmetic
expressions, control flow, or that a record ID names a declared schema.
Existing task, list and record runtime APIs retain their own checks.

## Example diagnostics

These are checker diagnostics, not accepted ViLok source syntax:

| Problem in the in-memory representation | Example message |
| --- | --- |
| An input has the wrong kind | `Input 'amount' for task 'double' must be a whole number, not text.` |
| A task name is missing | `Task 'paint' does not exist. Check the task name.` |
| A value is missing | `There is no value named 'amount' in this scope. Check the spelling.` |
| A task call has the wrong number of inputs | `Task 'double' needs 1 input, but this call supplies 2 inputs.` |
| An assignment changes kind | `The name 'total' must stay a whole number, not text.` |
| An experimental non-recursive check finds a cycle | `Task call cycle found: first calls second calls first. Recursive tasks are an experimental language choice.` |

Exact wording and whether these errors map into the future structured-failure
API still need review. The representation has no source locations, so current
messages do not include line numbers.

## Explicit choices, awaiting Sajid

1. **Recursion:** `Allow` leaves the language rule open. The opt-in
   `RejectCyclesExperimentally` check is a prototype only; it is not a final
   rule or the default. If recursion is allowed, the host still needs a
   reviewed runtime depth limit.
2. **Shadowing:** the default allows a nested block to reuse a parent
   variable's name; `RejectOuter` rejects it. A duplicate in the same scope is
   always an error. A task has a private root scope: it cannot read main
   variables, and task-local names can match main names. Whether a task local
   may reuse an input name remains undecided; this prototype treats parameters
   and root locals as the same scope, so that is a duplicate.
3. **Task results:** the representation supports either a result kind or no
   result, positional inputs only, and one final top-level return. Whether
   these choices match the language and how every control-flow path proves a
   result remain open.
4. **Kinds:** the prototype separates whole numbers from exact decimals and
   carries list item kinds and record layout IDs. The language's number model,
   yes/no values, list homogeneity and record type identity still need their
   own approval. It does not infer kinds from expressions or constrain the
   same value across all control-flow paths.
5. **Limits:** current defaults are prototype ceilings, not language-wide
   restrictions. `CheckerLimits` makes task count, binding count, statement
   count, call arguments, call sites, name bytes, lexical depth, call depth,
   graph visits and diagnostic count explicit and adjustable by the host.
   The non-recursive checker walks the call graph iteratively.
6. **Diagnostics:** ordering follows deterministic discovery: task definition
   scan; main statements in order; task statements in definition order; then
   call-graph traversal. There are no source spans or localization yet.
7. **Error handling:** static errors stop checking the represented program;
   they cannot be handled by a future `try`. How richer diagnostics relate to
   [`failure.rs`](../../src/failure.rs) and its malformed-program category is
   open.

## Resource bounds and failure behavior

The checker counts inspected tasks, declarations/parameters, statements,
argument values, call sites, graph edges and UTF-8 name bytes with checked
arithmetic. It reports the configured ceiling rather than wrapping counters.
Nested scopes and call graphs use explicit stacks, so input nesting does not
consume the Rust call stack. Graph visits and active path depth are separately
bounded. A limit or allocation failure stops the check and returns a
diagnostic; it does not return a success-shaped partial report.

The caller's `Program` is borrowed immutably. A failed check therefore cannot
change declarations, values or call bodies. The checker itself executes no
task and has no host capabilities. These limits are safeguards for this
prototype, not a sandbox for arbitrary Rust code or a guarantee against every
process-wide allocation failure. `CheckReport::is_valid` is false whenever a
resource ceiling stops the pass; `CheckCompletion` also makes an incomplete
pass distinguishable from a fully inspected program. A recursive graph allowed
by the experimental policy still needs a runtime call-depth limit.

## Possible connection to the interpreter

Today `engine::check` delegates parsing and type checks to
`src/engine/parser.rs`, producing a private `engine::Program` that
`src/engine.rs` runs. To connect a future checker without changing approved
syntax:

1. Wait for Sajid to settle task, list and record wording and semantics.
2. Extend the parser to preserve declarations, scopes, task signatures and
   expression kinds in its parsed representation. Keep today's interpreter
   path and syntax unchanged until those language decisions are approved.
3. Lower the parser's representation into this checker-only shape (or replace
   it with a source-located shared representation), then run semantic checks
   before constructing executable steps.
4. Map its diagnostics to source spans and plain-English check output.
   Malformed static programs should remain uncatchable; runtime task, list and
   record APIs must keep checking arity, kinds and their own budgets as a
   second boundary.
5. If structured failures are approved, map checker diagnostics to a
   malformed-program failure without losing their precise diagnostic code,
   source location or beginner-facing hint.

This plan does not call the existing interpreter or runtime APIs from the
checker and does not wire either direction. The current interpreter has only
text and whole-number values; experimental task, list and record cores remain
separate Rust APIs. Any lowering must preserve their isolation, bounded
accounting and failure atomicity rather than treating the checker as a
replacement for runtime validation.

## Tests and boundaries

The unit tests use only in-memory synthetic programs. They cover valid and
invalid task graphs, forward references, private and nested scopes, both
shadowing choices, task/variable collisions, undefined names and calls,
argument counts and kinds, return and assignment kinds, self and mutual
recursion, graph and program limits, stable diagnostic ordering, and
unchanged input state after errors.

No parser, CLI or WebAssembly behavior changes. No JavaScript/TypeScript,
unsafe Rust, dependency, file, network, shell or secret access is added.
