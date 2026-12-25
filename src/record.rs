//! Experimental bounded, typed record foundation for a future ViLok release.
//!
//! **Not active language syntax.** The parser, checker, runner, terminal
//! commands and WebAssembly exports do not use this module. It provides only
//! an internal Rust API for a future record decision.
//!
//! A record is a named collection of bounded fields. Fields stay in name
//! order, duplicate names are refused, unknown names are refused for fixed
//! schemas, and values use no implicit conversion. Numeric values use
//! [`crate::decimal::Decimal`] for exact base-ten storage.
//!
//! No `unsafe`, binary floating point, new dependency, file, shell, network,
//! secret or FFI capability is used.

use crate::decimal::Decimal;
use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

/// Provisional most fields allowed in one record.
pub const DEFAULT_MAX_RECORD_FIELDS: usize = 256;
/// Provisional most UTF-8 bytes used by field names and text values in one record.
pub const DEFAULT_MAX_RECORD_TEXT_BYTES: usize = 256 * 1024;
/// Provisional most field names allowed in all live records in one run.
pub const DEFAULT_MAX_RUN_FIELDS: usize = 10_000;
/// Provisional most UTF-8 bytes used by all live records in one run.
pub const DEFAULT_MAX_RUN_TEXT_BYTES: usize = 1024 * 1024;
/// Provisional most field visits made by record loops in one run.
pub const DEFAULT_MAX_RUN_ITERATIONS: usize = 1_000_000;
/// Provisional most UTF-8 bytes allowed in one field name.
pub const DEFAULT_MAX_FIELD_NAME_BYTES: usize = 128;

/// The value kinds supported by the experimental record API.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FieldKind {
    /// Text.
    Text,
    /// A whole number.
    Number,
    /// An exact decimal.
    Decimal,
    /// A yes/no choice.
    Boolean,
}

impl FieldKind {
    /// Returns the kind in plain English.
    #[must_use]
    pub const fn for_humans(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Number => "numbers",
            Self::Decimal => "decimals",
            Self::Boolean => "yes or no",
        }
    }
}

/// One typed value stored in a record.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum RecordValue {
    /// Text, with control characters refused.
    Text(Rc<str>),
    /// A checked whole number.
    Number(i64),
    /// An exact base-ten number.
    Decimal(Decimal),
    /// Yes or no.
    Boolean(bool),
}

impl RecordValue {
    /// Creates a text value.
    pub fn text(value: &str) -> Result<Self, RecordError> {
        if value.chars().any(char::is_control) {
            return Err(RecordError::InvalidText);
        }
        Ok(Self::Text(value.into()))
    }

    /// Creates a text value from an already shared string.
    #[must_use]
    pub fn text_rc(value: Rc<str>) -> Self {
        Self::Text(value)
    }

    /// Creates a whole-number value.
    #[must_use]
    pub const fn number(value: i64) -> Self {
        Self::Number(value)
    }

    /// Creates an exact decimal value.
    #[must_use]
    pub const fn decimal(value: Decimal) -> Self {
        Self::Decimal(value)
    }

    /// Creates a yes/no value.
    #[must_use]
    pub const fn boolean(value: bool) -> Self {
        Self::Boolean(value)
    }

    /// Returns the stored text, or `None` for another kind.
    #[must_use]
    pub fn as_text(&self) -> Option<&str> {
        match self {
            Self::Text(text) => Some(text),
            Self::Number(_) | Self::Decimal(_) | Self::Boolean(_) => None,
        }
    }

    /// Returns the stored whole number, or `None` for another kind.
    #[must_use]
    pub const fn as_number(&self) -> Option<i64> {
        match self {
            Self::Number(number) => Some(*number),
            Self::Text(_) | Self::Decimal(_) | Self::Boolean(_) => None,
        }
    }

    /// Returns the stored exact decimal, or `None` for another kind.
    #[must_use]
    pub const fn as_decimal(&self) -> Option<Decimal> {
        match self {
            Self::Decimal(decimal) => Some(*decimal),
            Self::Text(_) | Self::Number(_) | Self::Boolean(_) => None,
        }
    }

    /// Returns the stored yes/no value, or `None` for another kind.
    #[must_use]
    pub const fn as_boolean(&self) -> Option<bool> {
        match self {
            Self::Boolean(value) => Some(*value),
            Self::Text(_) | Self::Number(_) | Self::Decimal(_) => None,
        }
    }

    /// The kind of this value.
    #[must_use]
    pub const fn kind(&self) -> FieldKind {
        match self {
            Self::Text(_) => FieldKind::Text,
            Self::Number(_) => FieldKind::Number,
            Self::Decimal(_) => FieldKind::Decimal,
            Self::Boolean(_) => FieldKind::Boolean,
        }
    }

    fn text_bytes(&self) -> usize {
        match self {
            Self::Text(text) => text.len(),
            Self::Number(_) | Self::Decimal(_) | Self::Boolean(_) => 0,
        }
    }

    fn is_storable(&self) -> bool {
        match self {
            Self::Text(text) => !text.chars().any(char::is_control),
            Self::Number(_) | Self::Decimal(_) | Self::Boolean(_) => true,
        }
    }
}

impl fmt::Display for RecordValue {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Text(text) => write!(formatter, "\"{text}\""),
            Self::Number(number) => write!(formatter, "{number}"),
            Self::Decimal(decimal) => write!(formatter, "{decimal}"),
            Self::Boolean(value) => formatter.write_str(if *value { "yes" } else { "no" }),
        }
    }
}

/// Caps for one record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecordLimits {
    /// Most fields one record may hold.
    pub max_fields: usize,
    /// Most UTF-8 bytes in field names and text values.
    pub max_text_bytes: usize,
    /// Most UTF-8 bytes in one field name.
    pub max_field_name_bytes: usize,
}

impl RecordLimits {
    /// Creates explicit record limits.
    #[must_use]
    pub const fn new(
        max_fields: usize,
        max_text_bytes: usize,
        max_field_name_bytes: usize,
    ) -> Self {
        Self {
            max_fields,
            max_text_bytes,
            max_field_name_bytes,
        }
    }
}

impl Default for RecordLimits {
    fn default() -> Self {
        Self {
            max_fields: DEFAULT_MAX_RECORD_FIELDS,
            max_text_bytes: DEFAULT_MAX_RECORD_TEXT_BYTES,
            max_field_name_bytes: DEFAULT_MAX_FIELD_NAME_BYTES,
        }
    }
}

/// Caps shared by all records in one run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecordRunLimits {
    /// Most fields all live records may hold together.
    pub max_live_fields: usize,
    /// Most UTF-8 bytes all live records may use together.
    pub max_live_text_bytes: usize,
    /// Most field visits all record loops may make.
    pub max_iterations: usize,
}

impl RecordRunLimits {
    /// Creates explicit run limits.
    #[must_use]
    pub const fn new(
        max_live_fields: usize,
        max_live_text_bytes: usize,
        max_iterations: usize,
    ) -> Self {
        Self {
            max_live_fields,
            max_live_text_bytes,
            max_iterations,
        }
    }
}

impl Default for RecordRunLimits {
    fn default() -> Self {
        Self {
            max_live_fields: DEFAULT_MAX_RUN_FIELDS,
            max_live_text_bytes: DEFAULT_MAX_RUN_TEXT_BYTES,
            max_iterations: DEFAULT_MAX_RUN_ITERATIONS,
        }
    }
}

/// A record operation failure.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecordError {
    /// The record would hold too many fields.
    TooManyFields { limit: usize },
    /// Field names and text values would use too many bytes.
    RecordTextTooLong { limit: usize },
    /// All live records would hold too many fields.
    RunTooManyFields { limit: usize },
    /// All live records would use too many text bytes.
    RunTextTooLong { limit: usize },
    /// A field loop would exceed its run step cap.
    TooManySteps { limit: usize },
    /// A field name was empty.
    EmptyFieldName,
    /// A field name was too long.
    FieldNameTooLong { limit: usize },
    /// A field name or text value contained a control character.
    InvalidText,
    /// A fixed schema or flexible record already had this field.
    DuplicateField { name: Rc<str> },
    /// A fixed schema did not contain this field.
    UnknownField { name: Rc<str> },
    /// The value kind differed from a field kind.
    TypeMismatch {
        name: Rc<str>,
        expected: FieldKind,
        found: FieldKind,
    },
    /// A fixed record was built or completed without this field.
    MissingField { name: Rc<str> },
    /// Displaying the record would pass a supplied byte limit.
    DisplayTooLong { limit: usize },
    /// A checked allocation could not be completed.
    OutOfMemory,
}

impl fmt::Display for RecordError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooManyFields { limit } => write!(
                formatter,
                "This record can hold at most {limit} fields, and it is full."
            ),
            Self::RecordTextTooLong { limit } => write!(
                formatter,
                "This record would use more than {limit} field-name and text bytes."
            ),
            Self::RunTooManyFields { limit } => write!(
                formatter,
                "This run can hold at most {limit} record fields in total."
            ),
            Self::RunTextTooLong { limit } => write!(
                formatter,
                "This run's records would use more than {limit} text bytes."
            ),
            Self::TooManySteps { limit } => write!(
                formatter,
                "This run reached its limit of {limit} record steps."
            ),
            Self::EmptyFieldName => formatter.write_str("A field name cannot be empty."),
            Self::FieldNameTooLong { limit } => write!(
                formatter,
                "A field name can use at most {limit} UTF-8 bytes."
            ),
            Self::InvalidText => {
                formatter.write_str("Field names and text cannot contain control characters.")
            }
            Self::DuplicateField { name } => {
                write!(formatter, "The field \"{name}\" appears more than once.")
            }
            Self::UnknownField { name } => {
                write!(
                    formatter,
                    "The record does not have a field named \"{name}\"."
                )
            }
            Self::TypeMismatch {
                name,
                expected,
                found,
            } => write!(
                formatter,
                "Field \"{name}\" holds {}, not {}. Use a value of the same kind.",
                expected.for_humans(),
                found.for_humans()
            ),
            Self::MissingField { name } => {
                write!(formatter, "The field \"{name}\" is missing.")
            }
            Self::DisplayTooLong { limit } => {
                write!(
                    formatter,
                    "This record is too long to show within {limit} bytes."
                )
            }
            Self::OutOfMemory => formatter.write_str("There is not enough room for this record."),
        }
    }
}

impl std::error::Error for RecordError {}

/// One field description in a fixed schema.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldSpec {
    /// The exact field name.
    pub name: Rc<str>,
    /// The exact value kind.
    pub kind: FieldKind,
}

impl FieldSpec {
    /// Creates a field specification.
    #[must_use]
    pub fn new(name: &str, kind: FieldKind) -> Self {
        Self {
            name: name.into(),
            kind,
        }
    }
}

/// A fixed record field layout.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordSchema {
    fields: Vec<FieldSpec>,
}

impl RecordSchema {
    /// Validates and creates a fixed field layout.
    pub fn new(fields: &[FieldSpec]) -> Result<Self, RecordError> {
        Self::with_limits(fields, RecordLimits::default())
    }

    /// Validates and creates a fixed layout with explicit record limits.
    pub fn with_limits(fields: &[FieldSpec], limits: RecordLimits) -> Result<Self, RecordError> {
        if fields.len() > limits.max_fields {
            return Err(RecordError::TooManyFields {
                limit: limits.max_fields,
            });
        }
        let mut names = Vec::new();
        if names.try_reserve_exact(fields.len()).is_err() {
            return Err(RecordError::OutOfMemory);
        }
        let mut text_bytes = 0usize;
        for field in fields {
            validate_name(&field.name, &limits)?;
            if names
                .binary_search_by(|stored: &Rc<str>| stored.as_ref().cmp(field.name.as_ref()))
                .is_ok()
            {
                return Err(RecordError::DuplicateField {
                    name: field.name.clone(),
                });
            }
            let position = names
                .binary_search_by(|stored: &Rc<str>| stored.as_ref().cmp(field.name.as_ref()))
                .unwrap_or_else(|position| position);
            names.insert(position, field.name.clone());
            text_bytes = text_bytes
                .checked_add(field.name.len())
                .ok_or(RecordError::OutOfMemory)?;
            if text_bytes > limits.max_text_bytes {
                return Err(RecordError::RecordTextTooLong {
                    limit: limits.max_text_bytes,
                });
            }
        }
        let mut ordered = fields.to_vec();
        ordered.sort_by(|left, right| left.name.as_ref().cmp(right.name.as_ref()));
        Ok(Self { fields: ordered })
    }

    /// Returns a fixed schema's fields in deterministic name order.
    pub fn iter(&self) -> impl Iterator<Item = &FieldSpec> {
        self.fields.iter()
    }

    /// Finds a field by exact name.
    #[must_use]
    pub fn find(&self, name: &str) -> Option<&FieldSpec> {
        self.fields
            .binary_search_by(|field| field.name.as_ref().cmp(name))
            .ok()
            .map(|index| &self.fields[index])
    }

    /// How many fields the fixed schema declares.
    #[must_use]
    pub fn len(&self) -> usize {
        self.fields.len()
    }

    /// Whether the fixed schema declares no fields.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.fields.is_empty()
    }
}

fn validate_name(name: &str, limits: &RecordLimits) -> Result<(), RecordError> {
    if name.is_empty() {
        return Err(RecordError::EmptyFieldName);
    }
    if name.len() > limits.max_field_name_bytes {
        return Err(RecordError::FieldNameTooLong {
            limit: limits.max_field_name_bytes,
        });
    }
    if name.chars().any(char::is_control) {
        return Err(RecordError::InvalidText);
    }
    Ok(())
}

/// One field currently in a record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordField {
    name: Rc<str>,
    value: RecordValue,
}

impl RecordField {
    /// The exact field name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The typed field value.
    #[must_use]
    pub const fn value(&self) -> &RecordValue {
        &self.value
    }

    fn text_bytes_checked(&self) -> Result<usize, RecordError> {
        self.name
            .len()
            .checked_add(self.value.text_bytes())
            .ok_or(RecordError::OutOfMemory)
    }
}

#[derive(Debug, Default)]
struct RecordRunCounters {
    live_fields: usize,
    live_text_bytes: usize,
    iterations: usize,
}

/// Shared live-accounting handle for every record in one run.
#[derive(Clone, Debug)]
pub struct RecordRunBudget {
    limits: RecordRunLimits,
    counters: Rc<RefCell<RecordRunCounters>>,
}

impl RecordRunBudget {
    /// Creates a run budget with the provisional caps.
    #[must_use]
    pub fn new() -> Self {
        Self::with_limits(RecordRunLimits::default())
    }

    /// Creates a run budget with explicit caps.
    #[must_use]
    pub fn with_limits(limits: RecordRunLimits) -> Self {
        Self {
            limits,
            counters: Rc::new(RefCell::new(RecordRunCounters::default())),
        }
    }

    /// The run limits this budget enforces.
    #[must_use]
    pub const fn limits(&self) -> RecordRunLimits {
        self.limits
    }

    /// Fields currently held by live records sharing this budget.
    #[must_use]
    pub fn live_fields(&self) -> usize {
        self.counters.borrow().live_fields
    }

    /// Field-name and text bytes currently held by live records sharing this budget.
    #[must_use]
    pub fn live_text_bytes(&self) -> usize {
        self.counters.borrow().live_text_bytes
    }

    /// Field visits charged so far.
    #[must_use]
    pub fn steps(&self) -> usize {
        self.counters.borrow().iterations
    }

    fn claim_field(&self, text_bytes: usize) -> Result<(), RecordError> {
        let mut counters = self.counters.borrow_mut();
        if counters.live_fields >= self.limits.max_live_fields {
            return Err(RecordError::RunTooManyFields {
                limit: self.limits.max_live_fields,
            });
        }
        let next_text = counters
            .live_text_bytes
            .checked_add(text_bytes)
            .ok_or(RecordError::OutOfMemory)?;
        if next_text > self.limits.max_live_text_bytes {
            return Err(RecordError::RunTextTooLong {
                limit: self.limits.max_live_text_bytes,
            });
        }
        counters.live_fields += 1;
        counters.live_text_bytes = next_text;
        Ok(())
    }

    fn replace_text(
        &self,
        old_text_bytes: usize,
        new_text_bytes: usize,
    ) -> Result<(), RecordError> {
        let mut counters = self.counters.borrow_mut();
        if new_text_bytes >= old_text_bytes {
            let added = new_text_bytes - old_text_bytes;
            let next = counters
                .live_text_bytes
                .checked_add(added)
                .ok_or(RecordError::OutOfMemory)?;
            if next > self.limits.max_live_text_bytes {
                return Err(RecordError::RunTextTooLong {
                    limit: self.limits.max_live_text_bytes,
                });
            }
            counters.live_text_bytes = next;
        } else {
            counters.live_text_bytes = counters
                .live_text_bytes
                .saturating_sub(old_text_bytes - new_text_bytes);
        }
        Ok(())
    }

    fn give_back(&self, fields: usize, text_bytes: usize) {
        let mut counters = self.counters.borrow_mut();
        counters.live_fields = counters.live_fields.saturating_sub(fields);
        counters.live_text_bytes = counters.live_text_bytes.saturating_sub(text_bytes);
    }

    fn charge_step(&self) -> Result<(), RecordError> {
        let mut counters = self.counters.borrow_mut();
        if counters.iterations >= self.limits.max_iterations {
            return Err(RecordError::TooManySteps {
                limit: self.limits.max_iterations,
            });
        }
        counters.iterations += 1;
        Ok(())
    }
}

impl Default for RecordRunBudget {
    fn default() -> Self {
        Self::new()
    }
}

/// A checked, bounded typed record.
#[derive(Debug)]
pub struct Record {
    fields: Vec<RecordField>,
    text_bytes: usize,
    limits: RecordLimits,
    budget: RecordRunBudget,
    schema: Option<RecordSchema>,
}

impl Record {
    /// Creates an empty flexible record that accepts any typed field name.
    #[must_use]
    pub fn flexible(limits: RecordLimits, budget: &RecordRunBudget) -> Self {
        Self {
            fields: Vec::new(),
            text_bytes: 0,
            limits,
            budget: budget.clone(),
            schema: None,
        }
    }

    /// Creates an empty flexible record with provisional limits.
    #[must_use]
    pub fn empty() -> Self {
        Self::flexible(RecordLimits::default(), &RecordRunBudget::new())
    }

    /// Creates an empty fixed record for a validated schema.
    #[must_use]
    pub fn fixed(schema: RecordSchema, limits: RecordLimits, budget: &RecordRunBudget) -> Self {
        Self {
            fields: Vec::new(),
            text_bytes: 0,
            limits,
            budget: budget.clone(),
            schema: Some(schema),
        }
    }

    /// Builds a fixed record atomically from one complete field list.
    pub fn build_fixed(
        schema: RecordSchema,
        fields: &[RecordField],
        limits: RecordLimits,
        budget: &RecordRunBudget,
    ) -> Result<Self, RecordError> {
        let mut record = Self::fixed(schema.clone(), limits, budget);
        let mut seen = Vec::new();
        if seen.try_reserve_exact(fields.len()).is_err() {
            return Err(RecordError::OutOfMemory);
        }
        for field in fields {
            if seen
                .binary_search_by(|name: &Rc<str>| name.as_ref().cmp(field.name()))
                .is_ok()
            {
                return Err(RecordError::DuplicateField {
                    name: field.name.clone(),
                });
            }
            let position = seen
                .binary_search_by(|name: &Rc<str>| name.as_ref().cmp(field.name()))
                .unwrap_or_else(|position| position);
            seen.insert(position, field.name.clone());
            record.set_field(field.name(), field.value.clone())?;
        }
        record.require_complete()?;
        Ok(record)
    }

    /// Builds a flexible record atomically from a field list.
    pub fn build_flexible(
        fields: &[RecordField],
        limits: RecordLimits,
        budget: &RecordRunBudget,
    ) -> Result<Self, RecordError> {
        let mut record = Self::flexible(limits, budget);
        let mut seen = Vec::new();
        if seen.try_reserve_exact(fields.len()).is_err() {
            return Err(RecordError::OutOfMemory);
        }
        for field in fields {
            if seen
                .binary_search_by(|name: &Rc<str>| name.as_ref().cmp(field.name()))
                .is_ok()
            {
                return Err(RecordError::DuplicateField {
                    name: field.name.clone(),
                });
            }
            let position = seen
                .binary_search_by(|name: &Rc<str>| name.as_ref().cmp(field.name()))
                .unwrap_or_else(|position| position);
            seen.insert(position, field.name.clone());
            record.set_field(field.name(), field.value.clone())?;
        }
        Ok(record)
    }

    /// Creates a standalone field with its exact name and value.
    pub fn field(name: &str, value: RecordValue) -> Result<RecordField, RecordError> {
        validate_name(name, &RecordLimits::default())?;
        if !value.is_storable() {
            return Err(RecordError::InvalidText);
        }
        Ok(RecordField {
            name: name.into(),
            value,
        })
    }

    /// The record's fixed schema, if one exists.
    #[must_use]
    pub fn schema(&self) -> Option<&RecordSchema> {
        self.schema.as_ref()
    }

    /// The record's configured limits.
    #[must_use]
    pub const fn limits(&self) -> RecordLimits {
        self.limits
    }

    /// The shared run budget used by this record.
    #[must_use]
    pub fn budget(&self) -> &RecordRunBudget {
        &self.budget
    }

    /// How many fields the record holds.
    #[must_use]
    pub fn len(&self) -> usize {
        self.fields.len()
    }

    /// Whether the record holds no fields.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.fields.is_empty()
    }

    /// UTF-8 bytes used by field names and text values.
    #[must_use]
    pub fn text_bytes(&self) -> usize {
        self.text_bytes
    }

    /// Finds a field by exact name.
    pub fn get(&self, name: &str) -> Option<&RecordValue> {
        self.fields
            .binary_search_by(|field| field.name.as_ref().cmp(name))
            .ok()
            .map(|index| &self.fields[index].value)
    }

    /// Whether the record has a field with this exact name.
    #[must_use]
    pub fn contains(&self, name: &str) -> bool {
        self.get(name).is_some()
    }

    /// Sets or replaces one field atomically.
    ///
    /// The record is unchanged on every error: invalid names, invalid text,
    /// unknown or duplicate fixed fields, wrong kinds, record/run caps,
    /// allocation failure and every other refusal.
    pub fn set_field(&mut self, name: &str, value: RecordValue) -> Result<(), RecordError> {
        validate_name(name, &self.limits)?;
        if !value.is_storable() {
            return Err(RecordError::InvalidText);
        }
        if let Some(schema) = &self.schema {
            let spec = schema
                .find(name)
                .ok_or_else(|| RecordError::UnknownField { name: name.into() })?;
            if spec.kind != value.kind() {
                return Err(RecordError::TypeMismatch {
                    name: name.into(),
                    expected: spec.kind,
                    found: value.kind(),
                });
            }
        }

        let name_rc: Rc<str> = name.into();
        match self
            .fields
            .binary_search_by(|field| field.name.as_ref().cmp(name))
        {
            Ok(index) => {
                let old_text = self.fields[index].text_bytes_checked()?;
                let new_field = RecordField {
                    name: name_rc,
                    value,
                };
                let new_text = new_field.text_bytes_checked()?;
                let next_record_text = self
                    .text_bytes
                    .checked_sub(old_text)
                    .and_then(|remaining| remaining.checked_add(new_text))
                    .ok_or(RecordError::OutOfMemory)?;
                if next_record_text > self.limits.max_text_bytes {
                    return Err(RecordError::RecordTextTooLong {
                        limit: self.limits.max_text_bytes,
                    });
                }
                self.budget.replace_text(old_text, new_text)?;
                self.fields[index] = new_field;
                self.text_bytes = next_record_text;
                Ok(())
            }
            Err(position) => {
                if self.fields.len() >= self.limits.max_fields {
                    return Err(RecordError::TooManyFields {
                        limit: self.limits.max_fields,
                    });
                }
                let field = RecordField {
                    name: name_rc,
                    value,
                };
                let field_text = field.text_bytes_checked()?;
                let next_record_text = self
                    .text_bytes
                    .checked_add(field_text)
                    .ok_or(RecordError::OutOfMemory)?;
                if next_record_text > self.limits.max_text_bytes {
                    return Err(RecordError::RecordTextTooLong {
                        limit: self.limits.max_text_bytes,
                    });
                }
                self.budget.claim_field(field_text)?;
                if self.fields.try_reserve(1).is_err() {
                    self.budget.give_back(1, field_text);
                    return Err(RecordError::OutOfMemory);
                }
                self.fields.insert(position, field);
                self.text_bytes = next_record_text;
                Ok(())
            }
        }
    }

    /// Removes all fields and gives back shared live accounting.
    pub fn clear(&mut self) {
        let fields = self.fields.len();
        let text_bytes = self.text_bytes;
        self.fields.clear();
        self.text_bytes = 0;
        self.budget.give_back(fields, text_bytes);
    }

    /// Whether every fixed-schema field is present.
    #[must_use]
    pub fn is_complete(&self) -> bool {
        match &self.schema {
            None => true,
            Some(schema) => schema
                .iter()
                .all(|field| self.contains(field.name.as_ref())),
        }
    }

    /// Refuses an incomplete fixed record.
    pub fn require_complete(&self) -> Result<(), RecordError> {
        if let Some(schema) = &self.schema {
            for field in schema.iter() {
                if !self.contains(field.name.as_ref()) {
                    return Err(RecordError::MissingField {
                        name: field.name.clone(),
                    });
                }
            }
        }
        Ok(())
    }

    /// Visits fields in exact name order, charging one step per field.
    pub fn for_each(
        &self,
        mut visit: impl FnMut(&RecordField) -> Result<(), RecordError>,
    ) -> Result<(), RecordError> {
        for field in &self.fields {
            self.budget.charge_step()?;
            visit(field)?;
        }
        Ok(())
    }

    /// Iterates fields in exact name order without copying or charging steps.
    pub fn iter(&self) -> impl Iterator<Item = &RecordField> {
        self.fields.iter()
    }

    /// Copies fields in name order into a bounded allocation.
    pub fn snapshot(&self) -> Result<Vec<RecordField>, RecordError> {
        let mut copy = Vec::new();
        if copy.try_reserve_exact(self.fields.len()).is_err() {
            return Err(RecordError::OutOfMemory);
        }
        for field in &self.fields {
            self.budget.charge_step()?;
            copy.push(field.clone());
        }
        Ok(copy)
    }

    /// Renders `name=value, name=value` in name order.
    pub fn display_within(&self, limit: usize) -> Result<String, RecordError> {
        let mut out = String::new();
        let mut written = 0usize;
        let mut first = true;
        for field in &self.fields {
            let separator = if first { "" } else { ", " };
            let rendered = field.value.to_string();
            let next = written
                .checked_add(separator.len())
                .and_then(|value| value.checked_add(field.name.len()))
                .and_then(|value| value.checked_add(1))
                .and_then(|value| value.checked_add(rendered.len()))
                .ok_or(RecordError::OutOfMemory)?;
            if next > limit {
                return Err(RecordError::DisplayTooLong { limit });
            }
            if !first {
                out.push_str(separator);
            }
            first = false;
            out.push_str(field.name.as_ref());
            out.push('=');
            out.push_str(&rendered);
            written = next;
        }
        Ok(out)
    }
}

impl Drop for Record {
    fn drop(&mut self) {
        self.budget.give_back(self.fields.len(), self.text_bytes);
    }
}

impl PartialEq for Record {
    fn eq(&self, other: &Self) -> bool {
        self.fields == other.fields
    }
}

impl Eq for Record {}

#[cfg(test)]
mod tests;
