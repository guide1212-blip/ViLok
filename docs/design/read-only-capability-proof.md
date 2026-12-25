# Read-only capability proof

## Status and scope

This is an isolated proof of concept, not a ViLok language feature or a sandbox for the public interpreter. It adds no file syntax, CLI command, persistent grant, or production dependency. The proof package is not a workspace member; its only mutation is creating and removing disposable test roots. It has no create, write, move, delete, shell, or network capability.

The result is **no-go for enabling file reads**. It demonstrates a Linux handle-relative read path and a pure grant protocol, but does not provide a trusted prompt, connect to ViLok's parser/runner, or verify the required Windows/macOS and mount behavior. Do not describe the ViLok language as sandboxed.

## Trusted host boundary

The reference protocol has these stages:

1. The host reads the selected program under the existing source budget, checks those exact bytes, and retains an immutable `FrozenProgram`. Script source and script answers never become approval decisions.
2. A trusted host prompt shows the program, read scope and approved root identity. The user is asked outside of script input. Deny, cancellation, EOF and unattended execution all refuse.
3. The host rechecks the program bytes and root identity after the prompt. Any change requires a fresh check and approval; the grant cannot be widened or reused for changed bytes or a different root.
4. A non-cloneable one-run grant authorizes reads only under the exact component scope. It expires when dropped. There is no saved-grant store.
5. The backend opens targets relative to the held approved-root handle, verifies regular-file identity and bounded size, and fails closed on unsupported OS/kernel behavior. It never uses `canonicalize` plus string-prefix comparison as a containment check.

`proofs/read-only-capability/src/protocol.rs` tests the reference protocol only. Its caller-supplied `PromptChoice` is a test seam, not a UI; only trusted host code may supply that value in a future integration.

## Threat-model matrix

| Threat | Required control | Evidence here | Status |
| --- | --- | --- | --- |
| Undeclared read, wider scope, sibling-prefix confusion | Default deny; compare path components under one root identity | Pure model and Linux native positive/sibling tests | Pass in model and Linux proof |
| Program replaced while approval is open or on a later run | Freeze checked bytes; compare current bytes before granting and use only frozen bytes | Protocol mutation and second-run tests | Pass in reference model; not wired to a ViLok host |
| Scripted `yes`, cancelled prompt, EOF or unattended run | Trusted prompt API separate from script input; every non-allow outcome denies | Protocol tests | Pass in reference model; no real prompt exists |
| Root or descendant replaced during approval | Hold root handle; revalidate root identity; resolve relative to that handle with kernel constraints | Barrier-coordinated Linux root and descendant replacements with synthetic outside sentinels | Pass on Linux x86_64, kernel 6.12.121 |
| Absolute, parent, drive, UNC, device or alternate-stream path | Reject before open; kernel-enforce beneath-root resolution | Model and Linux path-form tests | Pass for tested forms on Linux; native Windows parsing unverified |
| Symlink, junction or reparse-point traversal | Reject links, including links that stay inside the root | Simulated symlink/junction refusal; Linux `openat2` no-symlink tests | Linux symlink case passes; Windows/macOS native cases unverified |
| Mount/volume crossing | Reject crossing from the approved root | Simulated mount refusal; Linux backend requests `RESOLVE_NO_XDEV` | Native mount fixture not attempted; **unverified** |
| Hard-link alias to outside data | Reject multiply-linked files before returning bytes | Simulated alias and Linux outside-sentinel hard-link tests | Tested Linux fixtures pass; link-count behavior is not a portable proof |
| Large read | Bound bytes and return no partial value on excess | Proof-only 1 MiB ceiling and oversized-read test | Pass in Linux proof; not a ViLok host-budget change |
| Filesystem case and Unicode aliases | Use actual filesystem identity/semantics; refuse uncertain names | Model platform cases; Linux composed-name read, case mismatch and decomposed-name rejection | Linux temporary filesystem only; Windows/macOS behavior unverified |

## Handle API evaluation

| Platform | Safe handle-relative approach | Important gaps |
| --- | --- | --- |
| Linux | `openat2` relative to a held directory descriptor with `RESOLVE_BENEATH \| RESOLVE_NO_SYMLINKS \| RESOLVE_NO_XDEV`; inspect opened-file metadata and read through that same descriptor | Requires Linux 5.6+ and a supported syscall ABI. This proof has no fallback if unavailable. A real mount-namespace fixture and other filesystems remain untested. |
| macOS | Open each path component relative to a directory descriptor with `openat` and `O_NOFOLLOW`; compare opened object IDs and volume/device identity to the approved root | No implementation or native test here. Case folding and Unicode normalization depend on the selected volume; do not infer them from string lowercasing. |
| Windows | Use a directory handle as `RootDirectory` for handle-relative `NtCreateFile`, open reparse points without traversing them, and inspect file ID, volume and reparse metadata | No implementation or native test here. Ordinary `CreateFileW` on a concatenated path is not an adequate substitute. Device, UNC, drive and alternate-data-stream cases need native tests. |

These are evaluation notes, not a claim that the latter two approaches are implemented or verified. On every platform, if the OS cannot provide a race-resistant handle-relative operation for the exact object, the operation must remain unavailable.

## Pinned candidate comparison

The comparison pins [`cap-std` 4.0.3](https://github.com/bytecodealliance/cap-std/tree/v4.0.3) as a proof-only dev dependency. Its upstream documentation describes capability-directory APIs on Linux, macOS and Windows and protection against traversal and links that escape the capability. The pinned crate's documented behavior also follows an in-root symlink; that does not meet ViLok's stricter initial policy to reject every symlink. No evidence was found here that it enforces mount exclusion or hard-link policy on ViLok's behalf.

On the Linux x86_64 host, Rust 1.100.1, release profile and the same synthetic read example:

| Candidate | Release example size | External crates in resolved graph | Declared license |
| --- | ---: | ---: | --- |
| Minimal Linux `openat2` proof | 476,600 bytes | 0 | ViLok proof: GPL-3.0-or-later |
| `cap-std` 4.0.3 proof | 508,280 bytes (**+31,680 bytes; +6.6%**) | 21 locked across targets; 14 active for Linux x86_64 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT |

The `cap-std` graph's resolved manifests declare MIT and/or Apache-family options; the proof lock also includes Windows-only crates. These are example-binary measurements, not final interpreter sizes. The minimal native binary contains a small unsafe syscall adapter; that code is confined to this proof crate and is not part of ViLok core. The cap-std result is source/version reviewed, **not advisory-cleared**: this environment has no Rust advisory scanner or GitHub advisory-database tool, so no vulnerability-clearance claim is made. Neither candidate is approved for production by this experiment.

## Evidence and limitations

**Simulation:** `src/permission.rs` still operates only on `SimFs`. Its policy now refuses every modeled symlink, junction, mount point and hard-linked file, and the target snapshot checks root/directory/file identity and link count. The tests also cover an alias added after authorization. These tests prove policy decisions in a reference model, not operating-system containment.

**Native Linux:** `proofs/read-only-capability/src/native.rs` uses `openat2` on Linux x86_64/aarch64 only. The kernel resolves descendants from the approved root descriptor with beneath-root, no-symlink and no-cross-device flags. It checks the opened descriptor is an unaliased regular file, verifies root device/inode, and bounds the read to 1 MiB. Unsupported syscalls and uncertain objects return errors; there is no path-based fallback. Tests create only private synthetic temporary roots and outside sentinel files, and use barriers/channels rather than sleeps for root and directory swaps.

The native test does not establish protection against every filesystem or concurrent metadata mutation. In particular, `st_nlink` is a point-in-time check, mount crossing has no real fixture, and the root pathname can change after revalidation; target opens remain anchored to the originally held root object, but a production host must decide and test its exact root-identity semantics. Nonblocking mode avoids hanging on FIFOs, but the prototype opens a target before it can inspect its file type; device-node open side effects are therefore a production blocker. There is no trusted prompt, confirmation replay store, program-file loader or ViLok parser integration in the native code.

## Audit loops and go/no-go

| Audit loop | Finding |
| --- | --- |
| Authorization correctness | Read-only-only grant, component scope, frozen bytes, exact root identity and default-deny prompt outcomes are represented and tested. No runtime or language command is wired in. |
| Containment, races and resources | Linux positive reads and synthetic escape cases pass with deterministic swaps; proof read is bounded. Mount fixtures, cross-platform races and filesystem-specific behavior are unverified. |
| Compatibility, docs and CI | The public interpreter, arithmetic/parser features, Rust/WASM budgets and dependency set are unchanged. CI compiles/tests the isolated proof on its existing OS matrix; only the Linux x86_64 host evidence is available in this run. |

**Selected follow-on direction:** develop separate handle-relative backends per OS, with native security tests on each. This is a research direction, not approval to enable reads; the go/no-go criteria below still apply.

**Enable read-first only after all of these are true:** trusted prompt implementation is outside script input; execution uses the exact checked bytes; root and target identity are bound to OS handles; native tests pass on Windows, macOS and Linux; mount/volume and hard-link behavior is exercised or explicitly refused; symlink/reparse and race tests pass with barriers and sentinels; file-read budgets and cancellation are enforced; the selected backend and all dependencies receive a security/advisory and license review. Until then, keep every file command disabled.
