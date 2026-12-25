//! Structured runtime failure foundation for a future ViLok release.
//!
//! **Not active language syntax.** The parser, checker, runner, terminal
//! commands and WebAssembly exports do not use this module. The approved 0.3
//! rules in `docs/specification.md`, the experimental list core in
//! [`crate::list`] and the permission proof in [`crate::permission`] are
//! unchanged. See `docs/design/structured-failure.md` for the wording choices
//! that still need Sajid and the path that later wires this into the engine.
//!
//! The module names the four distinct failure classes a run can meet and gives
//! a small executor that enforces the recovery semantics the `try` /
//! `otherwise` proposal in [error-handling](../docs/design/error-handling.md)
//! needs:
//!
//! * **Completed pure operations stay completed.** When a step succeeds, its
//!   effect persists and it is recorded in the completed ledger; a later
//!   failing step does not undo it.
//! * **A failed operation must not partially mutate state.** Each step is
//!   all-or-nothing: when it fails, state returns to exactly what it held
//!   before that step, with no half-applied change.
//! * **Handlers run at most once.** One `try` block's `otherwise` path runs
//!   for the first catchable failure inside it, and the rest of the block is
//!   skipped. A handler is never re-triggered by the same failure.
//! * **Fatal errors propagate directly.** Budget exhaustion and malformed
//!   programs are never caught: they skip every `try` and stop the run.
//!
//! No `unsafe`, no new dependency, and no file, shell, network, secret or FFI
//! capability. The tests are in-memory only.

use std::fmt;

/// The four distinct failure classes a ViLok run can meet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FailureClass {
    /// An ordinary, expected runtime failure that a `try` can catch and skip.
    Recoverable,
    /// The host ran out of a budgeted resource; the run stops.
    Fatal,
    /// The program itself is malformed; caught at check time, never by `try`.
    Malformed,
    /// The host refused a permission. A first-run refusal stops the run; a
    /// refused risky-step confirmation a `try` can skip.
    Denied,
}

/// The specific cause of one failure.
///
/// Each variant fixes its class and its plain-English wording, so the same
/// failure always reads the same. Wording is provisional until Sajid approves
/// integration; it mirrors the target messages in
/// [error-handling](../docs/design/error-handling.md).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Reason {
    // --- Ordinary runtime failures a `try` can catch ---
    /// A checked `+`, `-` or `*` ran past the stored range.
    ValueTooLarge,
    /// Input ended before the answer the program asked for.
    ClosedInput,
    /// An answer that should be a number was not.
    InvalidNumberAnswer,
    /// A list step asked for an item the list does not hold.
    MissingItem,
    /// A step that needs a website could not reach it.
    WebsiteUnreachable,
    /// A step that needs a file could not find it.
    FileMissing,
    // --- Budget exhaustion: the run must stop, no `try` catches it ---
    /// The run used all of its allowed steps.
    StepBudgetExhausted,
    /// The run wrote more output than the host allows.
    OutputBudgetExhausted,
    /// The host could not allocate the room a step asked for.
    OutOfMemory,
    // --- Malformed program: caught at check time, never by `try` ---
    /// A block was opened but not closed.
    UnclosedBlock,
    /// A step read a name the program never set on that path.
    UnknownName,
    /// A line uses wording the language does not know.
    BadSyntax,
    // --- Permission refusals: some stop the run, some a `try` skips ---
    /// The first-run screen did not grant the permission the step needs.
    PermissionNotGranted,
    /// The person answered no to a risky-step confirmation.
    RiskyStepRefused,
}

impl Reason {
    /// The class this cause belongs to.
    #[must_use]
    pub const fn class(self) -> FailureClass {
        match self {
            Self::ValueTooLarge
            | Self::ClosedInput
            | Self::InvalidNumberAnswer
            | Self::MissingItem
            | Self::WebsiteUnreachable
            | Self::FileMissing => FailureClass::Recoverable,
            Self::StepBudgetExhausted | Self::OutputBudgetExhausted | Self::OutOfMemory => {
                FailureClass::Fatal
            }
            Self::UnclosedBlock | Self::UnknownName | Self::BadSyntax => FailureClass::Malformed,
            Self::PermissionNotGranted | Self::RiskyStepRefused => FailureClass::Denied,
        }
    }

    /// Whether a `try` block may catch this cause.
    ///
    /// Every ordinary runtime failure is catchable. Budget exhaustion and
    /// malformed programs are not. A denied permission is catchable only when
    /// it is a risky-step "no"; a first-run refusal stops the run.
    #[must_use]
    pub const fn catchable(self) -> bool {
        matches!(
            self,
            Self::ValueTooLarge
                | Self::ClosedInput
                | Self::InvalidNumberAnswer
                | Self::MissingItem
                | Self::WebsiteUnreachable
                | Self::FileMissing
                | Self::RiskyStepRefused
        )
    }

    /// The plain-English cause, one fixed sentence per reason.
    #[must_use]
    pub const fn why(self) -> &'static str {
        match self {
            Self::ValueTooLarge => "The result is too large. Use smaller numbers.",
            Self::ClosedInput => {
                "The answer box closed before you answered. Run the program again."
            }
            Self::InvalidNumberAnswer => "Enter a number, like 5 or 2.50.",
            Self::MissingItem => "That item is not in the list, so nothing was removed.",
            Self::WebsiteUnreachable => {
                "Could not reach the website. Check your internet connection."
            }
            Self::FileMissing => "Could not find the file. Check the name and the folder.",
            Self::StepBudgetExhausted => "This run reached its step limit. Try fewer repeats.",
            Self::OutputBudgetExhausted => "The output reached its limit. Show less.",
            Self::OutOfMemory => "There is not enough room. Use fewer items or shorter text.",
            Self::UnclosedBlock => "Close the block before the program can run.",
            Self::UnknownName => "The name has no value yet. Check the spelling.",
            Self::BadSyntax => "This line is not valid ViLok. Check the wording.",
            Self::PermissionNotGranted => {
                "This program did not ask for that permission. Add it at the top."
            }
            Self::RiskyStepRefused => "You chose not to do that step, so it was skipped.",
        }
    }
}

/// One failure at one source line.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Failure {
    /// The 1-based source line the failure happened on, or 0 when unknown.
    pub line: u32,
    /// The specific cause.
    pub reason: Reason,
}

impl Failure {
    /// Builds a failure at a line with a cause.
    #[must_use]
    pub const fn at(line: u32, reason: Reason) -> Self {
        Self { line, reason }
    }

    /// The class this failure belongs to.
    #[must_use]
    pub const fn class(&self) -> FailureClass {
        self.reason.class()
    }

    /// Whether a `try` block may catch this failure.
    #[must_use]
    pub const fn catchable(&self) -> bool {
        self.reason.catchable()
    }

    /// Whether this failure stops the whole run, skipping every `try`.
    #[must_use]
    pub const fn is_fatal(&self) -> bool {
        !self.catchable()
    }

    /// The plain-English cause, without the line prefix.
    #[must_use]
    pub const fn why(&self) -> &'static str {
        self.reason.why()
    }

    /// The deterministic run-time message: the line, then the cause.
    ///
    /// The same failure always reads the same; no host-dependent detail such
    /// as a timestamp or pointer leaks into it.
    #[must_use]
    pub fn message(&self) -> String {
        if self.line == 0 {
            self.reason.why().to_string()
        } else {
            format!("Line {}: {}", self.line, self.reason.why())
        }
    }
}

impl fmt::Display for Failure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message())
    }
}

impl std::error::Error for Failure {}

/// A host step counter that refuses work once its allowance is spent.
///
/// Mirrors the engine's one-million-step cap: the allowance is a trusted host
/// value a program cannot raise, and the check is ordinary checked arithmetic
/// that stops the run instead of wrapping.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StepBudget {
    limit: u32,
    used: u32,
}

impl StepBudget {
    /// Creates a step budget with an explicit allowance. A zero allowance
    /// means the first charge is refused.
    #[must_use]
    pub const fn new(limit: u32) -> Self {
        Self { limit, used: 0 }
    }

    /// The host's step allowance.
    #[must_use]
    pub const fn limit(&self) -> u32 {
        self.limit
    }

    /// Steps charged so far.
    #[must_use]
    pub const fn used(&self) -> u32 {
        self.used
    }

    /// Whether the allowance is spent.
    #[must_use]
    pub const fn exhausted(&self) -> bool {
        self.used >= self.limit
    }

    /// Charges one step. At the limit it refuses, charges nothing and reports
    /// the fatal cause; the counter never passes its allowance.
    pub fn charge(&mut self) -> Result<(), Failure> {
        if self.used >= self.limit {
            return Err(Failure::at(0, Reason::StepBudgetExhausted));
        }
        self.used += 1;
        Ok(())
    }
}

/// Checked `+` for stored numbers. Past the stored range it reports the
/// recoverable value cause instead of wrapping.
pub fn checked_add(line: u32, left: i64, right: i64) -> Result<i64, Failure> {
    match left.checked_add(right) {
        Some(value) => Ok(value),
        None => Err(Failure::at(line, Reason::ValueTooLarge)),
    }
}

/// Checked `-` for stored numbers.
pub fn checked_sub(line: u32, left: i64, right: i64) -> Result<i64, Failure> {
    match left.checked_sub(right) {
        Some(value) => Ok(value),
        None => Err(Failure::at(line, Reason::ValueTooLarge)),
    }
}

/// Checked `*` for stored numbers.
pub fn checked_mul(line: u32, left: i64, right: i64) -> Result<i64, Failure> {
    match left.checked_mul(right) {
        Some(value) => Ok(value),
        None => Err(Failure::at(line, Reason::ValueTooLarge)),
    }
}

/// What one `try` block came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TryResult {
    /// The body ran to the end without a catchable failure.
    Completed,
    /// The body hit a catchable failure: its handler ran once and the rest of
    /// the body was skipped.
    Recovered(Failure),
}

/// Per-run bookkeeping a `try` driver keeps beside the program's state.
///
/// The completed ledger is the "what already happened" record a run's final
/// message can show. The handler counter proves a handler ran at most once.
#[derive(Clone, Debug, Default)]
pub struct RunContext {
    completed: Vec<u32>,
    handlers_run: usize,
}

impl RunContext {
    /// Starts a fresh ledger and counter for one run.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Records that the step at a source line finished.
    pub fn record_completed(&mut self, line: u32) {
        self.completed.push(line);
    }

    /// The source lines of the steps that finished, in the order they did.
    #[must_use]
    pub fn completed(&self) -> &[u32] {
        &self.completed
    }

    /// How many `otherwise` handlers have run in this context.
    ///
    /// A handler for one `try` block runs at most once per caught failure, so
    /// this counts distinct caught failures that reached a handler.
    #[must_use]
    pub const fn handlers_run(&self) -> usize {
        self.handlers_run
    }

    fn note_handler(&mut self) {
        self.handlers_run += 1;
    }
}

/// Runs one atomic step.
///
/// The step either succeeds and its effect stays, or it fails and state is
/// restored to exactly what it held before the step began, with no partial
/// change. A successful step is recorded in the ledger; a failed one is not.
///
/// The step is the unit of "all-or-nothing". An engine wires each statement
/// through this so a `set` that overflows, or a `move` that is refused, never
/// leaves state half changed.
pub fn run_step<S, O>(
    context: &mut RunContext,
    line: u32,
    state: &mut S,
    step: O,
) -> Result<(), Failure>
where
    S: Clone + fmt::Debug,
    O: FnOnce(&mut S) -> Result<(), Failure>,
{
    let before = state.clone();
    match step(state) {
        Ok(()) => {
            context.record_completed(line);
            Ok(())
        }
        Err(failure) => {
            *state = before;
            Err(failure)
        }
    }
}

/// Drives one `try` block.
///
/// `body` runs the block's steps in order, driving each through
/// [`run_step`] so every step is all-or-nothing, and returns the first
/// failure it meets (or `Ok(())` if none). On a **catchable** failure the
/// block's `otherwise` handler runs exactly once against the state that kept
/// the completed steps and dropped the failing step's partial change, and the
/// block returns [`TryResult::Recovered`]. On a **fatal** or otherwise
/// uncatchable failure the handler does not run, and the failure propagates to
/// the caller to stop the run.
///
/// The handler is a single call, so one caught failure triggers it once; the
/// rest of the body after the failing step is skipped.
pub fn run_try<S, B, H>(
    context: &mut RunContext,
    state: &mut S,
    body: B,
    handler: H,
) -> Result<TryResult, Failure>
where
    S: Clone + fmt::Debug,
    B: FnOnce(&mut RunContext, &mut S) -> Result<(), Failure>,
    H: FnOnce(&Failure, &mut RunContext, &mut S),
{
    match body(context, state) {
        Ok(()) => Ok(TryResult::Completed),
        Err(failure) => {
            if !failure.catchable() {
                // Budget exhaustion, a malformed program, or a first-run
                // refusal: never caught. State already holds the completed
                // steps with the failing step rolled back by `run_step`.
                return Err(failure);
            }
            context.note_handler();
            handler(&failure, context, state);
            Ok(TryResult::Recovered(failure))
        }
    }
}

#[cfg(test)]
mod tests;
