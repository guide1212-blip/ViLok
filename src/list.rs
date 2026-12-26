//! Bounded list values used by the ViLok interpreter.
//!
//! Guarantees this module provides on its own:
//!
//! * Every length, byte and step counter is checked arithmetic. Nothing
//!   reaches a negative count or an unchecked allocation.
//! * One list, and one run, can never store more elements or more text bytes
//!   than their declared limits, no matter how many operations a program uses.
//! * A failing operation leaves the list exactly as it was.
//! * Items keep the order they were added in, so output is reproducible.
//! * Iteration charges the run's step budget, and Rust's borrow rules make it
//!   impossible to change the list being read by the same loop.
//! * No `unsafe`, no binary floating point, no new dependency, and no file,
//!   shell, network, secret or FFI capability.

use crate::budget::format_bytes;
use crate::decimal::Decimal;
use std::cell::RefCell;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

/// Provisional most items allowed in one list.
pub const DEFAULT_MAX_LIST_ELEMENTS: usize = 10_000;
/// Provisional most UTF-8 text bytes stored by one list.
pub const DEFAULT_MAX_LIST_TEXT_BYTES: usize = 256 * 1024;
/// Provisional most elements stored by all lists in one run.
pub const DEFAULT_MAX_RUN_ELEMENTS: usize = 50_000;
/// Provisional most text bytes stored by all lists in one run.
pub const DEFAULT_MAX_RUN_TEXT_BYTES: usize = 1024 * 1024;
/// Provisional most element visits by all loops in one run.
pub const DEFAULT_MAX_RUN_ITERATIONS: usize = 1_000_000;

/// Caps checked before any list grows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ListLimits {
    /// Most items one list may hold.
    pub max_elements: usize,
    /// Most UTF-8 text bytes one list may hold.
    pub max_text_bytes: usize,
}

impl ListLimits {
    /// Creates explicit caps. A zero cap is allowed and means the list can
    /// never hold an item, so callers who want the provisional numbers use
    /// [`ListLimits::default`].
    #[must_use]
    pub const fn new(max_elements: usize, max_text_bytes: usize) -> Self {
        Self {
            max_elements,
            max_text_bytes,
        }
    }
}

impl Default for ListLimits {
    fn default() -> Self {
        Self {
            max_elements: DEFAULT_MAX_LIST_ELEMENTS,
            max_text_bytes: DEFAULT_MAX_LIST_TEXT_BYTES,
        }
    }
}

/// Caps shared by every list and loop in one run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RunLimits {
    /// Most elements all live lists may hold together.
    pub max_live_elements: usize,
    /// Most text bytes all live lists may hold together.
    pub max_live_text_bytes: usize,
    /// Most element visits all loops may make in total.
    pub max_iterations: usize,
}

impl Default for RunLimits {
    fn default() -> Self {
        Self {
            max_live_elements: DEFAULT_MAX_RUN_ELEMENTS,
            max_live_text_bytes: DEFAULT_MAX_RUN_TEXT_BYTES,
            max_iterations: DEFAULT_MAX_RUN_ITERATIONS,
        }
    }
}

/// A list operation failure.
///
/// Each variant carries the limit it hit so the interpreter can report the
/// failed operation at its source line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListError {
    /// The list already holds the most items it may hold.
    TooManyItems {
        /// The list's element cap.
        limit: usize,
    },
    /// This item would push the list past its text-byte cap.
    ListTextTooLong {
        /// The list's text-byte cap.
        limit: usize,
    },
    /// All lists in this run together already hold the most allowed items.
    RunTooManyItems {
        /// The run's live element cap.
        limit: usize,
    },
    /// All lists in this run together already hold the most allowed text.
    RunTextTooLong {
        /// The run's live text-byte cap.
        limit: usize,
    },
    /// A loop would visit more elements than the run may visit.
    TooManySteps {
        /// The run's iteration cap.
        limit: usize,
    },
    /// The list would hold two different kinds of item.
    MixedKinds {
        /// The kind already stored in the list.
        expected: ElementKind,
        /// The kind the program tried to add.
        found: ElementKind,
    },
    /// `remove` asked for an item the list does not hold.
    ItemNotFound,
    /// An index was outside the list.
    IndexOutOfRange {
        /// The index the program asked for.
        index: usize,
        /// The list's current length.
        len: usize,
    },
    /// Text contained a control character.
    InvalidText,
    /// Displaying the list would pass the supplied byte limit.
    DisplayTooLong {
        /// The display limit in bytes.
        limit: usize,
    },
    /// The bounded memory the operation asked for could not be allocated.
    OutOfMemory,
}

/// A list-iteration failure from either the shared step budget or the visitor.
#[derive(Debug, PartialEq, Eq)]
pub enum IterationError<E> {
    /// The run has reached its list-iteration limit.
    Budget(ListError),
    /// The visitor stopped the iteration with its own error.
    Visit(E),
}

impl fmt::Display for ListError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooManyItems { limit } => write!(
                formatter,
                "This list can hold at most {limit} items, and it is full."
            ),
            Self::ListTextTooLong { limit } => write!(
                formatter,
                "The text in this list would be longer than {}. Use shorter text or fewer text items.",
                format_bytes(*limit)
            ),
            Self::RunTooManyItems { limit } => write!(
                formatter,
                "This run can hold at most {limit} list items in total, and it is full."
            ),
            Self::RunTextTooLong { limit } => write!(
                formatter,
                "The text in this run's lists would be longer than {}. Use shorter text or fewer items.",
                format_bytes(*limit)
            ),
            Self::TooManySteps { limit } => write!(
                formatter,
                "This run reached its limit of {limit} list steps. Try fewer items or fewer repeats."
            ),
            Self::MixedKinds { expected, found } => write!(
                formatter,
                "This list holds {} only, so it cannot also hold {}. Use a separate list for each kind.",
                expected.for_humans(),
                found.for_humans()
            ),
            Self::ItemNotFound => formatter.write_str(
                "That item is not in this list, so it cannot be removed. Check the spelling and the exact spacing.",
            ),
            Self::IndexOutOfRange { index, len } => write!(
                formatter,
                "Item number {} does not exist in this list of {len} items. Item numbers start at 1.",
                index.saturating_add(1)
            ),
            Self::InvalidText => formatter.write_str(
                "List text cannot contain control characters. Remove them and try again.",
            ),
            Self::DisplayTooLong { limit } => write!(
                formatter,
                "This list is too long to show within {}. Show fewer items.",
                format_bytes(*limit)
            ),
            Self::OutOfMemory => formatter.write_str(
                "There is not enough room for this list. Use fewer items or shorter text.",
            ),
        }
    }
}

impl std::error::Error for ListError {}

/// The kind of item a list holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ElementKind {
    /// Text.
    Text,
    /// A whole number.
    Number,
    /// An exact decimal from the experimental core.
    Decimal,
    /// A yes/no value.
    Boolean,
}

impl ElementKind {
    /// The kind in plain English, for messages.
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

/// Values that may be stored in a bounded list.
///
/// The one-kind-per-list rule is checked through [`ListItem::kind`], so a list
/// of one concrete type is always accepted and a mixed list of
/// [`ListElement`] is refused before anything changes.
pub trait ListItem: Clone + fmt::Debug + PartialEq + Eq + Hash + fmt::Display {
    /// UTF-8 bytes this item adds to a list's text budget.
    fn text_bytes(&self) -> usize;

    /// The language kind, or `None` when the type itself guarantees one kind.
    fn kind(&self) -> Option<ElementKind> {
        None
    }

    /// Whether the item may be stored at all.
    fn is_storable(&self) -> bool {
        true
    }
}

impl ListItem for Rc<str> {
    fn text_bytes(&self) -> usize {
        self.len()
    }

    fn kind(&self) -> Option<ElementKind> {
        Some(ElementKind::Text)
    }

    fn is_storable(&self) -> bool {
        !self.chars().any(char::is_control)
    }
}

impl ListItem for String {
    fn text_bytes(&self) -> usize {
        self.len()
    }

    fn kind(&self) -> Option<ElementKind> {
        Some(ElementKind::Text)
    }

    fn is_storable(&self) -> bool {
        !self.chars().any(char::is_control)
    }
}

impl ListItem for i64 {
    fn text_bytes(&self) -> usize {
        0
    }

    fn kind(&self) -> Option<ElementKind> {
        Some(ElementKind::Number)
    }
}

impl ListItem for Decimal {
    fn text_bytes(&self) -> usize {
        0
    }

    fn kind(&self) -> Option<ElementKind> {
        Some(ElementKind::Decimal)
    }
}

/// The scalar element type stored by source-language lists.
///
/// It covers text, numbers, yes/no values and the experimental exact decimal
/// kind. Lists cannot hold other lists.
#[derive(Clone, Debug, Eq)]
pub enum ListElement {
    /// Text, case- and space-sensitive like existing text values.
    Text(Rc<str>),
    /// A whole number.
    Number(i64),
    /// An exact decimal from the experimental core.
    Decimal(Decimal),
    /// A yes/no value.
    Boolean(bool),
}

impl ListElement {
    /// Creates a text item, refusing control characters.
    pub fn text(value: &str) -> Result<Self, ListError> {
        if value.chars().any(char::is_control) {
            return Err(ListError::InvalidText);
        }
        Ok(Self::Text(value.into()))
    }

    /// Creates a text item from text already stored once.
    #[must_use]
    pub const fn text_rc(value: Rc<str>) -> Self {
        Self::Text(value)
    }

    /// Creates a whole-number item.
    #[must_use]
    pub const fn number(value: i64) -> Self {
        Self::Number(value)
    }

    /// Creates an exact decimal item.
    #[must_use]
    pub const fn decimal(value: Decimal) -> Self {
        Self::Decimal(value)
    }

    /// Creates a yes/no item.
    #[must_use]
    pub const fn boolean(value: bool) -> Self {
        Self::Boolean(value)
    }

    /// The stored text when this is a text item.
    #[must_use]
    pub fn as_text(&self) -> Option<&str> {
        match self {
            Self::Text(text) => Some(text),
            Self::Number(_) | Self::Decimal(_) | Self::Boolean(_) => None,
        }
    }

    /// The stored whole number when this is one.
    #[must_use]
    pub fn as_number(&self) -> Option<i64> {
        match self {
            Self::Number(number) => Some(*number),
            Self::Text(_) | Self::Decimal(_) | Self::Boolean(_) => None,
        }
    }

    /// The stored decimal when this is one.
    #[must_use]
    pub fn as_decimal(&self) -> Option<Decimal> {
        match self {
            Self::Decimal(decimal) => Some(*decimal),
            Self::Text(_) | Self::Number(_) | Self::Boolean(_) => None,
        }
    }

    /// The stored yes/no value when this is one.
    #[must_use]
    pub const fn as_boolean(&self) -> Option<bool> {
        match self {
            Self::Boolean(value) => Some(*value),
            Self::Text(_) | Self::Number(_) | Self::Decimal(_) => None,
        }
    }
}

impl ListItem for ListElement {
    fn text_bytes(&self) -> usize {
        match self {
            Self::Text(text) => text.len(),
            Self::Number(_) | Self::Decimal(_) | Self::Boolean(_) => 0,
        }
    }

    fn kind(&self) -> Option<ElementKind> {
        Some(match self {
            Self::Text(_) => ElementKind::Text,
            Self::Number(_) => ElementKind::Number,
            Self::Decimal(_) => ElementKind::Decimal,
            Self::Boolean(_) => ElementKind::Boolean,
        })
    }

    fn is_storable(&self) -> bool {
        match self {
            Self::Text(text) => !text.chars().any(char::is_control),
            Self::Number(_) | Self::Decimal(_) | Self::Boolean(_) => true,
        }
    }
}

impl fmt::Display for ListElement {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Text(text) => formatter.write_str(text),
            Self::Number(number) => write!(formatter, "{number}"),
            Self::Decimal(decimal) => write!(formatter, "{decimal}"),
            Self::Boolean(value) => formatter.write_str(if *value { "yes" } else { "no" }),
        }
    }
}

impl PartialEq for ListElement {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Text(left), Self::Text(right)) => left == right,
            (Self::Number(left), Self::Number(right)) => left == right,
            (Self::Decimal(left), Self::Decimal(right)) => left == right,
            (Self::Boolean(left), Self::Boolean(right)) => left == right,
            _ => false,
        }
    }
}

impl Hash for ListElement {
    fn hash<H: Hasher>(&self, hasher: &mut H) {
        match self {
            Self::Text(text) => {
                hasher.write_u8(0);
                text.hash(hasher);
            }
            Self::Number(number) => {
                hasher.write_u8(1);
                number.hash(hasher);
            }
            Self::Decimal(decimal) => {
                hasher.write_u8(2);
                decimal.hash(hasher);
            }
            Self::Boolean(value) => {
                hasher.write_u8(3);
                value.hash(hasher);
            }
        }
    }
}

/// Where the run's shared counters live.
#[derive(Debug, Default)]
struct RunCounters {
    live_elements: usize,
    live_text_bytes: usize,
    iterations: usize,
}

/// Counters every list and loop in one run shares.
///
/// Cloning a `RunBudget` gives another handle to the *same* counters, so a
/// program cannot escape its allowance by making more lists. Elements and
/// bytes are live counts: they go down when an item is removed or a list is
/// dropped, so a long run is not charged for memory it gave back. Steps are
/// cumulative and never go down.
#[derive(Clone, Debug)]
pub struct RunBudget {
    limits: RunLimits,
    counters: Rc<RefCell<RunCounters>>,
}

impl RunBudget {
    /// Creates a run budget with the provisional caps.
    #[must_use]
    pub fn new() -> Self {
        Self::with_limits(RunLimits::default())
    }

    /// Creates a run budget with explicit caps.
    #[must_use]
    pub fn with_limits(limits: RunLimits) -> Self {
        Self {
            limits,
            counters: Rc::new(RefCell::new(RunCounters::default())),
        }
    }

    /// The caps this budget enforces.
    #[must_use]
    pub const fn limits(&self) -> RunLimits {
        self.limits
    }

    /// Elements currently held by all lists that share this budget.
    #[must_use]
    pub fn live_elements(&self) -> usize {
        self.counters.borrow().live_elements
    }

    /// Text bytes currently held by all lists that share this budget.
    #[must_use]
    pub fn live_text_bytes(&self) -> usize {
        self.counters.borrow().live_text_bytes
    }

    /// Element visits charged so far.
    #[must_use]
    pub fn steps(&self) -> usize {
        self.counters.borrow().iterations
    }

    /// Claims room for one more item, or explains the cap it hit.
    ///
    /// Nothing changes when this returns an error.
    fn claim_element(&self, item_text_bytes: usize) -> Result<(), ListError> {
        let mut counters = self.counters.borrow_mut();
        if counters.live_elements >= self.limits.max_live_elements {
            return Err(ListError::RunTooManyItems {
                limit: self.limits.max_live_elements,
            });
        }
        let next_bytes = counters
            .live_text_bytes
            .checked_add(item_text_bytes)
            .ok_or(ListError::OutOfMemory)?;
        if next_bytes > self.limits.max_live_text_bytes {
            return Err(ListError::RunTextTooLong {
                limit: self.limits.max_live_text_bytes,
            });
        }
        counters.live_elements += 1;
        counters.live_text_bytes = next_bytes;
        Ok(())
    }

    /// Gives back room for items a list no longer holds.
    fn give_back(&self, elements: usize, text_bytes: usize) {
        let mut counters = self.counters.borrow_mut();
        counters.live_elements = counters.live_elements.saturating_sub(elements);
        counters.live_text_bytes = counters.live_text_bytes.saturating_sub(text_bytes);
    }

    /// Adjusts the shared text allowance for one replacement without changing
    /// the live element count.
    fn replace_text_bytes(&self, old: usize, new: usize) -> Result<(), ListError> {
        let mut counters = self.counters.borrow_mut();
        let next = if new >= old {
            counters
                .live_text_bytes
                .checked_add(new - old)
                .ok_or(ListError::OutOfMemory)?
        } else {
            counters
                .live_text_bytes
                .checked_sub(old - new)
                .ok_or(ListError::OutOfMemory)?
        };
        if next > self.limits.max_live_text_bytes {
            return Err(ListError::RunTextTooLong {
                limit: self.limits.max_live_text_bytes,
            });
        }
        counters.live_text_bytes = next;
        Ok(())
    }

    /// Charges one element visit.
    fn charge_step(&self) -> Result<(), ListError> {
        let mut counters = self.counters.borrow_mut();
        if counters.iterations >= self.limits.max_iterations {
            return Err(ListError::TooManySteps {
                limit: self.limits.max_iterations,
            });
        }
        counters.iterations += 1;
        Ok(())
    }
}

impl Default for RunBudget {
    fn default() -> Self {
        Self::new()
    }
}

/// A checked, bounded list that keeps the order items were added in.
///
/// Every change goes through a method, so the stored length, the stored text
/// bytes and the run's counters cannot drift apart. A failed call leaves the
/// list unchanged.
#[derive(Debug)]
pub struct List<T: ListItem> {
    elements: Vec<T>,
    text_bytes: usize,
    kind: Option<ElementKind>,
    limits: ListLimits,
    budget: RunBudget,
}

impl<T: ListItem> List<T> {
    /// Creates an empty list that shares the given run budget.
    ///
    /// No element memory is allocated until the first item is added.
    #[must_use]
    pub fn new(limits: ListLimits, budget: &RunBudget) -> Self {
        Self {
            elements: Vec::new(),
            text_bytes: 0,
            kind: None,
            limits,
            budget: budget.clone(),
        }
    }

    /// Creates an empty list with the provisional caps and budget.
    #[must_use]
    pub fn empty() -> Self {
        Self::new(ListLimits::default(), &RunBudget::new())
    }

    /// The caps this list enforces.
    #[must_use]
    pub const fn limits(&self) -> ListLimits {
        self.limits
    }

    /// The run budget this list shares.
    #[must_use]
    pub fn budget(&self) -> &RunBudget {
        &self.budget
    }

    /// The kind of item this list holds, once it holds one.
    #[must_use]
    pub const fn kind(&self) -> Option<ElementKind> {
        self.kind
    }

    /// How many items the list holds.
    #[must_use]
    pub fn len(&self) -> usize {
        self.elements.len()
    }

    /// Whether the list holds nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.elements.is_empty()
    }

    /// Text bytes stored by this list.
    #[must_use]
    pub fn text_bytes(&self) -> usize {
        self.text_bytes
    }

    /// Whether the list holds an equal item.
    #[must_use]
    pub fn contains(&self, item: &T) -> bool {
        self.index_of(item).is_some()
    }

    /// The position of the first equal item, counting from zero.
    #[must_use]
    pub fn index_of(&self, item: &T) -> Option<usize> {
        self.elements.iter().position(|stored| stored == item)
    }

    /// The item at a position, or an error naming the length.
    pub fn get(&self, index: usize) -> Result<&T, ListError> {
        self.elements.get(index).ok_or(ListError::IndexOutOfRange {
            index,
            len: self.elements.len(),
        })
    }

    /// Adds one item at the end, after every check passes.
    ///
    /// The list is unchanged when anything is refused: an invalid item, a
    /// second kind of item, a full list, or a run out of allowance.
    pub fn add(&mut self, item: T) -> Result<(), ListError> {
        self.insert(self.elements.len(), item)
    }

    /// Inserts one item at a zero-based position, after every check passes.
    ///
    /// Inserting at `len()` appends. A failed call leaves the list unchanged.
    pub fn insert(&mut self, index: usize, item: T) -> Result<(), ListError> {
        if index > self.elements.len() {
            return Err(ListError::IndexOutOfRange {
                index,
                len: self.elements.len(),
            });
        }
        if !item.is_storable() {
            return Err(ListError::InvalidText);
        }
        let item_kind = item.kind();
        match (self.kind, item_kind) {
            (Some(stored), Some(found)) if stored != found => {
                return Err(ListError::MixedKinds {
                    expected: stored,
                    found,
                });
            }
            _ => {}
        }
        if self.elements.len() >= self.limits.max_elements {
            return Err(ListError::TooManyItems {
                limit: self.limits.max_elements,
            });
        }
        let item_bytes = item.text_bytes();
        let next_text_bytes = self
            .text_bytes
            .checked_add(item_bytes)
            .ok_or(ListError::OutOfMemory)?;
        if next_text_bytes > self.limits.max_text_bytes {
            return Err(ListError::ListTextTooLong {
                limit: self.limits.max_text_bytes,
            });
        }
        self.budget.claim_element(item_bytes)?;
        // Amortised growth, bounded by max_elements: capacity can reach about
        // twice the stored count, never more.
        if self.elements.try_reserve(1).is_err() {
            self.budget.give_back(1, item_bytes);
            return Err(ListError::OutOfMemory);
        }
        self.elements.insert(index, item);
        self.text_bytes = next_text_bytes;
        if self.kind.is_none() {
            self.kind = item_kind;
        }
        Ok(())
    }

    /// Removes the first equal item and gives back its room.
    ///
    /// The order of the remaining items does not change, and one call removes
    /// one item even when the list holds duplicates.
    pub fn remove(&mut self, item: &T) -> Result<T, ListError> {
        let index = self.index_of(item).ok_or(ListError::ItemNotFound)?;
        self.remove_at(index)
    }

    /// Removes the item at a zero-based position and gives back its room.
    pub fn remove_at(&mut self, index: usize) -> Result<T, ListError> {
        self.get(index)?;
        let removed = self.elements.remove(index);
        let removed_bytes = removed.text_bytes();
        self.text_bytes = self.text_bytes.saturating_sub(removed_bytes);
        self.budget.give_back(1, removed_bytes);
        Ok(removed)
    }

    /// Replaces the item at a zero-based position after every check passes.
    ///
    /// The replacement must have the list's established kind. A failed call
    /// leaves both the list and shared run counters unchanged.
    pub fn replace_at(&mut self, index: usize, item: T) -> Result<T, ListError> {
        let previous = self.get(index)?;
        if !item.is_storable() {
            return Err(ListError::InvalidText);
        }
        if let (Some(expected), Some(found)) = (self.kind, item.kind())
            && expected != found
        {
            return Err(ListError::MixedKinds { expected, found });
        }
        let old_bytes = previous.text_bytes();
        let new_bytes = item.text_bytes();
        let next_text_bytes = if new_bytes >= old_bytes {
            self.text_bytes
                .checked_add(new_bytes - old_bytes)
                .ok_or(ListError::OutOfMemory)?
        } else {
            self.text_bytes
                .checked_sub(old_bytes - new_bytes)
                .ok_or(ListError::OutOfMemory)?
        };
        if next_text_bytes > self.limits.max_text_bytes {
            return Err(ListError::ListTextTooLong {
                limit: self.limits.max_text_bytes,
            });
        }
        self.budget.replace_text_bytes(old_bytes, new_bytes)?;
        self.text_bytes = next_text_bytes;
        Ok(std::mem::replace(&mut self.elements[index], item))
    }

    /// Removes every item and gives back all of the list's room.
    pub fn clear(&mut self) {
        let (count, bytes) = (self.elements.len(), self.text_bytes);
        self.elements.clear();
        self.text_bytes = 0;
        self.kind = None;
        self.budget.give_back(count, bytes);
    }

    /// Visits every item in stored order, charging one step each.
    ///
    /// This borrows the list, so the visit cannot add to or remove from the
    /// same list: Rust rejects that program before it runs. A different list
    /// that shares the budget may be changed while this loop runs.
    ///
    /// The loop stops at the first error, and the caller sees whether it ran
    /// to the end or was cut short by the step budget.
    pub fn for_each(
        &self,
        visit: impl FnMut(&T) -> Result<(), ListError>,
    ) -> Result<(), ListError> {
        self.try_for_each(visit).map_err(|error| match error {
            IterationError::Budget(error) | IterationError::Visit(error) => error,
        })
    }

    /// Visits each item with a fallible visitor and distinguishes visitor
    /// failures from the shared iteration budget.
    pub fn try_for_each<E>(
        &self,
        mut visit: impl FnMut(&T) -> Result<(), E>,
    ) -> Result<(), IterationError<E>> {
        for item in &self.elements {
            // Charged before the visit, and never held across it, so a visit
            // that changes another list cannot hit a borrow panic.
            self.budget.charge_step().map_err(IterationError::Budget)?;
            visit(item).map_err(IterationError::Visit)?;
        }
        Ok(())
    }

    /// Copies the items into a bounded vector, charging one step each.
    ///
    /// This is the primitive a snapshot-style `for each` would use: the copy
    /// is paid for up front, so growing or shrinking the original list during
    /// the loop cannot change what the loop sees.
    pub fn snapshot(&self) -> Result<Vec<T>, ListError> {
        let mut copy = Vec::new();
        if copy.try_reserve_exact(self.elements.len()).is_err() {
            return Err(ListError::OutOfMemory);
        }
        for item in &self.elements {
            self.budget.charge_step()?;
            copy.push(item.clone());
        }
        Ok(copy)
    }

    /// Renders the items separated by a comma and a space.
    ///
    /// An empty list renders as nothing. Text items render without quotes,
    /// which is the display choice still open in the design document.
    pub fn display_within(&self, limit: usize) -> Result<String, ListError> {
        let mut out = String::new();
        let mut written = 0_usize;
        let mut first = true;
        for item in &self.elements {
            // Keyed to the item count, not to what has been written, so an
            // item that renders as nothing still gets its separator.
            let separator = if first { "" } else { ", " };
            first = false;
            let text = item.to_string();
            let next = written
                .checked_add(separator.len())
                .and_then(|value| value.checked_add(text.len()))
                .ok_or(ListError::OutOfMemory)?;
            if next > limit {
                return Err(ListError::DisplayTooLong { limit });
            }
            out.push_str(separator);
            out.push_str(&text);
            written = next;
        }
        Ok(out)
    }
}

impl<T: ListItem> fmt::Display for List<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut first = true;
        for item in &self.elements {
            if first {
                first = false;
            } else {
                formatter.write_str(", ")?;
            }
            write!(formatter, "{item}")?;
        }
        Ok(())
    }
}

impl<T: ListItem> Drop for List<T> {
    fn drop(&mut self) {
        // Live counts only: a dropped list must not keep charging the run.
        self.budget.give_back(self.elements.len(), self.text_bytes);
    }
}

impl<T: ListItem> PartialEq for List<T> {
    fn eq(&self, other: &Self) -> bool {
        // Same items in the same order. Caps and budget are not part of
        // equality, so a reloaded list compares equal to the original.
        self.elements == other.elements
    }
}
impl<T: ListItem> Eq for List<T> {}

#[cfg(test)]
mod tests;
