mod parser;
pub use parser::check;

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
    Number(i64),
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
    With,
}

enum Expression<'a> {
    Single(Term<'a>),
    Chain(Sign, Vec<Expression<'a>>),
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

    fn number(&self, values: &Values) -> i64 {
        let Value::Number(n) = self.get(values) else {
            unreachable!("check requires a number here")
        };
        n
    }
}

fn checked_math(sign: Sign, left: i64, right: i64) -> Result<i64, &'static str> {
    match sign {
        Sign::Add => left.checked_add(right).ok_or(if left < 0 && right < 0 {
            "The result is too small."
        } else {
            "The result is too large."
        }),
        Sign::Sub => left.checked_sub(right).ok_or(if left < 0 {
            "The result is too small."
        } else {
            "The result is too large."
        }),
        Sign::Mul => left.checked_mul(right).ok_or_else(|| {
            let negative = (left < 0) ^ (right < 0);
            if negative {
                "The result is too small."
            } else {
                "The result is too large."
            }
        }),
        Sign::With => unreachable!("with is handled as text"),
    }
}

impl Expression<'_> {
    fn evaluate(&self, values: &Values) -> Result<Value, &'static str> {
        match self {
            Self::Single(term) => Ok(term.get(values)),
            Self::Chain(Sign::With, parts) => {
                let mut joined = String::new();
                for (index, part) in parts.iter().enumerate() {
                    if index > 0 {
                        joined.push(' ');
                    }
                    joined.push_str(&part.evaluate(values)?.as_text());
                }
                Ok(Value::Text(joined.into()))
            }
            Self::Chain(sign, parts) => {
                let Value::Number(mut total) = parts[0].evaluate(values)? else {
                    unreachable!("check requires a number here")
                };
                for part in &parts[1..] {
                    let Value::Number(right) = part.evaluate(values)? else {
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

fn whole(text: &str) -> Option<i64> {
    let digits = text.strip_prefix('-').unwrap_or(text);
    if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) {
        text.parse().ok()
    } else {
        None
    }
}

struct Run<'a, 'io> {
    values: Values<'a>,
    input: &'io mut dyn BufRead,
    output: &'io mut dyn Write,
    started: usize,
    completed: usize,
}

const WRITE_ERROR: &str = "Could not show the result. Check that your terminal is open.";

impl<'a> Run<'a, '_> {
    fn ask(&mut self, name: &str, kind: Kind) -> Result<Value, &'static str> {
        loop {
            write!(self.output, "{name}: ")
                .and_then(|_| self.output.flush())
                .map_err(|_| WRITE_ERROR)?;
            let mut answer = String::new();
            if self
                .input
                .read_line(&mut answer)
                .map_err(|_| "Could not read the answer. Try typing it again.")?
                == 0
            {
                return Err("Input ended. Run again and answer the question.");
            }
            let text = answer.trim_end_matches(['\r', '\n']);
            if kind == Kind::Text && !text.chars().any(char::is_control) {
                return Ok(Value::Text(text.into()));
            }
            if kind == Kind::Number {
                if let Some(number) = whole(text.trim()) {
                    return Ok(Value::Number(number));
                }
                writeln!(self.output, "Enter a whole number, like 5 or -3.")
            } else {
                writeln!(self.output, "Enter plain text without control characters.")
            }
            .map_err(|_| WRITE_ERROR)?;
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
                    let value = expression.evaluate(&self.values).map_err(fail)?;
                    self.values.insert(name, value);
                }
                Action::Show(expression) => {
                    match expression.evaluate(&self.values).map_err(fail)? {
                        Value::Text(text) => writeln!(self.output, "{text}"),
                        Value::Number(n) => writeln!(self.output, "{n}"),
                    }
                    .map_err(|_| fail(WRITE_ERROR))?;
                }
                Action::Ask(name, kind) => {
                    let answer = self.ask(name, *kind).map_err(fail)?;
                    self.values.insert(name, answer);
                }
                Action::If(condition, yes, no) => {
                    let matched = condition.evaluate(&self.values);
                    self.block(if matched { yes } else { no })?;
                }
                Action::Repeat(times, body) => {
                    let total = times.number(&self.values);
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

impl<'a> Program<'a> {
    pub fn run(&self, input: &mut dyn BufRead, output: &mut dyn Write) -> Result<(), String> {
        let mut run = Run {
            values: Values::new(),
            input,
            output,
            started: 0,
            completed: 0,
        };
        run.block(self)
    }
}

#[cfg(test)]
mod tests;
