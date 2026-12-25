//! Experimental bounded call-frame foundation for future reusable tasks.
//!
//! **Not active language syntax.** The parser, checker, runner, terminal
//! commands and WebAssembly exports do not use this module. See
//! `docs/design/program-structure.md` for proposed semantics and open choices.
//! It provides only in-memory values, typed parameters, isolated frames,
//! deterministic return values and host-selected call/work limits. There is
//! no file, network, shell, secret or FFI capability.

use crate::decimal::Decimal;
use std::fmt;
use std::rc::Rc;

/// The value kinds accepted by the experimental task API.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskKind {
    /// Text.
    Text,
    /// A whole number.
    Number,
    /// An exact decimal from the experimental decimal core.
    Decimal,
}

impl fmt::Display for TaskKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Text => "text",
            Self::Number => "a whole number",
            Self::Decimal => "a decimal number",
        })
    }
}

/// A value passed to or returned from an experimental task.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TaskValue {
    /// Text shared cheaply between isolated frames.
    Text(Rc<str>),
    /// A whole number.
    Number(i64),
    /// An exact decimal.
    Decimal(Decimal),
}

impl TaskValue {
    /// Creates a text value.
    #[must_use]
    pub fn text(value: impl AsRef<str>) -> Self {
        Self::Text(Rc::from(value.as_ref()))
    }

    /// The kind of this value.
    #[must_use]
    pub const fn kind(&self) -> TaskKind {
        match self {
            Self::Text(_) => TaskKind::Text,
            Self::Number(_) => TaskKind::Number,
            Self::Decimal(_) => TaskKind::Decimal,
        }
    }
}

/// A named, typed input accepted by a task.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Parameter {
    name: String,
    kind: TaskKind,
}

impl Parameter {
    /// Declares a parameter and its required value kind.
    #[must_use]
    pub fn new(name: impl Into<String>, kind: TaskKind) -> Self {
        Self {
            name: name.into(),
            kind,
        }
    }
}

/// Host-controlled limits for one task run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TaskLimits {
    /// Maximum number of active call frames, including the first task.
    pub max_call_depth: usize,
    /// Maximum cumulative work units for the whole run.
    pub max_work: usize,
    /// Maximum parameters and local values held by one frame.
    pub max_values_per_frame: usize,
}

impl TaskLimits {
    /// Creates explicit limits for a run.
    #[must_use]
    pub const fn new(max_call_depth: usize, max_work: usize, max_values_per_frame: usize) -> Self {
        Self {
            max_call_depth,
            max_work,
            max_values_per_frame,
        }
    }
}

/// A task API error. Messages are provisional until the language semantics
/// and wording are approved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TaskError {
    /// No task has this name.
    UnknownTask {
        /// Requested task name.
        name: String,
    },
    /// The registry already contains a task with this name.
    DuplicateTask {
        /// Conflicting task name.
        name: String,
    },
    /// A task declaration repeats a parameter name.
    DuplicateParameter {
        /// Task containing the declaration.
        task: String,
        /// Repeated parameter name.
        parameter: String,
    },
    /// The call supplied a different number of inputs than the task declares.
    Arity {
        /// Called task name.
        task: String,
        /// Required number of inputs.
        expected: usize,
        /// Supplied number of inputs.
        found: usize,
    },
    /// An input has a different kind from its declared parameter.
    ParameterType {
        /// Called task name.
        task: String,
        /// Parameter name.
        parameter: String,
        /// Required kind.
        expected: TaskKind,
        /// Supplied kind.
        found: TaskKind,
    },
    /// A task returned a different kind from its declaration.
    ReturnType {
        /// Returning task name.
        task: String,
        /// Required kind.
        expected: TaskKind,
        /// Returned kind.
        found: TaskKind,
    },
    /// A task tried to set an input parameter.
    ParameterIsReadOnly {
        /// Parameter name.
        name: String,
    },
    /// No current parameter or local has this name.
    UnknownBinding {
        /// Requested binding name.
        name: String,
    },
    /// A local value changed kind after its first assignment.
    LocalType {
        /// Local name.
        name: String,
        /// Kind fixed by the first assignment.
        expected: TaskKind,
        /// Kind of the attempted value.
        found: TaskKind,
    },
    /// A task would exceed the values allowed in one frame.
    TooManyValues {
        /// Per-frame value limit.
        limit: usize,
    },
    /// A nested call would exceed the host's active-frame limit.
    CallDepthExceeded {
        /// Maximum active frames.
        limit: usize,
    },
    /// A call or explicit work charge would exceed the run's work limit.
    WorkLimitExceeded {
        /// Maximum work units.
        limit: usize,
        /// Work units already charged.
        used: usize,
        /// Work units requested.
        requested: usize,
    },
    /// The bounded frame storage could not be allocated.
    OutOfMemory,
    /// A frame-only operation was attempted without an active task.
    NoActiveFrame,
}

impl fmt::Display for TaskError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownTask { name } => write!(formatter, "Task '{name}' does not exist."),
            Self::DuplicateTask { name } => write!(formatter, "Task '{name}' is defined twice."),
            Self::DuplicateParameter { task, parameter } => {
                write!(formatter, "Task '{task}' names input '{parameter}' twice.")
            }
            Self::Arity {
                task,
                expected,
                found,
            } => write!(
                formatter,
                "Task '{task}' needs {expected} inputs, but the call supplied {found}."
            ),
            Self::ParameterType {
                task,
                parameter,
                expected,
                found,
            } => write!(
                formatter,
                "Input '{parameter}' for task '{task}' must be {expected}, not {found}."
            ),
            Self::ReturnType {
                task,
                expected,
                found,
            } => write!(
                formatter,
                "Task '{task}' must return {expected}, not {found}."
            ),
            Self::ParameterIsReadOnly { name } => {
                write!(formatter, "Input '{name}' cannot be changed inside a task.")
            }
            Self::UnknownBinding { name } => {
                write!(
                    formatter,
                    "There is no input or local value named '{name}'."
                )
            }
            Self::LocalType {
                name,
                expected,
                found,
            } => write!(
                formatter,
                "Local value '{name}' must stay {expected}, not {found}."
            ),
            Self::TooManyValues { limit } => {
                write!(formatter, "A task frame can hold at most {limit} values.")
            }
            Self::CallDepthExceeded { limit } => {
                write!(
                    formatter,
                    "This run reached its call-depth limit of {limit}."
                )
            }
            Self::WorkLimitExceeded {
                limit,
                used,
                requested,
            } => write!(
                formatter,
                "This run has a work limit of {limit}; {used} units were used and {requested} more were requested."
            ),
            Self::OutOfMemory => formatter.write_str("There is not enough room for a task frame."),
            Self::NoActiveFrame => formatter.write_str("There is no active task frame."),
        }
    }
}

impl std::error::Error for TaskError {}

type TaskBody = dyn Fn(&mut TaskContext) -> Result<TaskValue, TaskError>;

/// A Rust-backed task definition for experiments and tests, not ViLok syntax.
pub struct TaskDefinition {
    name: String,
    parameters: Vec<Parameter>,
    return_kind: TaskKind,
    body: Rc<TaskBody>,
}

impl TaskDefinition {
    /// Creates a task with named typed inputs, one return kind and an in-memory
    /// implementation body.
    pub fn new(
        name: impl Into<String>,
        parameters: Vec<Parameter>,
        return_kind: TaskKind,
        body: impl Fn(&mut TaskContext) -> Result<TaskValue, TaskError> + 'static,
    ) -> Result<Self, TaskError> {
        let name = name.into();
        for (index, parameter) in parameters.iter().enumerate() {
            if parameters[..index]
                .iter()
                .any(|prior| prior.name == parameter.name)
            {
                return Err(TaskError::DuplicateParameter {
                    task: name,
                    parameter: parameter.name.clone(),
                });
            }
        }
        Ok(Self {
            name,
            parameters,
            return_kind,
            body: Rc::new(body),
        })
    }
}

/// A collection of task definitions.
#[derive(Default)]
pub struct TaskRegistry {
    tasks: Vec<TaskDefinition>,
}

impl TaskRegistry {
    /// Creates an empty task registry.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a task definition, refusing duplicate names.
    pub fn register(&mut self, definition: TaskDefinition) -> Result<(), TaskError> {
        if self.tasks.iter().any(|task| task.name == definition.name) {
            return Err(TaskError::DuplicateTask {
                name: definition.name,
            });
        }
        self.tasks
            .try_reserve(1)
            .map_err(|_| TaskError::OutOfMemory)?;
        self.tasks.push(definition);
        Ok(())
    }

    /// Runs a task using explicit host limits.
    pub fn run(
        &self,
        name: &str,
        arguments: &[TaskValue],
        limits: TaskLimits,
    ) -> Result<TaskOutcome, TaskError> {
        let mut context = TaskContext {
            registry: self,
            limits,
            work_used: 0,
            frames: Vec::new(),
        };
        let value = context.call(name, arguments)?;
        Ok(TaskOutcome {
            value,
            work_used: context.work_used,
        })
    }
}

/// A successful task result and the work charged during its run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskOutcome {
    /// Deterministic returned value.
    pub value: TaskValue,
    /// Cumulative work units used by all calls and explicit charges.
    pub work_used: usize,
}

struct Frame {
    parameters: Vec<(String, TaskValue)>,
    locals: Vec<(String, TaskValue)>,
}

/// The active call stack, private locals and shared per-run work counter.
pub struct TaskContext<'registry> {
    registry: &'registry TaskRegistry,
    limits: TaskLimits,
    work_used: usize,
    frames: Vec<Frame>,
}

impl TaskContext<'_> {
    /// Reads one immutable input from the current frame.
    pub fn parameter(&self, name: &str) -> Result<&TaskValue, TaskError> {
        self.current_frame()?
            .parameters
            .iter()
            .find(|(parameter_name, _)| parameter_name == name)
            .map(|(_, value)| value)
            .ok_or_else(|| TaskError::UnknownBinding {
                name: name.to_owned(),
            })
    }

    /// Reads a local value in the current frame. Other frames are not visible.
    pub fn local(&self, name: &str) -> Result<&TaskValue, TaskError> {
        self.current_frame()?
            .locals
            .iter()
            .find(|(local_name, _)| local_name == name)
            .map(|(_, value)| value)
            .ok_or_else(|| TaskError::UnknownBinding {
                name: name.to_owned(),
            })
    }

    /// Creates or updates a local in the current frame.
    ///
    /// Each local keeps the kind of its first value. Inputs are read-only and
    /// cannot be shadowed by locals.
    pub fn set_local(&mut self, name: &str, value: TaskValue) -> Result<(), TaskError> {
        let value_limit = self.limits.max_values_per_frame;
        let frame = self.current_frame_mut()?;
        if frame
            .parameters
            .iter()
            .any(|(parameter_name, _)| parameter_name == name)
        {
            return Err(TaskError::ParameterIsReadOnly {
                name: name.to_owned(),
            });
        }
        if let Some((_, current)) = frame
            .locals
            .iter_mut()
            .find(|(local_name, _)| local_name == name)
        {
            if current.kind() != value.kind() {
                return Err(TaskError::LocalType {
                    name: name.to_owned(),
                    expected: current.kind(),
                    found: value.kind(),
                });
            }
            *current = value;
            return Ok(());
        }
        if frame.parameters.len().saturating_add(frame.locals.len()) >= value_limit {
            return Err(TaskError::TooManyValues { limit: value_limit });
        }
        frame
            .locals
            .try_reserve(1)
            .map_err(|_| TaskError::OutOfMemory)?;
        frame.locals.push((name.to_owned(), value));
        Ok(())
    }

    /// Calls another registered task with typed positional values.
    pub fn call(&mut self, name: &str, arguments: &[TaskValue]) -> Result<TaskValue, TaskError> {
        let definition = self
            .registry
            .tasks
            .iter()
            .find(|task| task.name == name)
            .ok_or_else(|| TaskError::UnknownTask {
                name: name.to_owned(),
            })?;
        if arguments.len() != definition.parameters.len() {
            return Err(TaskError::Arity {
                task: name.to_owned(),
                expected: definition.parameters.len(),
                found: arguments.len(),
            });
        }
        for (parameter, value) in definition.parameters.iter().zip(arguments) {
            if value.kind() != parameter.kind {
                return Err(TaskError::ParameterType {
                    task: name.to_owned(),
                    parameter: parameter.name.clone(),
                    expected: parameter.kind,
                    found: value.kind(),
                });
            }
        }
        if definition.parameters.len() > self.limits.max_values_per_frame {
            return Err(TaskError::TooManyValues {
                limit: self.limits.max_values_per_frame,
            });
        }
        if self.frames.len() >= self.limits.max_call_depth {
            return Err(TaskError::CallDepthExceeded {
                limit: self.limits.max_call_depth,
            });
        }

        let body = Rc::clone(&definition.body);
        let task_name = definition.name.clone();
        let return_kind = definition.return_kind;
        let mut frame_parameters = Vec::new();
        frame_parameters
            .try_reserve_exact(arguments.len())
            .map_err(|_| TaskError::OutOfMemory)?;
        for (parameter, value) in definition.parameters.iter().zip(arguments) {
            frame_parameters.push((parameter.name.clone(), value.clone()));
        }
        self.frames
            .try_reserve(1)
            .map_err(|_| TaskError::OutOfMemory)?;
        self.charge_work(1)?;
        self.frames.push(Frame {
            parameters: frame_parameters,
            locals: Vec::new(),
        });

        let result = body(self);
        self.frames.pop();
        let value = result?;
        if value.kind() != return_kind {
            return Err(TaskError::ReturnType {
                task: task_name,
                expected: return_kind,
                found: value.kind(),
            });
        }
        Ok(value)
    }

    /// Charges explicit work units against the whole run.
    ///
    /// Each task call also costs one unit. A failed charge leaves the counter
    /// unchanged.
    pub fn charge_work(&mut self, units: usize) -> Result<(), TaskError> {
        let next = self
            .work_used
            .checked_add(units)
            .ok_or(TaskError::WorkLimitExceeded {
                limit: self.limits.max_work,
                used: self.work_used,
                requested: units,
            })?;
        if next > self.limits.max_work {
            return Err(TaskError::WorkLimitExceeded {
                limit: self.limits.max_work,
                used: self.work_used,
                requested: units,
            });
        }
        self.work_used = next;
        Ok(())
    }

    fn current_frame(&self) -> Result<&Frame, TaskError> {
        self.frames.last().ok_or(TaskError::NoActiveFrame)
    }

    fn current_frame_mut(&mut self) -> Result<&mut Frame, TaskError> {
        self.frames.last_mut().ok_or(TaskError::NoActiveFrame)
    }
}

#[cfg(test)]
mod tests;
