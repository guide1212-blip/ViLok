# Write your first ViLok program with AI

Open this repository and start a terminal in its folder. The included [reading-minutes example](../examples/reading.vilok) is the program used below. ViLok checks a whole-number reading total without using file, network or shell commands.

## Copy this prompt

```text
Write a small daily reading-minutes tracker for examples/reading.vilok.
Use only these ViLok forms:
show "text", show name, show whole_number, show 2 + 3
show "Total:" with total
ask for text as name
ask for a number as name
set color to "blue"
set total to 0
set total to total + minutes
if answer is 5
if color is "blue"
if answer is at least 13 and answer is at most 19
otherwise
end if
repeat sessions times
repeat 3 times
end repeat
note a short explanation
Use whole numbers from -9223372036854775808 to 9223372036854775807.
Use lowercase names with _ between words, like total_minutes, and straight double quotes.
Text stays on one line and cannot contain another double quote.
Use +, - and * with spaces around the sign. The same sign can repeat; use brackets when mixing signs.
Compare with is, is not, is more than, is less than, is at least or is at most.
Ordering words work on numbers only. Join full checks with and or or, never both.
Use with to join text and values with one space. A note must be on its own line starting with note.
Do not invent commands or syntax.
If my request needs an unsupported feature, reply only:
UNSUPPORTED: followed by a short honest reason.
Otherwise return only raw ViLok lines, with no Markdown fence or explanation.
I will save the code and check it with:
cargo run -- check examples/reading.vilok
That check must pass before I run:
cargo run -- run examples/reading.vilok
The check validates syntax and does not run steps or ask questions.
```

This prompt restricts the AI to the current language. If it replies `UNSUPPORTED:`, decide what simpler version you can make with the listed forms; do not treat invented syntax as ViLok.

## Check, then run

From the repository folder:

```sh
cargo run -- check examples/reading.vilok
cargo run -- run examples/reading.vilok
```

For a release executable, build it first. On macOS or Linux:

```sh
cargo build --release --locked
./target/release/vilok check examples/reading.vilok
./target/release/vilok run examples/reading.vilok
```

In Windows PowerShell:

```powershell
cargo build --release --locked
.\target\release\vilok.exe check examples\reading.vilok
.\target\release\vilok.exe run examples\reading.vilok
```

A successful check means the syntax and all paths are valid; it does not mean the program has run. `check` never asks for answers; `run` executes the script and can still stop on missing input, a number out of range, or a result that is too large or too small.

With answers `2`, `12`, and `18`, the program prints:

```text
How many reading sessions today?
sessions: Minutes in session:
1
minutes: Minutes in session:
2
minutes: Reading minutes today:
30
```

Try these two cases:

| Answers | Expected total |
| --- | --- |
| `2`, `12`, `18` | 30 minutes |
| `0` | 0 minutes; no session prompt |

## Fix a typical AI mistake

If the AI writes `show Good morning`, check reports:

```text
Line 1: Put multi-word text in double quotes, like 'show "Hello there"'. No steps ran.
```

Change that line to `show "Good morning"`, check again, then run. `Line 1` identifies the first source line; blank lines count too. A failed check prints its message in the terminal without printing program results or asking its questions.

Never put passwords, API keys, private details or other secrets in a ViLok program, a chat, or an AI prompt.
