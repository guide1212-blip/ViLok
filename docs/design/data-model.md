# Data model

Proposal, not decided. Today ViLok has whole numbers and text ([specification](../specification.md#values)). This adds the fewest kinds that cover chores and simple windows.

## Principles

- **Type inference stays the default.** A name's kind comes from its first value and never changes. An optional scalar declaration syntax is a separate, unapproved proposal in `work/explicit-types-draft`.
- **No automatic conversion.** Text never turns into a number or back by itself. **decided** for text and numbers; extended here to every kind.
- **No "nothing" value.** The checker already guarantees a name has a value before it's used. Things that might be missing (a file, a list item) fail with a clear message and can be caught with `try` ([error handling](error-handling.md)).

## Kinds

### Numbers (whole, negative and decimal)

One kind, `number`. Whole numbers, negatives (`-3`) and decimals (`2.50`) are all numbers.

| | |
| --- | --- |
| Create | `set price to 2.50`, `set lives to -1`, `ask for a number as price` |
| Display | As calculated, keeping decimal places: `2.50 * 3` shows `7.50`. No thousands separators |
| Compare | By value: `2.5 is 2.50` is true. `is more than`, `is at least` and the rest work |
| Operations | `+ - * /`, `round ... to 2 places` |
| Errors | Dividing by zero, a result too large, `2.5.1`, `1,000` (comma) |

Stored as an exact decimal, not floating point, so `0.1 + 0.2` is `0.3` and money adds up. Division rounds to at most 10 places by default, with ties away from zero. See the [arithmetic decision](../decisions.md#decimal-arithmetic). An exact decimal type needs a small dependency such as `rust_decimal`; adding it is Sajid's call.

`ask for a number` would accept `-3` and `2.50`. Whether to keep a whole-number-only prompt is in [decisions needed](decisions-needed.md).

### Text

| | |
| --- | --- |
| Create | `set color to "blue"`, `ask for text as name` |
| Display | Without quotes |
| Compare | `is` and `is not` only, exact and case-sensitive |
| Operations | `with` joins values into new text with one space: `show "Total:" with total`, `set label to "Hi" with name`. No `+` on text |
| Errors | `+` on text, `is more than` on text, a `"` inside text |

A way to put a quote inside text (for example `""` inside quotes) can wait.

### Yes/no values and expressions (open proposal)

The current spelling proposal is `yes` and `no`; `true` and `false` remain an
alternative for maintainer review. The draft implementation on
`work/boolean-values-draft` connects these values to the source interpreter;
it is not approved syntax and does not change the guide or specification.
The draft reserves `yes` and `no` as literals, so accepting it would make
those words unavailable as names.

| | |
| --- | --- |
| Create | `set done to no`; comparison results can also be stored |
| Display | `yes` or `no` |
| Compare | `is` and `is not`; the draft also accepts a bare yes/no value in `if` |
| Operations | `not`, `and` and `or`; `and`/`or` cannot mix in one expression, following the accepted condition rule |
| Containers | Homogeneous yes/no lists and record fields are supported by the draft |
| Errors | No automatic conversion; `"yes"` is text and cannot be compared with `yes` |

The draft uses short-circuit evaluation for `and` and `or`. Whether bare
`if done` should be accepted, and whether `yes`/`no` or `true`/`false` is the
canonical spelling, remain open.

### Optional scalar type declarations (open proposal)

The `work/explicit-types-draft` branch proposes annotations for text, numbers
and yes/no values. They are optional checks, not conversions; ordinary inferred
assignments remain valid.

```text
set name as text to "Maya"
set count as number to 5
set active as boolean to yes
```

The checker rejects a value whose kind differs from the annotation and reports
both kinds. Repeating the annotation on a later `set` is allowed only when the
value and the name keep the same kind. List, record and optional-value
annotations are not included in this slice and need a separate design.

### Lists

The initial source-language slice is approved in
[decisions.md](../decisions.md#bounded-list-source-syntax).

| | |
| --- | --- |
| Create | `set basket to list of "milk", "bread"` |
| Display | `show basket` prints the items separated by commas: `milk, bread` |
| Read | `length of basket`, `item 1 of basket`; item numbers start at 1 |
| Compare | Not allowed yet |
| Operations | `add "eggs" to basket`, `remove item 2 from basket`, `replace item 1 of basket with "oat milk"` |
| Errors | Mixing text and numbers, invalid or missing item numbers, exceeding a bounded list/run allowance |

One kind of item per list. A list of lists is not allowed. Duplicate values
are allowed, and updates preserve insertion order. Empty-list construction,
insertion and `for each` remain undecided and are not available in source.

### Records (later)

A record groups a few named parts, like a contact or an expense.

```text
set expense to an empty record
set item of expense to "Lunch"
set amount of expense to 12.50
show amount of expense
```

`of` is already the "part of" word (`count of basket`). Records are useful but they double the checker's work (each part has its own kind), so they belong after version 1. Lists of records come with them.

The internal Rust record experiment is documented in
[`bounded-records.md`](bounded-records.md). It does not add parser, checker,
runner or WebAssembly syntax. The exact names, access word, mutability rule,
equality rule and fixed/flexible layout remain waiting for Sajid.

## Mixed kinds

Every mix is a check-time error with a hint:

| Line | Message |
| --- | --- |
| `set total to price + "5"` | Only numbers can be added. Remove the quotes around 5. |
| `if answer is "15"` (answer is a number) | Compare a number with a number. Remove the quotes. |
| `add 5 to names` (a text list) | This list holds text. Put the 5 in quotes or use another list. |
| `if done is "yes"` | `done` is yes or no. Write `if done is yes` without quotes. |

The one explicit conversion, if needed later: `set age to number from answer`. It fails if the text isn't a number.

## Limits and cost

Each kind needs a size limit so a script can't fill memory: text length, list length (for example 100,000 items) and number size (an exact decimal holds about 28 digits). These should be friendly errors like the step limit. Numbers, text and yes/no are cheap. Lists add a loop and a memory limit. Records add the most checker work.
