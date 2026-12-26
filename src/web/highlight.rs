use super::{content::is_note_line, escape_html, json_string};

const BLOCK_WORDS: &[&str] = &["if", "otherwise", "repeat", "times"];
const CMD_WORDS: &[&str] = &["set", "show", "ask", "add", "remove", "replace"];
const OP_WORDS: &[&str] = &[
    "to", "from", "is", "not", "more", "less", "than", "at", "least", "most", "and", "or", "with",
];
const KW_WORDS: &[&str] = &[
    "for", "text", "a", "number", "as", "note", "list", "length", "item", "of", "record",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token {
    pub kind: &'static str,
    pub text: String,
}

fn text_of(chars: &[char]) -> String {
    chars.iter().collect()
}

fn is_word_start(ch: char) -> bool {
    ch.is_ascii_alphabetic() || ch == '_'
}

fn is_word_part(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_'
}

/// Declarative tokenizer matching `editors/vscode/syntaxes/vilok.tmLanguage.json`.
/// Never evaluates code; callers render tokens as safe DOM text.
pub fn tokenize_line(line: &str) -> Vec<Token> {
    let chars: Vec<char> = line.chars().collect();
    let mut tokens = Vec::new();
    let len = chars.len();

    if is_note_line(line) {
        let mut lead = 0;
        while lead < len && chars[lead].is_whitespace() {
            lead += 1;
        }
        if lead > 0 {
            tokens.push(Token {
                kind: "plain",
                text: text_of(&chars[..lead]),
            });
        }
        tokens.push(Token {
            kind: "comment",
            text: text_of(&chars[lead..]),
        });
        return tokens;
    }

    let mut i = 0;
    while i < len {
        let ch = chars[i];

        if ch.is_whitespace() {
            let mut j = i + 1;
            while j < len && chars[j].is_whitespace() {
                j += 1;
            }
            tokens.push(Token {
                kind: "plain",
                text: text_of(&chars[i..j]),
            });
            i = j;
            continue;
        }

        if ch == '"' {
            let mut j = i + 1;
            while j < len && chars[j] != '"' {
                j += 1;
            }
            if j < len {
                j += 1;
            }
            tokens.push(Token {
                kind: "string",
                text: text_of(&chars[i..j]),
            });
            i = j;
            continue;
        }

        if ch == '-' && i + 1 < len && chars[i + 1].is_ascii_digit() {
            let mut j = i + 2;
            while j < len && chars[j].is_ascii_digit() {
                j += 1;
            }
            if j + 1 < len && chars[j] == '.' && chars[j + 1].is_ascii_digit() {
                j += 2;
                while j < len && chars[j].is_ascii_digit() {
                    j += 1;
                }
            }
            tokens.push(Token {
                kind: "num",
                text: text_of(&chars[i..j]),
            });
            i = j;
            continue;
        }

        if matches!(ch, '+' | '-' | '*' | '(' | ')') {
            let prev = if i == 0 { ' ' } else { chars[i - 1] };
            let next = if i + 1 == len { ' ' } else { chars[i + 1] };
            let is_sign = matches!(ch, '+' | '-' | '*')
                && (prev.is_whitespace() || prev == '(')
                && (next.is_whitespace() || next == ')');
            let is_paren = matches!(ch, '(' | ')');
            tokens.push(Token {
                kind: if is_sign || is_paren { "op" } else { "plain" },
                text: ch.to_string(),
            });
            i += 1;
            continue;
        }

        if ch.is_ascii_digit() {
            let mut j = i + 1;
            while j < len && chars[j].is_ascii_digit() {
                j += 1;
            }
            if j + 1 < len && chars[j] == '.' && chars[j + 1].is_ascii_digit() {
                j += 2;
                while j < len && chars[j].is_ascii_digit() {
                    j += 1;
                }
            }
            tokens.push(Token {
                kind: "num",
                text: text_of(&chars[i..j]),
            });
            i = j;
            continue;
        }

        if is_word_start(ch) {
            let mut j = i + 1;
            while j < len && is_word_part(chars[j]) {
                j += 1;
            }
            let word = text_of(&chars[i..j]);

            if word == "end" {
                let mut k = j;
                while k < len && chars[k].is_whitespace() {
                    k += 1;
                }
                let closing_start = k;
                while k < len && is_word_part(chars[k]) {
                    k += 1;
                }
                let clause = text_of(&chars[closing_start..k]);
                if matches!(clause.as_str(), "if" | "repeat" | "record") && k > closing_start {
                    tokens.push(Token {
                        kind: "block",
                        text: text_of(&chars[i..k]),
                    });
                    i = k;
                    continue;
                }
            }

            let kind = if BLOCK_WORDS.contains(&word.as_str()) {
                "block"
            } else if CMD_WORDS.contains(&word.as_str()) {
                "cmd"
            } else if OP_WORDS.contains(&word.as_str()) {
                "op"
            } else if KW_WORDS.contains(&word.as_str()) {
                "kw"
            } else {
                "var"
            };
            tokens.push(Token { kind, text: word });
            i = j;
            continue;
        }

        tokens.push(Token {
            kind: "plain",
            text: ch.to_string(),
        });
        i += 1;
    }

    tokens
}

/// Compact JSON array of `[kind, text]` pairs for the browser editor.
pub fn tokenize_line_json(line: &str) -> String {
    let tokens = tokenize_line(line);
    let mut out = String::from("[");
    for (index, token) in tokens.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        out.push('[');
        out.push_str(&json_string(token.kind));
        out.push(',');
        out.push_str(&json_string(&token.text));
        out.push(']');
    }
    out.push(']');
    out
}

/// Convert source code into HTML spans with the same token classes as the site CSS.
pub fn highlight_html(code: &str) -> String {
    code.split('\n')
        .map(|line| {
            let mut out = String::new();
            for token in tokenize_line(line) {
                let text = escape_html(&token.text);
                if matches!(token.kind, "plain" | "var") {
                    out.push_str(&text);
                    continue;
                }
                let class = match token.kind {
                    "string" => "tok-str",
                    "comment" => "tok-comment",
                    "block" => "tok-blk",
                    "cmd" => "tok-cmd",
                    "op" => "tok-op",
                    "kw" => "tok-kw",
                    "num" => "tok-num",
                    _ => "",
                };
                if class.is_empty() {
                    out.push_str(&text);
                } else {
                    out.push_str("<span class=\"");
                    out.push_str(class);
                    out.push_str("\">");
                    out.push_str(&text);
                    out.push_str("</span>");
                }
            }
            out
        })
        .collect::<Vec<_>>()
        .join("\n")
}
