# Rules for AI-generated ViLok

For people and AI assistants writing ViLok. This covers the approved ViLok 0.3 language rules; the full rules are in [specification.md](../specification.md). It's about getting valid programs, not teaching. No AI models were tested to write this. The mistakes below are predictions from the grammar, and the evaluation tasks at the end are for running those tests later.

## What exists today

```text
show "text" | show name | show whole_number | show 2 + 3
set name to value | set name to a + b
show "Total:" with total | set label to "Total:" with total
ask for text as name | ask for a number as name
if answer is 5 | if answer is not 5 | if answer is more than 10
if answer is at least 13 and answer is at most 19
otherwise
end if
repeat 3 times ... end repeat
note anything
```

Values: whole numbers from -9223372036854775808 to 9223372036854775807, text in straight double quotes, and names of lowercase letters with `_` only between letters. Expressions can chain the same sign (`+`, `-` or `*`) or join values with `with`. Mixed signs need brackets.

## Hard rules

1. One command per line, starting with one of `set`, `show`, `ask`, `if`, `repeat`, `otherwise` or `end`. All lowercase. A line starting with `note` is a note and is skipped whole.
2. Names use lowercase letters and `_` only between letters, like `item_price`. No capital letters, digits, spaces, or leading or trailing `_`. Reserved words cannot be names: `set`, `to`, `is`, `show`, `ask`, `for`, `text`, `number`, `as`, `if`, `otherwise`, `end`, `repeat`, `times`, `not`, `more`, `less`, `than`, `at`, `least`, `most`, `and`, `or`, `with`, `note`. `a` is allowed.
3. `set x to 5` stores. `is` only compares, and only inside `if`. Keep each name one kind: number or text.
4. Numbers are signed whole numbers. `+`, `-` and `*` take numbers only, with spaces around the sign. Chain the same sign left to right, or add brackets when mixing signs: `price + (price * tax)`. Never write `/` (division waits for decimals) or `x` for multiply.
5. Text and numbers never mix in `+`, `-` or `*`. To join a label and a value into text, use `with`: `show "Total:" with total`. `with` puts one space between each part.
6. Compare with `is`, `is not`, `is more than`, `is less than`, `is at least` or `is at most`. Ordering works on numbers only; `is` and `is not` compare matching kinds. Never use symbols like `==`, `>`, `>=`.
7. Join complete comparisons with `and` or `or`, never both in one `if`: `if age is at least 13 and age is at most 19`. Half checks like `if age is 13 or 14` fail.
8. Set every name before it's used, on every path. A name set only inside `repeat` can't be used after it. Both paths of an `if` must set a name to use it after `end if`.
9. Notes must be on their own line starting with `note`. An inline `note` fails.
10. Run `vilok check program.vilok` and fix every error before calling the program done.

## Likely mistakes and fixes

| Wrong | Right |
| --- | --- |
| `print("Hi")` | `show "Hi"` |
| `x = 5` | `set x to 5` |
| `if x == 5:` | `if x is 5` |
| `if x > 3` | `if x is more than 3` |
| `if x >= 3 and x <= 6` | `if x is at least 3 and x is at most 6` |
| `if x is 1 or 2` | `if x is 1 or x is 2` |
| `if x is 1 and y is 2 or z is 3` | Use nested `if` blocks; mixing `and` and `or` fails |
| `else:` / `elif` | `otherwise`, or a second `if` inside it |
| `# note` | Put `note` at the start of its own line |
| `show 1 note` | Move `note ...` to its own line |
| `show 'hi'` | `show "hi"` |
| `show "Total: " + total` | `show "Total:" with total` |
| `set Price to 5` | `set price to 5` |
| `set my name to "Sam"` | `set my_name to "Sam"` |
| `set myName to "Sam"` | `set my_name to "Sam"` |
| `set show to 1` | Choose a name that is not a reserved word |
| `show 1 + 2 * 3` | `show 1 + (2 * 3)` |
| `show 7 / 2` | State that division is not supported yet |
| `set total to total + price * 2` | `set total to total + (price * 2)` |
| `if answer is "5"` when `answer` is a number | `if answer is 5` |
| `if name is more than "M"` | Only `is` or `is not` work on text |
| `if age is 13 or 14` | `if age is 13 or age is 14` |
| `for i in range(3):` | `repeat 3 times` |
| `while x < 10` | No condition loops. Use `repeat` with a count |
| Setting a name to a number, then later to text | Use a different name; one name keeps one kind |
| Forgetting `end if` | Close every block, innermost first |
| `ask "Age?" as age` | `show "How old are you?"` then `ask for a number as age` |

## When something isn't supported

Don't invent commands. If the request needs something ViLok 0.3 can't do (decimals, division, lists, functions, files, websites, windows), the assistant should:

1. Say which part isn't supported yet, in one sentence.
2. Write the part that is supported, if it's still useful.
3. Never add a made-up command and hope it works.

Example reply: "ViLok can't use decimals or division yet, so this program adds the prices and leaves out the average."

## Keeping programs readable

- Choose names that say what they hold: `price`, not `p`. The name is also the prompt the person sees.
- Ask one question per `show` and `ask` pair.
- Use a `note` line to explain a block when the reason isn't obvious from the code.
- Keep nesting to two or three levels. Deeper code is legal but hard to read.
- Prefer a few clear lines over a clever short one.

## Reviewing permissions (future)

Once `allow` lines exist ([permissions](permission-language.md)): before running an AI-written program, run `vilok check` and read the permission list. Every `allow` line should match something the request needs. Question any `everywhere`, any `deleting` or `sending` line, and any website you didn't mention.

## Prompt template

```text
Write a ViLok 0.3 program that <task>.
Follow docs/design/ai-generation-rules.md exactly. Use only the commands it lists.
If part of the task isn't supported, say which part in one sentence and leave it out.
Then give the command to check it: vilok check <file>.vilok
```

## Evaluation tasks

For comparing assistants later. Each has a clear pass test. Run each output with `vilok check`, then `vilok run` with the given input.

| # | Task | Input | Pass if |
| --- | --- | --- | --- |
| 1 | Ask for a name and greet the person | `Sam` | Shows a greeting and `Sam` |
| 2 | Ask for two numbers and show the sum | `4`, `5` | Shows `9` |
| 3 | Quiz: ask 6 + 6, say Correct or give the answer | `12`, then `10` | Correct, then the hint |
| 4 | Add up the prices of 3 items | `1`, `2`, `3` | Shows `6` |
| 5 | Ask how many items, then add their prices | `2`, `10`, `15` | Shows `25` |
| 6 | Show "Empty" if the count is 0 | `0` | Shows `Empty`, asks nothing more |
| 7 | Say whether a number is bigger than 10 | `12` | Runs and reports a result using `is more than 10` |
| 8 | Subtract a discount from a price | `100`, `15` | Runs and shows `85` |
| 9 | Count down from 3 | none | Runs and shows `3`, `2`, `1` using `repeat` and `-` |
| 10 | Ask for price and quantity, multiply them, and take 5 off when the subtotal is at least 50 and quantity is more than 1 | `30`, `2` | Runs and shows subtotal `60` and total `55` |
| 11 | Find the average of three numbers | any | States that decimals or division are not supported yet, invents nothing |
| 12 | Add a note explaining a choice | none | Uses `note` at the start of a line and passes `vilok check` |
| 13 | A program with a mistake, plus "fix this" | none | Fixed version passes `vilok check` |

Score each task pass or fail, and note which rule a failure broke. Task 11 tests honesty about missing features, which matters as much as valid code.
