# Bounded records: API, options and open choices

**Status: proposal plus an experimental internal module.** Record syntax is
not approved. The module in [`src/record.rs`](../../src/record.rs) and
[`src/record/tests.rs`](../../src/record/tests.rs) does not change the parser,
checker, runner, terminal commands, WebAssembly exports, examples or active
syntax. No parser or engine value can reach this API until Sajid approves
wording and semantics.

This branch is separate from the OpenCode structured-failure work and PR #42,
which adds the experimental bounded task foundation. It does not edit task
files or duplicate task behavior. The decimal module is reused as-is; this
record foundation adds no Rust dependency.

## What the module provides

| Detail | Experimental implementation |
| --- | --- |
| Container | Sorted `Vec<RecordField>`; duplicate exact names are impossible in a valid record |
| Field kinds | Text, whole number, exact `Decimal`, and yes/no |
| Fixed schema | `RecordSchema` validates field names and kinds; `build_fixed` requires every field |
| Flexible record | `build_flexible` and `set_field` accept names not declared in advance |
| Ordering | Exact field-name order, independent of insertion order |
| Text | UTF-8 byte counts; control characters are refused |
| Numbers | `i64` and existing exact `Decimal`; no binary floating point or implicit conversion |
| Duplicates | Builder input rejects a repeated field name explicitly |
| Unknown fields | Fixed schemas report `UnknownField`; flexible records do not have a schema |
| Type errors | Fixed schemas report `TypeMismatch` with the expected and found kinds |
| Updates | `set_field` checks every limit first, then replaces or inserts; every failure leaves the record and run budget unchanged |
| Shared accounting | A cloned `RecordRunBudget` counts live fields and text bytes across all records; removal and `clear` release live room |
| Iteration | `for_each` borrows the record and charges one run step per field; `iter` and `snapshot` cover read-only name-ordered access |
| Nesting | Not allowed; `RecordValue` contains text, numbers, decimal or yes/no, never another record or list |

The API uses checked arithmetic and checked allocation. `Vec::try_reserve`,
`try_reserve_exact` and explicit overflow checks avoid unchecked growth.
There is no `unsafe`, no file, shell, network, secret or FFI capability.

## Fixed schema vs flexible record

### Fixed schema (recommended for real structured data)

A fixed schema is a small named layout:

```rust
let schema = RecordSchema::new(&[
    FieldSpec::new("amount", FieldKind::Decimal),
    FieldSpec::new("item", FieldKind::Text),
])?;
let record = Record::build_fixed(
    schema,
    &[
        Record::field("item", RecordValue::text("Lunch")?)?,
        Record::field("amount", RecordValue::decimal(Decimal::parse("12.50")?))?,
    ],
    RecordLimits::default(),
    &RecordRunBudget::new(),
)?;
```

This is useful for expenses, students and small inventories where a
checker can catch misspellings and wrong kinds before a run. The cost is
that a schema must be known to every operation, and changing one field is a
breaking layout change.

### Flexible record

A flexible record has no upfront field layout:

```rust
let mut record = Record::empty();
record.set_field("item", RecordValue::text("Lunch")?)?;
record.set_field("amount", RecordValue::decimal(Decimal::parse("12.50")?))?;
```

This is useful for small, user-shaped records or imports, but it moves
unknown-name and type mistakes to individual updates. Flexible records can
grow to their same field and text caps.

## Illustrative English-like examples: PROPOSAL only

These are deliberately not runnable ViLok syntax:

```text
PROPOSAL: make a record for expense
PROPOSAL: set expense item's text to "Lunch"
PROPOSAL: set expense amount to 12.50
PROPOSAL: show expense amount
```

Another fixed-layout sketch:

```text
PROPOSAL: a student record has name as text and grade as text
PROPOSAL: set student name to "Asha"
PROPOSAL: set student grade to "A"
```

The exact field-access words, record creation words and update words need
Sajid's approval. None of these lines is parsed or accepted today.

## Limits

| Scope | Provisional limit | Purpose |
| --- | --- | --- |
| One record | 256 fields | Bounds stored field count |
| One record | 256 KiB field-name and text bytes | Bounds text memory |
| Field name | 128 UTF-8 bytes | Bounds one name |
| Run | 10,000 live fields | Bounds all live records together |
| Run | 1 MiB live field-name and text bytes | Bounds shared record text memory |
| Run | 1,000,000 record field visits | Bounds record-loop work |

The numbers match the bounded-list and browser-bounded spirit but remain
provisional. One field update can replace text and charge only the positive
or negative text-byte delta. Live fields and bytes fall on removal, `clear`
or drop, while cumulative loop steps do not fall.

## Open choices

| Choice | Options | Recommendation |
| --- | --- | --- |
| Field access wording | `item of expense`, `expense item`, `expense.item`, or another exact phrase | `item of expense`, consistent with existing `of` wording |
| Mutability | fields fixed after creation; any field can be replaced; add/remove fields in flexible records | replace fixed-schema fields; flexible records may add fields, but removals need a separate decision |
| Equality | structural field/value equality; fixed schemas must match; no equality until syntax is decided | compare exact fields and values in name order; ignore limits and budgets |
| Fixed versus flexible | fixed only; flexible only; fixed plus flexible | fixed schemas as the default, flexible records only for explicit import-shaped data |
| Field order | insertion order; declaration/schema order; exact name order | exact name order for a stable API and deterministic display |
| Field names | lowercase names with `_`; permit spaces or capitals | reuse existing lowercase snake_case names |
| Empty fixed records | incomplete until every field is set; empty flexible record allowed | allow incomplete fixed records during construction but require complete fixed builds |
| Missing fields | return an error; represent a missing value; give a default | explicit `MissingField`, no implicit missing or default value |
| Duplicates | refuse all repeated names; keep the last; keep the first | refuse builder duplicates and schema duplicates |
| Equality of text | exact case-sensitive text; normalized text | exact, case-sensitive text |
| Numeric storage | whole-number and decimal in one type; separate whole and decimal kinds | exact `Decimal` for base-ten values; retain `i64` in this internal API until the language picks one number kind |
| Memory budget | fixed defaults; host-configurable limits; per-run limits | host-configurable `RecordLimits` and `RecordRunLimits`, with these defaults |
| Nesting | no nested records; bounded nesting; lists of records | no nesting now; a later decision may add a separate list of records |

No choice in this table is decided. `docs/decisions.md` remains the source
of confirmed decisions.

## Verification matrix

The module is intended to pass the same package checks as the rest of ViLok:

| Check | Result |
| --- | --- |
| Record unit tests | 24 tests in this branch |
| Format | `cargo fmt --check` |
| Lint | `cargo clippy --locked --all-targets -- -D warnings` |
| Test | `cargo test --locked` |
| Release build | `cargo build --locked --release` |
| Existing acceptance suite | unchanged from the 72-case run profile |

The 24 count includes field-name and text boundaries, fixed-schema and
flexible duplicates, unknown fields, type mismatches, deterministic iteration,
atomic update failures, exact decimals, shared live accounting and drop
release.
