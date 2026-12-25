# ViLok

[![Check ViLok](https://github.com/sazid63/ViLok/actions/workflows/check.yml/badge.svg)](https://github.com/sazid63/ViLok/actions/workflows/check.yml)

ViLok is a small, security-first programming language that reads like plain English. It's made for beginners and for people who use AI to write code. Its promise is simple: **you can read what AI wrote.**

```text
note Work out a small order discount.
show "What is the price?"
ask for a number as price
show "How many items?"
ask for a number as quantity
set subtotal to price * quantity
if subtotal is at least 100 and quantity is more than 1
    show "You get 10 off. Total:" with (subtotal - 10)
otherwise
    show "Total:" with subtotal
end if
```

Read it out loud and you already know what it does. ViLok checks the whole program before it asks the first question. If something is wrong, it names the line and suggests the fix.

## Status

ViLok is an early preview. It runs programs in a terminal, and nothing has been released yet.

| Works today | Not yet |
| --- | --- |
| Text, whole numbers and exact decimals, including negatives | Lists and reusable tasks (approved internally, not connected yet) |
| `+`, `-` and `*`, with brackets when signs mix | Lists |
| `with` to join a label and a value | Reusable tasks |
| `show`, `ask for text`, `ask for a number` | File commands (permission model tested, still switched off) |
| `if` with `is`, `is not`, `is more than`, `is less than`, `is at least`, `is at most`, plus `and` or `or` | Websites and secrets |
| `otherwise`, `repeat 3 times` and `note` lines | Desktop windows |
| A checker that finds mistakes before anything runs | A published release or website |

The language rules on main are the approved 0.3 rules. The version number in `Cargo.toml` still says 0.2.0 until a release is approved. [docs/state.md](docs/state.md) has the full current picture.

## Try it

Install [Rust](https://rustup.rs/), open a terminal in this folder and run:

```sh
cargo run -- demo
cargo run -- check examples/discount.vilok
cargo run -- run examples/discount.vilok
```

The first command runs a built-in quiz. The second checks a program without running it. The third runs it. Try a price of 60 and a quantity of 2.

To write your own, save a file like `hello.vilok`, then run `cargo run -- check hello.vilok` and `cargo run -- run hello.vilok`. Once built with `cargo build --release --locked`, the program is `target/release/vilok` (`vilok.exe` on Windows) and you can use `vilok` in place of `cargo run --`.

You can also build a Windows, Linux or macOS package yourself, or run the browser playground locally. See the [installation guide](docs/installation.md) and the [playground](playground/README.md).

## The whole language on one screen

| Line | What it does |
| --- | --- |
| `set price to 20` | Stores a value. `is` never stores |
| `set total to price + tax` | Calculates with `+`, `-` or `*` |
| `show "Total:" with total` | Prints text and values on one line |
| `ask for a number as age` | Asks and stores the answer. Asks again if it isn't a number |
| `if age is at least 18` ... `otherwise` ... `end if` | Chooses one of two paths |
| `repeat 3 times` ... `end repeat` | Repeats some steps |
| `note Anything you like` | A note for people. ViLok skips it |

Names are lowercase with `_` between words, like `item_price`. The [one-page guide](docs/guide.md) explains every rule, and the [specification](docs/specification.md) has the exact grammar and messages.

## Safety

Today, a ViLok program can only read your answers and show text. It can't open files, reach the internet, read secrets or run other programs. The runner reads only the program file you choose, and limits on program size, answers and output stop a program from using too much memory. Don't type passwords into a program's questions.

Files and websites will need permission lines in plain English at the top of a program, like `allow reading files in "Downloads"`. ViLok will show what a program asks for before it runs and check again before anything risky, such as deleting a file. That model is designed and tested in a simulation, but it's switched off until the checks are finished. See the [permission language](docs/design/permission-language.md) and the [threat model](docs/design/threat-model.md).

## Documentation

- **Learn:** [first steps](docs/first-steps.md), [one-page guide](docs/guide.md), [troubleshooting](docs/troubleshooting.md) and [examples](examples)
- **Using AI:** [AI quickstart](docs/ai-quickstart.md) and [AI generation rules](docs/design/ai-generation-rules.md)
- **Reference:** [specification](docs/specification.md), [decisions](docs/decisions.md) and [current state](docs/state.md)
- **Where it's going:** [design documents](docs/design/README.md), [roadmap](docs/design/language-roadmap.md) and [open questions](docs/design/decisions-needed.md). These are proposals unless decisions.md says they're approved
- **Everything else:** [documentation index](docs/README.md)

## Help build it

Pick a task on the [project board](https://github.com/users/sazid63/projects/2/views/1) or a [good first issue](https://github.com/sazid63/ViLok/labels/good%20first%20issue). Read the [contributor guide](CONTRIBUTING.md) first. AI assistants start from [AGENTS.md](AGENTS.md).

Before opening a pull request, run:

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

GitHub runs the same checks on Windows, macOS and Linux. Browser checks for the playground and website are in the [contributor guide](CONTRIBUTING.md#browser-checks).

## License

ViLok is licensed under [GPL-3.0-or-later](LICENSE), as recorded in the [project decision](docs/decisions.md#project-license). Programs you write in ViLok belong to you.
