# ViLok 0.3 specification

This describes what the interpreter in this repository actually does today: the approved 0.3 language rules, checked against `src/engine.rs` and `src/engine/parser.rs` on 2026-12-26. It does not describe proposed features. For those, see [design/README.md](design/README.md). The workspace package version stays 0.2.0 until Sajid approves a release number.

Each section starts with the plain version. "Exact rules" are for people building or testing the interpreter.

## Programs and lines

A program is a UTF-8 text file ending in `.vilok`. It has one command per line, read from top to bottom. Blank lines are skipped. Spaces and tabs at the start of a line (indentation) don't change anything; they only help people read blocks. A line starting with `note` is a note and is skipped.

Exact rules:

- A byte order mark at the start is ignored. Windows (CRLF) and Unix (LF) line endings both work.
- A line is trimmed of whitespace. If it is empty, or equal to `note`, or starts with `note` followed by whitespace, the whole line is skipped before tokenizing. Line numbers still count skipped lines.
- Other lines are split into words at whitespace. Text in double quotes counts as one word and must be followed by whitespace, `)`, or the end of the line. Parentheses `(` and `)` are separate words with or without spaces around them.
- Commands must be lowercase and spelled exactly. `Show` is an error.
- `note` must start the line. An inline `note`, or a line starting with `#`, is an error: "Write 'note' at the start of a note."

## Statements

There are six commands.

| Command | Form | What it does |
| --- | --- | --- |
| set | `set price to 20` | Stores a value under a name, replacing any old value |
| show | `show price` | Prints the value on its own line |
| ask | `ask for text as name` or `ask for a number as age` | Asks the person and stores the answer |
| if | `if age is 18` ... `otherwise` ... `end if` | Runs one of two blocks |
| repeat | `repeat 3 times` ... `end repeat` | Runs a block a number of times |
| note | `note anything` | Skips the rest of the line |

## Grammar

EBNF is a compact way to write grammar rules. `{ x }` means "zero or more x", `[ x ]` means "x is optional", and `|` means "or".

```ebnf
program    = { line } ;
line       = blank | note | statement ;
statement  = set | show | ask | if | repeat ;
set        = "set" name "to" expression ;
show       = "show" expression ;
ask        = "ask" "for" "text" "as" name
           | "ask" "for" "a" "number" "as" name ;
if         = "if" condition NEWLINE block
             [ "otherwise" NEWLINE block ] "end" "if" ;
repeat     = "repeat" value "times" NEWLINE block "end" "repeat" ;
note       = "note" [ any words on the same line ] ;
block      = { line } ;
condition  = comparison { "and" comparison }
           | comparison { "or" comparison } ;
comparison = value "is" [ test ] value ;
test       = "not" | "more" "than" | "less" "than"
           | "at" "least" | "at" "most" ;
expression = part { sign part } ;           (* every sign on a line is the same *)
part       = value | "(" expression ")" ;
sign       = "+" | "-" | "*" | "with" ;
value      = number | text | name ;
number     = [ "-" ] digit { digit } ;
text       = '"' { character except '"' and control characters } '"' ;
name       = lower { lower | "_" lower } ;
lower      = "a" .. "z" ;
digit      = "0" .. "9" ;
```

Exact decimals and `/` are implemented. `round expression to places` is available on the right of `set` and in `show`.

## Values

There are two kinds of value.

- **Numbers**: signed whole numbers and exact base-ten decimals. Whole numbers keep the existing range from -9223372036854775808 to 9223372036854775807. A minus touching the digits makes a negative number: `-3`. `- 3` with a space fails. Literals use up to 18 decimal places and the storage is canonical: `1`, `1.0` and `1.00` display as `1`.
- **Text**: any characters between straight double quotes, on one line, with no double quote or control character (such as a tab) inside. `""` is empty text.

A name holds one kind for the whole program: once a number, always a number. `with` joins numbers and text into text. `+`, `-` and `*` work only on numbers. `if` compares values of the same kind.

## Names

A name uses lowercase English letters A to Z, with `_` allowed only between letters: not at the start or end, and never two in a row. `a` is a valid name. Names with capital letters, digits or spaces are refused.

These words are reserved and cannot be names: `set`, `to`, `is`, `show`, `ask`, `for`, `text`, `number`, `as`, `if`, `otherwise`, `end`, `repeat`, `times`, `not`, `more`, `less`, `than`, `at`, `least`, `most`, `and`, `or`, `with`, `note`. (`a` is not reserved; it only has a job inside `ask` lines.)

Setting or asking for a name with a different kind from before is an error: "'price' cannot switch between text and numbers. Use a different name."

## Expressions

An expression is one value, or parts joined by signs. Every sign on one line must be the same. Chains are read left to right: `1 + 2 + 3` is 6, `10 - 3 - 2` is 5, and `2 * 3 * 4` is 24.

To use different signs in one expression, add brackets to say which part comes first: `price + (price * tax)` or `1 + (2 * 3)`. Without brackets, mixed signs fail with "Add brackets to show which part comes first, like a + (b - c)." Brackets can nest up to 32 levels. Empty brackets, a missing bracket, or a stray `)` are errors.

`+`, `-`, `*` and `/` take numbers only. Using text with them fails: "Only numbers can be used with +, -, or *. Use 'with' to join text." `x` is refused with "Use * to multiply."

`with` joins any values into Text with one ASCII space between each part. Numbers are written the same way `show` writes them: `show "Total:" with 25` prints `Total: 25`, and `"a" with "b" with 3` gives `a b 3`. `with` in `set` stores text.

Arithmetic uses checked exact decimals while running. Addition, subtraction and multiplication are exact; division rounds only the result to at most ten places, with ties away from zero. Rounding uses `round expression to 2 places`, with 0 to 18 places. Overflow and division by zero stop the run with the usual line and steps-completed diagnostic. Checking a program does not execute arithmetic.

## Input

`ask` prints the name followed by a colon, like `age: `, and waits for a line.

- **Text:** the whole line is kept, including spaces at either end. An empty line is accepted as empty text. A line with control characters is refused with "Enter plain text without control characters." and asked again.
- **A number:** spaces at either end are ignored. A leading `-` is accepted. Whole numbers and decimals such as `-4` and `2.50` are accepted. An invalid or out-of-range answer gets "Enter a number, like 5, -3 or 2.50." and is asked again.
- If input ends (the person closes it), the run stops with an error.

There is no separate prompt text, so programs `show` a question first.

## Output

`show` prints the value and a new line. Text is printed without its quotes. Numbers print in base ten with no leading zeros. `with` joins values into text before `show` prints it.

## Conditions

`if` compares two values, then runs the first block when the check is true and the `otherwise` block (if any) when it is false.

- `is` and `is not` work on two numbers or two pieces of text. Comparison is exact and type-matched: `"A"` is not `"a"`, and comparing a number with text fails: "Compare two numbers or two pieces of text. Check the quotes."
- `is more than`, `is less than`, `is at least` and `is at most` work on numbers only. Using text fails: "Only numbers can be more or less than each other. Use 'is' or 'is not' for text."
- `and` joins two or more complete comparisons: `if age is at least 13 and age is at most 19`. `or` does the same. `and` stops at the first false comparison and `or` at the first true one. Never mix `and` and `or` in one `if`: "Use either 'and' or 'or' in one 'if'. Put the other choice in an 'if' inside it."
- Each side of `and` or `or` must be a full comparison. `if age is 13 or 14` fails: "Write the whole check on both sides, like 'age is 13 or age is 14'."
- Symbol comparisons such as `>` or `>=` fail with the comparison words as a hint. `=` and `==` suggest `is`. A comparison compares single values, not arithmetic expressions; store the arithmetic on a line first.

## Repetition

`repeat n times` reads the count once, when the loop starts. Changing the name inside the loop doesn't change how many times it runs. A count of 0 skips the block. A negative count stops the run: "The repeat count cannot be negative. Use 0 or a positive number." Text as the count is refused by the checker.

## Blocks

`if` closes with `end if` and `repeat` with `end repeat`, each on its own line. `otherwise` belongs to the nearest open `if` and may appear only once in it. Blocks can nest up to 32 levels.

## When a name can be used

The checker makes sure every name has a value before it's used, on every possible path:

- After `set` or `ask`, the name can be used on later lines.
- A name first set inside an `if` can be used after `end if` only if both paths set it, to the same kind.
- A name first set inside `repeat` can't be used after `end repeat`, because the loop might run zero times.

## Errors

ViLok works in two stages.

1. **Check.** The whole program is checked before anything runs. The first problem stops it with `Line 4: <what to fix> No steps ran.` `vilok check` does only this stage.
2. **Run.** If a step fails while running, ViLok stops with `Line 6: <what went wrong> Steps completed: 12.`

Messages go to the error output and the program exits with code 1. Common slips get a specific hint, such as "Use 'otherwise' in place of 'else'." or "Write 'note' at the start of a note."

## Limits

These are temporary implementation limits, not language rules (see docs/state.md):

| Limit | Value |
| --- | --- |
| Smallest number | -9223372036854775808 |
| Largest number | 9223372036854775807 |
| Nested blocks | 32 |
| Nested brackets | 32 |
| Steps per run | 1,000,000. Each statement counts one, and each extra loop round counts one |
| Text | one line, no `"` or control character inside |

## Terminal commands

`vilok demo` runs the built-in quiz. `vilok check file.vilok` checks without running. `vilok run file.vilok` checks, then runs. A program can't read files, reach the internet, read secrets or run other programs. Only the file named on the command line is read.

## Intended or accidental

| Behavior | Status |
| --- | --- |
| Check everything before running | Intended (decided) |
| A name keeps one kind; `with` joins values as text | Intended (decided) |
| Ask again on a bad number | Intended (decided) |
| Prompt shows the name | Intended for now (the guide says to choose clear names) |
| One sign per expression; brackets for mixed signs | Intended (decided) |
| Words for comparisons; `and`/`or` never mixed | Intended (decided) |
| Lowercase names; command and joining words reserved | Intended (decided) |
| A name set to different kinds on two `if` paths is unusable after `end if` | Accidental, rare |
| No decimals, division, lists, functions, file commands or windows | Not built yet |
