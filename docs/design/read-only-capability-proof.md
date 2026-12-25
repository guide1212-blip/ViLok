# Read-only capability proof

Status: isolated proof of concept. It adds no file command, syntax, network, shell or interpreter wiring. It adds no production dependency and no unsafe code to the ViLok core. The public language is **not** sandboxed yet. File, website, secret and shell commands remain disabled.

Branch: `work/read-only-capability-proof`, built on current `origin/main` (`c560027`). No production dependency or unsafe Rust was added. Temporary native proof crates lived only under ignored `target/` and are not part of the change.

## What changed

| Where | Change |
| --- | --- |
| `src/permission.rs` | Strengthened the pure permission policy: frozen program bytes and SHA-256 identity, host configuration binding, approved-folder object and mount binding, revalidation after the prompt and before each action, fail-closed links/junctions/reparse points/mount crossings/multiply linked files, prompt cancellation and ended input, and refusal of a move between different mounts. |
| `src/permission/tests.rs` | Added regression tests for the new invariants, including ambiguous case-variant host overrides and cross-mount moves. |
| `src/permission/read_only.rs` | Isolated read-only API: `ReadOnlyRequest::from_folders`, `preview`, `program_id`; `ReadOnlySession::start`, `read`, `authorize_read`, `active_grants`, `program_bytes`, `program_id`. There is no broad grant and no write, create, move, delete, list, network or shell operation. |
| `src/permission/read_only/tests.rs` | Positive in-root reads, default deny, path cases, unattended/cancel/EOF denial, frozen program and approval reuse, host/root changes, links/junctions/mounts, hard links (including a link created after approval), changed file after authorization, barrier swap, Unicode and Windows rules. |

Existing engine, parser, list, budget, browser and WASM behavior is untouched.

## Trusted host boundary rules

- Deny by default. A request grants nothing without a trusted host approval.
- Bind approval to frozen checked program bytes, the host configuration and the approved folder object identity and mount.
- Resolve descendants inside the approved root. Reject parent traversal, absolute paths, sibling prefixes, drive/UNC/device forms, alternate data streams and uncertain Unicode.
- Reject symbolic links, junctions, other reparse points and mount crossings. Reject multiply linked files conservatively in this first stage.
- Recheck the root identity after the prompt and the target identity before use. A changed program, host configuration, root, folder, file or hard-link count fails closed.
- Keep trusted confirmation separate from script input. Piped answers cannot approve. Cancellation, ended input and unattended runs deny. Grants last one run only.
- A move must stay within one mount on both ends. It cannot imply a copy/delete fallback.

## Threat-model matrix

This table separates simulation evidence from native evidence. "Pass" means the check passed in that environment. "Unverified" is not a pass.

| Case | Required outcome | Simulation (`SimFs`) | Native Windows temp roots | Limits / unverified |
| --- | --- | --- | --- | --- |
| Positive in-root read, including nested file | Allow the safe read | Pass | Pass (cap-std and minimal native) | Native Linux/macOS not run |
| Traversal, parent/dot/empty parts, absolute path, backslash, Windows drive/UNC/device/ADS/reserved/invalid names | Refuse before opening | Pass, including platform rules | Pass for path guard; OS-relative open adds rejection | Native Linux/macOS not run |
| Sibling prefix, e.g. `Downloads-old` for `Downloads` | Refuse | Pass | Pass | None |
| Root identity replacement or root path swap | Refuse after prompt or keep the approved root handle | Pass: replaced folder refused; barrier folder swap refused before apply | Root rename blocked by Windows handle sharing: **UNVERIFIED**; handle stayed anchored | Need native Linux/macOS swap tests |
| Folder swap between authorization and apply | Refuse and keep sentinel | Pass with synchronization barriers | Directory symlink swap not possible on this host: **UNVERIFIED** | Symlinks need host privilege |
| File replaced or changed after authorization | Refuse, or read only the already-open approved object | Pass: changed bytes/object refused | Pass: barrier swap after open returned old in-root bytes; outside sentinel unchanged | Native proof does not implement the prompt |
| Symbolic link, junction, reparse point, link loop | Refuse | Pass (all three platform models) | Junction escape refused by both native proofs | Symlink/directory symlink creation not permitted on this host: **UNVERIFIED** |
| Mount or volume crossing inside a grant | Refuse | Pass, including a grant rooted on a mount | Mount fixture unavailable without elevation: **UNVERIFIED** | Need native Linux/macOS mount/bind tests |
| Hard-link alias, existing or created later, including outside sentinel | Refuse; sentinel unchanged | Pass (including late hard link and late alias) | Existing hard-link alias refused; sentinel unchanged | Late hard-link native case not run separately |
| Case and Unicode variants | Apply platform rules; refuse uncertain combining marks and direction controls | Pass for simulated Windows case folding, exact Linux matching and uncertain marks | Not native-tested | Real macOS normalization and Windows/Unix case rules unverified |
| Approval replay, changed program or host config | Fresh approval or refuse | Pass: SHA-256 identity, changed bytes, host mismatch, second run asks again | No native prompt implemented | Trusted prompt is a host task |
| Unattended, cancelled, ended input, script text as approval | Deny | Pass: `Unattended`, `Cancelled`, `InputEnded`, action votes; script input cannot approve | No native prompt implemented | Host UI still to build |
| Cross-mount move | Refuse before mutation | Pass | Not native-tested (moves stay disabled) | Read-first stage exposes no move |
| Outside sentinel after refusal | Unchanged | Pass | Pass in both native proofs | None |

## Native evidence (separate from simulation)

Environment: Windows x86_64, Rust 1.99.1. Both proofs ran only in disposable folders created under the OS temp directory with our own `vilok-cap-proof-*` and `vilok-native-proof-*` prefixes, and deleted them. They did not access personal folders, credentials, browser data, external systems or live resources. A synthetic outside sentinel checked disclosure and mutation.

### Candidate A: pinned cap-std

- Crates: `cap-std = "=4.0.3"` and `cap-fs-ext = "=4.0.3"`.
- Proof code uses safe Rust only (`cap_std::fs::Dir`, `OpenOptions`, `cap_fs_ext::{DirExt, OpenOptionsFollowExt, MetadataExt}`).
- `cap-fs-ext::MetadataExt` provides device, inode and hard-link count for cap metadata on Windows; stable `std` does not expose those handle fields without nightly or unsafe FFI.
- Result: positive read, traversal/absolute/device-like refusal, sibling-prefix refusal, hard-link alias refusal, junction escape refusal, barrier file-swap anchoring and outside-sentinel checks passed. Symlink and directory symlink creation were not permitted by this host; directory symlink swap, root rename and mount crossing were unverified.

### Candidate B: minimal native Windows adapter

- Crates: none.
- Temporary proof used Windows FFI (`CreateFileW`, `NtOpenFile`, `GetFileInformationByHandle`, `CloseHandle`) only in the disposable proof crate. It is not in the repository. This proves a dependency-free path exists, but it needs `unsafe` platform code and a separate safe abstraction for each OS.
- Result: positive read, path refusals, sibling-prefix refusal, hard-link alias refusal, junction escape refusal, barrier file-swap anchoring and outside-sentinel checks passed. Symlink, mount crossing and root rename were unverified.
- Linux and macOS native adapters were not written or run. The simulation tests do not replace them.

## Binary size, dependencies and licensing

Measured on the same Windows x86_64 host with release builds. Both proof executables include their test harness, so sizes show the added dependency footprint plus proof code; they are not production library sizes.

| Build | Third-party crates | Release `.exe` size | Delta from empty baseline |
| --- | ---: | ---: | ---: |
| Empty Rust baseline | 0 | 123,904 bytes | — |
| cap-std proof | 16 unique (2 direct, 14 transitive) | 368,640 bytes | +244,736 bytes (+197.5%) |
| Minimal native proof | 0 | 301,568 bytes | +177,664 bytes (+143.4%) |

cap-std is 67,072 bytes larger than the minimal native proof here. The dependency tree includes duplicate versions of `windows-sys`, `windows-link` and `io-lifetimes`. All cap-std tree licenses are `MIT OR Apache-2.0` or `Apache-2.0 WITH LLVM-exception` variants; they are compatible with ViLok's `GPL-3.0-or-later` license. This is not a legal review.

The proof pins `cap-std`/`cap-primitives` 4.0.3 because advisory GHSA-hp8f-xmx4-4qrg affects `manual::open` trailing-slash symlink handling in versions up to 4.0.2 (fixed in 4.0.3 and 3.4.6). A full automated advisory audit of the whole tree was not run in this environment. Recheck advisories before any future dependency decision.

## Go/no-go for enabling only the read-first stage

Current decision: **NO-GO** to enable public read commands. The policy simulation and Windows native proofs are useful evidence, but the read-first stage needs all of the following first:

1. Sajid picks the adapter: pinned cap-std 4.0.3 with its dependency tree, or a reviewed safe native adapter. Do not add a production dependency or unsafe Rust without explicit approval.
2. Build the real host adapter with an approved root handle, root identity and mount, descendant handle-relative opens, no link/junction/reparse traversal, no mount crossing and no multiply linked file reads. If the OS or filesystem cannot prove containment, fail closed.
3. Pass native tests on Windows, Linux and macOS in disposable roots with outside sentinels. Include junction/reparse points, symlinks, mount/bind crossings, root/folder/file swaps with barriers, hard links, Windows ADS/UNC/device names, and macOS/Linux case and Unicode behavior. Mark unsupported cases unverified; do not count a skipped test as a pass.
4. Implement a trusted prompt separate from script input. Enforce cancellation, ended input, unattended denial, one-run grants, frozen program bytes + host configuration + root identity binding, and fresh approval when any bound value changes.
5. Keep broad read ("everywhere") out of the first stage unless Sajid separately approves it. Keep file writes, creates, moves, deletes, network, shell and new syntax disabled. Preserve existing budgets and define a bounded file-read limit before enabling any read command.
6. Run all required repository checks and the frozen 72-case CLI checks, and keep no secrets or answer text in errors or logs.

## Verification run (Windows local)

- `cargo fmt --check`; `cargo clippy --locked --all-targets -- -D warnings`; `cargo build --locked --release`: pass.
- `cargo test --locked`: 214 passed, 0 failed, 2 ignored (157 library, 13 budgets, 6 CLI, 12 diagnostics, 9 examples, 4 security CLI, 13 web). The library run includes 50 permission tests (36 policy, 14 read-only).
- Root WASM cdylib build and web-ui format/Clippy/WASM build: pass.
- Frozen CLI harness: 72/72 passed (`comparisons` 21/21, `integer-maths` 22/22, `names-notes` 21/21, `text-joining` 8/8).
- Website build and tests: pass (20 routes, 28 artifacts, 660 internal links, 28 search entries, 21 playground deep links); `git diff --check`: pass.
- macOS and Linux were not run locally. GitHub Actions must verify them. No interactive browser run was made.

## Open for Sajid

- Choose the read-first adapter: cap-std 4.0.3 (safe proof, 16 crates, larger binary) or minimal native adapters (no crates, platform-specific `unsafe` FFI).
- Confirm that the read-first stage allows scoped reads only, or allow broad `everywhere` with the typed-yes warning.
- Choose the file-read size limit and how it relates to the existing host budgets.
- Confirm when to run native Linux and macOS proof tests (local or CI) before any dependency or read command is enabled.
