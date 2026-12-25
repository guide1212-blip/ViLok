# ViLok

[![Check ViLok](https://github.com/sazid63/ViLok/actions/workflows/check.yml/badge.svg)](https://github.com/sazid63/ViLok/actions/workflows/check.yml)

Read your first program out loud. What will it do if you type 15?

```text
show "What is 8 + 7?"
ask for a number as answer
if answer is 15
    show "Correct!"
otherwise
    show "The answer is 15."
end if
```

ViLok is an experimental programming language for beginners and people who use AI to write code. It checks the entire program before asking the first question. If something is wrong, it points to a line and suggests a fix.

## Join the project

[Pick a task on the board](https://github.com/users/sazid63/projects/2/views/1) · [First issues](https://github.com/sazid63/ViLok/labels/good%20first%20issue) · [Contributor guide](CONTRIBUTING.md) · [AI instructions](AGENTS.md)

## Try the quiz

If you have the Windows preview package, extract the ZIP and double-click `Try-ViLok.cmd`. To run your own examples, open PowerShell in the extracted folder and type `.\vilok.exe run examples\shopping.vilok`.

To build from this repository, install [Rust](https://rustup.rs/), open a terminal in the repository folder and run these commands.

```sh
cargo run -- demo
cargo run -- check examples/shopping.vilok
cargo run -- run examples/shopping.vilok
```

The first command runs the quiz. The second checks the shopping program without running it. The third asks your name and how many items you have. Try two items at 10 and 15 dollars. You should see a total of 25.

## Make it yours

Open [quiz.vilok](examples/quiz.vilok) in a text editor. Change the question, the correct answer and the hint. Save it, then run `cargo run -- run examples/quiz.vilok`. The built-in demo stays the same until you rebuild it.

- [One-page guide](docs/guide.md) for people and AI assistants
- [AI quickstart](docs/ai-quickstart.md) for writing and checking a first program
- [Adding two prices](examples/price.vilok) and [adding a basket of prices](examples/shopping.vilok)
- [Reading-minutes tracker](examples/reading.vilok) and [discount example](examples/discount.vilok)
- [Specification](docs/specification.md) for the 0.3 grammar and exact messages
- [Project state](docs/state.md) and [design decisions](docs/decisions.md)
- [Browser playground](playground/README.md), [local website](website/README.md) and [experimental editor support](editors/vscode/README.md)

## Safety and scope

This preview runs terminal scripts. Scripts can read your answers and display them. Keep passwords and other secrets out of prompts. The runner reads the program file you select. Scripts have no file, network, shell or window commands. File permissions and simple desktop windows are planned.

## Build and test

Run `cargo build --release --locked` to create `target/release/vilok` (`vilok.exe` on Windows). Run `cargo test --locked` for the tests. GitHub also checks formatting, Clippy warnings and release builds on Windows, macOS and Linux.

## License

The project owner chose [GPL-3.0-or-later for ViLok](docs/decisions.md#project-license). Programs you write in ViLok belong to you. The license file and Cargo metadata are still pending.
