use super::*;

fn limits(depth: usize, work: usize, values: usize) -> TaskLimits {
    TaskLimits::new(depth, work, values)
}

fn definition(
    name: &str,
    parameters: Vec<Parameter>,
    return_kind: TaskKind,
    body: impl Fn(&mut TaskContext) -> Result<TaskValue, TaskError> + 'static,
) -> TaskDefinition {
    TaskDefinition::new(name, parameters, return_kind, body).unwrap()
}

fn number_parameter(name: &str) -> Parameter {
    Parameter::new(name, TaskKind::Number)
}

#[test]
fn calls_reject_wrong_arity_and_parameter_kind_before_running_body() {
    let mut registry = TaskRegistry::new();
    registry
        .register(definition(
            "double",
            vec![number_parameter("amount")],
            TaskKind::Number,
            |_| Ok(TaskValue::Number(0)),
        ))
        .unwrap();

    assert_eq!(
        registry.run("double", &[], limits(4, 10, 4)),
        Err(TaskError::Arity {
            task: "double".into(),
            expected: 1,
            found: 0,
        })
    );
    assert_eq!(
        registry.run("double", &[TaskValue::text("two")], limits(4, 10, 4)),
        Err(TaskError::ParameterType {
            task: "double".into(),
            parameter: "amount".into(),
            expected: TaskKind::Number,
            found: TaskKind::Text,
        })
    );
}

#[test]
fn parameters_are_read_only_and_locals_are_private_to_each_frame() {
    let mut registry = TaskRegistry::new();
    registry
        .register(definition(
            "inner",
            vec![number_parameter("input")],
            TaskKind::Number,
            |context| {
                assert_eq!(
                    context.local("caller_only"),
                    Err(TaskError::UnknownBinding {
                        name: "caller_only".into()
                    })
                );
                assert!(matches!(
                    context.set_local("input", TaskValue::Number(9)),
                    Err(TaskError::ParameterIsReadOnly { .. })
                ));
                context.set_local("private", TaskValue::Number(10))?;
                Ok(context.parameter("input")?.clone())
            },
        ))
        .unwrap();
    registry
        .register(definition("outer", vec![], TaskKind::Number, |context| {
            context.set_local("caller_only", TaskValue::Number(7))?;
            let result = context.call("inner", &[TaskValue::Number(3)])?;
            assert_eq!(
                context.local("private"),
                Err(TaskError::UnknownBinding {
                    name: "private".into()
                })
            );
            assert_eq!(context.local("caller_only")?, &TaskValue::Number(7));
            assert_eq!(result, TaskValue::Number(3));
            Ok(context.local("caller_only")?.clone())
        }))
        .unwrap();

    assert_eq!(
        registry.run("outer", &[], limits(3, 10, 3)).unwrap().value,
        TaskValue::Number(7)
    );
}

#[test]
fn call_depth_is_bounded_before_an_excess_frame_or_work_is_added() {
    let mut registry = TaskRegistry::new();
    registry
        .register(definition("again", vec![], TaskKind::Number, |context| {
            context.call("again", &[])
        }))
        .unwrap();

    assert_eq!(
        registry.run("again", &[], limits(3, 10, 0)),
        Err(TaskError::CallDepthExceeded { limit: 3 })
    );
}

#[test]
fn repeated_calls_return_the_same_value_and_charge_each_entry() {
    let mut registry = TaskRegistry::new();
    registry
        .register(definition(
            "double",
            vec![number_parameter("amount")],
            TaskKind::Number,
            |context| {
                let TaskValue::Number(amount) = context.parameter("amount")? else {
                    unreachable!("the declared parameter type is checked at call time")
                };
                let amount = *amount;
                context.charge_work(2)?;
                Ok(TaskValue::Number(amount * 2))
            },
        ))
        .unwrap();
    let arguments = [TaskValue::Number(21)];

    let first = registry.run("double", &arguments, limits(2, 3, 1)).unwrap();
    let second = registry.run("double", &arguments, limits(2, 3, 1)).unwrap();
    assert_eq!(
        first,
        TaskOutcome {
            value: TaskValue::Number(42),
            work_used: 3,
        }
    );
    assert_eq!(first, second);
}

#[test]
fn work_budget_counts_calls_and_explicit_units_without_partial_charge() {
    let mut registry = TaskRegistry::new();
    registry
        .register(definition("work", vec![], TaskKind::Number, |context| {
            context.charge_work(2)?;
            context.charge_work(1)?;
            Ok(TaskValue::Number(5))
        }))
        .unwrap();

    assert_eq!(
        registry
            .run("work", &[], limits(1, 4, 0))
            .unwrap()
            .work_used,
        4
    );
    assert_eq!(
        registry.run("work", &[], limits(1, 3, 0)),
        Err(TaskError::WorkLimitExceeded {
            limit: 3,
            used: 3,
            requested: 1,
        })
    );
}

#[test]
fn a_failed_nested_call_discards_its_locals_and_preserves_the_callers() {
    let mut registry = TaskRegistry::new();
    registry
        .register(definition("fails", vec![], TaskKind::Number, |context| {
            context.set_local("private", TaskValue::Number(99))?;
            context.charge_work(100)?;
            Ok(TaskValue::Number(0))
        }))
        .unwrap();
    registry
        .register(definition("caller", vec![], TaskKind::Number, |context| {
            context.set_local("saved", TaskValue::Number(17))?;
            assert!(matches!(
                context.call("fails", &[]),
                Err(TaskError::WorkLimitExceeded { .. })
            ));
            assert_eq!(
                context.local("private"),
                Err(TaskError::UnknownBinding {
                    name: "private".into()
                })
            );
            Ok(context.local("saved")?.clone())
        }))
        .unwrap();

    let outcome = registry.run("caller", &[], limits(2, 3, 1)).unwrap();
    assert_eq!(outcome.value, TaskValue::Number(17));
    assert_eq!(outcome.work_used, 2);
}

#[test]
fn a_return_kind_mismatch_fails_without_changing_the_callers_locals() {
    let mut registry = TaskRegistry::new();
    registry
        .register(definition("wrong", vec![], TaskKind::Number, |_| {
            Ok(TaskValue::text("not a number"))
        }))
        .unwrap();
    registry
        .register(definition("caller", vec![], TaskKind::Number, |context| {
            context.set_local("saved", TaskValue::Number(8))?;
            assert!(matches!(
                context.call("wrong", &[]),
                Err(TaskError::ReturnType { .. })
            ));
            Ok(context.local("saved")?.clone())
        }))
        .unwrap();

    assert_eq!(
        registry.run("caller", &[], limits(2, 4, 1)).unwrap().value,
        TaskValue::Number(8)
    );
}

#[test]
fn each_frame_enforces_its_value_limit() {
    let mut registry = TaskRegistry::new();
    registry
        .register(definition(
            "two_locals",
            vec![],
            TaskKind::Number,
            |context| {
                context.set_local("first", TaskValue::Number(1))?;
                context.set_local("second", TaskValue::Number(2))?;
                Ok(TaskValue::Number(3))
            },
        ))
        .unwrap();

    assert_eq!(
        registry.run("two_locals", &[], limits(1, 2, 1)),
        Err(TaskError::TooManyValues { limit: 1 })
    );
}
