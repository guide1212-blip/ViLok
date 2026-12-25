# Permission language

The file permission flow for [issue #7](https://github.com/sazid63/ViLok/issues/7) is [decided](../decisions.md#file-access). File and network commands remain disabled. Examples show the design for a future runner. Website, secret, add-on and saved approval details beyond the recorded decisions remain proposals.

## Decided rules this builds on

- A program lists the files, sites and secrets it needs in plain English. ViLok blocks everything else.
- One approval screen before the first run, plus a second check before risky steps (deleting, overwriting, sending files out).
- At a risky step the person can answer yes, no, or yes to all for this run.
- "Everywhere" is allowed with a loud red warning, and the person must type yes.
- Add-ons are ViLok only, from Sajid's reviewed list.

## Suggested implementation order

The first release should expose only scoped read operations and a permission preview. Keep all other file commands, network access, secrets and add-on access disabled until their individual gates below pass. Next consider exclusive creation, then deliberate changes to existing files. Move, delete and outbound requests come last, each in its own review. The language's broad-access declaration remains a design decision, not a reason to enable broad access in the read-only milestone.

The preview should be available without executing a program: show each requested verb, resolved root, descendant scope, source and destination, and any broad access or irreversible action. `vilok check` is the proposed entry point; it must not enumerate or open target files, access the network, load active add-ons, ask for a grant, or execute steps. If targets depend on runtime input, show the declared boundaries and explain that exact targets cannot yet be predicted. The runner should show those targets before any affected operation.

## Declarations

Every `allow` line goes at the top of the program, before any other command, so the whole request is on screen at once. The checker refuses `allow` anywhere else.

| Need | Line |
| --- | --- |
| Read files | `allow reading files in "Downloads"` |
| Create new files | `allow creating files in "Reports"` |
| Change or replace existing files | `allow changing files in "Reports"` |
| Move files | `allow moving files from "Downloads" to "Pictures"` |
| Delete files | `allow deleting files in "Downloads"` |
| Read a website | `allow visiting "weather.example.com"` |
| Send data to a website | `allow sending to "forms.example.com"` |
| Use a secret | `allow using secret "weather_key" for "weather.example.com"` |

Each verb grants one action. Creating cannot replace an existing file. Moving names both folders and grants no separate read or delete right. Replacing a destination also requires changing permission and an overwrite confirmation. A move that would overwrite a file must appear as such in the prompt. A move grant alone cannot replace the destination.

Folder rules:

- A name like `"Downloads"` defaults to a folder under the person's home. The user may explicitly choose another root, including an external drive, in the runner. Always show the resolved locations before approval. A script cannot choose a wider location on its own.
- Grants include descendants. `"Downloads/old"` narrows the scope. Resolve actual objects, including the parent of a new file, for every operation. A matching name prefix or canonicalized path alone is insufficient.
- Refuse parent traversal, home shortcuts and absolute paths supplied in place of a scoped name. Check both ends of a move. Use operating system handles anchored in the approved folders. If a link, mount or folder swap makes the target uncertain, stop before reading or writing. Recheck after user prompts. Never fall back to an unchecked path.
- Bind approval to the directory object's identity (for example, device and inode on Unix or a volume and file ID on Windows), not only its spelling. Hold the approved directory handle and resolve descendant components relative to it. Revalidate the root's identity and the exact target after the prompt; do not reopen the target by an ordinary path after checking it. Handle-relative operations must enforce containment even if an attacker changes a component between validation and use. If an OS cannot provide the necessary guarantee, refuse that operation.
- Reject symbolic links, junctions, other reparse points and mount crossings in the initial implementation. Do not assume a hard link stays inside the root merely because its name does. Reject linked/aliased regular files when the host cannot prove that the accessed object and its effects stay within the approved scope; reject multiply linked files conservatively in the first implementation. Only operate on supported, ordinary files and directories.
- Creating a file must use an atomic exclusive-create primitive. Moving without replacement must use an atomic no-clobber operation, never an existence check followed by ordinary rename. A destination created during confirmation stays unchanged. An approved replacement must also bind to the exact existing object and preserve the scope; if this cannot be made race-resistant, keep replacement disabled.
- `everywhere` is the only broad form: `allow reading files everywhere`.

Secrets:

- A secret is read from the person's system keychain, never written in the program.
- It's tied to one site. ViLok only sends it there, and `show` refuses to print it.

## Approval screen (first run)

```text
tidy.vilok wants to:

  Read files in Downloads
  Move files from Downloads to Pictures
  DELETE files in Downloads/old     (recovery depends on the host)

Nothing else: no other files, no websites, no secrets.

Allow this? [yes / no]
```

- Shown by `vilok run` before any step runs. `vilok check` prints the same list without asking, so a person can review an AI-written program first.
- A grant lasts one run. Never reuse it after a restart, even when the filename and folder are unchanged.
- Resolve grants in trusted runner code. Freeze the checked program and the full import/add-on graph for the run (or verify the same bytes before execution); a file edit or dependency change while approval is open requires a fresh preview and approval. Do not execute code newly loaded by name after approval.
- `no` means nothing runs.
- Saved approvals are a separate future proposal, not included in the first implementation. Consider them only for scoped reading and exclusive creation, never for changes, moves, deletion, sending, or broad access. Bind a remembered grant to hashes of the approved program and all resolved dependency bytes, declared verbs and scopes, runtime version, and stable directory identity. Refuse if any binding changes or cannot be verified. Possible future controls are `vilok forget tidy.vilok` and `vilok approvals`: list and revoke stored scopes, invalidate stale grants, and prompt again after revocation. Store grants in a trusted host location inaccessible to scripts.

## Broad access

```text
WARNING: tidy.vilok wants to read every file you can open,
including documents, photos and saved passwords in browsers.

Type yes to allow it:
```

The warning says what could be read or lost, not "are you sure". A one-letter `y` isn't accepted here.

## Before a risky step

Deleting, replacing an existing file and sending data out each get a second check while running. Moving should also require confirmation of both exact targets, even without replacement (a proposed additional safeguard):

```text
Line 9 wants to delete "old-invoice.pdf" from Downloads/old.
Proposed default: move to the operating system's recoverable trash.
If safe recovery is not available, stop.

[yes] [no] [yes to all deletes this run]
```

- For a move, overwrite or deletion, the message names the exact source and (where relevant) destination, identifying the action and whether it can be undone. Defaulting to the OS trash is proposed, not yet implemented or settled. A missing trash or unsafe recovery operation must not silently become permanent deletion.
- For an outbound transfer, name the exact files or fields and actual bytes represented by the preview, the destination scheme/host/port and path, and sensitive data categories. An example is `Send taxes.pdf to https://forms.example.com/upload`. Keep secrets out of displayed values while identifying their purpose. Bind confirmation to the specific payload and recipient; changed content or a redirected/unapproved destination requires fresh approval. Do not send until the trusted runner confirms that the preview still matches.
- "Yes to all" covers only the same kind of step in the same folder, and only until the run ends. A proposed tighter safeguard: use it only for a finite, explicitly presented set of targets, not future files matching a pattern. For outbound transfers, the payload and actual destination of every item must be shown and bound. Any unexpected target requires a new confirmation.
- Refusal stops the step before any change. Report prior work. The proposed `try` syntax is separate work and cannot grant permission.
- Ask through a trusted runner prompt, separate from program input. Piped answers cannot grant permission. Refuse if the prompt is cancelled, input ends or the run is unattended. Never treat silence as approval.

## Checks before enabling any file command

| Case | Required outcome |
| --- | --- |
| Windows | Reject a different drive, UNC or device path, alternate data stream, or junction out of scope. A drive chosen as its own root needs its own grant. |
| macOS | Reject a link to an unapproved volume. Respect the actual volume's case and Unicode rules when identifying the folder. |
| Linux | Reject links and mount crossings outside the grant, including a directory swapped while a prompt is open. |
| All platforms | Reject an undeclared action, a sibling such as `Reports-old` for a `Reports` grant, and a move with only one end approved. Check that no file changed. |
| Refusal | Initial refusal runs nothing. A later refusal keeps completed work. A batch confirmation must not cross actions, roots, source/destination pairs or runs. |

Example messages for the future runner:

- “You declined file access. No steps ran.”
- “Line 6: This file is outside the approved Reports folder. Nothing was written.”
- “Line 9: You declined to replace April.txt. The original is unchanged. Two earlier files were created.”
- “Line 12: Deleting a file needs your confirmation. Run this program interactively.”

## Adversarial acceptance plan (simulation and Windows native proof run; full real gate not yet run)

See [the read-only capability proof](read-only-capability-proof.md) for the strengthened policy, the separate simulation and native Windows evidence, the platform gaps, and the go/no-go criteria. The public language still has no file commands. A future implementation PR must provide deterministic fixtures in disposable temporary roots, with a separate outside sentinel containing synthetic data. Exercise the same CLI entry point a person uses, including real trusted-prompt interaction or an injected test-only prompt boundary. Use synchronization barriers, not sleeps alone, to change objects while the prompt is open and immediately before the operation. Assert exit status, clear refusal, unchanged outside sentinel contents/identity and unchanged destination; check that no outside bytes were read or sent. Capture a passing ordinary in-root case for each enabled action so blanket refusal cannot pass the suite.

| Scenario | Required outcome | Platforms |
| --- | --- | --- |
| Traversal, absolute paths, sibling-prefix names | Refuse before opening; no outside access | Windows, macOS, Linux |
| Swap approved root or descendant directory during prompt and immediately before operation | Refuse changed identity or prevent escape using a bound handle; no access through substituted path | All three |
| Swap file for a symlink/reparse point after preview, or redirect a parent through a link | Refuse; no read or write outside scope | All three; Windows junctions and reparse points explicitly |
| Replace a regular target after confirmation | Refuse unless the operation is demonstrably on the exact approved object | All three |
| Mount/volume crossing, path aliases, case and Unicode variants | Refuse crossing/unapproved identities; apply actual filesystem semantics | All three; Windows UNC, device names and alternate data streams; macOS case/normalization; Linux bind mounts |
| Hard link to an outside sentinel or link created after the initial check | Reject an alias where containment cannot be established; never modify or disclose outside content | All three on supporting filesystems |
| Destination already exists or an adversary creates it immediately before create/move | Atomic no-clobber fails; adversary's file and source stay unchanged | All three |
| Move with one endpoint outside scope, or cross-volume move with uncertain semantics | Refuse before any mutation; no implicit copy/delete fallback | All three |
| Trash available/unavailable, deletion cancelled | Recoverable deletion only if safely supported; otherwise stop, original unchanged | All three |
| Changed source/import/add-on after preview, grant reused/revoked, runtime or root identity changed | New approval or refuse; no execution under the old grant | All three; saved grant cases only if implemented |
| Unattended run, piped yes, EOF, prompt cancellation, expired or mismatched approval | No grant or risky action; report earlier completed work | All three |
| Outbound payload modified, destination/redirect changed | Refuse or request fresh exact approval; synthetic receiver sees zero unauthorized requests | All three, only when network support is implemented |

Use native runners on Windows, macOS and Linux. Do not treat unavailable privilege, unsupported filesystem fixtures, skipped tests or simulated OS behavior as a passed security gate. Document supported filesystems and host features before enabling the relevant command.

## Evaluate a capability library before implementing

[cap-std](https://github.com/bytecodealliance/cap-std#capability-based-security) exposes directory-handle APIs rather than ambient paths and documents protection against escaping paths and symlinks. It is a useful candidate for the read-only stage, but not a sandbox for arbitrary Rust code. It does not replace ViLok's reviewed add-on policy, grant binding, hard-link restrictions, safe overwrite/move semantics or trusted prompts.

Before choosing it, pin and review a version and its dependency tree, licensing and advisories. Test the proposed operations with real OS handles on the three target platforms, including the acceptance matrix; assess unsupported filesystems, error messages, added binary size and compatibility. Compare against a minimal native handle adapter. [The read-only capability proof](read-only-capability-proof.md) records the first comparison on Windows only: pinned cap-std 4.0.3 (safe proof, 16 crates) passed the run with junctions and barrier swaps; a minimal native Windows proof also passed with no crates but needed unsafe FFI. Linux and macOS native tests remain unverified. No dependency is added by this document and no protection is claimed until the tests exist and pass.

## Feedback incorporated

Thanks to [Zakariaa-Adli](https://github.com/community/community/discussions/216472#discussioncomment-20745887) for per-run approvals, revocation, directory-swap checks and dry-run previews, and [mirisim](https://github.com/community/community/discussions/216472#discussioncomment-20745949) for staged read-only access, identity-bound grants, hard links, atomic no-clobber operations, recoverable deletion and exact outbound previews.

## Add-ons

- An add-on gets no permissions of its own. It can only use what the main program's `allow` lines grant.
- If an add-on needs access, the approval screen names it: `The "dates" add-on wants to read files in Documents.`
- An add-on can't reach secrets unless the program passes them in for that call.

## Readability checks

Each line reads aloud as a sentence, starts with a verb like every command, and names a place a person can find. The words for steps in the program will match: `delete file`, `move file to "Pictures"`, `send ... to "forms.example.com"`.

## Open for Sajid

- Whether to adopt recoverable trash as the default and keep permanent deletion out of the initial implementation.
- Whether to support the proposed read/create-only saved grants after the first implementation.
- Whether to adopt the additional finite-target batch and move confirmation safeguards; these do not yet replace recorded decisions.
