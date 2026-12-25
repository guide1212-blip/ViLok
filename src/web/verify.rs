use std::fs;
use std::path::{Path, PathBuf};

use super::content::{EXAMPLES, LESSONS};

const REQUIRED_ARTIFACTS: &[&str] = &[
    "index.html",
    "learn/index.html",
    "docs/index.html",
    "playground/index.html",
    "examples/index.html",
    "download/index.html",
    "security/index.html",
    "community/index.html",
    "contribute/index.html",
    "roadmap/index.html",
    "faq/index.html",
    "404.html",
    "search-index.json",
    "sitemap.xml",
    "robots.txt",
    "assets/logo.svg",
    "assets/logo-mono.svg",
    "assets/wordmark.svg",
    "assets/favicon.svg",
    "assets/og-card.svg",
    "assets/styles.css",
    "assets/ui-page.js",
    "assets/vilok_ui.js",
    "assets/vilok_ui_bg.wasm",
    "playground-app/src/ui-page.js",
    "playground-app/src/ui-worker.js",
    "playground-app/src/vilok_ui.js",
    "playground-app/src/vilok_ui_bg.wasm",
];

#[derive(Debug)]
pub struct SiteCheckStats {
    pub required_artifacts: usize,
    pub html_pages: usize,
    pub checked_links: usize,
    pub search_entries: usize,
    pub query_links: usize,
}

fn collect_html(dir: &Path, files: &mut Vec<PathBuf>) -> Result<(), String> {
    let entries =
        fs::read_dir(dir).map_err(|err| format!("Could not read {}: {err}", dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|err| err.to_string())?;
        let path = entry.path();
        if path.is_dir() {
            collect_html(&path, files)?;
        } else if path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext == "html")
        {
            files.push(path);
        }
    }
    Ok(())
}

fn verify_links(dist_dir: &Path, file: &Path, html: &str) -> Result<usize, String> {
    let lower = html.to_lowercase();
    for tracker in ["google-analytics", "gtag(", "plausible", "hotjar"] {
        if lower.contains(tracker) {
            return Err(format!(
                "Tracker pattern '{tracker}' found in {}",
                file.display()
            ));
        }
    }
    let path_text = file.to_string_lossy().replace('\\', "/");
    if !path_text.contains("playground") && html.contains("vilok.wasm") {
        return Err(format!(
            "Unexpected WASM reference on non-playground page {}",
            file.display()
        ));
    }

    let bytes = html.as_bytes();
    let mut checked = 0;
    let mut i = 0;
    while i < bytes.len() {
        let rest = &bytes[i..];
        let prefix_len = if rest.starts_with(b"href=\"") {
            6
        } else if rest.starts_with(b"src=\"") {
            5
        } else {
            i += 1;
            continue;
        };
        let value_start = i + prefix_len;
        let Some(end_rel) = bytes[value_start..].iter().position(|&b| b == b'"') else {
            break;
        };
        let value = &html[value_start..value_start + end_rel];
        i = value_start + end_rel + 1;
        if !value.starts_with('/') {
            continue;
        }
        let target_end = value.find(['#', '?']).unwrap_or(value.len());
        let target = &value[..target_end];
        let trimmed = target.trim_start_matches('/');
        let resolved = if target.ends_with('/') {
            dist_dir.join(trimmed).join("index.html")
        } else {
            dist_dir.join(trimmed)
        };
        if !resolved.exists() {
            return Err(format!(
                "Broken internal link in {}: {target}",
                file.strip_prefix(dist_dir).unwrap_or(file).display()
            ));
        }
        checked += 1;
    }
    Ok(checked)
}

fn verify_query_links(html: &str) -> Result<usize, String> {
    let mut count = 0;
    let mut search_from = 0;
    while let Some(rel) = html[search_from..].find("/playground/?") {
        let pos = search_from + rel;
        let query = &html[pos + "/playground/?".len()..];
        let kind = if let Some(rest) = query.strip_prefix("example=") {
            Some(("example", rest))
        } else {
            query.strip_prefix("lesson=").map(|rest| ("lesson", rest))
        };
        if let Some((kind, value_rest)) = kind {
            let value_len = value_rest
                .chars()
                .take_while(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || *ch == '-')
                .count();
            let value = &value_rest[..value_len];
            if kind == "example" {
                if !EXAMPLES.iter().any(|example| example.id == value) {
                    return Err(format!("Unknown example id in deep-link: {value}"));
                }
            } else if !LESSONS.iter().any(|lesson| lesson.id.to_string() == value) {
                return Err(format!("Unknown lesson id in deep-link: {value}"));
            }
            count += 1;
            search_from = pos + "/playground/?".len() + value_len;
        } else {
            search_from = pos + "/playground/?".len();
        }
    }
    Ok(count)
}

pub fn verify_site(dist_dir: &Path) -> Result<SiteCheckStats, String> {
    for relative in REQUIRED_ARTIFACTS {
        if !dist_dir.join(relative).exists() {
            return Err(format!("Missing build artifact: {relative}"));
        }
    }
    let mut html_files = Vec::new();
    collect_html(dist_dir, &mut html_files)?;
    let mut checked_links = 0;
    let mut query_links = 0;
    for file in &html_files {
        let html = fs::read_to_string(file)
            .map_err(|err| format!("Could not read {}: {err}", file.display()))?;
        checked_links += verify_links(dist_dir, file, &html)?;
        query_links += verify_query_links(&html)?;
    }
    let search_raw = fs::read_to_string(dist_dir.join("search-index.json"))
        .map_err(|err| format!("Could not read search-index.json: {err}"))?;
    let trimmed = search_raw.trim();
    if !trimmed.starts_with('[') || !trimmed.ends_with(']') {
        return Err("search-index.json is not a JSON array".into());
    }
    let search_entries = trimmed.matches("\"url\":").count();
    if search_entries < 20 {
        return Err(format!(
            "Search index should contain at least 20 entries, found {search_entries}"
        ));
    }
    Ok(SiteCheckStats {
        required_artifacts: REQUIRED_ARTIFACTS.len(),
        html_pages: html_files.len(),
        checked_links,
        search_entries,
        query_links,
    })
}

/// Verify the assembled playground dist folder contains every static asset.
pub fn verify_playground_dist(dist_dir: &Path) -> Result<u64, String> {
    for relative in [
        "index.html",
        "src/styles.css",
        "src/ui-page.js",
        "src/ui-worker.js",
        "src/vilok_ui.js",
        "src/vilok_ui_bg.wasm",
    ] {
        let path = dist_dir.join(relative);
        if !path.is_file() {
            return Err(format!("Missing playground artifact: {relative}"));
        }
    }
    fs::metadata(dist_dir.join("src/vilok_ui_bg.wasm"))
        .map(|meta| meta.len())
        .map_err(|err| format!("Could not read UI WebAssembly metadata: {err}"))
}
