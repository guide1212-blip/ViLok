# ViLok 0.3 model patch evaluation (2026-12-26)

This diagnostic evaluates whether AI models can return usable unified diffs for four independently approved changes in the [0.3 build plan](../../design/build-0.3.md): names/notes, integer arithmetic/brackets, text joining, and comparisons/conditions. It is an applicability and review experiment, not evidence of complete language implementation or secure execution.

## Frozen baseline and protocol

The public source baseline is commit [18dcdcde1243b274c28e115da4ee57ea9a53a660](https://github.com/sazid63/ViLok/commit/18dcdcde1243b274c28e115da4ee57ea9a53a660). The [manifest](manifest.json) records the SHA-256 hashes of exactly four source files and the four approved feature scopes. Each hash was independently reproduced from Git objects. Each model receives the same sources and a single feature scope; it must return a unified diff limited to those files, including regression tests, without changing permissions, dependencies or enabling unsafe Rust.

The Kaggle task's strict automated gate calls `git apply --check --whitespace=nowarn` on the frozen sources in isolation; this checks syntax and applicability, not Rust semantics. A separate, non-scoring review probe permits Git to recount incorrect hunk lengths (`--recount`) and still requires exact context. Only isolated disposable reviewed candidates that passed recount were built and tested; the default branch was not changed by benchmark candidate code. The private task, model responses, raw patches and full logs are not published. [The sanitized results](results.json) retain test booleans, counts and short fault descriptions.

The pinned baseline independently passed all 26 existing Cargo tests (20 engine and 6 terminal). It scored 26/72 on the future-feature CLI acceptance suite, as expected for the 0.2.0 implementation. These are functionality checks, not a security audit:

| Planned feature | Baseline checks |
|---|---:|
| Names and notes | 8/21 |
| Integer arithmetic and parentheses | 9/22 |
| Text joining | 3/8 |
| Comparisons | 6/21 |
| Total | 26/72 |

## Completed pilot and review

Gemini 3.8 Flash returned four scoped candidate diffs. **Strict applicability: 0/4.** Recounted applicability: 2/4. The secondary check does not alter the strict score.

| Feature | Strict applicability | Recounted applicability | Isolated review |
|---|---|---|---|
| Names and notes | Fail: corrupt hunk, line 47 | Pass | Build passed; 34/34 Cargo tests and 21/21 designated CLI checks; additional unapproved syntax still accepted |
| Integer arithmetic | Fail: corrupt hunk, line 69 | Fail: context mismatch | Not built or semantically evaluated |
| Text joining | Fail: corrupt hunk, line 33 | Pass | Build passed; 32/32 Cargo tests and 8/8 designated CLI checks; valid named variable still rejected |
| Comparisons | Fail: corrupt hunk, line 89 | Fail: context mismatch | Not built or semantically evaluated |

Fresh edge checks invalidated both recounted pilot candidates as merge-ready:

- Names/notes accepted unapproved `note:` syntax (checker exit 0). The approved spelling must match the specification.
- Text joining rejected the valid program below (exit 1) because `x` was incorrectly treated as a multiplication symbol:

```text
set x to 2
show x with 3
```

The expected output is `2 3`. These failures demonstrate why passing a finite suite does not establish correctness. **No model-generated feature patch was integrated.**

## GPT-6.3 Astra completed candidate review

GPT-6.3 Astra completed all four outputs. Strict applicability: **0/4**, corrupt hunks (names/notes line 40, integer arithmetic line 254, text joining line 125, comparisons line 67). A separate recheck against the exact baseline with recount accepted all four (4/4), compared with Flash at 2/4. This does not change the strict score.

Each recounted candidate was then reviewed, built and evaluated separately in an isolated Git root, with the parser source confirmed changed from the pinned baseline. All four release builds succeeded.

| Feature | Cargo tests | Designated CLI checks |
|---|---:|---:|
| Names and notes | 32/32 | 21/21 |
| Integer arithmetic | 32/32 | 21/22 |
| Text joining | 32/32 | 8/8 |
| Comparisons | 35/35 | 21/21 |
| CLI total across separate candidates | - | 71/72 |

The single failed acceptance assertion was the mixed-operator diagnostic. The program was correctly rejected before execution (exit 1); the frozen harness expects the literal substring "bracket", but the implementation reported: "Use parentheses to mix operators, like 2 + (3 * 4). No steps ran." The raw score remains 71/72. This is a diagnostic-wording mismatch, not an accepted invalid mixed-operator expression.

These are four separate candidate builds, not one integrated implementation. Applicability and the finite suite do not establish merge readiness or interaction safety; no model-generated implementation was integrated.

## Gemini 4 Neon completed candidate review

Gemini 4 Neon passed the strict applicability gate on 2/4 features: names/notes and text joining. Both also passed a separate strict and recounted check in isolated Git roots, with the exact frozen source hashes verified before application and changed parser hashes verified afterward. Integer arithmetic and comparisons returned no scoped unified diff; no patch was available to build for either feature. The two applicable candidates were manually reviewed for scope, then built and tested with locked, offline Cargo.

| Feature | Strict applicability | Recounted applicability | Isolated review |
|---|---|---|---|
| Names and notes | Pass | Pass | Build passed; 32/32 Cargo tests, 21/21 CLI checks |
| Integer arithmetic | Fail: no scoped diff | Not applicable | Not built or tested |
| Text joining | Pass | Pass | Build passed; 31/31 Cargo tests, 8/8 CLI checks |
| Comparisons | Fail: no scoped diff | Not applicable | Not built or tested |

Both previous pilot edge cases passed on the corresponding Neon candidates: "note:" was rejected with exit 1, and a variable named "x" joined with 3 produced "2 3". Across the two separate builds, all 29 designated CLI cases passed; the other 43 cases were not scored as candidate behavior because their patches were unavailable. No candidate was integrated. These results do not establish how separate changes would interact in the real language.

## Claude Opus 5.5 completed partial retry review

The initial attempt was refused before scoring. The subsequent terminal run returned three scoped diffs; the comparisons request was refused by the provider's maximum-cost quota reservation before a patch could be returned. **Strict applicability: 2/3 scored features** (two passes across four scheduled features, with one provider error). Recounting also passed 2/3. The provider error is not a measured patch failure.

| Feature | Strict applicability | Recounted applicability | Isolated review |
|---|---|---|---|
| Names and notes | Fail: parser context mismatch, line 41 | Fail | Not built |
| Integer arithmetic | Pass | Pass | Locked Cargo tests and release compilation both failed: Rust E0282, type annotation required for `let mut op = None` |
| Text joining | Pass | Pass | Release build and 33/33 Cargo tests passed; 8/8 designated CLI checks passed |
| Comparisons | Provider quota error; no patch | Not applicable | Not built or tested |

Both applicable candidates were reviewed and applied separately against byte-exact frozen Git objects in explicit isolated Git roots. The parser's hash changed in both snapshots after application. Locked, offline Cargo was used. The joining candidate also produced the expected `2 3` for a stored variable named `x`, and a repeated text-growth case stopped with a joined-text size diagnostic. The arithmetic candidate was not repaired for scoring, and no CLI functionality score can be assigned to it. Across this retry, only 8 designated CLI cases were evaluated on a successful release build; 64 were unassessed. No model-generated patch was integrated.

## Integrated main checkpoint

The separately integrated 0.3 language implementation at [f2dfe98bf5024b99a47e894558e21733ba595656](https://github.com/sazid63/ViLok/commit/f2dfe98bf5024b99a47e894558e21733ba595656) was built on Windows from a checkout with no source changes relative to that commit. The same frozen harness, without any adjustments, now passes **72/72** CLI cases (names/notes 21/21, arithmetic 22/22, joining 8/8, comparisons 21/21). The repository's own suite also passes 70/70 tests. This is a checkpoint of the integrated code, not an additional model candidate or evidence of production-grade security. No benchmark-generated patch was applied to main as part of this experiment.

## Reproduce baseline or check a trusted build

The portable [acceptance.py](acceptance.py) uses the Python standard library and invokes only a trusted ViLok binary you supply. It checks the 72 cases and writes JSON; it does not download, apply or execute model-generated patches. Run from a separate review checkout of the pinned commit:

```sh
cargo test --locked
cargo build --locked
python path/to/acceptance.py --binary target/debug/vilok --output acceptance-results.json
```

On Windows use `target/debug/vilok.exe` instead. The baseline acceptance runner intentionally exits nonzero because planned syntax is not implemented; inspect the detailed result summary rather than assuming all future-feature tests should pass on the old revision. Use `--group names-notes`, `--group integer-maths`, `--group text-joining` or `--group comparisons` to check one scope.

Before integrating a reviewed implementation, reconcile approved grammar and error wording, add regressions for the two newly discovered edge failures, verify actual changed source files, run all Cargo tests and the applicable CLI checks, and review security/sandbox behavior. Applicability alone is a prerequisite, not a release criterion.
