mod parser;

use crate::budget::{self, AnswerError, AnswerReader, Budgets, LimitedWriter};

use std::collections::HashMap;
use std::io::{BufRead, Write};
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Number,
    Text,
}

#[derive(Clone, Debug, PartialEq)]
enum Value {
    Number(i64),
    Text(Rc<str>),
}

enum Term<'a> {
    Literal(Value),
    Name(&'a str),
}

enum Expression<'a> {
    Single(Term<'a>),
    Sum(Term<'a>, Term<'a>),
}

enum Action<'a> {
    Set(&'a str, Expression<'a>),
    Show(Expression<'a>),
    Ask(&'a str, Kind),
    If(Term<'a>, Term<'a>, Program<'a>, Program<'a>),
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

impl Expression<'_> {
    fn evaluate(&self, values: &Values) -> Result<Value, &'static str> {
        match self {
            Self::Single(term) => Ok(term.get(values)),
            Self::Sum(left, right) => left
                .number(values)
                .checked_add(right.number(values))
                .map(Value::Number)
                .ok_or("The sum is too large. Use smaller numbers."),
        }
    }
}

fn whole(text: &str) -> Option<i64> {
    if text.bytes().all(|b| b.is_ascii_digit()) {
        text.parse().ok()
    } else {
        None
    }
}

struct Run<'a, 'io> {
    values: Values<'a>,
    reader: AnswerReader<'io>,
    output: LimitedWriter<'io>,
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
                if let Some(number) = whole(text.trim()) {
                    return Ok(Value::Number(number));
                }
                if writeln!(
                    self.output,
                    "Enter a whole number from 0 to {}. Try 5.",
                    i64::MAX
                )
                .is_err()
                {
                    return Err(self.write_error());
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
                    let value = expression.evaluate(&self.values).map_err(fail)?;
                    self.values.insert(name, value);
                }
                Action::Show(expression) => {
                    let value = expression.evaluate(&self.values).map_err(fail)?;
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
                Action::If(left, right, yes, no) => {
                    let equal = left.get(&self.values) == right.get(&self.values);
                    self.block(if equal { yes } else { no })?;
                }
                Action::Repeat(times, body) => {
                    let total = times.number(&self.values);
                    for i in 0..total {
                        if i > 0 {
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
            started: 0,
            completed: 0,
        };
        run.block(self)
    }
}

#[cfg(test)]
mod tests;
