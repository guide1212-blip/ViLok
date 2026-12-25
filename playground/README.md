# ViLok Playground

A lightweight, static, browser-based playground powered by the **real ViLok Rust interpreter compiled to WebAssembly**.

## Architecture

- **Rust owns both interpreter and UI:** The dependency-free ViLok engine, content, highlighting and indentation logic remain in the root crate. The separate `web-ui` crate uses pinned `wasm-bindgen`, `web-sys` and `js-sys` browser bindings.
- **Isolated execution:** Rust's `web-ui/src/worker.rs` runs programs in a dedicated Web Worker; Stop terminates that worker and starts a fresh one. Request IDs prevent stale results from overwriting a later run.
- **Generated browser bridge:** No JavaScript application source is tracked. The build emits bindings and two small module initialization bootstraps; browsers still need these generated JavaScript files to instantiate WebAssembly and use browser APIs. No Node/npm/CDN/telemetry.
- **Safe rendering:** Rust DOM APIs insert program output and tokens as text, never executable HTML.
- **Transparent input model:** Because browser workers cannot block synchronously on live terminal stdin without `SharedArrayBuffer`/COOP/COEP headers, `ask` reads from the **Input lines** box upfront.

## Build & Run Locally

Requires Rust with the `wasm32-unknown-unknown` target. No Node.js is needed.

```sh
# 1. Install the matching build tools once
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.131 --locked

# 2. Compile Rust UI and assemble playground/dist/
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
