use super::*;
use crate::decimal::{Decimal, DecimalError, MAX_SCALE};
use crate::list::{ElementKind, ListLimits};
use std::collections::HashSet;

#[derive(Clone, Default)]
struct Names<'a> {
    kinds: HashMap<&'a str, Kind>,
    record_fields: HashMap<&'a str, HashMap<&'a str, Kind>>,
    task_names: HashSet<&'a str>,
    tasks: HashMap<&'a str, TaskSignature<'a>>,
}

#[derive(Clone)]
struct TaskSignature<'a> {
    parameters: Vec<TaskParameter<'a>>,
    return_kind: Kind,
}

impl<'a> Names<'a> {
    fn new() -> Self {
        Self::default()
    }

    fn get(&self, name: &str) -> Option<&Kind> {
        self.kinds.get(name)
    }

    fn insert(&mut self, name: &'a str, kind: Kind) -> Option<Kind> {
        self.kinds.insert(name, kind)
    }

    fn contains_key(&self, name: &str) -> bool {
        self.kinds.contains_key(name)
    }

    fn record_field(&self, record: &str, field: &str) -> Option<Kind> {
        self.record_fields.get(record)?.get(field).copied()
    }
}

const SMART_QUOTES: [char; 2] = ['“', '”'];
const QUOTE_HELP: &str =
    "Use straight double quotes, like \"Hello\". Replace the curly quotes around the text.";
const BRACKET_HELP: &str = "Add brackets to show which part comes first, like a + (b - c).";
const DIAGNOSTIC_NAME_LIMIT: usize = 32;
const COMMANDS: [&str; 11] = [
    "set", "show", "ask", "if", "repeat", "for", "add", "remove", "replace", "note", "task",
];
const START_WORDS: &str = "Start with 'set', 'show', 'ask', 'if', 'repeat', 'for', 'add', 'remove', 'replace', 'note' or 'task'.";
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
    "yes",
    "no",
    "and",
    "or",
    "with",
    "note",
    "round",
    "places",
    "add",
    "remove",
    "replace",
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

fn is_whole_literal(word: &str) -> bool {
    let digits = word.strip_prefix('-').unwrap_or(word);
    !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit())
}

fn is_number_literal(word: &str) -> bool {
    is_whole_literal(word) || word.contains('.')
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
            return match Decimal::parse(word) {
                Ok(_) => unreachable!("a valid decimal should be parsed before name checking"),
                Err(DecimalError::InvalidFormat) => {
                    "Write a number like 5, -3 or 2.50, with digits on both sides of the decimal point."
                        .into()
                }
                Err(DecimalError::ExponentNotSupported) => {
                    "Exponents are not supported. Write the number in full, like 2500 instead of 2.5e3."
                        .into()
                }
                Err(error) => error.to_string(),
            };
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

fn comma_is_grouping(text: &str, index: usize) -> bool {
    let left_start = text[..index]
        .rfind(|character: char| {
            character == ',' || character.is_whitespace() || character == '(' || character == ')'
        })
        .map_or(0, |position| position + 1);
    let right_end = text[index + 1..]
        .find(|character: char| {
            character == ',' || character.is_whitespace() || character == '(' || character == ')'
        })
        .map_or(text.len(), |offset| index + 1 + offset);
    let left = &text[left_start..index];
    let right = &text[index + 1..right_end];
    let has_previous_group = text[..left_start].ends_with(',');
    let valid_left = if has_previous_group {
        left.len() == 3
    } else {
        (1..=3).contains(&left.len())
    };
    valid_left
        && left.bytes().all(|byte| byte.is_ascii_digit())
        && right.len() == 3
        && right.bytes().all(|byte| byte.is_ascii_digit())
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
        } else if text.starts_with('(') || text.starts_with(')') || text.starts_with(',') {
            1
        } else {
            let end = text
                .char_indices()
                .find_map(|(index, character)| {
                    let delimiter = character.is_whitespace()
                        || character == '('
                        || character == ')'
                        || (character == ',' && !comma_is_grouping(text, index));
                    delimiter.then_some(index)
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
            && !rest.starts_with(|character: char| {
                character.is_whitespace() || character == ')' || character == ','
            })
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
    if names.task_names.contains(name) {
        return Err(format!(
            "'{name}' is a task name. Choose a different name for this value."
        ));
    }
    if let Some(&old) = names.get(name)
        && old != kind
    {
        let message = match (old, kind) {
            (Kind::Text, Kind::Number) | (Kind::Number, Kind::Text) => {
                "cannot switch between text and numbers".to_string()
            }
            _ => format!(
                "cannot change from {} to {}",
                kind_name(old),
                kind_name(kind)
            ),
        };
        return Err(if name.len() <= DIAGNOSTIC_NAME_LIMIT {
            format!("'{name}' {message}. Use a different name.")
        } else {
            format!("This name {message}. Use a different name.")
        });
    }
    names.insert(name, kind);
    Ok(())
}

fn term<'a>(word: &'a str, names: &Names) -> Result<(Term<'a>, Kind), String> {
    if let Some(text) = word.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
        return Ok((Term::Literal(Value::Text(text.into())), Kind::Text));
    }
    if word == "yes" || word == "no" {
        return Ok((Term::Literal(Value::Boolean(word == "yes")), Kind::Boolean));
    }
    if is_whole_literal(word) || word.contains('.') {
        let number = Decimal::parse(word).map_err(|error| error.to_string())?;
        return Ok((Term::Literal(Value::Number(number)), Kind::Number));
    }
    if !is_valid_name(word) {
        return Err(name_error(word));
    }
    if names.task_names.contains(word) {
        return Err(format!(
            "'{word}' is a task, not a value. Call it with 'using' after its name."
        ));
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

fn list_kind(name: &str, names: &Names) -> Result<ElementKind, String> {
    match names.get(name) {
        Some(Kind::List(kind)) => Ok(*kind),
        Some(Kind::Text | Kind::Number | Kind::Boolean) => Err(format!(
            "'{name}' is not a list. Set it with 'list of' first."
        )),
        Some(Kind::Record) => Err(format!(
            "'{name}' is a record, not a list. Set it with 'list of' first."
        )),
        None => Err(format!(
            "'{name}' might have no value here. Set it to 'list of' values first."
        )),
    }
}

fn source_element_kind(kind: Kind) -> Option<ElementKind> {
    match kind {
        Kind::Text => Some(ElementKind::Text),
        Kind::Number => Some(ElementKind::Decimal),
        Kind::Boolean => Some(ElementKind::Boolean),
        Kind::List(_) | Kind::Record => None,
    }
}

fn source_kind_for_element(kind: ElementKind) -> Kind {
    match kind {
        ElementKind::Text => Kind::Text,
        ElementKind::Number | ElementKind::Decimal => Kind::Number,
        ElementKind::Boolean => Kind::Boolean,
    }
}

fn list_kind_mismatch(expected: ElementKind, found: ElementKind) -> String {
    let describe = |kind| match kind {
        ElementKind::Text => "text",
        ElementKind::Number | ElementKind::Decimal => "numbers",
        ElementKind::Boolean => "yes or no values",
    };
    format!(
        "This list holds {} only, so it cannot also hold {}. Use a separate list for each kind.",
        describe(expected),
        describe(found)
    )
}

fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Text => "text",
        Kind::Number => "numbers",
        Kind::Boolean => "yes or no values",
        Kind::List(_) => "lists",
        Kind::Record => "records",
    }
}

fn parse_sign(word: &str) -> Result<Option<Sign>, String> {
    match word {
        "+" => Ok(Some(Sign::Add)),
        "-" => Ok(Some(Sign::Sub)),
        "*" => Ok(Some(Sign::Mul)),
        "/" => Ok(Some(Sign::Div)),
        "with" => Ok(Some(Sign::With)),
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
        if depth == 32 {
            return Err("Too many brackets inside each other. Use at most 32 levels.".into());
        }
        let start = *pos + 1;
        let mut nested = 1usize;
        let mut close = None;
        let mut cursor = start;
        while cursor < parts.len() {
            match parts[cursor] {
                "(" => {
                    nested += 1;
                    if depth + nested > 32 {
                        return Err(
                            "Too many brackets inside each other. Use at most 32 levels.".into(),
                        );
                    }
                }
                ")" => {
                    nested -= 1;
                    if nested == 0 {
                        close = Some(cursor);
                        break;
                    }
                }
                _ => {}
            }
            cursor += 1;
        }
        let close = close.ok_or_else(|| "Close this '(' with ')'.".to_string())?;
        if close == start {
            return Err("Brackets need a value inside, like (1 + 2).".into());
        }
        let (inner, kind) = grouped_expression(&parts[start..close], names, depth + 1)?;
        *pos = close + 1;
        Ok((inner, kind))
    } else if token == ")" {
        Err("Remove the extra ')' or add '(' before it.".into())
    } else if token == "-" {
        Err("Expected a value before '-'. For a negative number, write -3 with no space.".into())
    } else if matches!(token, "+" | "*" | "/" | "with") {
        Err("Expected a value before the sign.".into())
    } else if token == "absolute"
        && parts.get(*pos..=*pos + 2) == Some(&["absolute", "value", "of"])
    {
        *pos += 3;
        if *pos == parts.len() {
            return Err(
                "Add a number after 'absolute value of', like 'absolute value of price'.".into(),
            );
        }
        let (value, kind) = parse_part(parts, pos, names, depth + 1)?;
        if kind != Kind::Number {
            return Err("Use 'absolute value of' with a number.".into());
        }
        Ok((Expression::Absolute(Box::new(value)), Kind::Number))
    } else if token == "remainder" && parts.get(*pos + 1) == Some(&"of") {
        *pos += 2;
        if *pos == parts.len() {
            return Err(
                "Add a number after 'remainder of', like 'remainder of 10 divided by 3'.".into(),
            );
        }
        let (left, left_kind) = parse_part(parts, pos, names, depth + 1)?;
        if left_kind != Kind::Number {
            return Err("Use numbers with 'remainder of ... divided by ...'.".into());
        }
        if parts.get(*pos..*pos + 2) != Some(&["divided", "by"]) {
            return Err("Write 'remainder of 10 divided by 3'.".into());
        }
        *pos += 2;
        if *pos == parts.len() {
            return Err(
                "Add a number after 'divided by', like 'remainder of 10 divided by 3'.".into(),
            );
        }
        let (right, right_kind) = parse_part(parts, pos, names, depth + 1)?;
        if right_kind != Kind::Number {
            return Err("Use numbers with 'remainder of ... divided by ...'.".into());
        }
        Ok((
            Expression::Remainder(Box::new(left), Box::new(right)),
            Kind::Number,
        ))
    } else if matches!(token, "smaller" | "larger") && parts.get(*pos + 1) == Some(&"of") {
        let smaller = token == "smaller";
        *pos += 2;
        let (left, left_kind) = parse_part(parts, pos, names, depth + 1)?;
        if left_kind != Kind::Number {
            return Err("Use numbers with 'smaller of' or 'larger of'.".into());
        }
        if parts.get(*pos) != Some(&",") {
            return Err("Put a comma between the numbers, like 'smaller of price, 10'.".into());
        }
        *pos += 1;
        if *pos == parts.len() {
            return Err("Add a number after the comma, like 'smaller of price, 10'.".into());
        }
        let (right, right_kind) = parse_part(parts, pos, names, depth + 1)?;
        if right_kind != Kind::Number {
            return Err("Use numbers with 'smaller of' or 'larger of'.".into());
        }
        Ok((
            if smaller {
                Expression::Smaller(Box::new(left), Box::new(right))
            } else {
                Expression::Larger(Box::new(left), Box::new(right))
            },
            Kind::Number,
        ))
    } else if matches!(token, "number" | "text") && parts.get(*pos + 1) == Some(&"from") {
        let convert_to_number = token == "number";
        *pos += 2;
        if *pos == parts.len() {
            return Err(if convert_to_number {
                "Add text after 'number from', like 'number from \"12.50\"'.".into()
            } else {
                "Add a number after 'text from', like 'text from price'.".into()
            });
        }
        let (value, kind) = parse_part(parts, pos, names, depth + 1)?;
        if convert_to_number && kind != Kind::Text {
            return Err("'number from' needs text, like 'number from \"12.50\"'.".into());
        }
        if !convert_to_number && kind != Kind::Number {
            return Err("'text from' needs a number, like 'text from price'.".into());
        }
        Ok((
            if convert_to_number {
                Expression::NumberFromText(Box::new(value))
            } else {
                Expression::TextFromNumber(Box::new(value))
            },
            if convert_to_number {
                Kind::Number
            } else {
                Kind::Text
            },
        ))
    } else if token == "length" && parts.get(*pos + 1) == Some(&"of") {
        let Some([_, "of", name]) = parts.get(*pos..=*pos + 2) else {
            return Err("Write 'length of basket' to count a list's items.".into());
        };
        list_kind(name, names)?;
        *pos += 3;
        Ok((Expression::ListLength(name), Kind::Number))
    } else if token == "item" && parts.get(*pos + 2) == Some(&"of") {
        let Some([_, index, "of", name]) = parts.get(*pos..=*pos + 3) else {
            return Err("Write 'item 1 of basket' to read an item from a list.".into());
        };
        let (index, index_kind) = term(index, names)?;
        if index_kind != Kind::Number {
            return Err("Use a positive whole number for an item number, like 1.".into());
        }
        let kind = list_kind(name, names)?;
        *pos += 4;
        Ok((
            Expression::ListItem(name, index),
            source_kind_for_element(kind),
        ))
    } else if let Some([field, "of", record]) = parts.get(*pos..=*pos + 2)
        && matches!(names.get(record), Some(Kind::Record))
    {
        let Some(kind) = names.record_field(record, field) else {
            return Err(format!(
                "This record does not have a field named '{field}'. Check the field names in its record."
            ));
        };
        *pos += 3;
        Ok((Expression::RecordField(record, field), kind))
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
    if parts.get(*pos) == Some(&"round") {
        *pos += 1;
        let inner_start = *pos;
        let inner_end;
        if parts.get(*pos) == Some(&"(") {
            let open = *pos;
            *pos += 1;
            let mut nested = 1usize;
            let mut close = None;
            while *pos < parts.len() {
                match parts[*pos] {
                    "(" => {
                        nested += 1;
                        if nested > 32 {
                            return Err(
                                "Too many brackets inside each other. Use at most 32 levels."
                                    .into(),
                            );
                        }
                        *pos += 1;
                    }
                    ")" => {
                        nested -= 1;
                        if nested == 0 {
                            close = Some(*pos);
                            break;
                        }
                        *pos += 1;
                    }
                    _ => *pos += 1,
                }
            }
            let close = close.ok_or_else(|| "Close this '(' with ')'.".to_string())?;
            inner_end = close;
            *pos = open + 1;
            let inner = &parts[*pos..inner_end];
            if inner.is_empty() {
                return Err("Brackets need a value inside, like (1 + 2).".into());
            }
            let (rounded, kind) = expression(inner, names)?;
            if kind != Kind::Number {
                return Err("Only numbers can be rounded.".into());
            }
            *pos = close + 1;
            if parts.get(*pos) != Some(&"to") {
                return Err("Write 'round (1 / 3) to 2 places'.".into());
            }
            *pos += 1;
            let places = parts
                .get(*pos)
                .ok_or("Add the number of decimal places, like 'round 1.005 to 2 places'.")?;
            if !places.bytes().all(|byte| byte.is_ascii_digit()) {
                return Err("Use a whole-number place count from 0 to 18.".into());
            }
            let places = places
                .parse::<u32>()
                .map_err(|_| "Use a whole-number place count from 0 to 18.")?;
            if places > u32::from(MAX_SCALE) {
                return Err("Use a whole-number place count from 0 to 18.".into());
            }
            *pos += 1;
            if parts.get(*pos) != Some(&"places") {
                return Err("Write 'places' after the rounding number.".into());
            }
            *pos += 1;
            return Ok((Expression::Round(Box::new(rounded), places), Kind::Number));
        }

        let to = parts[inner_start..]
            .iter()
            .position(|word| *word == "to")
            .map(|offset| inner_start + offset);
        let to = to.ok_or("Write 'to' and a place count, like 'round price to 2 places'.")?;
        let inner = &parts[inner_start..to];
        if inner.is_empty() {
            return Err("Add a number to round, like 'round price to 2 places'.".into());
        }
        let (rounded, kind) = expression(inner, names)?;
        if kind != Kind::Number {
            return Err("Only numbers can be rounded.".into());
        }
        *pos = to + 1;
        let places = parts
            .get(*pos)
            .ok_or("Add the number of decimal places, like 'round 1.005 to 2 places'.")?;
        if !places.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err("Use a whole-number place count from 0 to 18.".into());
        }
        let places = places
            .parse::<u32>()
            .map_err(|_| "Use a whole-number place count from 0 to 18.")?;
        if places > u32::from(MAX_SCALE) {
            return Err("Use a whole-number place count from 0 to 18.".into());
        }
        *pos += 1;
        if parts.get(*pos) != Some(&"places") {
            return Err("Write 'places' after the rounding number.".into());
        }
        *pos += 1;
        Ok((Expression::Round(Box::new(rounded), places), Kind::Number))
    } else {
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
}

fn expression<'a>(parts: &[&'a str], names: &Names) -> Result<(Expression<'a>, Kind), String> {
    if parts.is_empty() {
        return Err("Expected a value, like 20 or \"Hello\".".into());
    }
    if parts[0] == "list" && parts.get(1) == Some(&"of") {
        let mut items = Vec::new();
        let mut item_kind = None;
        let mut expect_item = true;
        for &part in &parts[2..] {
            if part == "," {
                if expect_item {
                    return Err("Put one item between each comma in a list.".into());
                }
                expect_item = true;
                continue;
            }
            if !expect_item {
                return Err("Separate list items with commas, like 'list of 1, 2, 3'.".into());
            }
            let (item, kind) = term(part, names)?;
            let found_kind = source_element_kind(kind)
                .ok_or("Lists cannot contain other lists. Use a record to group values.")?;
            if let Some(expected) = item_kind
                && expected != found_kind
            {
                return Err(list_kind_mismatch(expected, found_kind));
            }
            item_kind = Some(found_kind);
            items.push(item);
            if items.len() > ListLimits::default().max_elements {
                return Err(format!(
                    "A list can hold at most {} items.",
                    ListLimits::default().max_elements
                ));
            }
            expect_item = false;
        }
        if items.is_empty() || expect_item {
            return Err("Add at least one item after 'list of'.".into());
        }
        return Ok((Expression::List(items), Kind::List(item_kind.unwrap())));
    }
    if has_boolean_syntax(parts)? {
        return Ok((
            Expression::Boolean(Box::new(parse_condition(parts, names)?)),
            Kind::Boolean,
        ));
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

fn grouped_expression<'a>(
    parts: &[&'a str],
    names: &Names,
    depth: usize,
) -> Result<(Expression<'a>, Kind), String> {
    if has_boolean_syntax(parts)? {
        return Ok((
            Expression::Boolean(Box::new(parse_condition(parts, names)?)),
            Kind::Boolean,
        ));
    }
    let mut pos = 0;
    let (expression, kind) = parse_expr(parts, &mut pos, names, depth)?;
    if pos != parts.len() {
        return Err("Use +, -, * or 'with' between values.".into());
    }
    Ok((expression, kind))
}

struct ParsedTaskCall<'a> {
    name: &'a str,
    arguments: Vec<Expression<'a>>,
    return_kind: Kind,
}

fn task_call<'a>(
    parts: &[&'a str],
    names: &Names<'a>,
) -> Result<Option<ParsedTaskCall<'a>>, String> {
    let Some(&task_name) = parts.first() else {
        return Ok(None);
    };
    let Some(signature) = names.tasks.get(task_name) else {
        return Ok(None);
    };
    if parts.len() == 1 && signature.parameters.is_empty() {
        return Ok(Some(ParsedTaskCall {
            name: task_name,
            arguments: Vec::new(),
            return_kind: signature.return_kind,
        }));
    }
    if parts.get(1) != Some(&"using") {
        return Err(format!(
            "Call task '{task_name}' with 'using' and its inputs, like 'set result to {task_name} using value'."
        ));
    }
    let mut argument_parts = Vec::new();
    let mut start = 2;
    let mut depth = 0usize;
    for index in 2..=parts.len() {
        if index < parts.len() {
            match parts[index] {
                "(" => depth += 1,
                ")" => depth = depth.saturating_sub(1),
                _ => {}
            }
        }
        let at_end = index == parts.len();
        if at_end || (parts[index] == "," && depth == 0) {
            if start == index {
                if at_end && argument_parts.is_empty() {
                    break;
                }
                return Err("Put one task input between each comma.".into());
            }
            argument_parts.push(&parts[start..index]);
            start = index + 1;
        }
    }
    if argument_parts.len() != signature.parameters.len() {
        let expected_word = if signature.parameters.len() == 1 {
            "input"
        } else {
            "inputs"
        };
        let found_word = if argument_parts.len() == 1 {
            "input"
        } else {
            "inputs"
        };
        return Err(format!(
            "Task '{task_name}' needs {} {expected_word}, but this call supplies {} {found_word}.",
            signature.parameters.len(),
            argument_parts.len()
        ));
    }
    let mut arguments = Vec::new();
    arguments
        .try_reserve_exact(argument_parts.len())
        .map_err(|_| "Not enough memory to check these task inputs.".to_string())?;
    for (parts, parameter) in argument_parts.iter().zip(&signature.parameters) {
        let (argument, found) = expression(parts, names)?;
        if found != parameter.kind {
            return Err(format!(
                "Input '{}' for task '{}' must be {}, not {}.",
                parameter.name,
                task_name,
                kind_name(parameter.kind),
                kind_name(found)
            ));
        }
        arguments.push(argument);
    }
    Ok(Some(ParsedTaskCall {
        name: task_name,
        arguments,
        return_kind: signature.return_kind,
    }))
}

fn boolean_operators(tokens: &[&str]) -> Result<(bool, bool, bool), String> {
    let mut depth = 0usize;
    let mut has_comparison = false;
    let mut has_and = false;
    let mut has_or = false;
    for token in tokens {
        match *token {
            "(" => {
                depth += 1;
                if depth > 32 {
                    return Err(
                        "Too many brackets inside each other. Use at most 32 levels.".into(),
                    );
                }
            }
            ")" if depth == 0 => {
                return Err("Remove the extra ')' or add '(' before it.".into());
            }
            ")" => depth -= 1,
            "is" if depth == 0 => has_comparison = true,
            "and" if depth == 0 => has_and = true,
            "or" if depth == 0 => has_or = true,
            "not" if depth == 0 => has_comparison = true,
            _ => {}
        }
    }
    if depth != 0 {
        return Err("Close this '(' with ')'.".into());
    }
    Ok((has_comparison, has_and, has_or))
}

fn has_boolean_syntax(tokens: &[&str]) -> Result<bool, String> {
    let (has_comparison, has_and, has_or) = boolean_operators(tokens)?;
    Ok(has_comparison
        || has_and
        || has_or
        || tokens
            .iter()
            .any(|word| matches!(*word, "=" | "==" | ">" | "<" | ">=" | "<=" | "!=")))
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
    let mut depth = 0usize;
    let mut operator = None;
    for (index, token) in tokens.iter().enumerate() {
        match *token {
            "(" => depth += 1,
            ")" => depth -= 1,
            "is" if depth == 0 => {
                if operator.is_some() {
                    return Err(
                        "Compare two values in one check. Join checks with 'and' or 'or'.".into(),
                    );
                }
                let (op, width) = match tokens.get(index + 1..) {
                    Some(["not", ..]) => (ComparisonOp::IsNot, 2),
                    Some(["more", "than", ..]) => (ComparisonOp::MoreThan, 3),
                    Some(["less", "than", ..]) => (ComparisonOp::LessThan, 3),
                    Some(["at", "least", ..]) => (ComparisonOp::AtLeast, 3),
                    Some(["at", "most", ..]) => (ComparisonOp::AtMost, 3),
                    _ => (ComparisonOp::Is, 1),
                };
                operator = Some((index, width, op));
            }
            _ => {}
        }
    }
    let Some((index, width, op)) = operator else {
        return Err("Try 'if age is 18' or 'if age is at least 18'.".into());
    };
    let left_tokens = &tokens[..index];
    let right_tokens = &tokens[index + width..];
    if left_tokens.is_empty() {
        return Err("Add a value before 'is', like 'if age is 18'.".into());
    }
    if right_tokens.is_empty() {
        return Err(match op {
            ComparisonOp::Is => "Add a value after 'is', like 'if age is 18'.".into(),
            ComparisonOp::IsNot => "Add a value after 'is not', like 'if age is not 18'.".into(),
            ComparisonOp::MoreThan | ComparisonOp::LessThan => {
                "Add a value after 'is more than' or 'is less than', like 'if age is more than 18'."
                    .into()
            }
            ComparisonOp::AtLeast => {
                "Add a value after 'is at least', like 'if age is at least 18'.".into()
            }
            ComparisonOp::AtMost => {
                "Add a value after 'is at most', like 'if age is at most 18'.".into()
            }
        });
    }
    let (left, left_kind) = expression(left_tokens, names)?;
    let (right, right_kind) = expression(right_tokens, names)?;
    if left_kind != right_kind {
        return Err(format!(
            "This check compares {} with {}. Compare values of the same kind.",
            kind_name(left_kind),
            kind_name(right_kind)
        ));
    }
    if matches!(left_kind, Kind::List(_)) {
        return Err("Compare numbers, text or yes/no values. Lists cannot be compared yet.".into());
    }
    if matches!(left_kind, Kind::Record) {
        return Err(
            "Compare numbers, text or yes/no values. Records cannot be compared yet.".into(),
        );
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
            "Only numbers can be more or less than each other. Use 'is' or 'is not' for text or yes/no values."
                .into(),
        );
    }
    Ok(Comparison {
        left: Box::new(left),
        op,
        right: Box::new(right),
    })
}

fn parse_condition<'a>(tokens: &[&'a str], names: &Names) -> Result<Condition<'a>, String> {
    let tokens = strip_condition_parentheses(tokens)?;
    if tokens.is_empty() {
        return Err("Add a yes/no value or comparison inside the brackets.".into());
    }
    if tokens.contains(&"and") && tokens.contains(&"or") {
        return Err(
            "Use either 'and' or 'or' in one 'if'. Put the other choice in an 'if' inside it."
                .into(),
        );
    }
    let (has_comparison, has_and, has_or) = boolean_operators(tokens)?;
    if has_and || has_or {
        let joiner = if has_and { "and" } else { "or" };
        let mut parts = Vec::new();
        let mut start = 0;
        let mut depth = 0usize;
        for (index, token) in tokens.iter().enumerate() {
            match *token {
                "(" => depth += 1,
                ")" => depth -= 1,
                word if depth == 0 && word == joiner => {
                    parts.push(&tokens[start..index]);
                    start = index + 1;
                }
                _ => {}
            }
        }
        parts.push(&tokens[start..]);
        if parts.iter().any(|part| part.is_empty()) {
            return Err(
                "Write the whole check on both sides, like 'age is 13 or age is 14'.".into(),
            );
        }
        let conditions = parts
            .into_iter()
            .map(|part| parse_condition(part, names))
            .collect::<Result<Vec<_>, _>>()?;
        return if has_and {
            Ok(Condition::All(conditions))
        } else {
            Ok(Condition::Any(conditions))
        };
    }
    if tokens[0] == "not" {
        let negations = tokens.iter().take_while(|token| **token == "not").count();
        if negations > 32 {
            return Err("Use at most 32 'not' words in one check.".into());
        }
        if negations == tokens.len() {
            return Err("Add a yes/no value after 'not', like 'not ready'.".into());
        }
        let mut condition = parse_condition(&tokens[negations..], names)?;
        for _ in 0..negations {
            condition = Condition::Not(Box::new(condition));
        }
        return Ok(condition);
    }
    if has_comparison
        || tokens
            .iter()
            .any(|word| matches!(*word, "=" | "==" | ">" | "<" | ">=" | "<=" | "!="))
    {
        return Ok(Condition::Check(parse_comparison(tokens, names)?));
    }
    if let [value] = tokens {
        if names.get(value).is_none() && is_valid_name(value) {
            return Err(format!(
                "Set '{value}' to yes or no first, or compare it like 'if {value} is 18'."
            ));
        }
        let (term, kind) = term(value, names)?;
        if kind == Kind::Boolean {
            return Ok(Condition::Value(term));
        }
        return Err("Write the whole check on both sides, like 'age is 13 or age is 14'.".into());
    }
    Err("Use a yes/no value or a comparison, like 'if age is 18'.".into())
}

fn strip_condition_parentheses<'slice, 'word>(
    mut tokens: &'slice [&'word str],
) -> Result<&'slice [&'word str], String> {
    let mut levels = 0usize;
    loop {
        if tokens.first() != Some(&"(") {
            return Ok(tokens);
        }
        levels += 1;
        if levels > 32 {
            return Err("Too many brackets inside each other. Use at most 32 levels.".into());
        }
        let mut depth = 0usize;
        let mut close = None;
        for (index, token) in tokens.iter().enumerate() {
            match *token {
                "(" => depth += 1,
                ")" => {
                    depth -= 1;
                    if depth == 0 {
                        close = Some(index);
                        break;
                    }
                }
                _ => {}
            }
        }
        let close = close.ok_or_else(|| "Close this '(' with ')'.".to_string())?;
        if close != tokens.len() - 1 {
            return Ok(tokens);
        }
        tokens = &tokens[1..close];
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
        && !matches!(
            parts.first().copied(),
            Some(
                "list"
                    | "length"
                    | "item"
                    | "absolute"
                    | "remainder"
                    | "smaller"
                    | "larger"
                    | "number"
                    | "text"
            )
        )
        && parts.iter().all(|word| {
            !names.contains_key(word) && word.bytes().all(|byte| byte.is_ascii_alphabetic())
        })
}

fn has_operator(words: &[&str]) -> bool {
    words
        .iter()
        .any(|word| matches!(*word, "+" | "-" | "*" | "/" | "with" | "note" | ","))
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
    iterating_lists: Vec<&'a str>,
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

    fn record_body(
        &mut self,
        names: &Names<'a>,
        opener: usize,
    ) -> Result<Vec<RecordEntry<'a>>, String> {
        let mut entries = Vec::new();
        let mut field_kinds = HashMap::new();
        loop {
            if let Some(line) = self
                .lines
                .peek()
                .and_then(|(line, tokens)| (tokens == &["end", "record"]).then_some(*line))
            {
                self.lines.next();
                if entries.is_empty() {
                    self.line = line;
                    return Err("Add at least one field to this record.".into());
                }
                return Ok(entries);
            }
            if let Some(line) = self
                .lines
                .peek()
                .and_then(|(line, tokens)| (tokens.first() == Some(&"end")).then_some(*line))
            {
                self.line = line;
                return Err("Close this record with 'end record' on its own line.".into());
            }
            if self.lines.peek().is_none() {
                break;
            }
            let (line, tokens) = self.lines.next().unwrap();
            self.line = line;
            let Some((field_token, value_tokens)) = tokens.split_first() else {
                return Err("Write a field like 'name: \"Maya\"'.".into());
            };
            let Some(field) = field_token.strip_suffix(':') else {
                return Err("Write a field like 'name: \"Maya\"'.".into());
            };
            if !is_valid_name(field) {
                return Err(
                    "Use a lowercase field name like 'unit_price' before the colon.".into(),
                );
            }
            if field.len() > RecordLimits::default().max_field_name_bytes {
                return Err(format!(
                    "A record field name can use at most {} letters.",
                    RecordLimits::default().max_field_name_bytes
                ));
            }
            if value_tokens.is_empty() {
                return Err(format!("Add a value after '{field}:'."));
            }
            if field_kinds.contains_key(field) {
                return Err(format!("The field '{field}' appears more than once."));
            }
            let (expression, kind) = expression(value_tokens, names)?;
            if !matches!(kind, Kind::Text | Kind::Number | Kind::Boolean) {
                return Err(
                    "Record fields can hold text, numbers or yes/no values for now.".into(),
                );
            }
            field_kinds.insert(field, kind);
            entries.push(RecordEntry {
                name: field,
                expression,
                kind,
            });
            if entries.len() > RecordLimits::default().max_fields {
                return Err(format!(
                    "A record can hold at most {} fields.",
                    RecordLimits::default().max_fields
                ));
            }
        }
        self.line = opener;
        Err("Close this 'record' with 'end record' on its own line.".into())
    }

    fn reject_iteration_mutation(&self, name: &str) -> Result<(), String> {
        if self.iterating_lists.contains(&name) {
            Err(format!(
                "Do not change '{name}' while looping through it. Use a different list inside this loop."
            ))
        } else {
            Ok(())
        }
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
                ["set", name, "to", "record"] if !names.contains_key("record") => {
                    let entries = self.record_body(names, line)?;
                    let fields = entries
                        .iter()
                        .map(|entry| (entry.name, entry.kind))
                        .collect();
                    define(names, name, Kind::Record)?;
                    names.record_fields.insert(name, fields);
                    Action::RecordCreate(name, entries)
                }
                ["set", field, "of", record, "to", parts @ ..] if !parts.is_empty() => {
                    let Some(Kind::Record) = names.get(record) else {
                        return Err(format!(
                            "'{record}' is not a record. Set it with a 'record' block first."
                        ));
                    };
                    let Some(expected) = names.record_field(record, field) else {
                        return Err(format!(
                            "This record does not have a field named '{field}'. Check the field names in its record."
                        ));
                    };
                    let (value, found) = expression(parts, names)?;
                    if expected != found {
                        return Err(format!(
                            "This field holds {}, so it cannot be changed to {}.",
                            kind_name(expected),
                            kind_name(found)
                        ));
                    }
                    Action::RecordSet(record, field, value)
                }
                ["set", name, "as", type_name, "to", parts @ ..]
                    if parts
                        .first()
                        .is_some_and(|task_name| names.task_names.contains(task_name)) =>
                {
                    let expected = match *type_name {
                        "text" => Kind::Text,
                        "number" => Kind::Number,
                        "boolean" => Kind::Boolean,
                        _ => {
                            return Err("Choose 'text', 'number' or 'boolean' after 'as'.".into());
                        }
                    };
                    let Some(call) = task_call(parts, names)? else {
                        return Err("A task cannot call another task in this draft.".into());
                    };
                    if expected != call.return_kind {
                        return Err(format!(
                            "'{name}' is declared as {type_name}, but the task returns {}.",
                            kind_name(call.return_kind)
                        ));
                    }
                    define(names, name, expected)?;
                    Action::TaskAssign(name, call.name, call.arguments)
                }
                ["set", name, "as", type_name, "to", parts @ ..] => {
                    let expected = match *type_name {
                        "text" => Kind::Text,
                        "number" => Kind::Number,
                        "boolean" => Kind::Boolean,
                        _ => {
                            return Err("Choose 'text', 'number' or 'boolean' after 'as'.".into());
                        }
                    };
                    if parts.is_empty() {
                        return Err(
                            "Add a value after 'to', like 'set age as number to 18'.".into()
                        );
                    }
                    if parts.len() > 1
                        && !has_operator(parts)
                        && parts[0].starts_with('"')
                        && parts[0].ends_with('"')
                    {
                        return Err(
                            "The closing quote ends the text. Remove extra words or put them inside the quotes, like 'set message as text to \"Hello there\"'."
                                .into(),
                        );
                    }
                    if is_unquoted_phrase(parts, names) {
                        return Err(
                            "Put text in double quotes, like 'set message as text to \"Hello there\"'."
                                .into(),
                        );
                    }
                    let (value, found) = expression(parts, names)?;
                    if expected != found {
                        return Err(format!(
                            "'{name}' is declared as {type_name}, but the value is {}.",
                            kind_name(found)
                        ));
                    }
                    define(names, name, expected)?;
                    Action::Set(name, value)
                }
                ["set", name, "to", parts @ ..]
                    if parts
                        .first()
                        .is_some_and(|task_name| names.task_names.contains(task_name)) =>
                {
                    let Some(call) = task_call(parts, names)? else {
                        return Err("A task cannot call another task in this draft.".into());
                    };
                    define(names, name, call.return_kind)?;
                    Action::TaskAssign(name, call.name, call.arguments)
                }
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
                    if matches!(kind, Kind::List(_)) && !matches!(value, Expression::List(_)) {
                        return Err(
                            "Make a new list with 'list of'. A list name cannot be copied yet."
                                .into(),
                        );
                    }
                    if matches!(kind, Kind::List(_)) && self.iterating_lists.contains(name) {
                        return Err(format!(
                            "Do not replace '{name}' while looping through it. Use a different list inside this loop."
                        ));
                    }
                    if kind == Kind::Record {
                        return Err(
                                "Create a new record with a 'record' block. Record names cannot be copied yet."
                                    .into(),
                        );
                    }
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
                ["add", parts @ ..] => {
                    let Some(to) = parts.iter().rposition(|word| *word == "to") else {
                        return Err("Write 'add \"orange\" to fruits'.".into());
                    };
                    if to == 0 || to + 2 != parts.len() {
                        return Err("Write 'add \"orange\" to fruits'.".into());
                    }
                    let name = parts[to + 1];
                    self.reject_iteration_mutation(name)?;
                    let expected = list_kind(name, names)?;
                    let (item, item_kind) = expression(&parts[..to], names)?;
                    let Some(found) = source_element_kind(item_kind) else {
                        return Err("Lists cannot contain other lists.".into());
                    };
                    if found != expected {
                        return Err(list_kind_mismatch(expected, found));
                    }
                    Action::ListAdd(name, item)
                }
                ["remove", "item", index, "from", name] => {
                    self.reject_iteration_mutation(name)?;
                    list_kind(name, names)?;
                    let (index, kind) = term(index, names)?;
                    if kind != Kind::Number {
                        return Err(
                            "Use a positive whole number for an item number, like 1.".into()
                        );
                    }
                    Action::ListRemove(name, index)
                }
                ["replace", "item", index, "of", name, "with", parts @ ..] if !parts.is_empty() => {
                    self.reject_iteration_mutation(name)?;
                    let expected = list_kind(name, names)?;
                    let (index, index_kind) = term(index, names)?;
                    if index_kind != Kind::Number {
                        return Err(
                            "Use a positive whole number for an item number, like 1.".into()
                        );
                    }
                    let (item, item_kind) = expression(parts, names)?;
                    let Some(found) = source_element_kind(item_kind) else {
                        return Err("Lists cannot contain other lists.".into());
                    };
                    if found != expected {
                        return Err(list_kind_mismatch(expected, found));
                    }
                    Action::ListReplace(name, index, item)
                }
                ["remove", ..] => {
                    return Err("Write 'remove item 2 from fruits'.".into());
                }
                ["replace", ..] => {
                    return Err("Write 'replace item 1 of scores with 95'.".into());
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
                        Program {
                            steps: Vec::new(),
                            tasks: Vec::new(),
                        }
                    };
                    self.close(line, "if")?;
                    // Only names set on both paths are safe after the choice.
                    for (&name, &kind) in &yes_names.kinds {
                        if no_names.get(name) == Some(&kind) {
                            names.insert(name, kind);
                            if kind == Kind::Record
                                && let (Some(yes_fields), Some(no_fields)) = (
                                    yes_names.record_fields.get(name),
                                    no_names.record_fields.get(name),
                                )
                            {
                                let common = yes_fields
                                    .iter()
                                    .filter_map(|(&field, &field_kind)| {
                                        (no_fields.get(field) == Some(&field_kind))
                                            .then_some((field, field_kind))
                                    })
                                    .collect();
                                names.record_fields.insert(name, common);
                            }
                        }
                    }
                    Action::If(cond, yes, no)
                }
                ["repeat", parts @ ..] if parts.last() == Some(&"times") => {
                    if parts.len() == 1 {
                        return Err(
                            "Add a whole-number count before 'times', like 'repeat 3 times'."
                                .into(),
                        );
                    }
                    let (times, kind) = expression(&parts[..parts.len() - 1], names)?;
                    if kind != Kind::Number {
                        return Err("Use a whole number, like 'repeat 3 times'.".into());
                    }
                    if let Expression::Single(Term::Literal(Value::Number(number))) = &times
                        && !number.is_whole()
                    {
                        return Err("Use a whole number, like 'repeat 3 times'.".into());
                    }
                    // A loop can run zero times.
                    let body = self.block(&mut names.clone(), depth + 1)?;
                    self.close(line, "repeat")?;
                    Action::Repeat(times, body)
                }
                ["for", "each", item_name, "in", list_name] => {
                    if names.contains_key(item_name) {
                        return Err(format!(
                            "Choose a new name for this loop item; '{item_name}' is already in use."
                        ));
                    }
                    let element_kind = list_kind(list_name, names)?;
                    let item_kind = source_kind_for_element(element_kind);
                    let mut loop_names = names.clone();
                    define(&mut loop_names, item_name, item_kind)?;
                    self.iterating_lists.push(list_name);
                    let body_result = self.block(&mut loop_names, depth + 1);
                    self.iterating_lists.pop();
                    let body = body_result?;
                    self.close(line, "for")?;
                    Action::ForEach(item_name, list_name, body)
                }
                ["for", "each", ..] => {
                    return Err(
                        "Write 'for each fruit in fruits', then close it with 'end for'.".into(),
                    );
                }
                ["for", ..] => {
                    return Err(
                        "Write 'for each fruit in fruits', then close it with 'end for'.".into(),
                    );
                }
                ["set", _, "as"] => {
                    return Err("Choose 'text', 'number' or 'boolean' after 'as'.".into());
                }
                ["set", _, "as", type_name]
                    if !matches!(*type_name, "text" | "number" | "boolean") =>
                {
                    return Err("Choose 'text', 'number' or 'boolean' after 'as'.".into());
                }
                ["set", name, "as", type_name] => {
                    return Err(format!(
                        "Add 'to' and a value, like 'set {name} as {type_name} to 18'."
                    ));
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
                ["end"] => {
                    return Err("Write 'end if', 'end repeat' or 'end for'.".into());
                }
                ["otherwise", ..] => {
                    return Err(
                        "Check the matching 'if', 'repeat' or 'for each' above this line. Use 'otherwise' inside an 'if', like 'if age is 18'."
                            .into(),
                    );
                }
                ["end", ..] => {
                    return Err(
                        "Check the matching 'if', 'repeat' or 'for each' above this line.".into(),
                    );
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
        Ok(Program {
            steps,
            tasks: Vec::new(),
        })
    }
}

const MAX_TASKS: usize = 64;
const MAX_TASK_PARAMETERS: usize = 32;

struct RawTask<'a> {
    line: usize,
    header: Vec<&'a str>,
    body: Vec<(usize, Vec<&'a str>)>,
}

type SourceLine<'a> = (usize, Vec<&'a str>);
type SourceError = (usize, String);

struct TaskSections<'a> {
    main: Vec<SourceLine<'a>>,
    tasks: Vec<RawTask<'a>>,
}

fn split_tasks<'a>(lines: Vec<SourceLine<'a>>) -> Result<TaskSections<'a>, SourceError> {
    let mut main = Vec::new();
    let mut tasks = Vec::new();
    let mut index = 0;
    let mut defining_tasks = false;
    while index < lines.len() {
        if lines[index].1.first() != Some(&"task") {
            if defining_tasks {
                return Err((
                    lines[index].0,
                    "Put the main steps before task definitions.".into(),
                ));
            }
            main.push(lines[index].clone());
            index += 1;
            continue;
        }
        defining_tasks = true;
        if tasks.len() == MAX_TASKS {
            return Err((
                lines[index].0,
                format!("A program can define at most {MAX_TASKS} tasks."),
            ));
        }
        let (line, header) = lines[index].clone();
        index += 1;
        let body_start = index;
        while index < lines.len() && lines[index].1.as_slice() != ["end", "task"] {
            if lines[index].1.first() == Some(&"task") {
                return Err((lines[index].0, "Tasks cannot be nested.".into()));
            }
            index += 1;
        }
        if index == lines.len() {
            return Err((line, "Close this task with 'end task'.".into()));
        }
        tasks.push(RawTask {
            line,
            header,
            body: lines[body_start..index].to_vec(),
        });
        index += 1;
    }
    Ok(TaskSections { main, tasks })
}

fn task_header<'a>(
    raw: &RawTask<'a>,
    task_names: &HashSet<&'a str>,
) -> Result<(&'a str, Vec<TaskParameter<'a>>), (usize, String)> {
    let invalid = |message: &str| (raw.line, message.to_string());
    let [_, task_name, header_parts @ ..] = raw.header.as_slice() else {
        return Err(invalid(
            "Write a task like 'task double' or 'task double using value as number'.",
        ));
    };
    if !is_valid_name(task_name) || task_name.len() > 64 {
        return Err(invalid(
            "Choose a lowercase task name like 'double' or 'split_bill'.",
        ));
    }
    if header_parts.is_empty() {
        return Ok((task_name, Vec::new()));
    }
    let Some(parameters) = header_parts.strip_prefix(&["using"]) else {
        return Err(invalid(
            "Add 'using' before the task inputs, like 'task double using value as number'.",
        ));
    };
    if parameters.is_empty() {
        return Err(invalid(
            "Add an input after 'using', like 'task double using value as number'.",
        ));
    }
    let mut result = Vec::new();
    let mut seen = HashSet::new();
    for parameter in parameters.split(|word| *word == ",") {
        if parameter.len() != 3 || parameter[1] != "as" {
            return Err(invalid(
                "Write each input as 'name as text', 'name as number' or 'name as boolean'.",
            ));
        }
        let name = parameter[0];
        if !is_valid_name(name) || name.len() > 64 || task_names.contains(name) {
            return Err(invalid(
                "Choose a new lowercase input name that is not a task name.",
            ));
        }
        if !seen.insert(name) {
            return Err(invalid("Each task input needs a different name."));
        }
        let kind = match parameter[2] {
            "text" => Kind::Text,
            "number" => Kind::Number,
            "boolean" => Kind::Boolean,
            _ => {
                return Err(invalid(
                    "Choose 'text', 'number' or 'boolean' for each task input.",
                ));
            }
        };
        if result.len() == MAX_TASK_PARAMETERS {
            return Err((
                raw.line,
                format!("A task can have at most {MAX_TASK_PARAMETERS} inputs."),
            ));
        }
        result.push(TaskParameter { name, kind });
    }
    if result.is_empty() {
        return Err(invalid("Add at least one task input."));
    }
    Ok((task_name, result))
}

fn task_definition<'a>(
    raw: RawTask<'a>,
    name: &'a str,
    parameters: Vec<TaskParameter<'a>>,
    task_names: &HashSet<&'a str>,
) -> Result<TaskDefinition<'a>, (usize, String)> {
    let Some((return_line, return_tokens)) = raw.body.last() else {
        return Err((
            raw.line,
            "End a task with 'give back value' to return its result.".into(),
        ));
    };
    if return_tokens.len() < 3 || return_tokens[..2] != ["give", "back"] {
        return Err((
            *return_line,
            "End a task with 'give back value' to return its result.".into(),
        ));
    }
    let mut names = Names::new();
    names.task_names.clone_from(task_names);
    for parameter in &parameters {
        names.insert(parameter.name, parameter.kind);
    }
    let body_lines = raw.body[..raw.body.len() - 1].to_vec();
    let mut parser = Parser {
        lines: body_lines.into_iter().peekable(),
        line: raw.line,
        iterating_lists: Vec::new(),
    };
    let body = parser
        .block(&mut names, 0)
        .map_err(|why| (parser.line, why))?;
    parser.line = *return_line;
    let (return_value, return_kind) =
        expression(&return_tokens[2..], &names).map_err(|why| (parser.line, why))?;
    if !matches!(return_kind, Kind::Text | Kind::Number | Kind::Boolean) {
        return Err((
            parser.line,
            "Tasks can return text, numbers or yes/no values for now.".into(),
        ));
    }
    Ok(TaskDefinition {
        name,
        parameters,
        return_kind,
        body,
        return_value,
        return_line: *return_line,
    })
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
    let TaskSections {
        main: main_lines,
        tasks: raw_tasks,
    } = split_tasks(lines).map_err(|(line, why)| error(line, why))?;
    let mut task_names = HashSet::new();
    for task in &raw_tasks {
        let Some(task_name) = task.header.get(1).copied() else {
            return Err(error(
                task.line,
                "Write a task like 'task double using value as number'.".into(),
            ));
        };
        if !task_names.insert(task_name) {
            return Err(error(
                task.line,
                format!("Task '{task_name}' is defined more than once."),
            ));
        }
    }
    let mut tasks = Vec::new();
    let mut signatures = HashMap::new();
    for raw in raw_tasks {
        let (name, parameters) =
            task_header(&raw, &task_names).map_err(|(line, why)| error(line, why))?;
        let task = task_definition(raw, name, parameters, &task_names)
            .map_err(|(line, why)| error(line, why))?;
        signatures.insert(
            name,
            TaskSignature {
                parameters: task.parameters.clone(),
                return_kind: task.return_kind,
            },
        );
        tasks.push(task);
    }
    let mut names = Names::new();
    names.task_names = task_names;
    names.tasks = signatures;
    let mut parser = Parser {
        lines: main_lines.into_iter().peekable(),
        line: 1,
        iterating_lists: Vec::new(),
    };
    let mut program = parser
        .block(&mut names, 0)
        .map_err(|why| error(parser.line, why))?;
    program.tasks = tasks;
    Ok(program)
}
