mod parser;

use crate::budget::{self, AnswerError, AnswerReader, Budgets, LimitedWriter};
use crate::decimal::{Decimal, DecimalError};

use std::collections::HashMap;
use std::io::{BufRead, Write};
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Number,
    Text,
}

#[derive(Clone, Debug, PartialEq)]
enum Value {
    Number(Decimal),
    Text(Rc<str>),
}

impl Value {
    fn as_text(&self) -> String {
        match self {
            Self::Text(text) => text.to_string(),
            Self::Number(number) => number.to_string(),
        }
    }
}

enum Term<'a> {
    Literal(Value),
    Name(&'a str),
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Sign {
    Add,
    Sub,
    Mul,
    Div,
    With,
}

enum Expression<'a> {
    Single(Term<'a>),
    Chain(Sign, Vec<Expression<'a>>),
    Round(Box<Expression<'a>>, u32),
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum ComparisonOp {
    Is,
    IsNot,
    MoreThan,
    LessThan,
    AtLeast,
    AtMost,
}

struct Comparison<'a> {
    left: Term<'a>,
    op: ComparisonOp,
    right: Term<'a>,
}

enum Condition<'a> {
    Single(Comparison<'a>),
    All(Vec<Comparison<'a>>),
    Any(Vec<Comparison<'a>>),
}

enum Action<'a> {
    Set(&'a str, Expression<'a>),
    Show(Expression<'a>),
    Ask(&'a str, Kind),
    If(Condition<'a>, Program<'a>, Program<'a>),
    Repeat(Term<'a>, Program<'a>),
}

struct Step<'a> {
    line: usize,
    action: Action<'a>,
}
pub struct Program<'a>(Vec<Step<'a>>);

type Values<'a> = HashMap<&'a str, Value>;

impl Term<'_> {
    fn get(&self, values: &Values) -> Value {
        match self {
            Self::Literal(value) => value.clone(),
            Self::Name(name) => values[name].clone(),
        }
    }

    fn number(&self, values: &Values) -> Decimal {
        let Value::Number(n) = self.get(values) else {
            unreachable!("check requires a number here")
        };
        n
    }
}

fn decimal_error(error: DecimalError) -> &'static str {
    match error {
        DecimalError::DivisionByZero => "You cannot divide by zero.",
        DecimalError::ResultTooLarge | DecimalError::LiteralTooLarge => "The result is too large.",
        DecimalError::ResultTooSmall | DecimalError::LiteralTooSmall => "The result is too small.",
        _ => "The number is not in the supported range.",
    }
}

fn checked_math(sign: Sign, left: Decimal, right: Decimal) -> Result<Decimal, &'static str> {
    match sign {
        Sign::Add => left.checked_add(right).map_err(decimal_error),
        Sign::Sub => left.checked_sub(right).map_err(decimal_error),
        Sign::Mul => left.checked_mul(right).map_err(decimal_error),
        Sign::Div => left.checked_div(right).map_err(decimal_error),
        Sign::With => unreachable!("with is handled as text"),
    }
}

impl Expression<'_> {
    fn evaluate(&self, values: &Values, value_limit: usize) -> Result<Value, &'static str> {
        match self {
            Self::Single(term) => Ok(term.get(values)),
            Self::Round(expression, places) => {
                let Value::Number(number) = expression.evaluate(values, value_limit)? else {
                    unreachable!("check requires a number here")
                };
                number
                    .round_to(*places)
                    .map(Value::Number)
                    .map_err(decimal_error)
            }
            Self::Chain(Sign::With, parts) => {
                let mut joined = String::new();
                for (index, part) in parts.iter().enumerate() {
                    if index > 0 {
                        joined.push(' ');
                    }
                    let text = part.evaluate(values, value_limit)?.as_text();
                    if joined.len().saturating_add(text.len()) > value_limit {
                        return Err("The joined text is too large. Use shorter text.");
                    }
                    joined.push_str(&text);
                }
                Ok(Value::Text(joined.into()))
            }
            Self::Chain(sign, parts) => {
                let Value::Number(mut total) = parts[0].evaluate(values, value_limit)? else {
                    unreachable!("check requires a number here")
                };
                for part in &parts[1..] {
                    let Value::Number(right) = part.evaluate(values, value_limit)? else {
                        unreachable!("check requires a number here")
                    };
                    total = checked_math(*sign, total, right)?;
                }
                Ok(Value::Number(total))
            }
        }
    }
}

impl Comparison<'_> {
    fn evaluate(&self, values: &Values) -> bool {
        let left = self.left.get(values);
        let right = self.right.get(values);
        match self.op {
            ComparisonOp::Is => left == right,
            ComparisonOp::IsNot => left != right,
            ComparisonOp::MoreThan => match (left, right) {
                (Value::Number(a), Value::Number(b)) => a > b,
                _ => unreachable!("check requires numbers here"),
            },
            ComparisonOp::LessThan => match (left, right) {
                (Value::Number(a), Value::Number(b)) => a < b,
                _ => unreachable!("check requires numbers here"),
            },
            ComparisonOp::AtLeast => match (left, right) {
                (Value::Number(a), Value::Number(b)) => a >= b,
                _ => unreachable!("check requires numbers here"),
            },
            ComparisonOp::AtMost => match (left, right) {
                (Value::Number(a), Value::Number(b)) => a <= b,
                _ => unreachable!("check requires numbers here"),
            },
        }
    }
}

impl Condition<'_> {
    fn evaluate(&self, values: &Values) -> bool {
        match self {
            Self::Single(comparison) => comparison.evaluate(values),
            Self::All(comparisons) => comparisons.iter().all(|item| item.evaluate(values)),
            Self::Any(comparisons) => comparisons.iter().any(|item| item.evaluate(values)),
        }
    }
}

struct Run<'a, 'io> {
    values: Values<'a>,
    reader: AnswerReader<'io>,
    output: LimitedWriter<'io>,
    value_limit: usize,
    started: usize,
    completed: usize,
}

const WRITE_ERROR: &str = "Could not show the result. Check that your terminal is open.";

impl<'a> Run<'a, '_> {
    fn write_error(&self) -> String {
        if self.output.reached() {
            format!(
                "This run showed more than {} of output. Try fewer repeats or shorter output.",
                budget::format_bytes(self.output.limit())
            )
        } else {
            WRITE_ERROR.to_string()
        }
    }

    fn answer_error(error: AnswerError) -> String {
        match error {
            AnswerError::EndOfInput => {
                "Input ended. Run again and answer the question.".to_string()
            }
            AnswerError::TooLong { limit } => format!(
                "This answer is longer than {}. Run again with a shorter answer.",
                budget::format_bytes(limit)
            ),
            AnswerError::TotalExceeded { limit } => format!(
                "Answers used more than {} in this run. Use fewer or shorter answers.",
                budget::format_bytes(limit)
            ),
            AnswerError::InvalidUtf8 => {
                "This answer is not valid UTF-8 text. Run again with a plain text answer."
                    .to_string()
            }
            AnswerError::Io => "Could not read the answer. Try typing it again.".to_string(),
            AnswerError::OutOfMemory => {
                "Not enough memory to read the answer. Run again with a shorter answer.".to_string()
            }
        }
    }

    fn ask(&mut self, name: &str, kind: Kind) -> Result<Value, String> {
        loop {
            if write!(self.output, "{name}: ")
                .and_then(|_| self.output.flush())
                .is_err()
            {
                return Err(self.write_error());
            }
            let text = self.reader.read_answer().map_err(Self::answer_error)?;
            if kind == Kind::Text && !text.chars().any(char::is_control) {
                return Ok(Value::Text(text.as_str().into()));
            }
            if kind == Kind::Number {
                match Decimal::parse(text.trim()) {
                    Ok(number) => return Ok(Value::Number(number)),
                    Err(error) => {
                        let message = match error {
                            DecimalError::Empty
                            | DecimalError::InvalidFormat
                            | DecimalError::ExponentNotSupported
                            | DecimalError::TooManyFractionDigits
                            | DecimalError::LiteralTooLarge
                            | DecimalError::LiteralTooSmall => {
                                "Enter a number, like 5, -3 or 2.50."
                            }
                            _ => decimal_error(error),
                        };
                        if writeln!(self.output, "{message}").is_err() {
                            return Err(self.write_error());
                        }
                    }
                }
            } else if writeln!(self.output, "Enter plain text without control characters.").is_err()
            {
                return Err(self.write_error());
            }
        }
    }

    fn count(&mut self, line: usize) -> Result<(), String> {
        if self.started >= 1_000_000 {
            return Err(format!(
                "Line {line}: This run reached one million steps. Try fewer repeats."
            ));
        }
        self.started += 1;
        Ok(())
    }

    fn block(&mut self, program: &Program<'a>) -> Result<(), String> {
        for Step { line, action } in &program.0 {
            let completed = self.completed;
            let fail = |why: &str| format!("Line {line}: {why} Steps completed: {completed}.");
            self.count(*line)?;
            match action {
                Action::Set(name, expression) => {
                    let value = expression
                        .evaluate(&self.values, self.value_limit)
                        .map_err(fail)?;
                    self.values.insert(name, value);
                }
                Action::Show(expression) => {
                    let value = expression
                        .evaluate(&self.values, self.value_limit)
                        .map_err(fail)?;
                    let wrote = match value {
                        Value::Text(text) => writeln!(self.output, "{text}"),
                        Value::Number(n) => writeln!(self.output, "{n}"),
                    };
                    if wrote.is_err() {
                        let why = self.write_error();
                        return Err(fail(&why));
                    }
                }
                Action::Ask(name, kind) => {
                    let answer = self.ask(name, *kind).map_err(|why| fail(&why))?;
                    self.values.insert(name, answer);
                }
                Action::If(condition, yes, no) => {
                    let matched = condition.evaluate(&self.values);
                    self.block(if matched { yes } else { no })?;
                }
                Action::Repeat(times, body) => {
                    let total = times.number(&self.values);
                    let Some(total) = total.to_i64() else {
                        return Err(fail("Use a whole number as the repeat count."));
                    };
                    if total < 0 {
                        return Err(fail(
                            "The repeat count cannot be negative. Use 0 or a positive number.",
                        ));
                    }
                    for round in 0..total {
                        if round > 0 {
                            self.count(*line)?;
                        }
                        self.block(body)?;
                    }
                }
            }
            self.completed += 1;
        }
        Ok(())
    }
}

/// Checks a program with the default host budgets.
pub fn check(source: &str) -> Result<Program<'_>, String> {
    check_with_budgets(source, &Budgets::default())
}

/// Checks a program with explicit host budgets.
///
/// The length check runs before parsing, so an oversized source never runs.
pub fn check_with_budgets<'a>(source: &'a str, budgets: &Budgets) -> Result<Program<'a>, String> {
    budget::validate_source_len(source.len(), budgets)?;
    parser::check(source)
}

impl<'a> Program<'a> {
    /// Runs a checked program with the default host budgets.
    pub fn run(&self, input: &mut dyn BufRead, output: &mut dyn Write) -> Result<(), String> {
        self.run_with_budgets(input, output, &Budgets::default())
    }

    /// Runs a checked program with explicit host budgets.
    ///
    /// Counters start fresh on every call. The script cannot change them.
    pub fn run_with_budgets<'io>(
        &self,
        input: &'io mut dyn BufRead,
        output: &'io mut dyn Write,
        budgets: &Budgets,
    ) -> Result<(), String> {
        let mut run = Run {
            values: Values::new(),
            reader: AnswerReader::new(input, budgets),
            output: LimitedWriter::new(output, budgets.output_bytes),
            value_limit: budgets.value_bytes,
            started: 0,
            completed: 0,
        };
        run.block(self)
    }
}

#[cfg(test)]
mod tests;
