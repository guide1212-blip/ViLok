use std::fs;
use std::path::{Path, PathBuf};

use super::content::{AI_PROMPT_TEMPLATE, EXAMPLES, LESSONS};
use super::highlight::highlight_html;
use super::markdown::render_markdown;
use super::{escape_html, json_string};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const REPO_URL: &str = "https://github.com/sazid63/ViLok";
const BOARD_URL: &str = "https://github.com/users/sazid63/projects/2/views/1";

struct NavItem {
    href: &'static str,
    label: &'static str,
}

const NAV: &[NavItem] = &[
    NavItem {
        href: "/learn/",
        label: "Learn",
    },
    NavItem {
        href: "/docs/",
        label: "Docs",
    },
    NavItem {
        href: "/playground/",
        label: "Playground",
    },
    NavItem {
        href: "/examples/",
        label: "Examples",
    },
    NavItem {
        href: "/download/",
        label: "Download",
    },
    NavItem {
        href: "/security/",
        label: "Security",
    },
    NavItem {
        href: "/community/",
        label: "Community",
    },
];

pub struct DocPage {
    pub slug: &'static str,
    pub file: &'static str,
    pub group: &'static str,
    pub title: &'static str,
    pub summary: &'static str,
}

pub const DOC_PAGES: &[DocPage] = &[
    DocPage {
        slug: "guide",
        file: "guide.md",
        group: "Getting Started",
        title: "One-page language guide",
        summary: "Every currently supported ViLok command on one page.",
    },
    DocPage {
        slug: "installation",
        file: "installation.md",
        group: "Getting Started",
        title: "Installation",
        summary: "Windows, Linux, and macOS setup instructions.",
    },
    DocPage {
        slug: "troubleshooting",
        file: "troubleshooting.md",
        group: "Practical Programming",
        title: "Troubleshooting",
        summary: "Fixes for common mistakes using real ViLok error messages.",
    },
    DocPage {
        slug: "state",
        file: "state.md",
        group: "Developer Resources",
        title: "Current state",
        summary: "What works today in the ViLok preview and what is in progress.",
    },
    DocPage {
        slug: "decisions",
        file: "decisions.md",
        group: "Developer Resources",
        title: "Design decisions",
        summary: "Agreed language principles, safety model, and licensing.",
    },
    DocPage {
        slug: "developer-experience-audit",
        file: "developer-experience-audit.md",
        group: "Developer Resources",
        title: "DX audit",
        summary: "Evaluation across beginners, AI developers, and older hardware.",
    },
    DocPage {
        slug: "beginner-review",
        file: "beginner-review.md",
        group: "Developer Resources",
        title: "Beginner review",
        summary: "First-timer review of syntax friction in ViLok 0.2.0.",
    },
    DocPage {
        slug: "release-checklist",
        file: "release-checklist.md",
        group: "Developer Resources",
        title: "Release checklist",
        summary: "Security, testing, packaging, and baseline measurements.",
    },
    DocPage {
        slug: "language-proposals",
        file: "language-proposals.md",
        group: "Future Features",
        title: "Language proposals",
        summary: "Draft ideas awaiting Sajid's approval (not yet implemented).",
    },
];

struct SearchEntry {
    title: String,
    url: String,
    category: String,
    summary: String,
    keywords: String,
}

#[derive(Debug)]
pub struct BuildStats {
    pub routes: usize,
    pub total_bytes: u64,
    pub has_wasm: bool,
}

fn code_block(code: &str, lang: &str) -> String {
    let body = if lang == "vilok" {
        highlight_html(code)
    } else {
        escape_html(code)
    };
    format!(
        "<div class=\"code-block\" data-lang=\"{}\"><button class=\"copy-code-btn\" type=\"button\" data-copy>Copy</button><pre><code>{}</code></pre></div>",
        escape_html(lang),
        body
    )
}

fn layout(title: &str, description: &str, current_path: &str, body: &str) -> String {
    let nav_html = NAV
        .iter()
        .map(|item| {
            let active = current_path == item.href
                || (item.href != "/" && current_path.starts_with(item.href));
            let marker = if active { " aria-current=\"page\"" } else { "" };
            format!(
                "<a href=\"{}\"{}>{}</a>",
                item.href,
                marker,
                escape_html(item.label)
            )
        })
        .collect::<String>();
    let escaped_title = escape_html(title);
    let escaped_description = escape_html(description);
    format!(
        r##"<!doctype html>
<html lang="en" data-theme="dark">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>{escaped_title}</title>
  <meta name="description" content="{escaped_description}">
  <meta property="og:title" content="{escaped_title}">
  <meta property="og:description" content="{escaped_description}">
  <meta property="og:type" content="website">
  <meta property="og:image" content="/assets/og-card.svg">
  <link rel="icon" type="image/svg+xml" href="/assets/favicon.svg">
  <link rel="stylesheet" href="/assets/styles.css">
</head>
<body>
  <a class="skip-link" href="#main">Skip to content</a>
  <header class="site-header">
    <div class="container nav-inner">
      <a class="brand" href="/">
        <img src="/assets/logo.svg" alt="" width="30" height="30">
        <span>ViLok</span>
      </a>
      <nav class="nav-links" id="navLinks" aria-label="Primary navigation">
        {nav_html}
      </nav>
      <div class="nav-actions">
        <button id="searchToggle" class="btn btn-ghost btn-sm" type="button" aria-label="Search documentation">Search</button>
        <button id="themeToggle" class="btn btn-ghost btn-sm" type="button" aria-label="Toggle light or dark theme">Theme</button>
        <button id="menuToggle" class="btn btn-secondary btn-sm menu-btn" type="button" aria-expanded="false" aria-controls="navLinks">Menu</button>
      </div>
    </div>
  </header>

  <div id="searchBackdrop" class="search-backdrop" hidden role="dialog" aria-modal="true" aria-label="Search ViLok">
    <div class="search-dialog">
      <div class="search-input-wrap">
        <label class="sr-only" for="searchInput">Search docs, examples, and FAQs</label>
        <input id="searchInput" type="search" placeholder="Search docs, keywords, examples, errors…" autocomplete="off">
        <button id="searchClose" class="btn btn-ghost btn-sm" type="button">Esc</button>
      </div>
      <div id="searchResults" class="search-results"></div>
    </div>
  </div>

  <main id="main">
    {body}
  </main>

  <footer class="site-footer">
    <div class="container">
      <div class="footer-grid">
        <div>
          <a class="brand" href="/">
            <img src="/assets/logo.svg" alt="" width="24" height="24">
            <span>ViLok</span>
          </a>
          <p>Lightweight, security-first, English-based programming language. You can read what AI wrote.</p>
        </div>
        <div>
          <strong>Learn</strong>
          <ul class="footer-links">
            <li><a href="/learn/">10-step learning path</a></li>
            <li><a href="/docs/">Documentation</a></li>
            <li><a href="/examples/">Example gallery</a></li>
            <li><a href="/playground/">Playground</a></li>
          </ul>
        </div>
        <div>
          <strong>Project</strong>
          <ul class="footer-links">
            <li><a href="/download/">Download</a></li>
            <li><a href="/security/">Security</a></li>
            <li><a href="/roadmap/">Roadmap</a></li>
            <li><a href="/faq/">FAQ</a></li>
          </ul>
        </div>
        <div>
          <strong>Open Source</strong>
          <ul class="footer-links">
            <li><a href="/community/">Community</a></li>
            <li><a href="/contribute/">Contribute &amp; AI guide</a></li>
            <li><a href="{REPO_URL}" target="_blank" rel="noopener noreferrer">GitHub</a></li>
            <li><a href="{BOARD_URL}" target="_blank" rel="noopener noreferrer">Project board</a></li>
          </ul>
        </div>
      </div>
      <div class="footer-bottom">
        <span>Preview {VERSION} · Under active development · Provisional SVG branding</span>
        <span>GPL-3.0-or-later (programs you write belong to you) · Zero analytics or tracking</span>
      </div>
    </div>
  </footer>
  <script type="module" src="/assets/ui-page.js"></script>
</body>
</html>"##
    )
}

fn build_homepage() -> String {
    let sample = "note Ask and greet\nshow \"What is your name?\"\nask for text as name\nshow \"Welcome!\" with name";
    let body = format!(
        r#"
    <section class="hero">
      <div class="container hero-grid">
        <div>
          <span class="status-pill">Preview {VERSION} · Under active development</span>
          <h1>Programming that reads like English.</h1>
          <p class="hero-lead">ViLok is a lightweight programming language built for humans and AI. Write programs you can understand — <strong>you can read what AI wrote.</strong></p>
          <div class="hero-actions">
            <a class="btn btn-primary" href="/playground/">Try ViLok</a>
            <a class="btn" href="/learn/">Get Started</a>
            <a class="btn btn-ghost" href="{REPO_URL}" target="_blank" rel="noopener noreferrer">View on GitHub</a>
          </div>
        </div>
        <div>
          {}
          <p style="font-size:13px;color:var(--text-muted);margin:6px 0 0;">Real ViLok code using the approved 0.3 language rules — checks every line before running. <a href="/playground/">Run it in the Playground →</a></p>
        </div>
      </div>
    </section>

    <section class="section">
      <div class="container">
        <div class="section-header">
          <h2>Why ViLok exists</h2>
          <p>AI can write code fast, but beginners often cannot tell what a script will do before running it. ViLok trades clever shortcuts for clarity.</p>
        </div>
        <div class="grid-3">
          <article class="card">
            <h3>Readable English syntax</h3>
            <p>One exact way to say each thing, lowercase commands, and closing words like <code>end if</code> and <code>end repeat</code>.</p>
          </article>
          <article class="card">
            <h3>Built for AI workflows</h3>
            <p>The entire current language fits on <a href="/docs/guide/">one page</a> so any AI assistant can learn it and validate output with <code>vilok check</code>.</p>
          </article>
          <article class="card">
            <h3>Security-first direction</h3>
            <p>In preview {VERSION}, scripts have no file, network, shell, or window access. Plain-English permission prompts are planned before adding them.</p>
          </article>
          <article class="card">
            <h3>Tiny &amp; portable</h3>
            <p>Native Rust engine with zero external crates. Runs on older computers and ships cleanly to the browser via WebAssembly.</p>
          </article>
          <article class="card">
            <h3>Learn through examples</h3>
            <p>Start with a greeting, build a quiz, and total a shopping basket in minutes using the <a href="/examples/">example gallery</a>.</p>
          </article>
          <article class="card">
            <h3>Open development</h3>
            <p>Built in public under GPL-3.0-or-later. Programs you write in ViLok belong entirely to you.</p>
          </article>
        </div>
      </div>
    </section>

    <section class="section section-alt">
      <div class="container grid-2">
        <div>
          <h2>Current status &amp; next steps</h2>
          <p style="color:var(--text-muted);">ViLok {VERSION} is a working terminal and browser preview with the approved 0.3 language rules. You can store text and signed whole numbers, use <code>+</code>, <code>-</code> and <code>*</code> with brackets, join values with <code>with</code>, ask questions, compare with words, combine checks with <code>and</code>/<code>or</code>, and repeat steps.</p>
          <div class="callout">Planned features like decimals, division, file permissions, lists, and simple desktop windows are <strong>not implemented yet</strong>. See the <a href="/roadmap/">roadmap</a> for current rules and approved next steps.</div>
        </div>
        <div class="card">
          <h3>Ready to contribute?</h3>
          <p>ViLok welcomes documentation, beginner feedback, editor support, and Rust improvements. Start with a small unclaimed task.</p>
          <div class="card-actions">
            <a class="btn btn-primary btn-sm" href="/contribute/">Contribution guide</a>
            <a class="btn btn-sm" href="{BOARD_URL}" target="_blank" rel="noopener noreferrer">Project board</a>
            <a class="btn btn-sm" href="{REPO_URL}/labels/good%20first%20issue" target="_blank" rel="noopener noreferrer">Good first issues</a>
          </div>
        </div>
      </div>
    </section>"#,
        code_block(sample, "vilok")
    );
    layout(
        "ViLok — Programming that reads like English",
        "ViLok is a lightweight, security-first programming language built for humans and AI. You can read what AI wrote.",
        "/",
        &body,
    )
}

fn build_learn_page() -> String {
    let cards = LESSONS
        .iter()
        .map(|lesson| {
            format!(
                r#"<article class="card">
      <span class="card-meta">Lesson {} of {}</span>
      <h3>{}</h3>
      <p>{}</p>
      {}
      <p><strong>Exercise:</strong> {}</p>
      <p style="font-size:13px;margin-top:4px;"><strong>Hint:</strong> {}</p>
      <div class="card-actions">
        <a class="btn btn-primary btn-sm" href="/playground/?lesson={}">Try in Playground</a>
        <button class="btn btn-sm" type="button" data-download-code data-filename="lesson-{}.vilok">Download .vilok</button>
      </div>
    </article>"#,
                lesson.id,
                LESSONS.len(),
                escape_html(lesson.title),
                escape_html(lesson.explanation),
                code_block(lesson.code, "vilok"),
                escape_html(lesson.exercise),
                escape_html(lesson.hint),
                lesson.id,
                lesson.id
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    let body = format!(
        r#"<section class="page-hero"><div class="container">
      <h1>Learn ViLok</h1>
      <p>Ten short lessons using only supported ViLok commands. Open any step in the <a href="/playground/">interactive Playground</a> to edit and run it immediately.</p>
    </div></section>
    <section class="section"><div class="container grid-2">{cards}</div></section>"#
    );
    layout(
        "Learn ViLok — 10-step beginner path",
        "Learn ViLok step by step with real examples, small exercises, and hints.",
        "/learn/",
        &body,
    )
}

fn build_examples_page() -> String {
    let mut categories = Vec::new();
    for example in EXAMPLES {
        if !categories.contains(&example.category) {
            categories.push(example.category);
        }
    }
    let options = categories
        .iter()
        .map(|category| {
            format!(
                "<option value=\"{}\">{}</option>",
                escape_html(category),
                escape_html(category)
            )
        })
        .collect::<String>();
    let cards = EXAMPLES
        .iter()
        .map(|example| {
            let search_text = format!(
                "{} {} {} {}",
                example.title, example.category, example.description, example.code
            );
            format!(
                r#"<article class="card" data-example-card data-category="{}" data-search-text="{}">
      <span class="card-meta">{} · {}</span>
      <h3 id="{}">{}</h3>
      <p>{}</p>
      {}
      <p style="font-size:13px;"><strong>Expected:</strong> {}</p>
      <div class="card-actions">
        <a class="btn btn-primary btn-sm" href="/playground/?example={}">Try in Playground</a>
        <button class="btn btn-sm" type="button" data-download-code data-filename="{}.vilok">Download .vilok</button>
      </div>
    </article>"#,
                escape_html(example.category),
                escape_html(&search_text),
                escape_html(example.category),
                escape_html(example.difficulty),
                escape_html(example.id),
                escape_html(example.title),
                escape_html(example.description),
                code_block(example.code, "vilok"),
                escape_html(example.expected),
                escape_html(example.id),
                escape_html(example.id)
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    let body = format!(
        r#"<section class="page-hero"><div class="container">
      <h1>Example gallery</h1>
      <p>Every example below runs in the real ViLok interpreter (preview {VERSION} with the approved 0.3 language rules) and is tested in the playground test suite.</p>
    </div></section>
    <section class="section"><div class="container">
      <div class="filter-bar">
        <label class="sr-only" for="exampleSearch">Search examples</label>
        <input id="exampleSearch" type="search" placeholder="Search examples by name or keyword…">
        <label class="sr-only" for="exampleCategory">Filter by category</label>
        <select id="exampleCategory" class="btn"><option value="all">All categories</option>{options}</select>
      </div>
      <div class="grid-2">{cards}</div>
    </div></section>"#
    );
    layout(
        "Examples — ViLok",
        "Verified ViLok example programs organized by category.",
        "/examples/",
        &body,
    )
}

fn build_playground_page(has_wasm: bool) -> String {
    let inner = if has_wasm {
        "<div class=\"playground-frame-wrap\"><iframe class=\"playground-frame\" data-src=\"/playground-app/index.html\" src=\"about:blank\" title=\"Interactive ViLok Playground\"></iframe><noscript><p>WebAssembly and its browser bindings are needed for the embedded playground. <a href=\"/playground-app/index.html\">Open standalone playground</a>.</p></noscript></div>".to_string()
    } else {
        "<div class=\"callout\">The Rust browser UI was not included in this static build. Install the pinned wasm-bindgen CLI and run <code>cargo run --bin vilok-web -- website-build</code>.</div>".to_string()
    };
    let body = format!(
        r#"<section class="page-hero"><div class="container">
      <h1>ViLok Playground</h1>
      <p>Powered by the real Rust interpreter compiled to WebAssembly inside an isolated Web Worker. Nothing leaves your browser.</p>
    </div></section>
    <section class="section" style="padding-top:16px;"><div class="container">
      {inner}
      <p style="font-size:13px;color:var(--text-muted);">Need the standalone full-screen view? <a href="/playground-app/index.html">Open Playground full screen</a>. Program input uses predefined <strong>Input lines</strong>; see <a href="/docs/guide/">the one-page guide</a> for supported commands.</p>
    </div></section>"#
    );
    layout(
        "Playground — ViLok",
        "Write, check, and run ViLok programs in your browser with WebAssembly.",
        "/playground/",
        &body,
    )
}

fn build_download_page() -> String {
    let body = format!(
        r#"<section class="page-hero"><div class="container">
      <h1>Download &amp; install</h1>
      <p id="detectedOs">Choose your platform below. No public GitHub Releases have been published yet — preview {VERSION} can be built from source or packaged locally with the included scripts.</p>
    </div></section>
    <section class="section"><div class="container">
      <div class="callout">Preview {VERSION} status: Official signed public release downloads are <strong>not yet published</strong>. Do not expect external installer links — use the verified source build and packaging commands below.</div>
      <div class="grid-3">
        <article class="card">
          <span class="card-meta">Windows x86-64 (Tested)</span>
          <h3>Portable ZIP package</h3>
          <p>Creates <code>ViLok/vilok.exe</code>, <code>Try-ViLok.cmd</code>, <code>START-HERE.txt</code>, <code>examples/</code>, <code>docs/</code>, and a SHA-256 checksum.</p>
          {}
        </article>
        <article class="card">
          <span class="card-meta">Linux x86-64 / ARM64</span>
          <h3>Portable tar.gz</h3>
          <p>Preserves executable permissions and writes a SHA-256 checksum file. Verified on GitHub Actions Ubuntu runners.</p>
          {}
        </article>
        <article class="card">
          <span class="card-meta">macOS Intel / Apple Silicon</span>
          <h3>Portable tar.gz</h3>
          <p>Requires Xcode Command Line Tools and Rust. Verified on GitHub Actions macOS runners.</p>
          {}
        </article>
      </div>
      <div style="margin-top:28px;" class="card">
        <h3>Build directly from source (all platforms)</h3>
        {}
        <div class="card-actions">
          <a class="btn btn-sm" href="/docs/installation/">Full installation guide</a>
          <a class="btn btn-sm" href="/docs/troubleshooting/">Troubleshooting</a>
        </div>
      </div>
    </div></section>"#,
        code_block(
            "powershell -ExecutionPolicy Bypass -File .\\scripts\\package-windows.ps1 -Verify",
            "sh"
        ),
        code_block(
            &format!(
                "./scripts/package-unix.sh\ntar -xzf dist/vilok-{VERSION}-linux-x64.tar.gz\n./ViLok/vilok demo"
            ),
            "sh"
        ),
        code_block(
            &format!(
                "./scripts/package-unix.sh\ntar -xzf dist/vilok-{VERSION}-macos-arm64.tar.gz\n./ViLok/vilok demo"
            ),
            "sh"
        ),
        code_block(
            "git clone https://github.com/sazid63/ViLok.git\ncd ViLok\ncargo build --release --locked\ncargo run -- demo\ncargo run -- check examples/shopping.vilok",
            "sh"
        )
    );
    layout(
        "Download & Install — ViLok",
        "Install ViLok on Windows, Linux, or macOS.",
        "/download/",
        &body,
    )
}

fn build_security_page() -> String {
    let body = format!(
        r#"<section class="page-hero"><div class="container">
      <h1>Security &amp; safety</h1>
      <p>ViLok is designed so people can understand what a program wants to do before it runs. Here is what works today and what is still planned.</p>
    </div></section>
    <section class="section"><div class="container grid-2">
      <article class="card">
        <span class="card-meta">Implemented today ({VERSION})</span>
        <h3>Preview protections</h3>
        <p>Scripts cannot read or write files, open websites, read secrets, or run shell commands. The CLI only reads the single <code>.vilok</code> file you pass on the command line. Every program is checked before the first step runs.</p>
      </article>
      <article class="card">
        <span class="card-meta">Current limits</span>
        <h3>Not a complete sandbox promise</h3>
        <p>Do not type passwords or secrets into prompts. The browser playground runs in a Web Worker with a 256 KB output cap, zero analytics, and <code>textContent</code> rendering, but ViLok is still an experimental preview.</p>
      </article>
      <article class="card">
        <span class="card-meta">Planned (not built yet)</span>
        <h3>Plain-English permissions</h3>
        <p>Future versions will require scripts to declare files, websites, and secrets in plain English with an approval prompt before running and extra checks before risky actions like deleting or overwriting.</p>
      </article>
      <article class="card">
        <span class="card-meta">Good habit</span>
        <h3>Always review AI-generated code</h3>
        <p>Read every line out loud, run <code>vilok check</code> first, and never paste secrets into AI chats. Report security concerns privately through the <a href="{REPO_URL}" target="_blank" rel="noopener noreferrer">GitHub repository</a>.</p>
      </article>
    </div></section>"#
    );
    layout(
        "Security — ViLok",
        "How ViLok protects users today and what permission controls are planned.",
        "/security/",
        &body,
    )
}

fn build_community_page() -> String {
    let body = format!(
        r#"<section class="page-hero"><div class="container">
      <h1>Community</h1>
      <p>ViLok development happens openly on GitHub. Only real, active project spaces are listed below.</p>
    </div></section>
    <section class="section"><div class="container grid-3">
      <article class="card">
        <h3>GitHub Repository</h3>
        <p>Browse source code, release checklists, and discussions in pull requests.</p>
        <div class="card-actions"><a class="btn btn-primary btn-sm" href="{REPO_URL}" target="_blank" rel="noopener noreferrer">Open repo</a></div>
      </article>
      <article class="card">
        <h3>Project Board</h3>
        <p>See what is Ready, In progress, and Waiting on Sajid.</p>
        <div class="card-actions"><a class="btn btn-sm" href="{BOARD_URL}" target="_blank" rel="noopener noreferrer">View board</a></div>
      </article>
      <article class="card">
        <h3>Issues &amp; PRs</h3>
        <p>Pick a good first issue or review active pull requests.</p>
        <div class="card-actions">
          <a class="btn btn-sm" href="{REPO_URL}/labels/good%20first%20issue" target="_blank" rel="noopener noreferrer">Good first issues</a>
          <a class="btn btn-sm" href="{REPO_URL}/pulls" target="_blank" rel="noopener noreferrer">Pull requests</a>
        </div>
      </article>
    </div></section>"#
    );
    layout(
        "Community — ViLok",
        "Connect with ViLok development on GitHub.",
        "/community/",
        &body,
    )
}

fn build_contribute_page() -> String {
    let body = format!(
        r#"<section class="page-hero"><div class="container">
      <h1>Contribute &amp; AI-assisted development</h1>
      <p>Help build ViLok, or copy our compact prompt to write valid ViLok scripts using the approved 0.3 rules with ChatGPT, Claude, Gemini, or GitHub Copilot.</p>
    </div></section>
    <section class="section"><div class="container grid-2">
      <article class="card">
        <h3>Copyable AI prompt</h3>
        <p>No API keys or built-in paid AI services required. Paste this into your preferred AI chat, describe your goal, then validate the output in the <a href="/playground/">Playground</a> or with <code>vilok check</code>.</p>
        {}
        <p style="font-size:13px;">Reminder: never share passwords, credentials, or private files with external AI tools.</p>
      </article>
      <article class="card">
        <h3>Contributing code &amp; docs</h3>
        <p>Pick an unclaimed task on the <a href="{BOARD_URL}" target="_blank" rel="noopener noreferrer">project board</a>, work on one branch per issue, and run all checks before opening a PR:</p>
        {}
        <div class="card-actions">
          <a class="btn btn-primary btn-sm" href="{REPO_URL}/blob/main/CONTRIBUTING.md" target="_blank" rel="noopener noreferrer">Read CONTRIBUTING.md</a>
          <a class="btn btn-sm" href="{REPO_URL}/issues" target="_blank" rel="noopener noreferrer">Open issues</a>
        </div>
      </article>
    </div></section>"#,
        code_block(AI_PROMPT_TEMPLATE, "text"),
        code_block(
            "cargo fmt --check\ncargo clippy --locked --all-targets -- -D warnings\ncargo test --locked\ncargo build --release --locked\ncargo run -- check examples/shopping.vilok",
            "sh"
        )
    );
    layout(
        "Contribute & AI Workflow — ViLok",
        "Contribute to ViLok and use any AI assistant effectively with ViLok.",
        "/contribute/",
        &body,
    )
}

fn build_roadmap_page() -> String {
    let body = format!(
        r#"<section class="page-hero"><div class="container">
      <h1>Roadmap</h1>
      <p>Clear separation between what works right now, approved next steps, and open proposals.</p>
    </div></section>
    <section class="section"><div class="container grid-3">
      <article class="card">
        <span class="card-meta">AVAILABLE NOW · {VERSION}</span>
        <h3>Preview interpreter</h3>
        <p><code>set</code>, <code>show</code>, <code>ask</code>, <code>if</code>/<code>otherwise</code>/<code>end if</code>, <code>repeat</code>/<code>end repeat</code>, lowercase snake_case names, <code>note</code> lines, signed checked <code>+</code>, <code>-</code> and <code>*</code> with brackets, <code>with</code> text joining, comparison words with <code>and</code>/<code>or</code>, pre-run checking, CLI, and WASM playground.</p>
      </article>
      <article class="card">
        <span class="card-meta">APPROVED FOR LATER</span>
        <h3>Decimals &amp; permissions</h3>
        <p>Exact decimal arithmetic, division, and plain-English file permission prompts are decided for after the 0.3 language rules. <strong>None are implemented yet.</strong></p>
      </article>
      <article class="card">
        <span class="card-meta">PROPOSED / EXPERIMENTAL</span>
        <h3>Input budgets, editors &amp; windows</h3>
        <p>Configurable runner input limits, simple desktop windows, and the experimental VS Code/Antigravity/Cursor extension remain proposed or experimental.</p>
      </article>
    </div></section>"#
    );
    layout(
        "Roadmap — ViLok",
        "What works today in the ViLok preview and what is planned next.",
        "/roadmap/",
        &body,
    )
}

fn build_faq_page() -> String {
    let items = [
        (
            "Do I need Rust installed to try ViLok?",
            "No. You can run ViLok immediately in the browser Playground, or extract a portable Windows ZIP package and double-click Try-ViLok.cmd.",
        ),
        (
            "Do programs I write in ViLok belong to me?",
            "Yes. ViLok itself is licensed under GPL-3.0-or-later, and your own .vilok programs belong entirely to you.",
        ),
        (
            "Can ViLok scripts access my files or the internet?",
            "Not in the current preview. Scripts can only show text and ask questions in the terminal or Playground. Permission-checked file/network access is planned for later.",
        ),
        (
            "Does the Playground send my code to a server?",
            "No. It runs the real Rust interpreter compiled to WebAssembly inside a local Web Worker. Nothing is uploaded.",
        ),
        (
            "Why does ViLok use straight double quotes and lowercase commands?",
            "Keeping one exact wording per command makes programs easier for beginners to read and easier for AI assistants to write accurately.",
        ),
    ];
    let cards = items
        .iter()
        .map(|(q, a)| {
            format!(
                "<article class=\"card\"><h3>{}</h3><p>{}</p></article>",
                escape_html(q),
                escape_html(a)
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    let body = format!(
        r#"<section class="page-hero"><div class="container"><h1>Frequently asked questions</h1><p>Quick answers for beginners, educators, and developers.</p></div></section>
    <section class="section"><div class="container grid-2">{cards}</div></section>"#
    );
    layout(
        "FAQ — ViLok",
        "Frequently asked questions about ViLok.",
        "/faq/",
        &body,
    )
}

fn write_page(dist_dir: &Path, rel_route: &str, html: &str) -> Result<(), String> {
    let dir = if rel_route.is_empty() {
        dist_dir.to_path_buf()
    } else {
        dist_dir.join(rel_route)
    };
    fs::create_dir_all(&dir).map_err(|err| format!("Could not create {}: {err}", dir.display()))?;
    let destination = dir.join("index.html");
    fs::write(
        &destination,
        if dist_dir.join("assets/ui-page.js").is_file() {
            html.to_owned()
        } else {
            html.replace(
                r#"<script type="module" src="/assets/ui-page.js"></script>"#,
                "",
            )
        },
    )
    .map_err(|err| format!("Could not write {}: {err}", destination.display()))
}

fn build_docs_portal(
    root: &Path,
    dist_dir: &Path,
    search_index: &mut Vec<SearchEntry>,
) -> Result<(), String> {
    let mut groups: Vec<&str> = Vec::new();
    for doc in DOC_PAGES {
        if !groups.contains(&doc.group) {
            groups.push(doc.group);
        }
    }

    let sidebar = |active_slug: &str| -> String {
        groups
            .iter()
            .map(|group| {
                let mut html = format!(
                    "<div class=\"docs-nav-group\"><div class=\"docs-nav-title\">{}</div>",
                    escape_html(group)
                );
                for doc in DOC_PAGES.iter().filter(|doc| doc.group == *group) {
                    let current = if doc.slug == active_slug {
                        " aria-current=\"page\""
                    } else {
                        ""
                    };
                    html.push_str(&format!(
                        "<a href=\"/docs/{}/\"{}>{}</a>",
                        doc.slug,
                        current,
                        escape_html(doc.title)
                    ));
                }
                html.push_str("</div>");
                html
            })
            .collect()
    };

    let index_cards = DOC_PAGES
        .iter()
        .map(|doc| {
            format!(
                "<article class=\"card\"><span class=\"card-meta\">{}</span><h3><a href=\"/docs/{}/\">{}</a></h3><p>{}</p></article>",
                escape_html(doc.group),
                doc.slug,
                escape_html(doc.title),
                escape_html(doc.summary)
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    write_page(
        dist_dir,
        "docs",
        &layout(
            "Documentation — ViLok",
            "Official ViLok documentation generated from repository markdown.",
            "/docs/",
            &format!(
                "<section class=\"page-hero\"><div class=\"container\"><h1>Documentation</h1><p>Single source of truth generated directly from <code>docs/*.md</code> in the ViLok repository.</p></div></section>\n      <section class=\"section\"><div class=\"container grid-3\">{index_cards}</div></section>"
            ),
        ),
    )?;

    for (index, doc) in DOC_PAGES.iter().enumerate() {
        let source_path = root.join("docs").join(doc.file);
        let raw = fs::read_to_string(&source_path)
            .map_err(|err| format!("Could not read {}: {err}", source_path.display()))?;
        let rendered = render_markdown(&raw);
        let toc_html = if rendered.toc.is_empty() {
            String::new()
        } else {
            let mut html = "<div class=\"docs-nav-title\">On this page</div>".to_string();
            for entry in &rendered.toc {
                html.push_str(&format!(
                    "<a class=\"toc-{}\" href=\"#{}\">{}</a>",
                    entry.level,
                    escape_html(&entry.id),
                    escape_html(&entry.text)
                ));
            }
            html
        };
        let prev = index.checked_sub(1).and_then(|i| DOC_PAGES.get(i));
        let next = DOC_PAGES.get(index + 1);
        let prev_html = match prev {
            Some(prev) => format!(
                "<a class=\"btn btn-sm\" href=\"/docs/{}/\">← {}</a>",
                prev.slug,
                escape_html(prev.title)
            ),
            None => "<span></span>".to_string(),
        };
        let next_html = match next {
            Some(next) => format!(
                "<a class=\"btn btn-sm\" href=\"/docs/{}/\">{} →</a>",
                next.slug,
                escape_html(next.title)
            ),
            None => "<span></span>".to_string(),
        };
        let pager = format!(
            "<div class=\"docs-pager\">{prev_html}<a class=\"btn btn-ghost btn-sm\" href=\"{REPO_URL}/blob/main/docs/{}\" target=\"_blank\" rel=\"noopener noreferrer\">Edit on GitHub</a>{next_html}</div>",
            doc.file
        );
        let body = format!(
            "<div class=\"container docs-layout\"><aside class=\"docs-sidebar\" aria-label=\"Documentation navigation\">{}</aside><article class=\"prose\">{}{pager}</article><nav class=\"docs-toc\" aria-label=\"Table of contents\">{}</nav></div>",
            sidebar(doc.slug),
            rendered.html,
            toc_html
        );
        write_page(
            dist_dir,
            &format!("docs/{}", doc.slug),
            &layout(
                &format!("{} — ViLok Docs", doc.title),
                doc.summary,
                &format!("/docs/{}/", doc.slug),
                &body,
            ),
        )?;
        search_index.push(SearchEntry {
            title: doc.title.to_string(),
            url: format!("/docs/{}/", doc.slug),
            category: format!("Docs · {}", doc.group),
            summary: doc.summary.to_string(),
            keywords: rendered
                .toc
                .iter()
                .map(|entry| entry.text.as_str())
                .collect::<Vec<_>>()
                .join(" "),
        });
    }
    Ok(())
}

fn copy_file(from: &Path, to: &Path) -> Result<(), String> {
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent)
            .map_err(|err| format!("Could not create {}: {err}", parent.display()))?;
    }
    fs::copy(from, to).map_err(|err| {
        format!(
            "Could not copy {} to {}: {err}",
            from.display(),
            to.display()
        )
    })?;
    Ok(())
}

/// Copy the reproducibly generated binding module, WebAssembly and bootstraps.
fn copy_ui_bundle(ui: &Path, dest: &Path, worker: bool) -> Result<(), String> {
    for file in ["vilok_ui.js", "vilok_ui_bg.wasm", "ui-page.js"] {
        copy_file(&ui.join(file), &dest.join(file))?;
    }
    if worker {
        copy_file(&ui.join("ui-worker.js"), &dest.join("ui-worker.js"))?;
    }
    Ok(())
}

fn build_playground_bundle(
    root: &Path,
    dist_dir: &Path,
    wasm: Option<&Path>,
) -> Result<bool, String> {
    let Some(ui) = wasm else {
        return Ok(false);
    };
    let pg_src = root.join("playground");
    let pg_dest = dist_dir.join("playground-app");
    fs::create_dir_all(pg_dest.join("src"))
        .map_err(|err| format!("Could not create {}: {err}", pg_dest.display()))?;
    for relative in ["index.html", "src/styles.css"] {
        copy_file(&pg_src.join(relative), &pg_dest.join(relative))?;
    }
    copy_ui_bundle(ui, &pg_dest.join("src"), true)?;
    Ok(true)
}

fn total_bytes(dir: &Path) -> Result<u64, String> {
    let mut total = 0;
    let entries =
        fs::read_dir(dir).map_err(|err| format!("Could not read {}: {err}", dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|err| err.to_string())?;
        let path = entry.path();
        if entry.path().is_dir() {
            total += total_bytes(&path)?;
        } else {
            total += fs::metadata(&path)
                .map_err(|err| format!("Could not read {}: {err}", path.display()))?
                .len();
        }
    }
    Ok(total)
}

fn render_search_index(entries: &[SearchEntry]) -> String {
    let mut out = String::from("[\n");
    for (index, entry) in entries.iter().enumerate() {
        if index > 0 {
            out.push_str(",\n");
        }
        out.push_str("  {\n");
        out.push_str(&format!("    \"title\": {},\n", json_string(&entry.title)));
        out.push_str(&format!("    \"url\": {},\n", json_string(&entry.url)));
        out.push_str(&format!(
            "    \"category\": {},\n",
            json_string(&entry.category)
        ));
        out.push_str(&format!(
            "    \"summary\": {},\n",
            json_string(&entry.summary)
        ));
        out.push_str(&format!(
            "    \"keywords\": {}\n",
            json_string(&entry.keywords)
        ));
        out.push_str("  }");
    }
    out.push_str("\n]\n");
    out
}

/// Build the static website into `dist_dir` from repository files under `root`.
pub fn build_site(root: &Path, dist_dir: &Path, wasm: Option<&Path>) -> Result<BuildStats, String> {
    if dist_dir.exists() {
        fs::remove_dir_all(dist_dir)
            .map_err(|err| format!("Could not clear {}: {err}", dist_dir.display()))?;
    }
    let assets_dest = dist_dir.join("assets");
    fs::create_dir_all(&assets_dest)
        .map_err(|err| format!("Could not create {}: {err}", assets_dest.display()))?;

    let assets_src = root.join("website").join("assets");
    let entries = fs::read_dir(&assets_src)
        .map_err(|err| format!("Could not read {}: {err}", assets_src.display()))?;
    for entry in entries {
        let entry = entry.map_err(|err| err.to_string())?;
        let path = entry.path();
        if entry.path().is_file() {
            let name = entry.file_name();
            copy_file(&path, &assets_dest.join(name))?;
        }
    }
    copy_file(
        &root.join("website").join("src").join("styles.css"),
        &assets_dest.join("styles.css"),
    )?;
    if let Some(ui) = wasm {
        copy_ui_bundle(ui, &assets_dest, false)?;
    }

    let has_wasm = build_playground_bundle(root, dist_dir, wasm)?;
    let mut search_index = vec![
        SearchEntry {
            title: "Learn ViLok".into(),
            url: "/learn/".into(),
            category: "Guide".into(),
            summary: "10-step beginner learning path".into(),
            keywords: "lesson tutorial start".into(),
        },
        SearchEntry {
            title: "Playground".into(),
            url: "/playground/".into(),
            category: "Tool".into(),
            summary: "Run ViLok in your browser via WebAssembly".into(),
            keywords: "run check wasm".into(),
        },
        SearchEntry {
            title: "Download & Install".into(),
            url: "/download/".into(),
            category: "Setup".into(),
            summary: "Windows, Linux, macOS installation".into(),
            keywords: "zip tar.gz cargo build".into(),
        },
        SearchEntry {
            title: "Security".into(),
            url: "/security/".into(),
            category: "Safety".into(),
            summary: "Current protections and planned permissions".into(),
            keywords: "sandbox permissions".into(),
        },
        SearchEntry {
            title: "Community".into(),
            url: "/community/".into(),
            category: "Project".into(),
            summary: "GitHub repo, project board, issues".into(),
            keywords: "github board".into(),
        },
        SearchEntry {
            title: "Contribute & AI Prompt".into(),
            url: "/contribute/".into(),
            category: "Project".into(),
            summary: "Copyable AI prompt and contribution guide".into(),
            keywords: "chatgpt claude gemini copilot".into(),
        },
        SearchEntry {
            title: "Roadmap".into(),
            url: "/roadmap/".into(),
            category: "Project".into(),
            summary: "Current preview status, approved next steps, proposals".into(),
            keywords: "future windows".into(),
        },
        SearchEntry {
            title: "FAQ".into(),
            url: "/faq/".into(),
            category: "Help".into(),
            summary: "Frequently asked questions".into(),
            keywords: "license gpl rust privacy".into(),
        },
    ];
    for example in EXAMPLES {
        search_index.push(SearchEntry {
            title: example.title.to_string(),
            url: format!("/examples/#{}", example.id),
            category: format!("Example · {}", example.category),
            summary: example.description.to_string(),
            keywords: example.code.to_string(),
        });
    }

    write_page(dist_dir, "", &build_homepage())?;
    write_page(dist_dir, "learn", &build_learn_page())?;
    write_page(dist_dir, "examples", &build_examples_page())?;
    write_page(dist_dir, "playground", &build_playground_page(has_wasm))?;
    write_page(dist_dir, "download", &build_download_page())?;
    write_page(dist_dir, "security", &build_security_page())?;
    write_page(dist_dir, "community", &build_community_page())?;
    write_page(dist_dir, "contribute", &build_contribute_page())?;
    write_page(dist_dir, "roadmap", &build_roadmap_page())?;
    write_page(dist_dir, "faq", &build_faq_page())?;
    build_docs_portal(root, dist_dir, &mut search_index)?;

    let not_found = layout(
        "Page not found — ViLok",
        "The requested page could not be found.",
        "/404",
        "<section class=\"page-hero\"><div class=\"container\"><h1>Page not found</h1><p>Try returning to the <a href=\"/\">homepage</a>, browsing <a href=\"/docs/\">docs</a>, or opening the <a href=\"/playground/\">Playground</a>.</p></div></section>",
    );
    fs::write(
        dist_dir.join("404.html"),
        if dist_dir.join("assets/ui-page.js").is_file() {
            not_found
        } else {
            not_found.replace(
                r#"<script type="module" src="/assets/ui-page.js"></script>"#,
                "",
            )
        },
    )
    .map_err(|err| format!("Could not write 404.html: {err}"))?;
    fs::write(
        dist_dir.join("search-index.json"),
        render_search_index(&search_index),
    )
    .map_err(|err| format!("Could not write search-index.json: {err}"))?;
    fs::write(dist_dir.join("robots.txt"), "User-agent: *\nAllow: /\n")
        .map_err(|err| format!("Could not write robots.txt: {err}"))?;

    let mut routes: Vec<String> = [
        "/",
        "/learn/",
        "/docs/",
        "/playground/",
        "/examples/",
        "/download/",
        "/security/",
        "/community/",
        "/contribute/",
        "/roadmap/",
        "/faq/",
    ]
    .into_iter()
    .map(str::to_string)
    .collect();
    for doc in DOC_PAGES {
        routes.push(format!("/docs/{}/", doc.slug));
    }
    let mut sitemap = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n",
    );
    for (index, route) in routes.iter().enumerate() {
        if index > 0 {
            sitemap.push('\n');
        }
        sitemap.push_str(&format!("  <url><loc>{}</loc></url>", escape_html(route)));
    }
    sitemap.push_str("\n</urlset>\n");
    fs::write(dist_dir.join("sitemap.xml"), sitemap)
        .map_err(|err| format!("Could not write sitemap.xml: {err}"))?;

    Ok(BuildStats {
        routes: routes.len(),
        total_bytes: total_bytes(dist_dir)?,
        has_wasm,
    })
}

#[derive(Debug)]
pub struct PlaygroundBuildStats {
    pub total_bytes: u64,
    pub wasm_bytes: u64,
}

/// Assemble the static playground distribution folder.
pub fn build_playground(
    root: &Path,
    dist_dir: &Path,
    wasm: &Path,
) -> Result<PlaygroundBuildStats, String> {
    if dist_dir.exists() {
        fs::remove_dir_all(dist_dir)
            .map_err(|err| format!("Could not clear {}: {err}", dist_dir.display()))?;
    }
    let src = root.join("playground");
    fs::create_dir_all(dist_dir.join("src"))
        .map_err(|err| format!("Could not create {}: {err}", dist_dir.display()))?;
    for relative in ["index.html", "src/styles.css"] {
        copy_file(&src.join(relative), &dist_dir.join(relative))?;
    }
    copy_ui_bundle(wasm, &dist_dir.join("src"), true)?;
    let wasm_bytes = fs::metadata(dist_dir.join("src/vilok_ui_bg.wasm"))
        .map_err(|err| format!("Could not read UI WebAssembly metadata: {err}"))?
        .len();
    Ok(PlaygroundBuildStats {
        total_bytes: total_bytes(dist_dir)?,
        wasm_bytes,
    })
}

/// Repository root used by the command-line web tool.
pub fn default_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}
