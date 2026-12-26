mod parser;

use crate::budget::{self, AnswerError, AnswerReader, Budgets, LimitedWriter};
use crate::decimal::{Decimal, DecimalError};
use crate::list::{ElementKind, IterationError, List, ListElement, ListLimits, RunBudget};
use crate::record::{FieldSpec, Record, RecordLimits, RecordRunBudget, RecordSchema, RecordValue};

use std::cell::RefCell;
use std::collections::HashMap;
use std::io::{BufRead, Write};
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Number,
    Text,
    Boolean,
    List(ElementKind),
    Record,
}

#[derive(Clone, Debug)]
enum Value {
    Number(Decimal),
    Text(Rc<str>),
    Boolean(bool),
    List(Rc<RefCell<List<ListElement>>>),
    Record(Rc<RefCell<Record>>),
}

impl Value {
    fn kind(&self) -> Kind {
        match self {
            Self::Number(_) => Kind::Number,
            Self::Text(_) => Kind::Text,
            Self::Boolean(_) => Kind::Boolean,
            Self::List(list) => Kind::List(list.borrow().kind().expect("lists are not empty")),
            Self::Record(_) => Kind::Record,
        }
    }

    fn as_text(&self, limit: usize) -> Result<String, String> {
        match self {
            Self::Text(text) => Ok(text.to_string()),
            Self::Number(number) => Ok(number.to_string()),
            Self::Boolean(value) => Ok(if *value { "yes" } else { "no" }.to_string()),
            Self::List(list) => list
                .borrow()
                .display_within(limit)
                .map_err(|error| error.to_string()),
            Self::Record(record) => record
                .borrow()
                .display_within(limit)
                .map_err(|error| error.to_string()),
        }
    }
}

impl PartialEq for Value {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Number(left), Self::Number(right)) => left == right,
            (Self::Text(left), Self::Text(right)) => left == right,
            (Self::Boolean(left), Self::Boolean(right)) => left == right,
            _ => false,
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
    Boolean(Box<Condition<'a>>),
    List(Vec<Term<'a>>),
    ListLength(&'a str),
    ListItem(&'a str, Term<'a>),
    RecordField(&'a str, &'a str),
    Absolute(Box<Expression<'a>>),
    Remainder(Box<Expression<'a>>, Box<Expression<'a>>),
    Smaller(Box<Expression<'a>>, Box<Expression<'a>>),
    Larger(Box<Expression<'a>>, Box<Expression<'a>>),
    NumberFromText(Box<Expression<'a>>),
    TextFromNumber(Box<Expression<'a>>),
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
    left: Box<Expression<'a>>,
    op: ComparisonOp,
    right: Box<Expression<'a>>,
}

enum Condition<'a> {
    Check(Comparison<'a>),
    Value(Term<'a>),
    Not(Box<Condition<'a>>),
    All(Vec<Condition<'a>>),
    Any(Vec<Condition<'a>>),
}

enum Action<'a> {
    Set(&'a str, Expression<'a>),
    RecordCreate(&'a str, Vec<RecordEntry<'a>>),
    RecordSet(&'a str, &'a str, Expression<'a>),
    Show(Expression<'a>),
    Ask(&'a str, Kind),
    ListAdd(&'a str, Expression<'a>),
    ListRemove(&'a str, Term<'a>),
    ListReplace(&'a str, Term<'a>, Expression<'a>),
    TaskAssign(&'a str, &'a str, Vec<Expression<'a>>),
    If(Condition<'a>, Program<'a>, Program<'a>),
    Repeat(Expression<'a>, Program<'a>),
    ForEach(&'a str, &'a str, Program<'a>),
}

struct RecordEntry<'a> {
    name: &'a str,
    expression: Expression<'a>,
    kind: Kind,
}

struct Step<'a> {
    line: usize,
    action: Action<'a>,
}

#[derive(Clone)]
struct TaskParameter<'a> {
    name: &'a str,
    kind: Kind,
}

struct TaskDefinition<'a> {
    name: &'a str,
    parameters: Vec<TaskParameter<'a>>,
    return_kind: Kind,
    body: Program<'a>,
    return_value: Expression<'a>,
    return_line: usize,
}

pub struct Program<'a> {
    steps: Vec<Step<'a>>,
    tasks: Vec<TaskDefinition<'a>>,
}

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
        DecimalError::RemainderByZero => "You cannot find a remainder after dividing by zero.",
        DecimalError::ResultTooLarge | DecimalError::LiteralTooLarge => "The result is too large.",
        DecimalError::ResultTooSmall | DecimalError::LiteralTooSmall => "The result is too small.",
        _ => "The number is not in the supported range.",
    }
}

fn number_from_text_error(error: DecimalError) -> String {
    match error {
        DecimalError::Empty | DecimalError::InvalidFormat => {
            "This text is not a supported number. Write it like \"12\" or \"2.50\".".into()
        }
        DecimalError::ExponentNotSupported => {
            "Write the full number instead of exponent notation, like 2500.".into()
        }
        DecimalError::TooManyFractionDigits => {
            "This number has more than 18 decimal places.".into()
        }
        DecimalError::LiteralTooLarge => {
            "This number is too large. Numbers stay below 9223372036854775808.".into()
        }
        DecimalError::LiteralTooSmall => {
            "This number is too small. The smallest number is -9223372036854775808.".into()
        }
        _ => decimal_error(error).to_string(),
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
    fn evaluate(
        &self,
        values: &Values,
        value_limit: usize,
        list_budget: &RunBudget,
    ) -> Result<Value, String> {
        match self {
            Self::Single(term) => Ok(term.get(values)),
            Self::Boolean(condition) => Ok(Value::Boolean(condition.evaluate(
                values,
                value_limit,
                list_budget,
            )?)),
            Self::Round(expression, places) => {
                let Value::Number(number) =
                    expression.evaluate(values, value_limit, list_budget)?
                else {
                    unreachable!("check requires a number here")
                };
                number
                    .round_to(*places)
                    .map(Value::Number)
                    .map_err(|error| decimal_error(error).to_string())
            }
            Self::Chain(Sign::With, parts) => {
                let mut joined = String::new();
                for (index, part) in parts.iter().enumerate() {
                    if index > 0 {
                        joined.push(' ');
                    }
                    let text = part
                        .evaluate(values, value_limit, list_budget)?
                        .as_text(value_limit)?;
                    if joined.len().saturating_add(text.len()) > value_limit {
                        return Err("The joined text is too large. Use shorter text.".into());
                    }
                    joined.push_str(&text);
                }
                Ok(Value::Text(joined.into()))
            }
            Self::Chain(sign, parts) => {
                let Value::Number(mut total) =
                    parts[0].evaluate(values, value_limit, list_budget)?
                else {
                    unreachable!("check requires a number here")
                };
                for part in &parts[1..] {
                    let Value::Number(right) = part.evaluate(values, value_limit, list_budget)?
                    else {
                        unreachable!("check requires a number here")
                    };
                    total = checked_math(*sign, total, right).map_err(str::to_string)?;
                }
                Ok(Value::Number(total))
            }
            Self::List(items) => {
                let mut list = List::new(ListLimits::default(), list_budget);
                for item in items {
                    let element = list_element(item.get(values))?;
                    list.add(element).map_err(|error| error.to_string())?;
                }
                Ok(Value::List(Rc::new(RefCell::new(list))))
            }
            Self::ListLength(name) => {
                let Some(Value::List(list)) = values.get(name) else {
                    unreachable!("check requires a list here")
                };
                let length = i64::try_from(list.borrow().len())
                    .map_err(|_| "This list is too long to count.".to_string())?;
                Ok(Value::Number(Decimal::from(length)))
            }
            Self::ListItem(name, index) => {
                let Some(Value::List(list)) = values.get(name) else {
                    unreachable!("check requires a list here")
                };
                let list = list.borrow();
                let index = list_index(index.number(values))?;
                let index = checked_list_index(index, list.len())?;
                let item = list.get(index).map_err(|error| error.to_string())?.clone();
                Ok(value_from_list_element(item))
            }
            Self::RecordField(record_name, field_name) => {
                let Some(Value::Record(record)) = values.get(record_name) else {
                    unreachable!("check requires a record here")
                };
                record
                    .borrow()
                    .get(field_name)
                    .cloned()
                    .map(value_from_record_value)
                    .ok_or_else(|| {
                        format!("This record does not have a field named '{field_name}'.")
                    })
            }
            Self::Absolute(expression) => {
                let Value::Number(number) =
                    expression.evaluate(values, value_limit, list_budget)?
                else {
                    unreachable!("check requires a number here")
                };
                number
                    .checked_abs()
                    .map(Value::Number)
                    .map_err(|error| decimal_error(error).to_string())
            }
            Self::Remainder(left, right) => {
                let Value::Number(left) = left.evaluate(values, value_limit, list_budget)? else {
                    unreachable!("check requires a number here")
                };
                let Value::Number(right) = right.evaluate(values, value_limit, list_budget)? else {
                    unreachable!("check requires a number here")
                };
                left.checked_rem(right)
                    .map(Value::Number)
                    .map_err(|error| decimal_error(error).to_string())
            }
            Self::Smaller(left, right) | Self::Larger(left, right) => {
                let Value::Number(left) = left.evaluate(values, value_limit, list_budget)? else {
                    unreachable!("check requires a number here")
                };
                let Value::Number(right) = right.evaluate(values, value_limit, list_budget)? else {
                    unreachable!("check requires a number here")
                };
                let choose_left = match self {
                    Self::Smaller(_, _) => left <= right,
                    Self::Larger(_, _) => left >= right,
                    _ => unreachable!(),
                };
                Ok(Value::Number(if choose_left { left } else { right }))
            }
            Self::NumberFromText(expression) => {
                let Value::Text(text) = expression.evaluate(values, value_limit, list_budget)?
                else {
                    unreachable!("check requires text here")
                };
                if text.len() > MAX_NUMBER_TEXT_BYTES {
                    return Err(
                        "This text is too long to convert. Keep it to 64 bytes or fewer.".into(),
                    );
                }
                Decimal::parse(text.trim())
                    .map(Value::Number)
                    .map_err(number_from_text_error)
            }
            Self::TextFromNumber(expression) => {
                let Value::Number(number) =
                    expression.evaluate(values, value_limit, list_budget)?
                else {
                    unreachable!("check requires a number here")
                };
                Ok(Value::Text(number.to_string().into()))
            }
        }
    }
}

fn list_element(value: Value) -> Result<ListElement, String> {
    match value {
        Value::Text(text) => Ok(ListElement::text_rc(text)),
        Value::Number(number) => Ok(ListElement::decimal(number)),
        Value::Boolean(value) => Ok(ListElement::boolean(value)),
        Value::List(_) => Err("Lists cannot contain other lists.".into()),
        Value::Record(_) => Err("Lists cannot contain records yet.".into()),
    }
}

fn value_from_list_element(value: ListElement) -> Value {
    match value {
        ListElement::Text(text) => Value::Text(text),
        ListElement::Number(number) => Value::Number(Decimal::from(number)),
        ListElement::Decimal(number) => Value::Number(number),
        ListElement::Boolean(value) => Value::Boolean(value),
    }
}

fn record_value(value: Value) -> Result<RecordValue, String> {
    match value {
        Value::Text(text) => Ok(RecordValue::text_rc(text)),
        Value::Number(number) => Ok(RecordValue::decimal(number)),
        Value::Boolean(value) => Ok(RecordValue::boolean(value)),
        Value::List(_) | Value::Record(_) => Err(
            "Record fields can hold text, numbers or yes/no values, not another collection.".into(),
        ),
    }
}

fn value_from_record_value(value: RecordValue) -> Value {
    match value {
        RecordValue::Text(text) => Value::Text(text),
        RecordValue::Number(number) => Value::Number(Decimal::from(number)),
        RecordValue::Decimal(number) => Value::Number(number),
        RecordValue::Boolean(value) => Value::Boolean(value),
    }
}

fn list_index(index: Decimal) -> Result<i64, String> {
    let Some(index) = index.to_i64() else {
        return Err("Use a positive whole number for an item number, like 1.".into());
    };
    if index <= 0 {
        return Err("Item numbers start at 1. Use a positive whole number.".into());
    }
    Ok(index - 1)
}

fn checked_list_index(index: i64, len: usize) -> Result<usize, String> {
    let requested = index + 1;
    let len = i64::try_from(len).unwrap_or(i64::MAX);
    if requested > len {
        return Err(format!(
            "Item number {requested} does not exist in this list of {len} items. Item numbers start at 1."
        ));
    }
    usize::try_from(index)
        .map_err(|_| "Use a positive whole number for an item number, like 1.".into())
}

fn list_value_mut<'a>(
    values: &'a mut Values<'_>,
    name: &str,
) -> &'a mut Rc<RefCell<List<ListElement>>> {
    let Some(Value::List(list)) = values.get_mut(name) else {
        unreachable!("check requires a list here")
    };
    list
}

fn record_value_mut<'a>(values: &'a mut Values<'_>, name: &str) -> &'a mut Rc<RefCell<Record>> {
    let Some(Value::Record(record)) = values.get_mut(name) else {
        unreachable!("check requires a record here")
    };
    record
}

impl Comparison<'_> {
    fn evaluate(
        &self,
        values: &Values,
        value_limit: usize,
        list_budget: &RunBudget,
    ) -> Result<bool, String> {
        let left = self.left.evaluate(values, value_limit, list_budget)?;
        let right = self.right.evaluate(values, value_limit, list_budget)?;
        Ok(match self.op {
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
        })
    }
}

impl Condition<'_> {
    fn evaluate(
        &self,
        values: &Values,
        value_limit: usize,
        list_budget: &RunBudget,
    ) -> Result<bool, String> {
        match self {
            Self::Check(comparison) => comparison.evaluate(values, value_limit, list_budget),
            Self::Value(term) => Ok(matches!(term.get(values), Value::Boolean(true))),
            Self::Not(condition) => Ok(!condition.evaluate(values, value_limit, list_budget)?),
            Self::All(conditions) => {
                for condition in conditions {
                    if !condition.evaluate(values, value_limit, list_budget)? {
                        return Ok(false);
                    }
                }
                Ok(true)
            }
            Self::Any(conditions) => {
                for condition in conditions {
                    if condition.evaluate(values, value_limit, list_budget)? {
                        return Ok(true);
                    }
                }
                Ok(false)
            }
        }
    }
}

struct Run<'a, 'io> {
    values: Values<'a>,
    tasks: &'a [TaskDefinition<'a>],
    reader: AnswerReader<'io>,
    output: LimitedWriter<'io>,
    value_limit: usize,
    list_budget: RunBudget,
    record_budget: RecordRunBudget,
    started: usize,
    completed: usize,
    task_depth: usize,
    task_frame: bool,
}

const WRITE_ERROR: &str = "Could not show the result. Check that your terminal is open.";
const MAX_NUMBER_TEXT_BYTES: usize = 64;
const MAX_TASK_CALL_DEPTH: usize = 16;
const MAX_TASK_FRAME_VALUES: usize = 256;

impl<'a> Run<'a, '_> {
    fn set_value(&mut self, name: &'a str, value: Value) -> Result<(), String> {
        if !self.values.contains_key(name) {
            if self.task_frame && self.values.len() >= MAX_TASK_FRAME_VALUES {
                return Err(format!(
                    "A task call can hold at most {MAX_TASK_FRAME_VALUES} input and local values."
                ));
            }
            self.values
                .try_reserve(1)
                .map_err(|_| "Not enough memory to store this value.".to_string())?;
        }
        self.values.insert(name, value);
        Ok(())
    }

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
        for Step { line, action } in &program.steps {
            let completed = self.completed;
            let fail = |why: &str| format!("Line {line}: {why} Steps completed: {completed}.");
            self.count(*line)?;
            match action {
                Action::Set(name, expression) => {
                    let value = expression
                        .evaluate(&self.values, self.value_limit, &self.list_budget)
                        .map_err(|why| fail(&why))?;
                    self.set_value(name, value).map_err(|why| fail(&why))?;
                }
                Action::RecordCreate(name, entries) => {
                    let mut specs = Vec::new();
                    let mut fields = Vec::new();
                    specs
                        .try_reserve_exact(entries.len())
                        .map_err(|_| fail("Not enough memory to create this record."))?;
                    fields
                        .try_reserve_exact(entries.len())
                        .map_err(|_| fail("Not enough memory to create this record."))?;
                    for entry in entries {
                        let value = entry
                            .expression
                            .evaluate(&self.values, self.value_limit, &self.list_budget)
                            .map_err(|why| fail(&why))?;
                        let value = record_value(value).map_err(|why| fail(&why))?;
                        specs.push(FieldSpec::new(entry.name, value.kind()));
                        fields.push(
                            Record::field(entry.name, value)
                                .map_err(|error| fail(&error.to_string()))?,
                        );
                    }
                    let schema =
                        RecordSchema::new(&specs).map_err(|error| fail(&error.to_string()))?;
                    let record = Record::build_fixed(
                        schema,
                        &fields,
                        RecordLimits::default(),
                        &self.record_budget,
                    )
                    .map_err(|error| fail(&error.to_string()))?;
                    self.set_value(name, Value::Record(Rc::new(RefCell::new(record))))
                        .map_err(|why| fail(&why))?;
                }
                Action::RecordSet(name, field, expression) => {
                    let value = expression
                        .evaluate(&self.values, self.value_limit, &self.list_budget)
                        .map_err(|why| fail(&why))?;
                    let value = record_value(value).map_err(|why| fail(&why))?;
                    record_value_mut(&mut self.values, name)
                        .borrow_mut()
                        .set_field(field, value)
                        .map_err(|error| fail(&error.to_string()))?;
                }
                Action::Show(expression) => {
                    let value = expression
                        .evaluate(&self.values, self.value_limit, &self.list_budget)
                        .map_err(|why| fail(&why))?;
                    let text = value.as_text(self.value_limit).map_err(|why| fail(&why))?;
                    let wrote = writeln!(self.output, "{text}");
                    if wrote.is_err() {
                        let why = self.write_error();
                        return Err(fail(&why));
                    }
                }
                Action::Ask(name, kind) => {
                    let answer = self.ask(name, *kind).map_err(|why| fail(&why))?;
                    self.set_value(name, answer).map_err(|why| fail(&why))?;
                }
                Action::ListAdd(name, expression) => {
                    let value = expression
                        .evaluate(&self.values, self.value_limit, &self.list_budget)
                        .map_err(|why| fail(&why))?;
                    let element = list_element(value).map_err(|why| fail(&why))?;
                    list_value_mut(&mut self.values, name)
                        .borrow_mut()
                        .add(element)
                        .map_err(|error| fail(&error.to_string()))?;
                }
                Action::ListRemove(name, index) => {
                    let index = list_index(index.number(&self.values)).map_err(|why| fail(&why))?;
                    let mut list = list_value_mut(&mut self.values, name).borrow_mut();
                    let index = checked_list_index(index, list.len()).map_err(|why| fail(&why))?;
                    list.remove_at(index)
                        .map_err(|error| fail(&error.to_string()))?;
                }
                Action::ListReplace(name, index, expression) => {
                    let index = list_index(index.number(&self.values)).map_err(|why| fail(&why))?;
                    let list = list_value_mut(&mut self.values, name).borrow();
                    let index = checked_list_index(index, list.len()).map_err(|why| fail(&why))?;
                    drop(list);
                    let value = expression
                        .evaluate(&self.values, self.value_limit, &self.list_budget)
                        .map_err(|why| fail(&why))?;
                    let element = list_element(value).map_err(|why| fail(&why))?;
                    list_value_mut(&mut self.values, name)
                        .borrow_mut()
                        .replace_at(index, element)
                        .map_err(|error| fail(&error.to_string()))?;
                }
                Action::TaskAssign(name, task_name, arguments) => {
                    let task = self
                        .tasks
                        .iter()
                        .find(|task| task.name == *task_name)
                        .expect("checked task calls have a definition");
                    if self.task_depth >= MAX_TASK_CALL_DEPTH {
                        return Err(fail("This run reached its task call-depth limit."));
                    }
                    let mut argument_values = Vec::new();
                    argument_values
                        .try_reserve_exact(arguments.len())
                        .map_err(|_| fail("Not enough memory to prepare these task inputs."))?;
                    for argument in arguments {
                        argument_values.push(
                            argument
                                .evaluate(&self.values, self.value_limit, &self.list_budget)
                                .map_err(|why| fail(&why))?,
                        );
                    }
                    if argument_values.len() != task.parameters.len() {
                        return Err(fail("This task call has the wrong number of inputs."));
                    }
                    for (parameter, value) in task.parameters.iter().zip(&argument_values) {
                        if value.kind() != parameter.kind {
                            return Err(fail(&format!(
                                "Input '{}' for task '{}' has the wrong kind.",
                                parameter.name, task.name
                            )));
                        }
                    }
                    let mut frame = HashMap::new();
                    frame
                        .try_reserve(task.parameters.len())
                        .map_err(|_| fail("Not enough memory to start this task."))?;
                    for (parameter, value) in task.parameters.iter().zip(argument_values) {
                        frame.insert(parameter.name, value);
                    }

                    let caller_values = std::mem::replace(&mut self.values, frame);
                    let caller_task_frame = self.task_frame;
                    self.task_depth += 1;
                    self.task_frame = true;
                    let result = self.block(&task.body).and_then(|()| {
                        self.count(task.return_line)?;
                        let completed = self.completed;
                        let value = task
                            .return_value
                            .evaluate(&self.values, self.value_limit, &self.list_budget)
                            .map_err(|why| {
                                format!(
                                    "Line {}: {why} Steps completed: {completed}.",
                                    task.return_line
                                )
                            })?;
                        self.completed += 1;
                        Ok(value)
                    });
                    self.task_depth -= 1;
                    self.task_frame = caller_task_frame;
                    self.values = caller_values;
                    let value = result?;
                    if value.kind() != task.return_kind {
                        return Err(fail("The task returned a value of the wrong kind."));
                    }
                    self.set_value(name, value).map_err(|why| fail(&why))?;
                }
                Action::If(condition, yes, no) => {
                    let matched = condition
                        .evaluate(&self.values, self.value_limit, &self.list_budget)
                        .map_err(|why| fail(&why))?;
                    self.block(if matched { yes } else { no })?;
                }
                Action::Repeat(times, body) => {
                    let total = times
                        .evaluate(&self.values, self.value_limit, &self.list_budget)
                        .map_err(|why| fail(&why))?;
                    let Value::Number(total) = total else {
                        unreachable!("check requires a number here")
                    };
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
                Action::ForEach(name, list_name, body) => {
                    let Some(Value::List(list)) = self.values.get(list_name) else {
                        unreachable!("check requires a list here")
                    };
                    let list = Rc::clone(list);
                    let result = list.borrow().try_for_each(|item| {
                        self.set_value(name, value_from_list_element(item.clone()))?;
                        self.block(body)
                    });
                    self.values.remove(name);
                    match result {
                        Ok(()) => {}
                        Err(IterationError::Budget(error)) => {
                            return Err(fail(&error.to_string()));
                        }
                        Err(IterationError::Visit(error)) => return Err(error),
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
            tasks: &self.tasks,
            reader: AnswerReader::new(input, budgets),
            output: LimitedWriter::new(output, budgets.output_bytes),
            value_limit: budgets.value_bytes,
            list_budget: RunBudget::new(),
            record_budget: RecordRunBudget::new(),
            started: 0,
            completed: 0,
            task_depth: 0,
            task_frame: false,
        };
        run.block(self)
    }
}

#[cfg(test)]
mod tests;
