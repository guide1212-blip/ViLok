//! Experimental, in-memory static semantic checking for future ViLok programs.
//!
//! **Not active language syntax.** The parser, interpreter, terminal commands
//! and WebAssembly exports do not use this module. It checks a small typed
//! program representation without reading files or accessing the shell,
//! network, secrets or host state. Scope, shadowing and recursion policies are
//! explicit experiments, not language decisions.

use crate::list::ElementKind;
use std::collections::HashMap;
use std::fmt;

#[cfg(test)]
mod tests;

/// Identifies a record layout in an in-memory program.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RecordTypeId(pub u32);

/// A provisional value kind shared by declarations, task signatures and calls.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ValueKind {
    /// Text.
    Text,
    /// A checked whole number.
    Number,
    /// An exact decimal.
    Decimal,
    /// A yes/no value.
    YesNo,
    /// A list whose items have the indicated scalar kind.
    List(ElementKind),
    /// A record with the given in-memory layout identity.
    Record(RecordTypeId),
}

impl fmt::Display for ValueKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Text => formatter.write_str("text"),
            Self::Number => formatter.write_str("a whole number"),
            Self::Decimal => formatter.write_str("a decimal number"),
            Self::YesNo => formatter.write_str("yes or no"),
            Self::List(ElementKind::Text) => formatter.write_str("a list of text"),
            Self::List(ElementKind::Number) => formatter.write_str("a list of whole numbers"),
            Self::List(ElementKind::Decimal) => formatter.write_str("a list of decimal numbers"),
            Self::List(ElementKind::Boolean) => formatter.write_str("a list of yes/no values"),
            Self::Record(RecordTypeId(id)) => write!(formatter, "record layout {id}"),
        }
    }
}

/// A reference to a value or a literal passed as a task argument.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Argument {
    /// Read a name in the current scope.
    Name(String),
    /// A value whose kind is known in this representation.
    Literal(ValueKind),
}

impl Argument {
    /// Refers to a named value.
    #[must_use]
    pub fn name(name: impl Into<String>) -> Self {
        Self::Name(name.into())
    }

    /// Represents a literal of the given kind.
    #[must_use]
    pub const fn literal(kind: ValueKind) -> Self {
        Self::Literal(kind)
    }
}

/// An expression that produces a typed value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Expression {
    /// Read a name in the current scope.
    Name(String),
    /// A value whose kind is known in this representation.
    Literal(ValueKind),
    /// Call a task with positional arguments.
    Call {
        /// Name of the task to call.
        task: String,
        /// Positional arguments, each a literal or a current-scope name.
        arguments: Vec<Argument>,
    },
}

impl Expression {
    /// Reads a named value.
    #[must_use]
    pub fn name(name: impl Into<String>) -> Self {
        Self::Name(name.into())
    }

    /// Represents a literal of the given kind.
    #[must_use]
    pub const fn literal(kind: ValueKind) -> Self {
        Self::Literal(kind)
    }

    /// Calls a task with the supplied positional arguments.
    #[must_use]
    pub fn call(task: impl Into<String>, arguments: Vec<Argument>) -> Self {
        Self::Call {
            task: task.into(),
            arguments,
        }
    }
}

/// A statement in the small checker-only program representation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Statement {
    /// Creates a name whose kind is inferred from its first value.
    Let {
        /// Name to create in the current scope.
        name: String,
        /// Initial value.
        value: Expression,
    },
    /// Updates an existing name without changing its kind.
    Assign {
        /// Name to update in the nearest containing scope.
        name: String,
        /// New value.
        value: Expression,
    },
    /// Checks an expression whose value is not used.
    Evaluate(Expression),
    /// Returns a value from a task.
    Return(Expression),
    /// Checks statements in a child lexical scope.
    Block(Vec<Statement>),
}

impl Statement {
    /// Creates a name with its first value.
    #[must_use]
    pub fn let_value(name: impl Into<String>, value: Expression) -> Self {
        Self::Let {
            name: name.into(),
            value,
        }
    }

    /// Updates an existing name.
    #[must_use]
    pub fn assign(name: impl Into<String>, value: Expression) -> Self {
        Self::Assign {
            name: name.into(),
            value,
        }
    }
}

/// One typed parameter in a task signature.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Parameter {
    /// Parameter name.
    pub name: String,
    /// Required argument kind.
    pub kind: ValueKind,
}

impl Parameter {
    /// Declares a named parameter and its required kind.
    #[must_use]
    pub fn new(name: impl Into<String>, kind: ValueKind) -> Self {
        Self {
            name: name.into(),
            kind,
        }
    }
}

/// A typed task and its checker-only body.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Task {
    /// Task name.
    pub name: String,
    /// Ordered positional parameters.
    pub parameters: Vec<Parameter>,
    /// Kind returned by the task, or `None` for a task with no result.
    pub return_kind: Option<ValueKind>,
    /// Statements checked in the task's private root scope.
    pub body: Vec<Statement>,
}

impl Task {
    /// Creates a task with a result kind.
    #[must_use]
    pub fn returning(
        name: impl Into<String>,
        parameters: Vec<Parameter>,
        return_kind: ValueKind,
        body: Vec<Statement>,
    ) -> Self {
        Self {
            name: name.into(),
            parameters,
            return_kind: Some(return_kind),
            body,
        }
    }

    /// Creates a task that does not return a value.
    #[must_use]
    pub fn without_result(
        name: impl Into<String>,
        parameters: Vec<Parameter>,
        body: Vec<Statement>,
    ) -> Self {
        Self {
            name: name.into(),
            parameters,
            return_kind: None,
            body,
        }
    }
}

/// A main program and its declared tasks.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Program {
    /// Main-program statements.
    pub main: Vec<Statement>,
    /// Task definitions; calls may refer to definitions later in this vector.
    pub tasks: Vec<Task>,
}

impl Program {
    /// Creates an in-memory program.
    #[must_use]
    pub fn new(main: Vec<Statement>, tasks: Vec<Task>) -> Self {
        Self { main, tasks }
    }
}

/// Whether a nested name may hide a name from a containing scope.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShadowingPolicy {
    /// A child block may declare a name already present in a parent block.
    AllowOuter,
    /// A child block may not redeclare any name from a parent block.
    RejectOuter,
}

/// Whether recursive task call graphs are permitted by this checker run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecursionPolicy {
    /// Leave recursive-graph language behavior undecided and accept the graph.
    Allow,
    /// Prototype a rule that reports recursive task call cycles as errors.
    RejectCyclesExperimentally,
}

/// Resource ceilings for one in-memory check.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CheckerLimits {
    /// Maximum number of task definitions inspected.
    pub max_tasks: usize,
    /// Maximum number of declarations and parameters inspected.
    pub max_bindings: usize,
    /// Maximum number of statements inspected.
    pub max_statements: usize,
    /// Maximum number of call arguments inspected.
    pub max_call_arguments: usize,
    /// Maximum number of task-call sites recorded.
    pub max_call_edges: usize,
    /// Maximum nested lexical scopes, including a program/task root scope.
    pub max_scope_depth: usize,
    /// Maximum active task nodes in a call-graph path, including its root.
    pub max_call_depth: usize,
    /// Maximum call-graph edges visited across all graph walks.
    pub max_graph_visits: usize,
    /// Maximum UTF-8 byte length of one task or value name.
    pub max_name_bytes: usize,
    /// Maximum UTF-8 bytes across all names inspected in one check.
    pub max_total_name_bytes: usize,
    /// Maximum ordinary diagnostics before a final diagnostic-limit message.
    pub max_diagnostics: usize,
}

impl Default for CheckerLimits {
    fn default() -> Self {
        Self {
            max_tasks: 512,
            max_bindings: 10_000,
            max_statements: 100_000,
            max_call_arguments: 16_384,
            max_call_edges: 16_384,
            max_scope_depth: 64,
            max_call_depth: 256,
            max_graph_visits: 100_000,
            max_name_bytes: 128,
            max_total_name_bytes: 1024 * 1024,
            max_diagnostics: 256,
        }
    }
}

/// Configuration for one checker run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CheckOptions {
    /// Explicit work and memory-shape ceilings.
    pub limits: CheckerLimits,
    /// How nested block names interact with containing scopes.
    pub shadowing: ShadowingPolicy,
    /// Experimental choice for recursive task graphs.
    pub recursion: RecursionPolicy,
}

impl Default for CheckOptions {
    fn default() -> Self {
        Self {
            limits: CheckerLimits::default(),
            shadowing: ShadowingPolicy::AllowOuter,
            recursion: RecursionPolicy::Allow,
        }
    }
}

/// Stable category for a semantic diagnostic.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiagnosticCode {
    /// A task name appears more than once.
    DuplicateTask,
    /// A parameter name appears more than once.
    DuplicateParameter,
    /// A binding is declared twice in the same scope.
    DuplicateBinding,
    /// A task name conflicts with a name in the main program.
    TaskNameCollision,
    /// A nested declaration violates the configured shadowing policy.
    ShadowedBinding,
    /// A value name cannot be resolved in the current scope.
    UndefinedName,
    /// A task name cannot be resolved.
    UndefinedTask,
    /// A task call supplied the wrong number of arguments.
    ArgumentCount,
    /// A task call supplied an argument of the wrong kind.
    ArgumentKind,
    /// An assignment changed the kind of an existing name.
    AssignmentKind,
    /// A return value differs from the task's declared result kind.
    ReturnKind,
    /// A task with a result kind has no final return statement.
    MissingReturn,
    /// A return appears in main or a nested block.
    ReturnPlacement,
    /// A task without a result tries to return a value.
    UnexpectedReturn,
    /// A value-returning task is used where no result is expected.
    UnusedTaskResult,
    /// A no-result task is used as an expression.
    MissingTaskResult,
    /// The optional experimental policy rejected a cycle.
    RecursiveCall,
    /// A call path exceeds the configured graph depth.
    CallDepthLimit,
    /// A configured checker resource ceiling was reached.
    ResourceLimit,
    /// A bounded internal allocation could not be completed.
    AllocationFailed,
}

/// One stable, user-readable semantic error.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    /// Machine-readable category.
    pub code: DiagnosticCode,
    /// Beginner-readable explanation. Exact wording remains provisional.
    pub message: String,
}

/// Whether the checker finished or stopped at a configured/internal limit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CheckCompletion {
    /// The represented program was fully inspected.
    #[default]
    Complete,
    /// A configured checker resource ceiling stopped the pass.
    ResourceLimit,
    /// The diagnostic ceiling stopped the pass.
    DiagnosticLimit,
    /// A required allocation could not be reserved.
    AllocationFailure,
}

/// Result of checking one program.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CheckReport {
    /// Diagnostics in deterministic discovery order.
    pub diagnostics: Vec<Diagnostic>,
    /// Whether the checker finished or stopped at a configured/internal limit.
    pub completion: CheckCompletion,
}

impl CheckReport {
    /// Whether no semantic errors were found and the check completed.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.is_complete() && self.diagnostics.is_empty()
    }

    /// Whether the checker completed without hitting a resource ceiling.
    #[must_use]
    pub fn is_complete(&self) -> bool {
        self.completion == CheckCompletion::Complete
    }
}

/// Checks an in-memory program without changing it or executing its tasks.
#[must_use]
pub fn check(program: &Program, options: CheckOptions) -> CheckReport {
    Checker::new(program, options).run()
}

struct ScopeFrame<'a> {
    statements: &'a [Statement],
    next: usize,
}

struct Checker<'a> {
    program: &'a Program,
    options: CheckOptions,
    report: CheckReport,
    task_names: HashMap<String, usize>,
    task_edges: Vec<Vec<usize>>,
    binding_count: usize,
    statement_count: usize,
    argument_count: usize,
    edge_count: usize,
    name_bytes: usize,
    halted: bool,
    diagnostic_limit_reported: bool,
}

impl<'a> Checker<'a> {
    fn new(program: &'a Program, options: CheckOptions) -> Self {
        Self {
            program,
            options,
            report: CheckReport::default(),
            task_names: HashMap::new(),
            task_edges: Vec::new(),
            binding_count: 0,
            statement_count: 0,
            argument_count: 0,
            edge_count: 0,
            name_bytes: 0,
            halted: false,
            diagnostic_limit_reported: false,
        }
    }

    fn run(mut self) -> CheckReport {
        if self.program.tasks.len() > self.options.limits.max_tasks {
            self.limit("task definitions", self.options.limits.max_tasks);
            return self.report;
        }
        if self
            .task_edges
            .try_reserve_exact(self.program.tasks.len())
            .is_err()
        {
            self.allocation_failed();
            return self.report;
        }
        self.task_edges
            .resize_with(self.program.tasks.len(), Vec::new);

        self.collect_task_names();
        if !self.halted {
            self.check_statements(&self.program.main, None, HashMap::new());
        }

        for (task_index, task) in self.program.tasks.iter().enumerate() {
            if self.halted {
                break;
            }
            let mut root = HashMap::new();
            for parameter in &task.parameters {
                if !self.count_name(&parameter.name) {
                    break;
                }
                if !self.count_binding() {
                    break;
                }
                if root.contains_key(&parameter.name) {
                    self.emit(
                        DiagnosticCode::DuplicateParameter,
                        format!(
                            "Task '{}' names input '{}' twice.",
                            task.name, parameter.name
                        ),
                    );
                    continue;
                }
                if root.try_reserve(1).is_err() {
                    self.allocation_failed();
                    break;
                }
                root.insert(parameter.name.clone(), parameter.kind);
            }
            if !self.halted {
                self.check_statements(&task.body, Some(task_index), root);
                self.check_task_return(task);
            }
        }

        if !self.halted {
            self.check_call_graph();
        }
        self.report
    }

    fn collect_task_names(&mut self) {
        for (index, task) in self.program.tasks.iter().enumerate() {
            if !self.count_name(&task.name) {
                return;
            }
            if self.task_names.contains_key(&task.name) {
                self.emit(
                    DiagnosticCode::DuplicateTask,
                    format!("Task '{}' is defined twice.", task.name),
                );
                continue;
            }
            if self.task_names.try_reserve(1).is_err() {
                self.allocation_failed();
                return;
            }
            self.task_names.insert(task.name.clone(), index);
        }
    }

    fn check_statements(
        &mut self,
        statements: &'a [Statement],
        owner: Option<usize>,
        root: HashMap<String, ValueKind>,
    ) {
        let mut scopes = Vec::new();
        let mut frames = Vec::new();
        if scopes.try_reserve(1).is_err() || frames.try_reserve(1).is_err() {
            self.allocation_failed();
            return;
        }
        scopes.push(root);
        frames.push(ScopeFrame {
            statements,
            next: 0,
        });

        while !self.halted {
            let Some(frame) = frames.last_mut() else {
                break;
            };
            if frame.next == frame.statements.len() {
                frames.pop();
                if scopes.len() > 1 || !frames.is_empty() {
                    scopes.pop();
                }
                continue;
            }
            let statement = &frame.statements[frame.next];
            frame.next += 1;
            if !self.count_statement() {
                break;
            }

            match statement {
                Statement::Let { name, value } => {
                    if !self.count_name(name) {
                        break;
                    }
                    if owner.is_none() && self.task_names.contains_key(name) {
                        self.emit(
                            DiagnosticCode::TaskNameCollision,
                            format!(
                                "The name '{name}' is used by a task and by the main program. Choose a different name."
                            ),
                        );
                    }
                    let kind = self.check_expression(value, &scopes, owner, true);
                    if !self.count_binding() {
                        break;
                    }
                    if scopes.last().is_some_and(|scope| scope.contains_key(name)) {
                        self.emit(
                            DiagnosticCode::DuplicateBinding,
                            format!("The name '{name}' is defined twice in this scope."),
                        );
                        continue;
                    }
                    let shadows_outer = scopes
                        .iter()
                        .take(scopes.len().saturating_sub(1))
                        .any(|scope| scope.contains_key(name));
                    if shadows_outer && self.options.shadowing == ShadowingPolicy::RejectOuter {
                        self.emit(
                            DiagnosticCode::ShadowedBinding,
                            format!(
                                "The name '{name}' is already used in an outer block. Choose a different name."
                            ),
                        );
                    }
                    if let Some(kind) = kind {
                        let scope = scopes.last_mut().expect("a root scope is always present");
                        if scope.try_reserve(1).is_err() {
                            self.allocation_failed();
                            break;
                        }
                        scope.insert(name.clone(), kind);
                    }
                }
                Statement::Assign { name, value } => {
                    if !self.count_name(name) {
                        break;
                    }
                    let assigned_kind = self.check_expression(value, &scopes, owner, true);
                    let Some(expected) = Self::lookup(&scopes, name) else {
                        self.emit(
                            DiagnosticCode::UndefinedName,
                            format!(
                                "There is no value named '{name}' in this scope. Check the spelling."
                            ),
                        );
                        continue;
                    };
                    if let Some(found) = assigned_kind
                        && found != expected
                    {
                        self.emit(
                            DiagnosticCode::AssignmentKind,
                            format!("The name '{name}' must stay {expected}, not {found}."),
                        );
                    }
                }
                Statement::Evaluate(expression) => {
                    self.check_expression(expression, &scopes, owner, false);
                }
                Statement::Return(expression) => {
                    if owner.is_none() || scopes.len() != 1 {
                        self.emit(
                            DiagnosticCode::ReturnPlacement,
                            "A task result can only be returned at the end of a task.".to_owned(),
                        );
                    }
                    let actual = self.check_expression(expression, &scopes, owner, true);
                    if let Some(task_index) = owner {
                        let task = &self.program.tasks[task_index];
                        match (task.return_kind, actual) {
                            (None, _) => self.emit(
                                DiagnosticCode::UnexpectedReturn,
                                format!("Task '{}' does not return a value.", task.name),
                            ),
                            (Some(expected), Some(found)) if expected != found => self.emit(
                                DiagnosticCode::ReturnKind,
                                format!(
                                    "Task '{}' must return {expected}, not {found}.",
                                    task.name
                                ),
                            ),
                            _ => {}
                        }
                    }
                }
                Statement::Block(children) => {
                    if scopes.len() >= self.options.limits.max_scope_depth {
                        self.limit("nested scopes", self.options.limits.max_scope_depth);
                        break;
                    }
                    if scopes.try_reserve(1).is_err() || frames.try_reserve(1).is_err() {
                        self.allocation_failed();
                        break;
                    }
                    scopes.push(HashMap::new());
                    frames.push(ScopeFrame {
                        statements: children,
                        next: 0,
                    });
                }
            }
        }
    }

    fn check_expression(
        &mut self,
        expression: &Expression,
        scopes: &[HashMap<String, ValueKind>],
        owner: Option<usize>,
        result_expected: bool,
    ) -> Option<ValueKind> {
        match expression {
            Expression::Name(name) => {
                if !self.count_name(name) {
                    return None;
                }
                match Self::lookup(scopes, name) {
                    Some(kind) => Some(kind),
                    None => {
                        self.emit(
                        DiagnosticCode::UndefinedName,
                        format!(
                            "There is no value named '{name}' in this scope. Check the spelling."
                        ),
                    );
                        None
                    }
                }
            }
            Expression::Literal(kind) => Some(*kind),
            Expression::Call { task, arguments } => {
                if !self.count_name(task) {
                    return None;
                }
                let Some(task_index) = self.task_names.get(task).copied() else {
                    self.emit(
                        DiagnosticCode::UndefinedTask,
                        format!("Task '{task}' does not exist. Check the task name."),
                    );
                    self.check_arguments(arguments, scopes, owner);
                    return None;
                };

                if !self.record_call_site(owner, task_index) {
                    return None;
                }

                let definition = &self.program.tasks[task_index];
                let too_many_arguments = !self.count_arguments(arguments.len());
                if arguments.len() != definition.parameters.len() && !too_many_arguments {
                    self.emit(
                        DiagnosticCode::ArgumentCount,
                        format!(
                            "Task '{}' needs {} {}, but this call supplies {} {}.",
                            definition.name,
                            definition.parameters.len(),
                            if definition.parameters.len() == 1 {
                                "input"
                            } else {
                                "inputs"
                            },
                            arguments.len(),
                            if arguments.len() == 1 {
                                "input"
                            } else {
                                "inputs"
                            }
                        ),
                    );
                }
                for (index, argument) in arguments.iter().enumerate() {
                    if self.halted {
                        break;
                    }
                    let found = self.check_argument(argument, scopes);
                    if let (Some(parameter), Some(found)) =
                        (definition.parameters.get(index), found)
                        && parameter.kind != found
                    {
                        self.emit(
                            DiagnosticCode::ArgumentKind,
                            format!(
                                "Input '{}' for task '{}' must be {}, not {}.",
                                parameter.name, definition.name, parameter.kind, found
                            ),
                        );
                    }
                }
                if too_many_arguments {
                    return None;
                }
                match (definition.return_kind, result_expected) {
                    (Some(_), false) => {
                        self.emit(
                            DiagnosticCode::UnusedTaskResult,
                            format!(
                                "Task '{}' returns a value. Use it in a name or return statement.",
                                definition.name
                            ),
                        );
                        definition.return_kind
                    }
                    (None, true) => {
                        self.emit(
                            DiagnosticCode::MissingTaskResult,
                            format!(
                                "Task '{}' does not return a value, so this expression has no result.",
                                definition.name
                            ),
                        );
                        None
                    }
                    (kind, _) => kind,
                }
            }
        }
    }

    fn check_arguments(
        &mut self,
        arguments: &[Argument],
        scopes: &[HashMap<String, ValueKind>],
        _owner: Option<usize>,
    ) {
        if !self.count_arguments(arguments.len()) {
            return;
        }
        for argument in arguments {
            if self.halted {
                break;
            }
            self.check_argument(argument, scopes);
        }
    }

    fn check_argument(
        &mut self,
        argument: &Argument,
        scopes: &[HashMap<String, ValueKind>],
    ) -> Option<ValueKind> {
        match argument {
            Argument::Literal(kind) => Some(*kind),
            Argument::Name(name) => {
                if !self.count_name(name) {
                    return None;
                }
                match Self::lookup(scopes, name) {
                    Some(kind) => Some(kind),
                    None => {
                        self.emit(
                        DiagnosticCode::UndefinedName,
                        format!(
                            "There is no value named '{name}' in this scope. Check the spelling."
                        ),
                    );
                        None
                    }
                }
            }
        }
    }

    fn check_task_return(&mut self, task: &Task) {
        let Some(expected) = task.return_kind else {
            return;
        };
        let has_return = task
            .body
            .iter()
            .any(|statement| matches!(statement, Statement::Return(_)));
        if !matches!(task.body.last(), Some(Statement::Return(_))) && !has_return {
            self.emit(
                DiagnosticCode::MissingReturn,
                format!(
                    "Task '{}' promises to return {expected}, but it has no final return value.",
                    task.name
                ),
            );
        }
        for statement in task.body.iter().take(task.body.len().saturating_sub(1)) {
            if matches!(statement, Statement::Return(_)) {
                self.emit(
                    DiagnosticCode::ReturnPlacement,
                    format!(
                        "The return from task '{}' must be its last statement.",
                        task.name
                    ),
                );
            }
        }
    }

    fn check_call_graph(&mut self) {
        if self.options.limits.max_call_depth == 0 && !self.program.tasks.is_empty() {
            self.limit("task call depth", 0);
            return;
        }

        let task_count = self.program.tasks.len();
        let mut states = Vec::new();
        if states.try_reserve_exact(task_count).is_err() {
            self.allocation_failed();
            return;
        }
        states.resize(task_count, 0_u8);
        let mut stack: Vec<(usize, usize)> = Vec::new();
        let mut cycle_nodes: Vec<Vec<usize>> = Vec::new();
        let mut visits = 0_usize;
        let mut depth_reported = false;

        for root in 0..task_count {
            if self.halted {
                return;
            }
            states.fill(0);
            stack.clear();
            if stack
                .try_reserve(task_count.min(self.options.limits.max_call_depth))
                .is_err()
            {
                self.allocation_failed();
                return;
            }
            states[root] = 1;
            stack.push((root, 0));

            while let Some((node, edge_index)) = stack.last_mut() {
                if self.halted {
                    return;
                }
                if *edge_index == self.task_edges[*node].len() {
                    states[*node] = 2;
                    stack.pop();
                    continue;
                }
                let target = self.task_edges[*node][*edge_index];
                *edge_index += 1;
                let Some(next_visits) = visits.checked_add(1) else {
                    self.limit("call-graph visits", self.options.limits.max_graph_visits);
                    return;
                };
                if next_visits > self.options.limits.max_graph_visits {
                    self.limit("call-graph visits", self.options.limits.max_graph_visits);
                    return;
                }
                visits = next_visits;

                if states[target] == 1 {
                    if self.options.recursion == RecursionPolicy::RejectCyclesExperimentally {
                        let start = stack
                            .iter()
                            .position(|(active, _)| *active == target)
                            .unwrap_or(0);
                        let mut members = Vec::new();
                        if members.try_reserve_exact(stack.len() - start).is_err() {
                            self.allocation_failed();
                            return;
                        }
                        members.extend(stack[start..].iter().map(|(active, _)| *active));
                        members.sort_unstable();
                        members.dedup();
                        if !cycle_nodes.contains(&members) {
                            let mut path = Vec::new();
                            if path.try_reserve_exact(stack.len() - start + 1).is_err()
                                || cycle_nodes.try_reserve(1).is_err()
                            {
                                self.allocation_failed();
                                return;
                            }
                            path.extend(
                                stack[start..]
                                    .iter()
                                    .map(|(active, _)| self.program.tasks[*active].name.clone()),
                            );
                            path.push(self.program.tasks[target].name.clone());
                            cycle_nodes.push(members);
                            self.emit(
                                DiagnosticCode::RecursiveCall,
                                format!(
                                    "Task call cycle found: {}. Recursive tasks are an experimental language choice.",
                                    path.join(" calls ")
                                ),
                            );
                        }
                    }
                    continue;
                }

                if stack.len() >= self.options.limits.max_call_depth {
                    if !depth_reported {
                        let path = stack
                            .iter()
                            .map(|(active, _)| self.program.tasks[*active].name.as_str())
                            .collect::<Vec<_>>()
                            .join(" calls ");
                        self.emit(
                            DiagnosticCode::CallDepthLimit,
                            format!(
                                "Task call path '{path} calls {}' goes deeper than the configured limit of {}.",
                                self.program.tasks[target].name,
                                self.options.limits.max_call_depth
                            ),
                        );
                        depth_reported = true;
                    }
                    continue;
                }
                states[target] = 1;
                stack.push((target, 0));
            }
        }
    }

    fn record_call_site(&mut self, owner: Option<usize>, callee: usize) -> bool {
        let Some(next_count) = self.edge_count.checked_add(1) else {
            self.limit("task call sites", self.options.limits.max_call_edges);
            return false;
        };
        if next_count > self.options.limits.max_call_edges {
            self.limit("task call sites", self.options.limits.max_call_edges);
            return false;
        }
        self.edge_count = next_count;
        if let Some(owner) = owner {
            let edges = &mut self.task_edges[owner];
            if edges.try_reserve(1).is_err() {
                self.allocation_failed();
                return false;
            }
            edges.push(callee);
        }
        true
    }

    fn count_arguments(&mut self, count: usize) -> bool {
        let Some(next_count) = self.argument_count.checked_add(count) else {
            self.limit(
                "task call arguments",
                self.options.limits.max_call_arguments,
            );
            return false;
        };
        if next_count > self.options.limits.max_call_arguments {
            self.limit(
                "task call arguments",
                self.options.limits.max_call_arguments,
            );
            return false;
        }
        self.argument_count = next_count;
        true
    }

    fn count_binding(&mut self) -> bool {
        let Some(next_count) = self.binding_count.checked_add(1) else {
            self.limit("names and inputs", self.options.limits.max_bindings);
            return false;
        };
        if next_count > self.options.limits.max_bindings {
            self.limit("names and inputs", self.options.limits.max_bindings);
            return false;
        }
        self.binding_count = next_count;
        true
    }

    fn count_name(&mut self, name: &str) -> bool {
        if name.len() > self.options.limits.max_name_bytes {
            self.limit("bytes in one name", self.options.limits.max_name_bytes);
            return false;
        }
        let Some(next_count) = self.name_bytes.checked_add(name.len()) else {
            self.limit("bytes of names", self.options.limits.max_total_name_bytes);
            return false;
        };
        if next_count > self.options.limits.max_total_name_bytes {
            self.limit("bytes of names", self.options.limits.max_total_name_bytes);
            return false;
        }
        self.name_bytes = next_count;
        true
    }

    fn count_statement(&mut self) -> bool {
        let Some(next_count) = self.statement_count.checked_add(1) else {
            self.limit("statements", self.options.limits.max_statements);
            return false;
        };
        if next_count > self.options.limits.max_statements {
            self.limit("statements", self.options.limits.max_statements);
            return false;
        }
        self.statement_count = next_count;
        true
    }

    fn limit(&mut self, resource: &str, limit: usize) {
        self.report.completion = CheckCompletion::ResourceLimit;
        self.emit(
            DiagnosticCode::ResourceLimit,
            format!("The checker reached its limit of {limit} {resource}."),
        );
        self.halted = true;
    }

    fn allocation_failed(&mut self) {
        self.report.completion = CheckCompletion::AllocationFailure;
        self.emit(
            DiagnosticCode::AllocationFailed,
            "The checker could not reserve enough memory to finish safely.".to_owned(),
        );
        self.halted = true;
    }

    fn emit(&mut self, code: DiagnosticCode, message: String) {
        if self.report.diagnostics.len() < self.options.limits.max_diagnostics {
            if self.report.diagnostics.try_reserve(1).is_err() {
                self.report.completion = CheckCompletion::AllocationFailure;
                self.halted = true;
                return;
            }
            self.report.diagnostics.push(Diagnostic { code, message });
        } else if !self.diagnostic_limit_reported {
            self.diagnostic_limit_reported = true;
            self.report.completion = CheckCompletion::DiagnosticLimit;
            if self.report.diagnostics.try_reserve(1).is_ok() {
                self.report.diagnostics.push(Diagnostic {
                    code: DiagnosticCode::ResourceLimit,
                    message: format!(
                        "The checker reached its limit of {} diagnostics.",
                        self.options.limits.max_diagnostics
                    ),
                });
            }
            self.halted = true;
        }
    }

    fn lookup(scopes: &[HashMap<String, ValueKind>], name: &str) -> Option<ValueKind> {
        scopes
            .iter()
            .rev()
            .find_map(|scope| scope.get(name).copied())
    }
}
