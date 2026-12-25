# First steps with ViLok

Start in the repository folder. Check a program before running it:

```sh
cargo run -- check examples/practice.vilok
cargo run -- run examples/practice.vilok
```

For a built release executable, build once and use the matching command for your terminal:

```sh
cargo build --release --locked
./target/release/vilok check examples/practice.vilok
./target/release/vilok run examples/practice.vilok
```

In PowerShell, use:

```powershell
.\target\release\vilok.exe check examples\practice.vilok
.\target\release\vilok.exe run examples\practice.vilok
```

Try answers `5`, `6` and `7`. ViLok prints:

```text
Question 1: What is 2 + 3?
answer: Correct!
Question 2: What is 4 + 2?
answer: Correct!
Question 3: What is 3 + 4?
answer: Correct!
Your score out of 3:
3
```

The transcript shows program output; typed answers are not echoed by ViLok itself. A number question asks again if the input is not a whole number. End-of-file stops the program with an error instead of showing a score.

## Change a question

In `examples/practice.vilok`, change the first question to `What is 2 + 4?`, its `if answer is 5` to `if answer is 6`, and its hint to `The answer is 6.` Save, check, then run the file again. Answer `6` first; the final score should still be `3` if you also answer the other two questions correctly.

## Fix a checker error

Check before running. `Line 4:` points to the line to inspect; blank lines count. Fix the wording there, run the check again, and only run after it says `Check passed. No steps ran.`

- Use straight double quotes (`"text"`), not curly quotes (`“text”`). The checker suggests straight quotes.
- Close each choice with `end if`. The checker says `Close this 'if' with 'end if' on its own line.`
- Store and update a number with forms such as `set total to 0` and `set total to total + deposit`.

## Ask an AI for help

You can paste this prompt with your program:

> Write a three-question ViLok number quiz using `set score to 0`, `show`, `ask for a number as answer`, `if answer is 5`, `otherwise`, `end if`, and `set score to score + 1`. Use whole-number addition questions and straight double quotes. Do not invent commands or syntax. Return only the ViLok program, then help me fix any lines rejected by `cargo run -- check examples/practice.vilok`.
