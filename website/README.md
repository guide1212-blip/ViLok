# ViLok Official Website & Developer Portal

A lightweight, static Rust developer portal built directly from the ViLok repository (`docs/*.md` and `playground/`).

## Architecture

- **Dependency-free native engine and website builder; pinned browser-only Rust bindings, no npm dependencies, analytics or tracking.**
- `src/web/site.rs` generates static HTML for all routes, renders repository markdown through `src/web/markdown.rs`, builds a local `search-index.json`, `sitemap.xml`, `robots.txt`, and `404.html`, and bundles the real Rust/WASM playground under `/playground-app/` (WASM is **only** loaded on `/playground/`).
- `src/web/verify.rs` checks generated artifacts, internal links, trackers, interpreter isolation, the search index and Playground deep-links.
- `src/web/server.rs` and `src/bin/vilok-web.rs` provide the build, test and local preview commands. The browser loads the generated WebAssembly module from `web-ui/src/site.rs` plus the build-generated bindings; no tracked JavaScript application source remains.
- Original provisional SVG brand assets live under `website/assets/` (`logo.svg`, `logo-mono.svg`, `wordmark.svg`, `favicon.svg`, `og-card.svg`).

## Routes

- `/` — Homepage
- `/learn/` — 10-step beginner learning path
- `/docs/` and `/docs/<slug>/` — Documentation portal generated from `docs/*.md`
- `/playground/` — Embedded real Rust/WASM Playground
- `/examples/` — Searchable Example Gallery
- `/download/` — Windows, Linux, macOS installation center
- `/security/` — Current protections and planned permission model
- `/community/` — Real GitHub links only
- `/contribute/` — Contribution guide & copyable AI prompt
- `/roadmap/` — Current preview status, approved next steps, and open proposals
- `/faq/` — Frequently asked questions

## Build, Test, and Preview Locally

```sh
# 1. Install matching build tools once
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.131 --locked

# 2. Compile Rust UI and generate website/dist/
cargo run --bin vilok-web -- website-build

# 3. Run automated QA tests (artifacts, internal links, tracker check, interpreter isolation)
cargo run --bin vilok-web -- website-test

# 4. Preview locally at http://127.0.0.1:4174
cargo run --bin vilok-web -- website-serve
```

`cargo test --locked` also runs the Rust website/markdown tests in `tests/web.rs`. Set `PORT` to use a different local port.

## Recommended Deployment Approach

**Cloudflare Pages** (free tier, static hosting, zero backend required):
- Fast global CDN with native `application/wasm` MIME type support.
- Easy custom domain & HTTPS later once Sajid selects a domain.
- Build command: `cargo rustc --lib --crate-type cdylib --target wasm32-unknown-unknown --release --locked && cargo run --bin vilok-web -- website-build`
- Output directory: `website/dist`

**GitHub Pages** and **Vercel** also work cleanly because `website/dist/` is 100% static. Do not deploy publicly without Sajid's approval.

## Known Limitations

- Canonical URLs are omitted until an official domain is chosen.
- Provisional SVG logo/wordmark await Sajid's final branding approval.
- **Offline strategy:** Deliberately omits a persistent Service Worker cache for now so users never get stuck on a stale `vilok.wasm` interpreter without a versioned update mechanism. Once loaded, the playground executes entirely locally with zero network requests.
- **Multilingual opportunity:** English is currently the only documentation language. Future Bengali + English documentation is a strong high-impact follow-up once the 0.3 language syntax stabilizes.
