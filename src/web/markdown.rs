use super::escape_html;

pub struct TocEntry {
    pub level: usize,
    pub text: String,
    pub id: String,
}

pub struct RenderedMarkdown {
    pub html: String,
    pub toc: Vec<TocEntry>,
}

fn slugify(text: &str) -> String {
    let mut cleaned = String::new();
    for ch in text.to_lowercase().chars() {
        if ch.is_ascii_alphanumeric() || ch.is_whitespace() || ch == '-' {
            cleaned.push(ch);
        }
    }
    let trimmed = cleaned.trim();
    let mut out = String::new();
    let mut in_space = false;
    for ch in trimmed.chars() {
        if ch.is_whitespace() {
            if !in_space {
                out.push('-');
                in_space = true;
            }
        } else {
            out.push(ch);
            in_space = false;
        }
    }
    if out.is_empty() {
        "section".into()
    } else {
        out
    }
}

fn rewrite_doc_link(href: &str) -> String {
    if href.starts_with("http://")
        || href.starts_with("https://")
        || href.starts_with('#')
        || href.starts_with('/')
    {
        return href.to_string();
    }
    let clean = href.strip_prefix("./").unwrap_or(href);
    let mapped = match clean {
        "guide.md" => Some("/docs/guide/"),
        "installation.md" => Some("/docs/installation/"),
        "troubleshooting.md" => Some("/docs/troubleshooting/"),
        "decisions.md" => Some("/docs/decisions/"),
        "state.md" => Some("/docs/state/"),
        "beginner-review.md" => Some("/docs/beginner-review/"),
        "developer-experience-audit.md" => Some("/docs/developer-experience-audit/"),
        "language-proposals.md" => Some("/docs/language-proposals/"),
        "release-checklist.md" => Some("/docs/release-checklist/"),
        "README.md" => Some("/docs/"),
        "../CONTRIBUTING.md" => Some("/contribute/"),
        "../AGENTS.md" => Some("https://github.com/sazid63/ViLok/blob/main/AGENTS.md"),
        "../editors/vscode/README.md" => {
            Some("https://github.com/sazid63/ViLok/blob/main/editors/vscode/README.md")
        }
        "../examples/quiz.vilok" => Some("/examples/#quiz"),
        "../examples/price.vilok" => Some("/examples/#price"),
        "../examples/shopping.vilok" => Some("/examples/#shopping"),
        _ => None,
    };
    mapped
        .map(str::to_string)
        .unwrap_or_else(|| format!("https://github.com/sazid63/ViLok/blob/main/docs/{clean}"))
}

fn format_links(escaped: &str) -> String {
    let chars: Vec<char> = escaped.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '['
            && let Some(close_label) = chars[i + 1..].iter().position(|&c| c == ']')
        {
            let label_end = i + 1 + close_label;
            if label_end > i + 1
                && label_end + 1 < chars.len()
                && chars[label_end + 1] == '('
                && let Some(close_href) = chars[label_end + 2..].iter().position(|&c| c == ')')
            {
                let href_end = label_end + 2 + close_href;
                let href: String = chars[label_end + 2..href_end].iter().collect();
                if !href.is_empty() && !href.chars().any(char::is_whitespace) {
                    let label: String = chars[i + 1..label_end].iter().collect();
                    let safe_href = rewrite_doc_link(&href);
                    let external =
                        safe_href.starts_with("http://") || safe_href.starts_with("https://");
                    let attrs = if external {
                        " target=\"_blank\" rel=\"noopener noreferrer\""
                    } else {
                        ""
                    };
                    out.push_str("<a href=\"");
                    out.push_str(&safe_href);
                    out.push('"');
                    out.push_str(attrs);
                    out.push('>');
                    out.push_str(&label);
                    out.push_str("</a>");
                    i = href_end + 1;
                    continue;
                }
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

fn format_emphasis(input: &str) -> String {
    let chars: Vec<char> = input.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '*'
            && i + 1 < chars.len()
            && chars[i + 1] == '*'
            && let Some(pos) = chars[i + 2..].iter().position(|&c| c == '*')
        {
            let end = i + 2 + pos;
            if end > i + 2 && end + 1 < chars.len() && chars[end + 1] == '*' {
                out.push_str("<strong>");
                out.extend(&chars[i + 2..end]);
                out.push_str("</strong>");
                i = end + 2;
                continue;
            }
        }
        if chars[i] == '*'
            && let Some(pos) = chars[i + 1..].iter().position(|&c| c == '*')
        {
            let end = i + 1 + pos;
            if end > i + 1 {
                out.push_str("<em>");
                out.extend(&chars[i + 1..end]);
                out.push_str("</em>");
                i = end + 1;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

fn format_inline_segment(segment: &str) -> String {
    let escaped = escape_html(segment);
    let linked = format_links(&escaped);
    format_emphasis(&linked)
}

fn inline_format(raw: &str) -> String {
    let chars: Vec<char> = raw.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '`'
            && let Some(pos) = chars[i + 1..].iter().position(|&c| c == '`')
            && pos > 0
        {
            let end = i + 1 + pos;
            let code: String = chars[i + 1..end].iter().collect();
            out.push_str("<code>");
            out.push_str(&escape_html(&code));
            out.push_str("</code>");
            i = end + 1;
            continue;
        }
        let start = i;
        i += 1;
        while i < chars.len() {
            if chars[i] == '`'
                && let Some(pos) = chars[i + 1..].iter().position(|&c| c == '`')
                && pos > 0
            {
                break;
            }
            i += 1;
        }
        let segment: String = chars[start..i].iter().collect();
        out.push_str(&format_inline_segment(&segment));
    }
    out
}

fn flush_list(out: &mut Vec<String>, list_type: &mut Option<&'static str>) {
    if let Some(kind) = list_type.take() {
        out.push(format!("</{kind}>"));
    }
}

fn is_table_separator(cell: &str) -> bool {
    let mut chars = cell.trim().chars().peekable();
    if chars.peek() == Some(&':') {
        chars.next();
    }
    let mut dashes = 0;
    while chars.peek() == Some(&'-') {
        chars.next();
        dashes += 1;
    }
    if dashes == 0 {
        return false;
    }
    if chars.peek() == Some(&':') {
        chars.next();
    }
    chars.next().is_none()
}

fn flush_table(out: &mut Vec<String>, rows: &mut Vec<Vec<String>>) {
    if rows.is_empty() {
        return;
    }
    let head = &rows[0];
    let head_html = head
        .iter()
        .map(|cell| format!("<th>{}</th>", inline_format(cell)))
        .collect::<String>();
    let mut body_html = String::new();
    for row in rows.iter().skip(1) {
        if row.iter().all(|cell| is_table_separator(cell)) {
            continue;
        }
        body_html.push_str("<tr>");
        for cell in row {
            body_html.push_str("<td>");
            body_html.push_str(&inline_format(cell));
            body_html.push_str("</td>");
        }
        body_html.push_str("</tr>");
    }
    out.push(format!(
        "<div class=\"table-wrap\"><table><thead><tr>{head_html}</tr></thead><tbody>{body_html}</tbody></table></div>"
    ));
    rows.clear();
}

fn unordered_item(line: &str) -> Option<&str> {
    let rest = line.trim_start();
    let mut chars = rest.chars();
    let marker = chars.next()?;
    if marker != '-' && marker != '*' {
        return None;
    }
    let after = chars.as_str();
    let trimmed = after.trim_start();
    if trimmed.len() == after.len() || trimmed.is_empty() {
        return None;
    }
    Some(trimmed)
}

fn ordered_item(line: &str) -> Option<&str> {
    let rest = line.trim_start();
    let digits = rest.chars().take_while(char::is_ascii_digit).count();
    if digits == 0 {
        return None;
    }
    let after_digits = &rest[digits..];
    let after_dot = after_digits.strip_prefix('.')?;
    let trimmed = after_dot.trim_start();
    if trimmed.len() == after_dot.len() || trimmed.is_empty() {
        return None;
    }
    Some(trimmed)
}

fn heading(line: &str) -> Option<(usize, &str)> {
    let hashes = line.chars().take_while(|&ch| ch == '#').count();
    if !(1..=4).contains(&hashes) {
        return None;
    }
    let rest = &line[hashes..];
    if !rest.chars().next().is_some_and(char::is_whitespace) {
        return None;
    }
    let text = rest.trim();
    if text.is_empty() {
        return None;
    }
    Some((hashes, text))
}

pub fn render_markdown(md: &str) -> RenderedMarkdown {
    let normalized = md.replace("\r\n", "\n");
    let lines: Vec<&str> = normalized.split('\n').collect();
    let mut out: Vec<String> = Vec::new();
    let mut toc: Vec<TocEntry> = Vec::new();
    let mut in_code = false;
    let mut code_lang = String::new();
    let mut code_lines: Vec<&str> = Vec::new();
    let mut list_type: Option<&'static str> = None;
    let mut table_rows: Vec<Vec<String>> = Vec::new();

    for line in lines {
        if let Some(after_fence) = line.strip_prefix("```") {
            flush_list(&mut out, &mut list_type);
            flush_table(&mut out, &mut table_rows);
            if !in_code {
                in_code = true;
                code_lang = after_fence.trim().to_string();
                code_lines.clear();
            } else {
                let raw = code_lines.join("\n");
                let encoded = escape_html(&raw);
                let lang = if code_lang.is_empty() {
                    "text"
                } else {
                    code_lang.as_str()
                };
                out.push(format!(
                    "<div class=\"code-block\" data-lang=\"{}\"><button class=\"copy-code-btn\" type=\"button\" data-copy>Copy</button><pre><code>{}</code></pre></div>",
                    escape_html(lang),
                    encoded
                ));
                in_code = false;
                code_lang.clear();
            }
            continue;
        }

        if in_code {
            code_lines.push(line);
            continue;
        }

        if line.trim().is_empty() {
            flush_list(&mut out, &mut list_type);
            flush_table(&mut out, &mut table_rows);
            continue;
        }

        let trimmed = line.trim();
        if trimmed.len() >= 3 && trimmed.chars().all(|ch| ch == '-') {
            flush_list(&mut out, &mut list_type);
            flush_table(&mut out, &mut table_rows);
            out.push("<hr>".into());
            continue;
        }

        if let Some((level, text)) = heading(line) {
            flush_list(&mut out, &mut list_type);
            flush_table(&mut out, &mut table_rows);
            let id = slugify(text);
            if level == 2 || level == 3 {
                toc.push(TocEntry {
                    level,
                    text: text.to_string(),
                    id: id.clone(),
                });
            }
            let escaped_id = escape_html(&id);
            out.push(format!(
                "<h{level} id=\"{escaped_id}\">{} <a class=\"anchor\" href=\"#{escaped_id}\" aria-label=\"Link to section\">#</a></h{level}>",
                inline_format(text)
            ));
            continue;
        }

        if trimmed.starts_with('|') && trimmed.ends_with('|') && trimmed.len() >= 2 {
            flush_list(&mut out, &mut list_type);
            let inner = &trimmed[1..trimmed.len() - 1];
            table_rows.push(
                inner
                    .split('|')
                    .map(|cell| cell.trim().to_string())
                    .collect(),
            );
            continue;
        } else {
            flush_table(&mut out, &mut table_rows);
        }

        if let Some(rest) = line.strip_prefix("> ") {
            flush_list(&mut out, &mut list_type);
            out.push(format!("<blockquote>{}</blockquote>", inline_format(rest)));
            continue;
        }

        if let Some(item) = unordered_item(line) {
            if list_type != Some("ul") {
                flush_list(&mut out, &mut list_type);
                list_type = Some("ul");
                out.push("<ul>".into());
            }
            out.push(format!("<li>{}</li>", inline_format(item)));
            continue;
        }

        if let Some(item) = ordered_item(line) {
            if list_type != Some("ol") {
                flush_list(&mut out, &mut list_type);
                list_type = Some("ol");
                out.push("<ol>".into());
            }
            out.push(format!("<li>{}</li>", inline_format(item)));
            continue;
        }

        flush_list(&mut out, &mut list_type);
        out.push(format!("<p>{}</p>", inline_format(line)));
    }

    flush_list(&mut out, &mut list_type);
    flush_table(&mut out, &mut table_rows);
    RenderedMarkdown {
        html: out.join("\n"),
        toc,
    }
}
