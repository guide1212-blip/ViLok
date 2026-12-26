# Decisions needed from Sajid

The 15 questions that matter most, in the order that unblocks interpreter work. Each has a recommendation, but none is decided until it's recorded in [decisions.md](../decisions.md).

**Questions 1 to 7 were approved on 2026-12-26** and are recorded in decisions.md. They're kept below for the reasoning. Questions 8 and 9 were resolved for [a later release](../decisions.md#decimal-arithmetic). Question 10's initial source-language list slice and question 12 were [resolved](../decisions.md#bounded-list-source-syntax). Empty-list construction, iteration and mutation-during-iteration remain open; questions 11 and 13 to 15 remain open.

### 1. Comparison words

- **Question:** How do people write greater than, less than and not equal?
- **Why:** The most common next step after `if age is 18`.
- **Recommended:** `is not`, `is more than`, `is less than`, `is at least`, `is at most`. Example: `if score is at least 50`.
- **Alternative:** `>`, `<`, `>=`, `<=`, `!=`. Shorter and familiar to programmers, but beginners mix up the direction and AI will mix in `==`.
- **Build:** Small. Number-only for the ordering words.

### 2. Joining conditions

- **Question:** Can a condition use `and` and `or`, and can one line mix them?
- **Recommended:** Either word, not both on one line, with a full comparison on each side. Example: `if age is at least 13 and age is at most 19`.
- **Alternative:** Allow mixing with brackets. More power, but English doesn't say which part comes first.
- **Build:** Small.

### 3. Maths signs

- **Question:** Which signs for subtract, multiply and divide, and what about order?
- **Recommended:** `-`, `*`, `/`. A line with different signs needs brackets. Example: `set total to price + (price * tax)`.
- **Alternative:** Words (`minus`, `times`, `divided by`). `times` clashes with `repeat 3 times`. Or normal maths order without brackets, which few people remember.
- **Build:** Small. Overflow checks as for `+` today. `/` ships with decimals (question 8), because `7 / 2` has no good whole-number answer.

### 4. Negative numbers

- **Recommended:** A minus stuck to the number (`-3`) is negative; with spaces it subtracts. `ask for a number` accepts negatives.
- **Alternative:** Only allow negatives as results (`0 - 3`). Simpler to build, odd to read.
- **Build:** Small.

### 5. Name rules

- **Question:** Should names be lowercase, allow `_`, and exclude command words?
- **Why:** Today `Price` and `price` are different names, and `set show to 5` works.
- **Recommended:** Lowercase letters with `_` between them (`add_tax`). Every command and joining word reserved.
- **Alternative:** Keep capitals but refuse two names that differ only in capitals.
- **Build:** Small. Breaks rare 0.2 programs, so the checker should explain.

### 6. Joining a label and a value

- **Recommended:** `with` joins values into text with one space, in `show` and `set`. Example: `show "Total:" with total`.
- **Alternative:** Allow `+` on text. Breaks the decided "no mixing" rule and confuses `+`.
- **Build:** Small.

### 7. Notes

- **Recommended:** A line starting with `note`. Example: `note Moves photos out of Downloads.`
- **Alternative:** `#`, which AI already writes, but it doesn't start with a word.
- **Build:** Tiny.

### 8. Decimals (decided)

- **Question:** One number kind with exact decimals, or whole numbers only in version 1?
- **Why:** Money is a common first program.
- **Recommended:** One kind, stored exactly, so `0.1 + 0.2` is `0.3`. Example: `set price to 2.50`.
- **Alternative:** Whole numbers only (cents), or floating point, which shows `0.30000000000000004`.
- **Build:** Medium. Needs a dependency such as `rust_decimal`, which is yours to approve.

### 9. Division (decided)

- **Recommended:** Division rounds to at most 10 places by default. It and `round x to 2 places` round ties away from zero. Dividing by zero stops with a message naming the zero.
- **Alternative:** Whole-number division with a remainder. Surprising for money.
- **Build:** Small once decimals exist.

### 10. Lists (initial source slice decided)

The initial syntax is recorded in [decisions.md](../decisions.md#bounded-list-source-syntax): `list of`, `length of`, one-based `item N of`, `add`, indexed `remove` and indexed `replace`. Items are homogeneous, nested lists are excluded, and invalid indexes fail clearly.

Still open: typed empty-list construction, `for each` wording and scope, and whether a future loop may mutate the list it reads. The experimental module supports more operations than the source language currently exposes.

A draft interpreter implementation proposes `for each score in scores` as the
block opener and `end for` as its closer. The item name is new and local to
the loop body, and the source list cannot be reassigned or changed while it is
being read. See the
[bounded-lists proposal](bounded-lists.md#draft-for-each-source-proposal) for
the full candidate rules and the snapshot-iteration alternative. None of these
choices is approved yet.

### 11. Handling a failure

- **Recommended:** `try` ... `otherwise` ... `end try`, with `otherwise` required. Example in [error handling](error-handling.md).
- **Alternative:** A suffix such as `move file to "Pictures" or skip`. Shorter, but easy to miss when reading.
- **Build:** Medium.
- **Security:** Can't catch check-time mistakes, first-run refusals or the step limit.

### 12. File permission verbs (decided)

- **Question:** Separate reading, creating, changing, moving and deleting, or fewer?
- **Recommended:** All five. Example: `allow deleting files in "Downloads/old"`.
- **Alternative:** Three (reading, adding, removing). Shorter, but "removing" hides whether a file is moved or gone.
- **Security:** More verbs means the approval screen can mark exactly what's irreversible.

### 13. File types

- **Recommended:** `if kind of file is "picture"`. It reuses `is` with text.
- **Alternative:** `if file is a picture` from the sketch. Reads well but needs type words in the grammar.
- **Build:** Small either way. Needs a fixed list of kinds.

### 14. Secrets

- **Recommended:** `allow using secret "weather_key" for "weather.example.com"`. The secret is only ever sent to that site and can't be shown.
- **Alternative:** `allow using secret "weather_key"` with no site. Simpler, but a program could send it anywhere it's allowed to send.
- **Security:** Tying a secret to a site stops a leaked key going to the wrong place.

### 15. Window wording

- **Recommended:** `window` ... `end window` using `show` for text and `ask` for boxes, `button "Add"`, and `when "Add" is pressed` ... `end when`. See [desktop apps](desktop-apps.md).
- **Alternative:** New words for boxes (`box for text as name`). Clearer that it doesn't wait, but more to learn.
- **Build:** High. Needs a GUI library, which is yours to choose.

Next after these: task wording (`task`, `using`, `give back`, `do`) and the yes/no values.

### Yes/no values and expressions (open)

A draft branch connects scalar yes/no values and boolean expressions to
assignments, comparisons, `if`, lists and records. It uses the data-model
proposal's `yes`/`no` spelling; `true`/`false` is an alternative. Before
stabilizing the syntax, decide:

- Should the literals be `yes`/`no` or `true`/`false`?
- Should `if ready` be accepted, or should a check require `if ready is yes`?
- Should yes/no items be allowed in lists and fields, or only as standalone values?

The draft keeps the approved rule that one expression cannot mix `and` and
`or`, and short-circuits both operators. See
[data-model.md](data-model.md#yes-no-values-and-expressions-open-proposal).

### Explicit scalar type declarations (open)

A separate draft proposes `set name as text|number|boolean to value` as an
optional check while keeping inference as the default. Decide whether this
wording is suitable and whether the initial annotation set should include only
scalars or also bounded lists and records. Optional values need their own
representation and are not part of this draft. See
[data-model.md](data-model.md#optional-scalar-type-declarations-open-proposal).

### Numeric helper operations (open)

A draft proposes `remainder of a divided by b`, `absolute value of a`,
`smaller of a, b`, `larger of a, b`, `number from text` and `text from number`.
It uses exact decimal arithmetic, keeps the remainder sign from the left
operand, trims spaces when parsing numeric text, and permits full numeric
expressions in comparisons. The runtime conversion input is capped at 64 bytes
to bound repeat-loop work; decide whether these forms and edge cases are
appropriate before adding them to the stable specification. See
[arithmetic.md](arithmetic.md#numeric-helper-syntax-open-proposal).
