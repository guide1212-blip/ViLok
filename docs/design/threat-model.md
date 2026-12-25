# Threat model for running ViLok code

This document explains what ViLok currently protects, what is still a proposal, and how the safety checks work. It is for beginner users and for maintainers. The [input size policy](../decisions.md#input-size-policy) and the [file access decision](../decisions.md#file-access) are already recorded by Sajid. The permission model here is a pure simulation and does **not** enable real file, website or shell commands. A separate read-only capability proof adds an isolated policy API and disposable-temp-root native checks on Windows; see [read-only capability proof](read-only-capability-proof.md).

## In plain words

ViLok runs small programs written by people or by AI. Some of those programs may be wrong, very large, or written by someone who wants to do harm. ViLok's current answer is:

1. **The program file is read with a size limit.** A huge file stops before it is parsed or run.
2. **Answers are read with a size limit.** A huge line stops cleanly. It is not cut short and then run.
3. **All answers in one run share a limit.** Blank lines and retry attempts count too.
4. **Output has a limit.** A short program with many repeats cannot flood the terminal or browser forever.
5. **Joined text has a limit.** A short loop cannot double one text value forever with `with`.
6. **A program cannot change these limits.** The person or host running ViLok sets them.
7. **A program cannot touch files, websites, secrets or the shell.** Those commands do not exist yet.

The next safety step is the permission model in `src/permission.rs`. It is tested only with a simulated file system. Its job is to prove the rules below before any real file operation is added:

- Everything is denied unless a person clearly approved it before the run started.
- Reading, creating, changing, moving and deleting are separate permissions.
- A move checks both the source and the destination.
- Creating a new file never replaces an old file.
- Deleting or replacing an existing file gets a second, trusted prompt during the run.
- Answers typed into the program can never approve anything.
- When nobody is available to approve, the answer is no.
- Approvals disappear when the run ends.

## Assets

| Asset | Why it matters |
| --- | --- |
| The person's files and folders | Changing, moving or deleting them can lose data |
| Answers typed into a prompt | People may type private text or secrets |
| Secrets in a keychain | Must never be shown by `show` or sent to the wrong site |
| CPU time, memory and the terminal or browser tab | A small program must not freeze or exhaust the machine |
| Trust in the permission screen | If approvals are vague or reused, people stop reading them |
| Other contributors' source and test data | Concurrent work must not be overwritten |

## Trust boundaries

| Zone | Trust | What can enter or leave |
| --- | --- | --- |
| Script source | Untrusted during a run, though checked first | Text only; no direct file, network, secret or shell access |
| Program answers (stdin / Input lines) | Untrusted data | Counted against budgets; never used as approval; never echoed in errors |
| Host budgets and trusted configuration | Trusted | Set before the run; not readable or changeable by the script |
| Trusted approval prompt | Trusted host UI | Separate from program input; returns allow, deny or same-scope batch for this run |
| Browser Web Worker and WASM | Untrusted script inside a sandbox | Receives source and answer bytes; no host file system or network imports |
| Add-ons and other scripts | Not supported yet | Must receive no grants of their own in the future design |

## Entry points

| Entry point | Input checked | Current protection |
| --- | --- | --- |
| `vilok check file.vilok` | `.vilok` file opened once | Bounded read, length check, UTF-8 check, parser limits |
| `vilok run file.vilok` | Source plus stdin answers | Same source checks; per-answer, total-answer and output limits |
| `vilok demo` | Built-in quiz and stdin | Same default run budgets |
| `engine::check_with_budgets` | Any Rust host caller's source | Length check before parsing |
| `Program::run_with_budgets` | Answer reader and output writer | Bounded answers, cumulative total, limited output, step limit |
| `web-ui/src/ingress.rs`, `web-ui/src/worker.rs` and legacy `src/wasm.rs` | Browser source and Input lines | Rust pre-checks host UTF-16 text for UTF-8 byte sizes before allocation; rejects oversized values at UI and worker; shared native budgets; 256 KiB output cap |
| `src/permission.rs` (simulation only) | Declarations and script actions | Default deny, resolved-target scope checks, frozen program and root identity binding, link/mount/hard-link refusal, trusted approvals |
| `src/permission/read_only.rs` (isolated proof only) | Read-only folder requests and read actions | Read-only surface, no broad grant or write verbs, one-run grants; not connected to the interpreter |

## Threat cases and enforcement

| Threat | Example | Enforcement now |
| --- | --- | --- |
| Huge source | A 10 MB `.vilok` file | Bounded read stops after limit + 1 byte; check rejects excess before parsing or running |
| File grows after a metadata check | File is small when named, then grows | The file is opened once and read through the bounded reader; metadata size is not trusted |
| Oversized source ends in a split character | Multi-byte UTF-8 character crosses the limit | Excess is reported before UTF-8 decoding; no prefix runs |
| Invalid UTF-8 inside the limit | Binary bytes in a `.vilok` file | Rejected as invalid UTF-8 text before parsing |
| Huge answer | A 2 MB line typed at a prompt | Bounded reader stops near the per-answer limit; no partial value is stored; later steps do not run; the rest of the stream is not drained |
| CRLF and EOF answers | `12345\r\n` or a final line without `\n` | One LF or CRLF is excluded from the per-answer content limit; a final answer without a newline is accepted; EOF with no answer stops clearly |
| Malformed or excessive source | Unmatched quote, mixed `+` and `*` without brackets, 33 nested blocks or brackets, oversized number | Check rejects before any step runs. Long flat expressions and conditions are valid in 0.3, but source size, one million steps and output budgets still bound them |
| Negative repeat | `repeat -1 times` | Check accepts signed numbers in 0.3; the runner stops before the body with a clear error |
| Answer size counted in characters | 32,768 copies of `é` | Raw UTF-8 bytes are counted; 65,536 bytes fit, one more byte fails |
| Retries and blanks bypass the total | Invalid numbers or empty lines repeated | Every raw byte, line ending, blank answer and retry counts in the per-run total |
| Script raises its own budget | Script tries to set a limit | Budgets exist only in the trusted host API; the language has no command for them |
| Output amplification | A short loop prints a long text many times | Host output budget stops the run; browser still caps at 256 KiB; step limit remains one million |
| Text value growth | `set total to total with total` repeated in a loop | Host joined-text budget stops the join before it allocates over the limit; one literal is bounded by source size and an answer by the answer budget |
| Huge invalid retry output | Many bad answers each print a retry message | Output budget and total input budget both bound the run (measured: a 1.1 MB invalid stream hit the 8 MiB output cap before the 1 MiB input cap) |
| WASM allocates blindly | Browser receives 100 MB source or answers | Worker measures UTF-8 bytes without allocating and rejects excess before encoding; Rust allocation is capped; lengths are rechecked before copying and before Rust reads |
| Check mode reads answers | Input box has text while pressing Check | Check ignores the answer box, never encodes it and never prompts |
| Lexical path escape | `../Secrets/key.txt`, `/etc/passwd`, `C:/Windows`, `\\server\share`, `file:stream` | Rejected by the simulated path parser |
| Sibling prefix mistake | Grant for `Reports` used for `Reports-old` | Scope check compares path components of the resolved target, never string prefixes |
| Case or Unicode alias | Different case on Windows or macOS; decomposed `Café` | Resolved canonical components are compared with platform case rules; combining marks and direction controls are refused as uncertain Unicode |
| Symlink or junction escape | Link inside `Downloads` pointing to another folder | Simulation follows links, checks the real target's components against the grant, refuses loops, dangling links, device or UNC targets |
| Move only partly approved | Source approved, destination outside grant | A move grant must cover both resolved ends |
| Move replaces a file | Move over an existing destination | Move alone is refused; it also needs Change and a risky-step confirmation; refusal keeps both files |
| Create overwrites | Create at an existing name | Refused even with a Create grant; replacing uses Change and a prompt |
| Directory swap while a prompt is open | Another process replaces the folder with a link | Authorization records resolved targets, folder identity and mount; apply re-resolves and refuses if anything changed |
| Root or program changed during approval | Another process replaces the approved root, or edits the program while the prompt is open | The request binds frozen program bytes and host configuration; the run binds root object identity and mount before the prompt and rechecks after it |
| Prompt cancelled or closed | The person closes the prompt, input ends, or nobody is there | Cancellation, ended input and unattended runs deny; script input cannot approve |
| Mount crossing or hard-link alias | A mounted folder or a hard link points outside the grant | Mount crossings and multiply linked files are refused, including links created after approval; simulation and Windows native proof records are separate |
| Script input approves itself | Program prints “yes” or says it has permission | Approval is a separate trusted trait call; program input and declarations never call it |
| Unattended run guesses | No person is there to approve | Unattended approval refuses the first screen and every risky step |
| Approval reuse or widening | Second run, add-on or script asks for earlier grants | Grants and batch answers live only inside one run object; there is no global or saved store and no widening API |
| Broad access typed casually | “Everywhere” approved with one key | Broad reading requires an explicit typed-yes flag from the host; a normal allow does not pass |

## Real path security before a file backend

The current module resolves **simulated** paths. No real file handle is opened. A prefix comparison of path strings is never enough for real files. Before real file commands are enabled, the host backend must pass these checks on each operating system:

| Platform | Required checks |
| --- | --- |
| Windows | Anchored handles under an approved root; reject other drives, UNC and device paths, alternate data streams, reserved names, trailing dots or spaces; recheck junctions; treat a new drive as its own explicit root |
| macOS | Follow the actual volume and link targets; respect volume case and Unicode normalization; reject links or mounts to unapproved volumes; recheck after prompts |
| Linux | Open with directory-relative handles where possible; reject links and mount crossings outside the grant; detect a directory renamed or replaced while a prompt is open |
| All | Resolve actual targets not strings; allow only regular files for file reads and writes; stop on uncertainty instead of falling back; check no file changed on every refusal |

The simulation tests prove the policy and refusal order first. The [read-only capability proof](read-only-capability-proof.md) records the first real OS handle evidence on Windows only, with cap-std 4.0.3 and a minimal native adapter. Linux and macOS native tests, trusted host prompts and a production adapter remain to be built. File, website, secret and shell commands remain disabled, and the public language is not sandboxed yet.

## Limits supported now and future work

Supported by the host budget layer (defaults are a measured test profile, not language rules):

| Limit | Default | Notes |
| --- | ---: | --- |
| Source bytes | 1,048,576 | Includes BOM and line endings; applies in check and run |
| One answer | 65,536 | UTF-8 content excluding one LF or CRLF |
| All answers in one run | 1,048,576 | Raw bytes including endings, blanks and retries; resets per run |
| Output bytes | 8,388,608 | Terminal default; browser worker keeps its 256 KiB cap |
| Joined text value | 1,048,576 | Largest text built by joining values with spaces; source literals and answers have their own limits |
| Nested blocks | 32 | Existing parser guard |
| Steps per run | 1,000,000 | Existing guard; loop rounds and statements count |

Design for later, not yet enforced as separate budgets:

- **Lists and total memory:** single joined text values are bounded now. Lists, records and the sum of all live values will still need a total-memory budget.
- **Module recursion and call depth:** there are no tasks or module imports yet. Loaded modules and recursive calls will need depth and total-module budgets rather than relying on the OS stack.
- **Wall-clock time:** only the step count and output budget bound work. A timer with predictable checks is still needed for hosts that need a deadline.
- **Parser memory:** measured 1 MiB of many short lines used about 25 MiB peak working set because the parser stores steps. Parser memory and output growth need their own review before choosing those defaults.
- **Browser worker cancellation:** the existing Stop button terminates the worker; the worker still loads answers as a batch, not live terminal input.

## Questions for Sajid

1. Should the measured test profile (1 MiB source, 64 KiB answer, 1 MiB total answers, 1 MiB joined text, 8 MiB output) become the documented host defaults, or stay example values that each host chooses?
2. Should deletion go to the bin by default in the first real file backend?
3. Are saved grants still postponed, as the current file access decision says?
