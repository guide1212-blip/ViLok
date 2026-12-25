# ViLok Playground

A lightweight, static, browser-based playground powered by the **real ViLok Rust interpreter compiled to WebAssembly**.

## Architecture

- **Rust owns the logic:** `src/lib.rs` exports the existing engine and a minimal `#[cfg(target_arch = "wasm32")]` C-ABI wrapper (`src/wasm.rs`) with zero new Rust dependencies. Lessons, examples, AI prompt text, tokenization and auto-indent rules live in `src/web/content.rs`, `src/web/highlight.rs` and `src/web/play.rs`, and are exported through the same WASM module.
- **Minimal browser glue:** `src/wasm.js` loads WASM and passes UTF-8 strings; `src/app.js` and `src/worker.js` only handle DOM events, the Web Worker and WASM calls. No separate JavaScript interpreter, highlighter or content data.
- **Isolated execution:** Programs run inside a Web Worker (`src/worker.js`) so clicking **Stop** terminates the worker immediately and keeps the UI responsive.
- **Zero runtime dependencies:** Vanilla ES modules, CSS custom properties, and safe `textContent` rendering (no `eval`, no `innerHTML` for user output, no CDN requests, no telemetry).
- **Transparent input model:** Because browser workers cannot block synchronously on live terminal stdin without `SharedArrayBuffer`/COOP/COEP headers, `ask` reads from the **Input lines** box upfront.

## Build & Run Locally

Requires Rust with the `wasm32-unknown-unknown` target. No Node.js is needed.

```sh
# 1. Build the WebAssembly interpreter
cargo rustc --lib --crate-type cdylib --target wasm32-unknown-unknown --release --locked

# 2. Assemble playground/dist/
cargo run --bin vilok-web -- playground-build

# 3. Verify the assembled artifacts
cargo run --bin vilok-web -- playground-test

# 4. Start the local dev server (http://127.0.0.1:4173)
cargo run --bin vilok-web -- playground-serve
```

`cargo test --locked` runs the Rust playground behaviour tests in `tests/web.rs`. Set `PORT` to use a different local port.

## Features

- Syntax-highlighted editor matching `editors/vscode/syntaxes/vilok.tmLanguage.json` (line numbers, active/error line highlighting, auto-indent, `Tab`/`Shift+Tab`, Find bar, adjustable font size, light/dark themes, copy, clear, reset, download `.vilok`).
- Keyboard shortcuts: `Ctrl/Cmd+Enter` (Run), `F8` (Check), `Esc` (Stop).
- Output terminal with clickable **Jump to line N** error links.
- 10 interactive beginner lessons with optional browser-only progress saving (`localStorage`, never terminal input).
- Example gallery (including `discount.vilok`, `price.vilok`, `quiz.vilok`, and `shopping.vilok`) using the 0.3 language forms.
- Copyable AI prompt guide for ChatGPT, Claude, Gemini, and Copilot.

## Security Boundaries

- Programs cannot access browser credentials, arbitrary local files, network APIs, or JavaScript execution.
- Output is capped at 256 KB per run inside `src/web/play.rs` (playground safeguard; official CLI limits are unchanged).
- All user output and error messages are rendered as plain text via `textContent`.
- `src/web/server.rs` sends a strict Content-Security-Policy allowing only `'self'` and `'wasm-unsafe-eval'`.

## Static Hosting

`playground/dist/` is completely static and ready for **GitHub Pages**, **Cloudflare Pages**, or **Vercel** (ensure `.wasm` files are served as `application/wasm`). Do not commit `playground/dist/` or generated `.wasm` binaries.

## Known Limitations

- Live interactive prompt-by-prompt stdin is not yet implemented (uses predefined **Input lines**).
- Automated tests exercise the shared Rust logic; compile the WASM module and check the affected flow in a browser after changes.
