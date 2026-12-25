mod parser;
pub use parser::check;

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
                writeln!(
                    self.output,
                    "Enter a whole number from 0 to {}. Try 5.",
                    i64::MAX
                )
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
