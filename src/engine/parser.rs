use super::*;

type Names<'a> = HashMap<&'a str, Kind>;

const SMART_QUOTES: [char; 2] = ['“', '”'];
const QUOTE_HELP: &str =
    "Use straight double quotes, like \"Hello\". Replace the curly quotes around the text.";
const DIAGNOSTIC_NAME_LIMIT: usize = 32;
const COMMANDS: [&str; 5] = ["set", "show", "ask", "if", "repeat"];

fn words(mut text: &str) -> Result<Vec<&str>, String> {
    if text.starts_with("```") {
        return Err(
            "Copy only the ViLok code between the Markdown fences; do not include the fences."
                .into(),
        );
    }
    let mut result = Vec::new();
    while !text.is_empty() {
        let size = if let Some(after) = text.strip_prefix('"') {
            // Curly punctuation inside a complete string belongs to the user.
            let end = after.find('"').ok_or_else(|| {
                if after.contains(SMART_QUOTES) {
                    QUOTE_HELP
                } else {
                    "Close the text with a double quote (\")."
                }
            })?;
            if after[..end].chars().any(char::is_control) {
                return Err("Remove control characters from the text.".into());
            }
            end + 2
        } else {
            let end = text.find(char::is_whitespace).unwrap_or(text.len());
            if text[..end].contains(SMART_QUOTES) {
                return Err(QUOTE_HELP.into());
            }
            end
        };
        let (word, rest) = text.split_at(size);
        if !rest.is_empty() && !rest.starts_with(char::is_whitespace) {
            return Err("Leave a space after the closing quote.".into());
        }
        result.push(word);
        text = rest.trim_start();
    }
    Ok(result)
}

fn define<'a>(names: &mut Names<'a>, name: &'a str, kind: Kind) -> Result<(), String> {
    if !name.bytes().all(|b| b.is_ascii_alphabetic()) || matches!(name, "set" | "is" | "to") {
        return Err(
            "Choose a name like 'price' using letters A to Z. Avoid 'set', 'to' and 'is'.".into(),
        );
    }
    if names.get(name).is_some_and(|old| *old != kind) {
        return Err(if name.len() <= DIAGNOSTIC_NAME_LIMIT {
            format!("'{name}' cannot switch between text and numbers. Use a different name.")
        } else {
            "This name cannot switch between text and numbers. Use a different name.".into()
        });
    }
    names.insert(name, kind);
    Ok(())
}

fn term<'a>(word: &'a str, names: &Names) -> Result<(Term<'a>, Kind), String> {
    if let Some(text) = word.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
        return Ok((Term::Literal(Value::Text(text.into())), Kind::Text));
    }
    if word.bytes().all(|b| b.is_ascii_digit()) {
        let number = whole(word)
            .ok_or_else(|| format!("Use a smaller number. The largest is {}.", i64::MAX))?;
        return Ok((Term::Literal(Value::Number(number)), Kind::Number));
    }
    if !word.bytes().all(|b| b.is_ascii_alphabetic()) {
        return Err(
            "Use a name, a whole number or text in double quotes. Leave spaces around '+'.".into(),
        );
    }
    let kind = names.get(word).ok_or_else(|| {
        if word.len() <= DIAGNOSTIC_NAME_LIMIT {
            format!(
                "'{word}' might have no value here. Set it first on every path, or write \"{word}\" for text."
            )
        } else {
            "This name might have no value here. Set it first on every path, or write the text in double quotes.".into()
        }
    })?;
    Ok((Term::Name(word), *kind))
}

fn expression<'a>(parts: &[&'a str], names: &Names) -> Result<(Expression<'a>, Kind), String> {
    match parts {
        [word] => {
            let (value, kind) = term(word, names)?;
            Ok((Expression::Single(value), kind))
        }
        [left, "+", right] => {
            let (a, x) = term(left, names)?;
            let (b, y) = term(right, names)?;
            if x != Kind::Number || y != Kind::Number {
                return Err(
                    "Only numbers can be added. To show text and a number, use two 'show' lines."
                        .into(),
                );
            }
            Ok((Expression::Sum(a, b), Kind::Number))
        }
        _ if parts.iter().any(|w| matches!(*w, "-" | "*" | "/" | "x")) => {
            Err("This preview can only add, using '+'. Other maths is not ready yet.".into())
        }
        _ if parts.iter().filter(|w| **w == "+").count() > 1 => Err(
            "Add two values at a time. Store the first sum with 'set', then add the next value."
                .into(),
        ),
        _ => Err("Use one value or two numbers joined by '+', like 2 + 3.".into()),
    }
}

/// Spots a name typed with spaces, like `set my name to "Sam"`.
fn spaced_name(words: &[&str]) -> Option<String> {
    (words.len() > 1
        && words
            .iter()
            .all(|w| w.bytes().all(|b| b.is_ascii_alphabetic())))
    .then(|| format!("Names can't have spaces. Try '{}'.", words.concat()))
}

/// Explains common slips from other languages before the general message.
fn near_miss(tokens: &[&str]) -> String {
    let first = tokens[0];
    let lower = first.to_lowercase();
    if lower != first
        && matches!(
            lower.as_str(),
            "set" | "show" | "ask" | "if" | "repeat" | "otherwise" | "end"
        )
    {
        return format!("Commands are lowercase. Write '{lower}'.");
    }
    match lower.as_str() {
        "else" | "elif" | "elseif" => "Use 'otherwise' in place of 'else'.".into(),
        "endif" => "Write 'end if' as two words.".into(),
        "endrepeat" => "Write 'end repeat' as two words.".into(),
        "print" | "echo" | "say" => "Use 'show' to display something, like show \"Hello\".".into(),
        _ if first.starts_with('#') || first.starts_with("//") => {
            "ViLok has no notes yet. Remove this line.".into()
        }
        _ => "Start with 'set', 'show', 'ask', 'if' or 'repeat'.".into(),
    }
}

fn is_unquoted_phrase(parts: &[&str], names: &Names) -> bool {
    parts.len() > 1
        && parts.iter().all(|word| {
            !names.contains_key(*word) && word.bytes().all(|byte| byte.is_ascii_alphabetic())
        })
}

fn one_edit_or_swap(left: &[u8], right: &[u8]) -> bool {
    if left.len() == right.len() {
        let mut first = None;
        let mut second = None;
        for (index, (left, right)) in left.iter().zip(right).enumerate() {
            if left != right {
                match (first, second) {
                    (None, _) => first = Some(index),
                    (Some(_), None) => second = Some(index),
                    (Some(_), Some(_)) => return false,
                }
            }
        }
        return match (first, second) {
            (Some(_), None) => true,
            (Some(first), Some(second)) => {
                second == first + 1 && left[first] == right[second] && left[second] == right[first]
            }
            _ => false,
        };
    }

    let (longer, shorter) = if left.len() > right.len() {
        (left, right)
    } else {
        (right, left)
    };
    if longer.len() - shorter.len() != 1 {
        return false;
    }
    let mut long_index = 0;
    let mut short_index = 0;
    let mut edits = 0;
    while long_index < longer.len() && short_index < shorter.len() {
        if longer[long_index] == shorter[short_index] {
            long_index += 1;
            short_index += 1;
        } else {
            edits += 1;
            long_index += 1;
            if edits > 1 {
                return false;
            }
        }
    }
    if long_index < longer.len() {
        edits += 1;
    }
    edits == 1
}

fn command_error(word: &str) -> String {
    if word.is_ascii() && word.len() <= 7 {
        let mut normalized = [0; 7];
        for (output, input) in normalized.iter_mut().zip(word.bytes()) {
            *output = input.to_ascii_lowercase();
        }
        let word_bytes = &normalized[..word.len()];
        let mut suggestion = None;
        for command in COMMANDS {
            if word.eq_ignore_ascii_case(command) {
                return format!("Commands are lowercase. Write '{command}'.");
            }
            if one_edit_or_swap(word_bytes, command.as_bytes()) {
                if suggestion.is_some() {
                    return "Start with 'set', 'show', 'ask', 'if' or 'repeat'.".into();
                }
                suggestion = Some(command);
            }
        }
        if let Some(command) = suggestion {
            return format!("Did you mean '{command}'? Commands are lowercase.");
        }
    }
    "Start with 'set', 'show', 'ask', 'if' or 'repeat'.".into()
}

struct Parser<'a> {
    lines: std::iter::Peekable<std::vec::IntoIter<(usize, Vec<&'a str>)>>,
    line: usize,
}

impl<'a> Parser<'a> {
    fn close(&mut self, opener: usize, kind: &str) -> Result<(), String> {
        if let Some((_, words)) = self.lines.peek()
            && words == &["end", kind]
        {
            self.lines.next();
            return Ok(());
        }
        if kind == "if"
            && let Some((line, words)) = self.lines.peek()
            && words == &["otherwise"]
        {
            self.line = *line;
            return Err(
                "Use 'otherwise' only once in an 'if'; close the block with 'end if'.".into(),
            );
        }
        self.line = opener;
        Err(format!(
            "Close this '{kind}' with 'end {kind}' on its own line."
        ))
    }

    fn block(&mut self, names: &mut Names<'a>, depth: usize) -> Result<Program<'a>, String> {
        if depth > 32 {
            return Err("Too many blocks inside each other. Use at most 32 levels.".into());
        }
        let mut steps = Vec::new();
        while let Some((_, tokens)) = self.lines.peek() {
            if depth > 0 && matches!(tokens.as_slice(), ["otherwise"] | ["end", _]) {
                break;
            }
            let (line, tokens) = self.lines.next().unwrap();
            self.line = line;
            let action = match tokens.as_slice() {
                ["set", name, "to", parts @ ..] => {
                    if parts.is_empty() {
                        return Err("Add a value after 'to', like 'set price to 20'.".into());
                    }
                    if parts.len() > 1
                        && !parts.contains(&"+")
                        && parts[0].starts_with('"')
                        && parts[0].ends_with('"')
                    {
                        return Err(
                            "The closing quote ends the text. Remove extra words or put them inside the quotes, like 'set message to \"Hello there\"'."
                                .into(),
                        );
                    }
                    if is_unquoted_phrase(parts, names) {
                        return Err(
                            "Put text in double quotes, like 'set message to \"Hello there\"'."
                                .into(),
                        );
                    }
                    let (value, kind) = expression(parts, names)?;
                    define(names, name, kind)?;
                    Action::Set(name, value)
                }
                ["show"] => {
                    return Err("Add a value to show, like 'show \"Hello\"'.".into());
                }
                ["show", first, rest @ ..]
                    if !rest.is_empty()
                        && !rest.contains(&"+")
                        && first.starts_with('"')
                        && first.ends_with('"') =>
                {
                    return Err(
                        "The closing quote ends the text. Remove extra words or put them inside the quotes, like 'show \"Hello there\"'."
                            .into(),
                    );
                }
                ["show", parts @ ..] if is_unquoted_phrase(parts, names) => {
                    return Err(
                        "Put multi-word text in double quotes, like 'show \"Hello there\"'.".into(),
                    );
                }
                ["show", parts @ ..] => Action::Show(expression(parts, names)?.0),
                ["ask", "for", "text", "as", name] => {
                    define(names, name, Kind::Text)?;
                    Action::Ask(name, Kind::Text)
                }
                ["ask", "for", "a", "number", "as", name] => {
                    define(names, name, Kind::Number)?;
                    Action::Ask(name, Kind::Number)
                }
                ["ask", "for", "text"] => {
                    return Err("Add 'as' and a name, like 'ask for text as name'.".into());
                }
                ["ask", "for", "text", "as"] => {
                    return Err("Add a name after 'as', like 'ask for text as name'.".into());
                }
                ["ask", "for", "a", "number"] => {
                    return Err("Add 'as' and a name, like 'ask for a number as age'.".into());
                }
                ["ask", "for", "a", "number", "as"] => {
                    return Err("Add a name after 'as', like 'ask for a number as age'.".into());
                }
                ["if"] => {
                    return Err("Start a choice with 'if age is 18'.".into());
                }
                ["if", _] => {
                    return Err("Write 'is' and a value, like 'if age is 18'.".into());
                }
                ["if", _, "is"] => {
                    return Err("Add a value after 'is', like 'if age is 18'.".into());
                }
                ["if", left, "is", right] => {
                    let (a, x) = term(left, names)?;
                    let (b, y) = term(right, names)?;
                    if x != y {
                        return Err(
                            "Compare two numbers or two pieces of text. Check the quotes.".into(),
                        );
                    }
                    let mut yes_names = names.clone();
                    let yes = self.block(&mut yes_names, depth + 1)?;
                    let mut no_names = names.clone();
                    let no = if self.lines.peek().is_some_and(|(_, w)| w == &["otherwise"]) {
                        self.lines.next();
                        self.block(&mut no_names, depth + 1)?
                    } else {
                        Program(Vec::new())
                    };
                    self.close(line, "if")?;
                    // Only names set on both paths are safe after the choice.
                    for (name, kind) in yes_names {
                        if no_names.get(name) == Some(&kind) {
                            names.insert(name, kind);
                        }
                    }
                    Action::If(a, b, yes, no)
                }
                ["repeat", count, "times"] => {
                    let (times, kind) = term(count, names)?;
                    if kind != Kind::Number {
                        return Err("Use a whole number, like 'repeat 3 times'.".into());
                    }
                    // A loop can run zero times.
                    let body = self.block(&mut names.clone(), depth + 1)?;
                    self.close(line, "repeat")?;
                    Action::Repeat(times, body)
                }
                ["set", rest @ ..] => {
                    let to = rest.iter().position(|w| *w == "to").unwrap_or(0);
                    return Err(spaced_name(&rest[..to]).unwrap_or_else(|| {
                        "Try 'set price to 20'. Use 'is' only for comparisons.".into()
                    }));
                }
                ["ask", "for", "text", "as", rest @ ..]
                | ["ask", "for", "a", "number", "as", rest @ ..]
                    if spaced_name(rest).is_some() =>
                {
                    return Err(spaced_name(rest).unwrap());
                }
                ["repeat"] => {
                    return Err(
                        "Add a whole-number count and 'times', like 'repeat 3 times'.".into(),
                    );
                }
                ["repeat", "times"] => {
                    return Err(
                        "Add a whole-number count before 'times', like 'repeat 3 times'.".into(),
                    );
                }
                ["repeat", _] => {
                    return Err("Add 'times' after the count, like 'repeat 3 times'.".into());
                }
                ["ask", ..] => {
                    return Err("Try 'ask for text as name' or 'ask for a number as age'.".into());
                }
                ["if", rest @ ..]
                    if rest.iter().any(|w| {
                        matches!(*w, "not" | ">" | "<" | ">=" | "<=" | "!=" | "more" | "less")
                    }) =>
                {
                    return Err(
                        "This preview only checks if two things are the same, like 'if age is 18'."
                            .into(),
                    );
                }
                ["if", rest @ ..] if rest.iter().any(|w| matches!(*w, "=" | "==")) => {
                    return Err("Use 'is' to compare, like 'if age is 18'.".into());
                }
                ["if", ..] => return Err("Try 'if age is 18'.".into()),
                ["repeat", ..] => return Err("Try 'repeat 3 times'.".into()),
                ["end"] => return Err("Write 'end if' or 'end repeat'.".into()),
                ["otherwise", ..] => {
                    return Err(
                        "Check the matching 'if' or 'repeat' above this line. Use 'otherwise' inside an 'if', like 'if age is 18'."
                            .into(),
                    );
                }
                ["end", ..] => {
                    return Err("Check the matching 'if' or 'repeat' above this line.".into());
                }
                _ => {
                    let message = near_miss(&tokens);
                    if message == "Start with 'set', 'show', 'ask', 'if' or 'repeat'." {
                        return Err(command_error(tokens.first().copied().unwrap_or_default()));
                    }
                    return Err(message);
                }
            };
            steps.push(Step { line, action });
        }
        Ok(Program(steps))
    }
}

pub fn check(source: &str) -> Result<Program<'_>, String> {
    let error = |line: usize, why: String| format!("Line {line}: {why} No steps ran.");
    let mut lines = Vec::new();
    for (index, text) in source.trim_start_matches('\u{feff}').lines().enumerate() {
        if !text.trim().is_empty() {
            let line = index + 1;
            lines.push((line, words(text.trim()).map_err(|why| error(line, why))?));
        }
    }
    let mut parser = Parser {
        lines: lines.into_iter().peekable(),
        line: 1,
    };
    parser
        .block(&mut Names::new(), 0)
        .map_err(|why| error(parser.line, why))
}
