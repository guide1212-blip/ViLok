# ViLok in one page

Save your program as plain UTF-8 text with a name like `hello.vilok`. Write one command per line. Use lowercase commands and straight double quotes. Blank lines are fine. A line starting with `note` is a note; ViLok skips it.

```text
show "What is your name?"
ask for text as name
show "Hello!" with name
```

`with` joins text and values into one piece of text with a space between each part: `"Hello!" with name` shows `Hello! Sam`. Quotes tell ViLok to show the exact words inside them. Without quotes, `name` means the answer you stored. The prompt uses the name you choose, so choose something clear.

## Keep a running total

```text
set total to 0
repeat 3 times
    ask for a number as price
    set total to total + price
end repeat
show "Total:" with total
```

`set` stores a value or replaces it. The right side uses the previous value. You can also store text with `set color to "blue"`. Keep each name either text or a number; names are lowercase letters with `_` between words, like `item_price`. A number prompt asks again until it gets a whole number, including negative numbers like `-3`.

Numbers can be signed whole numbers or exact decimals. Use `+`, `-`, `*` and `/` with spaces around the sign. Chain the same sign: `total + price + tax`. To mix signs, add brackets: `price + (price * tax)`. Division rounds longer results to ten decimal places. Use `round (total / 3) to 2 places` for explicit rounding. Ties round away from zero.

Use a number or a stored count after `repeat`. ViLok reads the count once. A zero count skips the block, so set any running total before the repeat starts.

## Make a choice

```text
if total is 0
    show "Nothing to pay."
otherwise
    show "Please pay at the counter."
end if
```

Compare with `is`, `is not`, `is more than`, `is less than`, `is at least` or `is at most`. The four ordering words work on numbers only; `is` and `is not` compare two numbers or two pieces of text, and capitalization matters. Join whole checks with `and` or with `or`, never both in one `if`: `if age is at least 13 and age is at most 19`. Leave out `otherwise` and its lines if you only need the first choice. Indent to help readers. Always write the closing words.

## Keep a list

```text
set groceries to list of "milk", "bread", "eggs"
show "Items:" with length of groceries
show item 1 of groceries
add "apples" to groceries
replace item 2 of groceries with "wholegrain bread"
remove item 3 from groceries
show groceries
```

`list of` makes a list of text or numbers, all one kind. Item numbers start at 1. `add` puts an item at the end; `remove` and `replace` use an existing item number. A missing item is an error. A list literal needs an item; lists cannot be nested, compared or copied to another name yet, and `for each` has not been added.

## Change the quiz

Open `examples/quiz.vilok`. Change the question to `What is 6 + 6?`, the expected answer to `12`, and the hint to `The answer is 12.` Save the file. From the repository folder, run `cargo run -- run examples/quiz.vilok`.

Type `12` to see `Correct!`. Run it again and type `10` to see the hint. Try `examples/discount.vilok` to see a note, `*`, `-`, comparisons and `with`.

## Check your work

Run `vilok check hello.vilok`, then `vilok run hello.vilok`. From source, use `cargo run --` in place of `vilok`.

This preview supports only the commands above. Names use lowercase English letters with `_` only between letters; the named words (`set`, `to`, `is`, `show`, `ask`, `for`, `text`, `number`, `as`, `if`, `otherwise`, `end`, `repeat`, `times`, `not`, `more`, `less`, `than`, `at`, `least`, `most`, `and`, `or`, `with`, `note`) are reserved. Text fits on one line without double quotes inside it. A program can nest 32 blocks and 32 brackets and run up to one million steps.
