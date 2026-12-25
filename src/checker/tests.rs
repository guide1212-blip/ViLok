use super::*;

fn number() -> ValueKind {
    ValueKind::Number
}

fn text() -> ValueKind {
    ValueKind::Text
}

fn returning(name: &str, parameters: Vec<Parameter>, body: Vec<Statement>) -> Task {
    Task::returning(name, parameters, number(), body)
}

fn identity(name: &str, parameter: &str) -> Task {
    returning(
        name,
        vec![Parameter::new(parameter, number())],
        vec![Statement::Return(Expression::name(parameter))],
    )
}

fn call(task: &str, args: Vec<Argument>) -> Expression {
    Expression::call(task, args)
}

fn diagnostic_codes(report: &CheckReport) -> Vec<DiagnosticCode> {
    report
        .diagnostics
        .iter()
        .map(|diagnostic| diagnostic.code)
        .collect()
}

#[test]
fn checks_forward_task_calls_and_typed_return_values() {
    let program = Program::new(
        vec![
            Statement::let_value("amount", Expression::literal(number())),
            Statement::let_value(
                "result",
                call("copy_amount", vec![Argument::name("amount")]),
            ),
            Statement::Evaluate(Expression::name("result")),
        ],
        vec![identity("copy_amount", "input")],
    );

    assert!(check(&program, CheckOptions::default()).is_valid());

    let mismatch = Program::new(
        vec![Statement::Evaluate(call(
            "read_record",
            vec![Argument::literal(ValueKind::Record(RecordTypeId(4)))],
        ))],
        vec![Task::without_result(
            "read_record",
            vec![Parameter::new("record", ValueKind::Record(RecordTypeId(5)))],
            vec![],
        )],
    );
    let report = check(&mismatch, CheckOptions::default());
    assert_eq!(
        report.diagnostics[0].message,
        "Input 'record' for task 'read_record' must be record layout 5, not record layout 4."
    );
}

#[test]
fn list_and_record_kinds_are_distinct_typed_task_values() {
    let record_kind = ValueKind::Record(RecordTypeId(4));
    let list_kind = ValueKind::List(ElementKind::Text);
    let task = Task::returning(
        "keep_record",
        vec![
            Parameter::new("record", record_kind),
            Parameter::new("labels", list_kind),
        ],
        record_kind,
        vec![Statement::Return(Expression::name("record"))],
    );
    let program = Program::new(
        vec![Statement::let_value(
            "saved",
            call(
                "keep_record",
                vec![Argument::literal(record_kind), Argument::literal(list_kind)],
            ),
        )],
        vec![task],
    );

    assert!(check(&program, CheckOptions::default()).is_valid());
}

#[test]
fn rejects_duplicate_tasks_parameters_and_same_scope_names() {
    let duplicate_parameter = Task::returning(
        "repeat",
        vec![
            Parameter::new("value", number()),
            Parameter::new("value", text()),
        ],
        number(),
        vec![
            Statement::let_value("local", Expression::literal(number())),
            Statement::let_value("local", Expression::literal(number())),
            Statement::Return(Expression::name("value")),
        ],
    );
    let program = Program::new(
        vec![],
        vec![
            duplicate_parameter,
            Task::without_result("repeat", vec![], vec![]),
        ],
    );

    let report = check(&program, CheckOptions::default());
    assert_eq!(
        diagnostic_codes(&report),
        vec![
            DiagnosticCode::DuplicateTask,
            DiagnosticCode::DuplicateParameter,
            DiagnosticCode::DuplicateBinding,
        ]
    );
    assert!(report.diagnostics[0].message.contains("defined twice"));
    assert!(
        report.diagnostics[1]
            .message
            .contains("names input 'value' twice")
    );
}

#[test]
fn task_names_cannot_collide_with_main_program_names() {
    let program = Program::new(
        vec![Statement::let_value(
            "convert",
            Expression::literal(number()),
        )],
        vec![Task::without_result("convert", vec![], vec![])],
    );

    let report = check(&program, CheckOptions::default());
    assert_eq!(
        diagnostic_codes(&report),
        vec![DiagnosticCode::TaskNameCollision]
    );
    assert_eq!(
        report.diagnostics[0].message,
        "The name 'convert' is used by a task and by the main program. Choose a different name."
    );
}

#[test]
fn task_and_main_scopes_are_private_but_nested_shadowing_is_configurable() {
    let program = Program::new(
        vec![
            Statement::let_value("item", Expression::literal(text())),
            Statement::Block(vec![
                Statement::let_value("item", Expression::literal(number())),
                Statement::Evaluate(Expression::name("item")),
            ]),
            Statement::Evaluate(Expression::name("item")),
        ],
        vec![Task::returning(
            "use_item",
            vec![],
            number(),
            vec![
                Statement::let_value("item", Expression::literal(number())),
                Statement::Return(Expression::name("item")),
            ],
        )],
    );

    assert!(check(&program, CheckOptions::default()).is_valid());

    let rejected = check(
        &program,
        CheckOptions {
            shadowing: ShadowingPolicy::RejectOuter,
            ..CheckOptions::default()
        },
    );
    assert_eq!(
        diagnostic_codes(&rejected),
        vec![DiagnosticCode::ShadowedBinding]
    );
    assert!(rejected.diagnostics[0].message.contains("outer block"));
}

#[test]
fn nested_names_do_not_escape_their_scope() {
    let program = Program::new(
        vec![
            Statement::Block(vec![Statement::let_value(
                "private",
                Expression::literal(number()),
            )]),
            Statement::Evaluate(Expression::name("private")),
        ],
        vec![],
    );

    let report = check(&program, CheckOptions::default());
    assert_eq!(
        diagnostic_codes(&report),
        vec![DiagnosticCode::UndefinedName]
    );
    assert!(
        report.diagnostics[0]
            .message
            .contains("There is no value named 'private'")
    );
}

#[test]
fn tasks_cannot_read_main_names_and_report_undefined_task_calls() {
    let program = Program::new(
        vec![Statement::let_value(
            "private_to_main",
            Expression::literal(number()),
        )],
        vec![Task::returning(
            "reader",
            vec![],
            number(),
            vec![Statement::Return(Expression::name("private_to_main"))],
        )],
    );

    let report = check(&program, CheckOptions::default());
    assert_eq!(
        diagnostic_codes(&report),
        vec![DiagnosticCode::UndefinedName]
    );

    let call_program = Program::new(
        vec![Statement::Evaluate(call("missing_task", vec![]))],
        vec![],
    );
    let report = check(&call_program, CheckOptions::default());
    assert_eq!(
        diagnostic_codes(&report),
        vec![DiagnosticCode::UndefinedTask]
    );
    assert!(
        report.diagnostics[0]
            .message
            .contains("Task 'missing_task' does not exist")
    );
}

#[test]
fn checks_arity_argument_assignment_and_return_kinds() {
    let program = Program::new(
        vec![
            Statement::let_value("answer", call("double", vec![Argument::literal(text())])),
            Statement::assign("answer", Expression::literal(number())),
            Statement::Evaluate(call("double", vec![])),
        ],
        vec![Task::returning(
            "double",
            vec![Parameter::new("amount", number())],
            text(),
            vec![Statement::Return(Expression::literal(number()))],
        )],
    );

    let report = check(&program, CheckOptions::default());
    assert_eq!(
        diagnostic_codes(&report),
        vec![
            DiagnosticCode::ArgumentKind,
            DiagnosticCode::AssignmentKind,
            DiagnosticCode::ArgumentCount,
            DiagnosticCode::UnusedTaskResult,
            DiagnosticCode::ReturnKind,
        ]
    );
    assert_eq!(
        report.diagnostics[0].message,
        "Input 'amount' for task 'double' must be a whole number, not text."
    );
    assert_eq!(
        report.diagnostics[2].message,
        "Task 'double' needs 1 input, but this call supplies 0 inputs."
    );
    assert_eq!(
        report.diagnostics[4].message,
        "Task 'double' must return text, not a whole number."
    );
}

#[test]
fn checks_undefined_names_in_arguments_even_if_call_arity_is_wrong() {
    let program = Program::new(
        vec![Statement::Evaluate(call(
            "takes_two",
            vec![Argument::name("not_declared")],
        ))],
        vec![Task::without_result(
            "takes_two",
            vec![
                Parameter::new("first", number()),
                Parameter::new("second", number()),
            ],
            vec![],
        )],
    );

    let report = check(&program, CheckOptions::default());
    assert_eq!(
        diagnostic_codes(&report),
        vec![DiagnosticCode::ArgumentCount, DiagnosticCode::UndefinedName]
    );
}

#[test]
fn checks_missing_and_unexpected_task_results() {
    let program = Program::new(
        vec![Statement::let_value("answer", call("do_work", vec![]))],
        vec![
            Task::returning("missing", vec![], number(), vec![]),
            Task::without_result(
                "do_work",
                vec![],
                vec![Statement::Return(Expression::literal(number()))],
            ),
        ],
    );

    let report = check(&program, CheckOptions::default());
    assert_eq!(
        diagnostic_codes(&report),
        vec![
            DiagnosticCode::MissingTaskResult,
            DiagnosticCode::MissingReturn,
            DiagnosticCode::UnexpectedReturn,
        ]
    );
}

#[test]
fn return_values_must_be_final_and_inside_tasks() {
    let program = Program::new(
        vec![Statement::Return(Expression::literal(number()))],
        vec![returning(
            "early",
            vec![],
            vec![
                Statement::Return(Expression::literal(number())),
                Statement::Evaluate(Expression::literal(number())),
            ],
        )],
    );
    let report = check(&program, CheckOptions::default());

    assert_eq!(
        diagnostic_codes(&report),
        vec![
            DiagnosticCode::ReturnPlacement,
            DiagnosticCode::ReturnPlacement,
        ]
    );
}

#[test]
fn optional_non_recursive_policy_reports_self_and_mutual_cycles() {
    let tasks = vec![
        returning(
            "first",
            vec![],
            vec![
                Statement::let_value("next", call("second", vec![])),
                Statement::Return(Expression::name("next")),
            ],
        ),
        returning(
            "second",
            vec![],
            vec![
                Statement::let_value("next", call("first", vec![])),
                Statement::Return(Expression::name("next")),
            ],
        ),
    ];
    let program = Program::new(vec![], tasks);

    assert!(check(&program, CheckOptions::default()).is_valid());

    let report = check(
        &program,
        CheckOptions {
            recursion: RecursionPolicy::RejectCyclesExperimentally,
            ..CheckOptions::default()
        },
    );
    assert_eq!(
        diagnostic_codes(&report),
        vec![DiagnosticCode::RecursiveCall]
    );
    assert!(
        report.diagnostics[0]
            .message
            .contains("first calls second calls first")
    );

    let self_call = Program::new(
        vec![],
        vec![returning(
            "again",
            vec![],
            vec![
                Statement::let_value("next", call("again", vec![])),
                Statement::Return(Expression::name("next")),
            ],
        )],
    );
    assert_eq!(
        diagnostic_codes(&check(
            &self_call,
            CheckOptions {
                recursion: RecursionPolicy::RejectCyclesExperimentally,
                ..CheckOptions::default()
            }
        )),
        vec![DiagnosticCode::RecursiveCall]
    );
}

#[test]
fn bounded_call_depth_and_graph_visits_are_reported() {
    let tasks = vec![
        returning(
            "one",
            vec![],
            vec![
                Statement::let_value("next", call("two", vec![])),
                Statement::Return(Expression::name("next")),
            ],
        ),
        returning(
            "two",
            vec![],
            vec![
                Statement::let_value("next", call("three", vec![])),
                Statement::Return(Expression::name("next")),
            ],
        ),
        returning(
            "three",
            vec![],
            vec![Statement::Return(Expression::literal(number()))],
        ),
    ];
    let program = Program::new(vec![], tasks);
    let report = check(
        &program,
        CheckOptions {
            limits: CheckerLimits {
                max_call_depth: 2,
                ..CheckerLimits::default()
            },
            ..CheckOptions::default()
        },
    );
    assert_eq!(
        diagnostic_codes(&report),
        vec![DiagnosticCode::CallDepthLimit]
    );
    assert!(report.diagnostics[0].message.contains("limit of 2"));

    let graph_limited = check(
        &program,
        CheckOptions {
            limits: CheckerLimits {
                max_graph_visits: 0,
                ..CheckerLimits::default()
            },
            ..CheckOptions::default()
        },
    );
    assert_eq!(
        diagnostic_codes(&graph_limited),
        vec![DiagnosticCode::ResourceLimit]
    );
    assert!(
        graph_limited.diagnostics[0]
            .message
            .contains("call-graph visits")
    );
}

#[test]
fn bounded_program_size_and_scope_limits_fail_clearly() {
    let task_limit = Program::new(
        vec![],
        vec![
            Task::without_result("one", vec![], vec![]),
            Task::without_result("two", vec![], vec![]),
        ],
    );
    let report = check(
        &task_limit,
        CheckOptions {
            limits: CheckerLimits {
                max_tasks: 1,
                ..CheckerLimits::default()
            },
            ..CheckOptions::default()
        },
    );
    assert_eq!(
        diagnostic_codes(&report),
        vec![DiagnosticCode::ResourceLimit]
    );
    assert!(report.diagnostics[0].message.contains("task definitions"));

    let nested = Program::new(
        vec![Statement::Block(vec![Statement::Block(vec![])])],
        vec![],
    );
    let report = check(
        &nested,
        CheckOptions {
            limits: CheckerLimits {
                max_scope_depth: 2,
                ..CheckerLimits::default()
            },
            ..CheckOptions::default()
        },
    );
    assert_eq!(
        diagnostic_codes(&report),
        vec![DiagnosticCode::ResourceLimit]
    );
    assert!(report.diagnostics[0].message.contains("nested scopes"));

    let statements = Program::new(
        vec![
            Statement::Evaluate(Expression::literal(number())),
            Statement::Evaluate(Expression::literal(number())),
        ],
        vec![],
    );
    let report = check(
        &statements,
        CheckOptions {
            limits: CheckerLimits {
                max_statements: 1,
                ..CheckerLimits::default()
            },
            ..CheckOptions::default()
        },
    );
    assert_eq!(
        diagnostic_codes(&report),
        vec![DiagnosticCode::ResourceLimit]
    );
    assert!(report.diagnostics[0].message.contains("statements"));

    let name_program = Program::new(
        vec![Statement::let_value(
            "lengthy",
            Expression::literal(number()),
        )],
        vec![],
    );
    let report = check(
        &name_program,
        CheckOptions {
            limits: CheckerLimits {
                max_name_bytes: 3,
                ..CheckerLimits::default()
            },
            ..CheckOptions::default()
        },
    );
    assert_eq!(
        diagnostic_codes(&report),
        vec![DiagnosticCode::ResourceLimit]
    );
    assert!(report.diagnostics[0].message.contains("bytes in one name"));
    assert_eq!(report.completion, CheckCompletion::ResourceLimit);
    assert!(!report.is_complete());

    let empty_task = Program::new(vec![], vec![Task::without_result("one", vec![], vec![])]);
    let report = check(
        &empty_task,
        CheckOptions {
            limits: CheckerLimits {
                max_call_depth: 0,
                ..CheckerLimits::default()
            },
            ..CheckOptions::default()
        },
    );
    assert_eq!(
        diagnostic_codes(&report),
        vec![DiagnosticCode::ResourceLimit]
    );
    assert!(report.diagnostics[0].message.contains("task call depth"));

    let total_name_program = Program::new(
        vec![
            Statement::let_value("one", Expression::literal(number())),
            Statement::Evaluate(Expression::name("one")),
        ],
        vec![],
    );
    let report = check(
        &total_name_program,
        CheckOptions {
            limits: CheckerLimits {
                max_name_bytes: 3,
                max_total_name_bytes: 5,
                ..CheckerLimits::default()
            },
            ..CheckOptions::default()
        },
    );
    assert_eq!(
        diagnostic_codes(&report),
        vec![DiagnosticCode::ResourceLimit]
    );
    assert!(report.diagnostics[0].message.contains("bytes of names"));
}

#[test]
fn bounds_bindings_arguments_edges_and_diagnostic_count() {
    let program = Program::new(
        vec![
            Statement::let_value("value", Expression::literal(number())),
            Statement::Evaluate(call(
                "needs_one",
                vec![Argument::name("value"), Argument::name("value")],
            )),
        ],
        vec![Task::without_result(
            "needs_one",
            vec![Parameter::new("input", number())],
            vec![],
        )],
    );
    let report = check(
        &program,
        CheckOptions {
            limits: CheckerLimits {
                max_call_arguments: 1,
                ..CheckerLimits::default()
            },
            ..CheckOptions::default()
        },
    );
    assert_eq!(
        diagnostic_codes(&report),
        vec![DiagnosticCode::ResourceLimit]
    );
    assert!(
        report.diagnostics[0]
            .message
            .contains("task call arguments")
    );

    let report = check(
        &program,
        CheckOptions {
            limits: CheckerLimits {
                max_bindings: 0,
                ..CheckerLimits::default()
            },
            ..CheckOptions::default()
        },
    );
    assert_eq!(
        diagnostic_codes(&report),
        vec![DiagnosticCode::ResourceLimit]
    );
    assert!(report.diagnostics[0].message.contains("names and inputs"));

    let report = check(
        &program,
        CheckOptions {
            limits: CheckerLimits {
                max_call_edges: 0,
                ..CheckerLimits::default()
            },
            ..CheckOptions::default()
        },
    );
    assert_eq!(
        diagnostic_codes(&report),
        vec![DiagnosticCode::ResourceLimit]
    );
    assert!(report.diagnostics[0].message.contains("task call sites"));

    let bad = Program::new(
        vec![
            Statement::Evaluate(Expression::name("one")),
            Statement::Evaluate(Expression::name("two")),
        ],
        vec![],
    );
    let report = check(
        &bad,
        CheckOptions {
            limits: CheckerLimits {
                max_diagnostics: 1,
                ..CheckerLimits::default()
            },
            ..CheckOptions::default()
        },
    );
    assert_eq!(
        diagnostic_codes(&report),
        vec![DiagnosticCode::UndefinedName, DiagnosticCode::ResourceLimit]
    );
    assert!(
        report.diagnostics[1]
            .message
            .contains("limit of 1 diagnostics")
    );
}

#[test]
fn diagnostics_are_deterministic_and_report_in_discovery_order() {
    let program = Program::new(
        vec![
            Statement::Evaluate(Expression::name("first_missing")),
            Statement::Evaluate(call("missing_task", vec![Argument::name("second_missing")])),
        ],
        vec![],
    );
    let first = check(&program, CheckOptions::default());
    let second = check(&program, CheckOptions::default());

    assert_eq!(first, second);
    assert_eq!(
        first
            .diagnostics
            .iter()
            .map(|diagnostic| diagnostic.message.as_str())
            .collect::<Vec<_>>(),
        vec![
            "There is no value named 'first_missing' in this scope. Check the spelling.",
            "Task 'missing_task' does not exist. Check the task name.",
            "There is no value named 'second_missing' in this scope. Check the spelling.",
        ]
    );
}

#[test]
fn errors_do_not_change_the_in_memory_program() {
    let program = Program::new(
        vec![
            Statement::let_value("amount", Expression::literal(number())),
            Statement::assign("amount", Expression::literal(text())),
            Statement::Evaluate(call("missing", vec![])),
        ],
        vec![identity("copy", "input")],
    );
    let before = program.clone();

    let report = check(&program, CheckOptions::default());

    assert!(!report.is_valid());
    assert_eq!(program, before);
}

#[test]
fn no_result_tasks_work_as_statements_but_not_values() {
    let task = Task::without_result("greet", vec![], vec![]);
    let valid = Program::new(
        vec![Statement::Evaluate(call("greet", vec![]))],
        vec![task.clone()],
    );
    assert!(check(&valid, CheckOptions::default()).is_valid());

    let invalid = Program::new(
        vec![Statement::let_value("result", call("greet", vec![]))],
        vec![task],
    );
    assert_eq!(
        diagnostic_codes(&check(&invalid, CheckOptions::default())),
        vec![DiagnosticCode::MissingTaskResult]
    );
}

#[test]
fn unused_task_results_are_not_silently_discarded() {
    let program = Program::new(
        vec![Statement::Evaluate(call(
            "identity",
            vec![Argument::literal(number())],
        ))],
        vec![identity("identity", "input")],
    );

    let report = check(&program, CheckOptions::default());
    assert_eq!(
        diagnostic_codes(&report),
        vec![DiagnosticCode::UnusedTaskResult]
    );
    assert!(report.diagnostics[0].message.contains("Use it in a name"));
}
