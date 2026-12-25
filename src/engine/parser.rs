use super::*;

type Names<'a> = HashMap<&'a str, Kind>;

const SMART_QUOTES: [char; 2] = ['“', '”'];
const QUOTE_HELP: &str =
    "Use straight double quotes, like \"Hello\". Replace the curly quotes around the text.";
const BRACKET_HELP: &str = "Add brackets to show which part comes first, like a + (b - c).";
const DIAGNOSTIC_NAME_LIMIT: usize = 32;
const COMMANDS: [&str; 6] = ["set", "show", "ask", "if", "repeat", "note"];
const START_WORDS: &str = "Start with 'set', 'show', 'ask', 'if', 'repeat' or 'note'.";
const RESERVED: &[&str] = &[
    "set",
    "to",
    "is",
    "show",
    "ask",
    "for",
    "text",
    "number",
    "as",
    "if",
    "otherwise",
    "end",
    "repeat",
    "times",
    "not",
    "more",
    "less",
    "than",
    "at",
    "least",
    "most",
    "and",
    "or",
    "with",
    "note",
];

fn is_valid_name(name: &str) -> bool {
    if name.is_empty() || RESERVED.contains(&name) {
        return false;
    }
    let bytes = name.as_bytes();
    if !bytes[0].is_ascii_lowercase() || !bytes[bytes.len() - 1].is_ascii_lowercase() {
        return false;
    }
    let mut previous_underscore = false;
    for &byte in bytes {
        if byte == b'_' {
            if previous_underscore {
                return false;
            }
            previous_underscore = true;
        } else if byte.is_ascii_lowercase() {
            previous_underscore = false;
        } else {
            return false;
        }
    }
    true
}

fn is_number_literal(word: &str) -> bool {
    let digits = word.strip_prefix('-').unwrap_or(word);
    !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit())
}

/// Spots a number typed with a decimal point or commas, like `2.50` or `1,000`.
fn number_like(word: &str) -> Option<char> {
    let digits = word.strip_prefix('-').unwrap_or(word);
    let mark = digits.chars().find(|c| matches!(c, '.' | ','))?;
    let well_formed = digits.starts_with(|c: char| c.is_ascii_digit())
        && digits.ends_with(|c: char| c.is_ascii_digit())
        && digits.chars().all(|c| c.is_ascii_digit() || c == mark);
    well_formed.then_some(mark)
}

fn name_error(word: &str) -> String {
    if RESERVED.contains(&word) {
        return format!("'{word}' is a reserved word. Choose a name like 'my_name'.");
    }
    match number_like(word) {
        Some('.') => {
            return "Decimals like 2.50 aren't supported yet. Use a whole number, like 3.".into();
        }
        Some(_) => return "Write numbers without commas, like 1000.".into(),
        None => {}
    }
    if !is_number_literal(word)
        && word
            .bytes()
            .any(|byte| matches!(byte, b'+' | b'-' | b'*' | b'/'))
    {
        return "Leave spaces around '+'. Do the same for '-' and '*'.".into();
    }
    if word.bytes().any(|byte| byte.is_ascii_uppercase()) {
        return "Use lowercase letters in names, like 'price' or 'my_name'.".into();
    }
    if word.bytes().any(|byte| byte.is_ascii_digit()) {
        return "Names use lowercase letters and '_' only, not digits. Try 'my_name'.".into();
    }
    "Use lowercase letters, with '_' only between them, like 'my_name'.".into()
}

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
        } else if text.starts_with('(') || text.starts_with(')') {
            1
        } else {
            let end = text
                .find(|character: char| {
                    character.is_whitespace() || character == '(' || character == ')'
                })
                .unwrap_or(text.len());
            if text[..end].contains(SMART_QUOTES) {
                return Err(QUOTE_HELP.into());
            }
            end
        };
        let (word, rest) = text.split_at(size);
        if word.starts_with('"')
            && !rest.is_empty()
            && !rest.starts_with(|character: char| character.is_whitespace() || character == ')')
        {
            return Err("Leave a space after the closing quote.".into());
        }
        result.push(word);
        text = rest.trim_start();
    }
    Ok(result)
}

fn define<'a>(names: &mut Names<'a>, name: &'a str, kind: Kind) -> Result<(), String> {
    if !is_valid_name(name) {
        return Err(name_error(name));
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
    if is_number_literal(word) {
        let number = whole(word).ok_or_else(|| {
            "This whole number is out of range. Whole numbers go from -9223372036854775808 to 9223372036854775807."
                .to_string()
        })?;
        return Ok((Term::Literal(Value::Number(number)), Kind::Number));
    }
    if !is_valid_name(word) {
        return Err(name_error(word));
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

fn parse_sign(word: &str) -> Result<Option<Sign>, String> {
    match word {
        "+" => Ok(Some(Sign::Add)),
        "-" => Ok(Some(Sign::Sub)),
        "*" => Ok(Some(Sign::Mul)),
        "with" => Ok(Some(Sign::With)),
        "/" => Err("Division is coming with decimals.".into()),
        "x" => Err("Use * to multiply.".into()),
        "note" => Err("Write 'note' at the start of a note.".into()),
        _ => Ok(None),
    }
}

fn parse_part<'a>(
    parts: &[&'a str],
    pos: &mut usize,
    names: &Names,
    depth: usize,
) -> Result<(Expression<'a>, Kind), String> {
    if depth > 32 {
        return Err("Too many brackets inside each other. Use at most 32 levels.".into());
    }
    let Some(&token) = parts.get(*pos) else {
        return Err("Expected a value after the sign.".into());
    };
    if token == "(" {
        *pos += 1;
        if parts.get(*pos) == Some(&")") {
            return Err("Brackets need a value inside, like (1 + 2).".into());
        }
        let (inner, kind) = parse_expr(parts, pos, names, depth + 1)?;
        match parts.get(*pos) {
            Some(&")") => {
                *pos += 1;
                Ok((inner, kind))
            }
            _ => Err("Close this '(' with ')'.".into()),
        }
    } else if token == ")" {
        Err("Remove the extra ')' or add '(' before it.".into())
    } else if token == "-" {
        Err("Expected a value before '-'. For a negative number, write -3 with no space.".into())
    } else if matches!(token, "+" | "*" | "with") {
        Err("Expected a value before the sign.".into())
    } else if token == "/" {
        Err("Division is coming with decimals.".into())
    } else if token == "note" {
        Err("Write 'note' at the start of a note.".into())
    } else {
        let (value, kind) = term(token, names)?;
        *pos += 1;
        Ok((Expression::Single(value), kind))
    }
}

fn parse_expr<'a>(
    parts: &[&'a str],
    pos: &mut usize,
    names: &Names,
    depth: usize,
) -> Result<(Expression<'a>, Kind), String> {
    let (first_expr, first_kind) = parse_part(parts, pos, names, depth)?;
    let mut active_sign: Option<Sign> = None;
    let mut items = vec![first_expr];

    while *pos < parts.len() {
        let word = parts[*pos];
        if word == ")" {
            break;
        }
        let Some(sign) = parse_sign(word)? else {
            return Err("Use +, -, * or 'with' between values.".into());
        };
        if let Some(previous) = active_sign {
            if previous != sign {
                return Err(BRACKET_HELP.into());
            }
        } else {
            active_sign = Some(sign);
        }
        *pos += 1;
        let (next_expr, next_kind) = parse_part(parts, pos, names, depth)?;
        if sign != Sign::With && (first_kind != Kind::Number || next_kind != Kind::Number) {
            return Err(
                "Only numbers can be used with +, -, or *. Use 'with' to join text.".into(),
            );
        }
        items.push(next_expr);
    }

    match active_sign {
        None => Ok((items.pop().unwrap(), first_kind)),
        Some(Sign::With) => Ok((Expression::Chain(Sign::With, items), Kind::Text)),
        Some(sign) => Ok((Expression::Chain(sign, items), Kind::Number)),
    }
}

fn expression<'a>(parts: &[&'a str], names: &Names) -> Result<(Expression<'a>, Kind), String> {
    if parts.is_empty() {
        return Err("Expected a value, like 20 or \"Hello\".".into());
    }
    let mut pos = 0;
    let (expr, kind) = parse_expr(parts, &mut pos, names, 0)?;
    if pos != parts.len() {
        return Err(if parts[pos] == ")" {
            "Remove the extra ')' or add '(' before it.".into()
        } else {
            "Use +, -, * or 'with' between values.".into()
        });
    }
    Ok((expr, kind))
}

fn parse_comparison<'a>(tokens: &[&'a str], names: &Names) -> Result<Comparison<'a>, String> {
    if tokens.iter().any(|word| matches!(*word, "=" | "==")) {
        return Err("Use 'is' to compare, like 'if age is 18'.".into());
    }
    if tokens
        .iter()
        .any(|word| matches!(*word, ">" | "<" | ">=" | "<=" | "!="))
    {
        return Err(
            "Use words to compare: 'is not', 'is more than', 'is less than', 'is at least' or 'is at most'."
                .into(),
        );
    }
    let (left_tok, op, right_tok) = match tokens {
        [left, "is", right] => (*left, ComparisonOp::Is, *right),
        [left, "is", "not", right] => (*left, ComparisonOp::IsNot, *right),
        [left, "is", "more", "than", right] => (*left, ComparisonOp::MoreThan, *right),
        [left, "is", "less", "than", right] => (*left, ComparisonOp::LessThan, *right),
        [left, "is", "at", "least", right] => (*left, ComparisonOp::AtLeast, *right),
        [left, "is", "at", "most", right] => (*left, ComparisonOp::AtMost, *right),
        _ => {
            if let Some(last) = tokens.last() {
                match *last {
                    "is" => {
                        return Err("Add a value after 'is', like 'if age is 18'.".into());
                    }
                    "not" if tokens.len() >= 3 && tokens[tokens.len() - 2] == "is" => {
                        return Err("Add a value after 'is not', like 'if age is not 18'.".into());
                    }
                    "than" => {
                        return Err(
                            "Add a value after 'is more than' or 'is less than', like 'if age is more than 18'."
                                .into(),
                        );
                    }
                    "least" => {
                        return Err(
                            "Add a value after 'is at least', like 'if age is at least 18'.".into(),
                        );
                    }
                    "most" => {
                        return Err(
                            "Add a value after 'is at most', like 'if age is at most 18'.".into(),
                        );
                    }
                    _ => {}
                }
            }
            return Err("Try 'if age is 18' or 'if age is at least 18'.".into());
        }
    };
    let (left, left_kind) = term(left_tok, names)?;
    let (right, right_kind) = term(right_tok, names)?;
    if left_kind != right_kind {
        return Err("Compare two numbers or two pieces of text. Check the quotes.".into());
    }
    if matches!(
        op,
        ComparisonOp::MoreThan
            | ComparisonOp::LessThan
            | ComparisonOp::AtLeast
            | ComparisonOp::AtMost
    ) && left_kind != Kind::Number
    {
        return Err(
            "Only numbers can be more or less than each other. Use 'is' or 'is not' for text."
                .into(),
        );
    }
    Ok(Comparison { left, op, right })
}

fn parse_condition<'a>(tokens: &[&'a str], names: &Names) -> Result<Condition<'a>, String> {
    let has_and = tokens.contains(&"and");
    let has_or = tokens.contains(&"or");
    if has_and && has_or {
        return Err(
            "Use either 'and' or 'or' in one 'if'. Put the other choice in an 'if' inside it."
                .into(),
        );
    }
    let joiner = if has_and {
        Some("and")
    } else if has_or {
        Some("or")
    } else {
        None
    };
    let Some(joiner) = joiner else {
        return Ok(Condition::Single(parse_comparison(tokens, names)?));
    };

    let mut comparisons = Vec::new();
    for part in tokens.split(|word| *word == joiner) {
        if part.len() <= 1 {
            return Err(
                "Write the whole check on both sides, like 'age is 13 or age is 14'.".into(),
            );
        }
        comparisons.push(parse_comparison(part, names)?);
    }
    if has_and {
        Ok(Condition::All(comparisons))
    } else {
        Ok(Condition::Any(comparisons))
    }
}

/// Spots a name typed with spaces, like `set my name to "Sam"`.
fn spaced_name(words: &[&str]) -> Option<String> {
    (words.len() > 1
        && words
            .iter()
            .all(|word| !word.is_empty() && word.bytes().all(|byte| byte.is_ascii_lowercase())))
    .then(|| format!("Names can't have spaces. Try '{}'.", words.join("_")))
}

/// Explains common slips from other languages before the general message.
fn near_miss(tokens: &[&str]) -> String {
    let first = tokens[0];
    let lower = first.to_lowercase();
    if lower != first
        && matches!(
            lower.as_str(),
            "set" | "show" | "ask" | "if" | "repeat" | "otherwise" | "end" | "note"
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
            "Write 'note' at the start of a note.".into()
        }
        _ => START_WORDS.into(),
    }
}

fn is_unquoted_phrase(parts: &[&str], names: &Names) -> bool {
    parts.len() > 1
        && parts.iter().all(|word| {
            !names.contains_key(*word) && word.bytes().all(|byte| byte.is_ascii_alphabetic())
        })
}

fn has_operator(words: &[&str]) -> bool {
    words
        .iter()
        .any(|word| matches!(*word, "+" | "-" | "*" | "/" | "with" | "note"))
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
                    return START_WORDS.into();
                }
                suggestion = Some(command);
            }
        }
        if let Some(command) = suggestion {
            return format!("Did you mean '{command}'? Commands are lowercase.");
        }
    }
    START_WORDS.into()
}

fn is_note_line(trimmed: &str) -> bool {
    trimmed == "note"
        || trimmed
            .strip_prefix("note")
            .and_then(|rest| rest.chars().next())
            .is_some_and(char::is_whitespace)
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
                        && !has_operator(parts)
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
                        && !has_operator(rest)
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
                ["if", cond_tokens @ ..] => {
                    let cond = parse_condition(cond_tokens, names)?;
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
                    Action::If(cond, yes, no)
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
                    if message == START_WORDS {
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
        let trimmed = text.trim();
        if trimmed.is_empty() || is_note_line(trimmed) {
            continue;
        }
        let line = index + 1;
        lines.push((line, words(trimmed).map_err(|why| error(line, why))?));
    }
    let mut parser = Parser {
        lines: lines.into_iter().peekable(),
        line: 1,
    };
    parser
        .block(&mut Names::new(), 0)
        .map_err(|why| error(parser.line, why))
}
