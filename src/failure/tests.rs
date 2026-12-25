//! Tests for the structured failure foundation.
//!
//! Everything here is in-memory: a small `State` type stands in for the
//! engine's values, and no test reaches a file, shell, network, secret or
//! FFI boundary.

use super::*;

/// A stand-in for the engine's per-run values and external-effect ledger.
#[derive(Clone, Debug, PartialEq)]
struct State {
    total: i64,
    moved: Vec<&'static str>,
}

impl State {
    const fn new() -> Self {
        Self {
            total: 0,
            moved: Vec::new(),
        }
    }
}

/// A catchable value failure at a line, for a step that mutated state first.
fn too_large(line: u32) -> Failure {
    Failure::at(line, Reason::ValueTooLarge)
}

// --- Failure classes and catchability -----------------------------------

#[test]
fn recoverable_reasons_are_catchable() {
    let reasons = [
        Reason::ValueTooLarge,
        Reason::ClosedInput,
        Reason::InvalidNumberAnswer,
        Reason::MissingItem,
        Reason::WebsiteUnreachable,
        Reason::FileMissing,
    ];
    for reason in reasons {
        assert_eq!(reason.class(), FailureClass::Recoverable);
        assert!(reason.catchable(), "{reason:?} should be catchable");
        assert!(!Failure::at(1, reason).is_fatal());
    }
}

#[test]
fn fatal_reasons_never_catchable() {
    for reason in [
        Reason::StepBudgetExhausted,
        Reason::OutputBudgetExhausted,
        Reason::OutOfMemory,
    ] {
        assert_eq!(reason.class(), FailureClass::Fatal);
        assert!(!reason.catchable(), "{reason:?} must not be catchable");
        assert!(Failure::at(1, reason).is_fatal());
    }
}

#[test]
fn malformed_reasons_are_check_time_and_uncatchable() {
    for reason in [
        Reason::UnclosedBlock,
        Reason::UnknownName,
        Reason::BadSyntax,
    ] {
        assert_eq!(reason.class(), FailureClass::Malformed);
        assert!(!reason.catchable(), "{reason:?} is caught at check time");
        assert!(Failure::at(1, reason).is_fatal());
    }
}

#[test]
fn denied_splits_by_subcase() {
    // A first-run refusal stops the run: a `try` cannot catch it.
    assert_eq!(Reason::PermissionNotGranted.class(), FailureClass::Denied);
    assert!(!Reason::PermissionNotGranted.catchable());
    assert!(Failure::at(1, Reason::PermissionNotGranted).is_fatal());
    // A risky-step "no" is an ordinary skippable failure.
    assert_eq!(Reason::RiskyStepRefused.class(), FailureClass::Denied);
    assert!(Reason::RiskyStepRefused.catchable());
    assert!(!Failure::at(1, Reason::RiskyStepRefused).is_fatal());
}

// --- Deterministic messages --------------------------------------------

#[test]
fn messages_are_deterministic_and_named() {
    let failure = Failure::at(6, Reason::MissingItem);
    assert_eq!(
        failure.message(),
        "Line 6: That item is not in the list, so nothing was removed."
    );
    // Two failures with the same line and reason read the same.
    assert_eq!(
        failure.message(),
        Failure::at(6, Reason::MissingItem).message()
    );
    // No line means no "Line" prefix.
    assert_eq!(
        Failure::at(0, Reason::StepBudgetExhausted).message(),
        "This run reached its step limit. Try fewer repeats."
    );
}

#[test]
fn every_reason_has_a_unique_fixed_why() {
    // The module promises one exact wording per cause; assert each variant
    // maps to a distinct, non-empty sentence.
    let all = [
        Reason::ValueTooLarge,
        Reason::ClosedInput,
        Reason::InvalidNumberAnswer,
        Reason::MissingItem,
        Reason::WebsiteUnreachable,
        Reason::FileMissing,
        Reason::StepBudgetExhausted,
        Reason::OutputBudgetExhausted,
        Reason::OutOfMemory,
        Reason::UnclosedBlock,
        Reason::UnknownName,
        Reason::BadSyntax,
        Reason::PermissionNotGranted,
        Reason::RiskyStepRefused,
    ];
    for reason in &all {
        assert!(!reason.why().is_empty());
        for other in &all {
            if !std::ptr::eq(reason, other) {
                assert_ne!(
                    reason.why(),
                    other.why(),
                    "{reason:?} and {other:?} must not share wording"
                );
            }
        }
    }
}

// --- Checked limits ------------------------------------------------------

#[test]
fn step_budget_refuses_at_the_limit() {
    let mut budget = StepBudget::new(3);
    assert!(!budget.exhausted());
    for _ in 0..3 {
        assert!(budget.charge().is_ok());
    }
    assert_eq!(budget.used(), 3);
    assert!(budget.exhausted());
    // The fourth charge is refused and reports the fatal cause.
    let err = budget.charge().unwrap_err();
    assert_eq!(err.reason, Reason::StepBudgetExhausted);
    assert!(err.is_fatal());
    // Refusing did not move the counter.
    assert_eq!(budget.used(), 3);
}

#[test]
fn step_budget_zero_refuses_immediately() {
    let mut budget = StepBudget::new(0);
    let err = budget.charge().unwrap_err();
    assert_eq!(err.reason, Reason::StepBudgetExhausted);
    assert_eq!(budget.used(), 0);
}

#[test]
fn checked_arithmetic_reports_overflow_not_wrap() {
    assert_eq!(checked_add(1, 2, 3).unwrap(), 5);
    assert!(checked_add(1, i64::MAX, 1).is_err());
    assert!(checked_add(1, i64::MAX, 1).unwrap_err().reason == Reason::ValueTooLarge);
    assert!(checked_sub(1, i64::MIN, 1).is_err());
    assert!(checked_mul(1, i64::MAX, 2).is_err());
    // A failure names the line it overflowed on.
    assert_eq!(checked_add(9, i64::MAX, 1).unwrap_err().line, 9);
}

// --- run_step: atomic all-or-nothing steps -----------------------------

#[test]
fn a_failing_step_leaves_state_unchanged() {
    let mut context = RunContext::new();
    let mut state = State::new();
    // Complete two steps so there is something to preserve.
    run_step(&mut context, 1, &mut state, |s| {
        s.total += 1;
        Ok(())
    })
    .unwrap();
    run_step(&mut context, 2, &mut state, |s| {
        s.total += 1;
        Ok(())
    })
    .unwrap();
    assert_eq!(state.total, 2);
    assert_eq!(context.completed(), &[1, 2]);
    // A step that mutates and then fails must leave no trace.
    let err = run_step(&mut context, 3, &mut state, |s| {
        s.total += 100; // partial change
        Err(too_large(3))
    });
    assert!(err.is_err());
    assert_eq!(state.total, 2, "the failed step's partial change is undone");
    assert_eq!(
        context.completed(),
        &[1, 2],
        "the failed step is not recorded as completed"
    );
}

#[test]
fn a_successful_step_persists_and_is_recorded() {
    let mut context = RunContext::new();
    let mut state = State::new();
    run_step(&mut context, 4, &mut state, |s| {
        s.moved.push("cat.jpg");
        Ok(())
    })
    .unwrap();
    assert_eq!(state.moved, vec!["cat.jpg"]);
    assert_eq!(context.completed(), &[4]);
}

// --- run_try: catch, skip, propagate ------------------------------------

#[test]
fn a_catchable_failure_runs_the_handler_once_and_skips_the_rest() {
    let mut context = RunContext::new();
    let mut state = State::new();
    let mut step_after_ran = false;
    let result = run_try(
        &mut context,
        &mut state,
        |ctx, st| {
            // Step 1 succeeds and stays done.
            run_step(ctx, 1, st, |s| {
                s.total += 1;
                Ok(())
            })?;
            // Step 2 mutates then fails (catchable).
            run_step(ctx, 2, st, |s| {
                s.total += 500;
                Err(too_large(2))
            })?;
            // Step 3 must be skipped: the block stopped at step 2.
            step_after_ran = true;
            run_step(ctx, 3, st, |s| {
                s.total += 1;
                Ok(())
            })
        },
        |failure, _, _| {
            assert_eq!(failure.line, 2);
            assert_eq!(failure.reason, Reason::ValueTooLarge);
        },
    );
    assert_eq!(result, Ok(TryResult::Recovered(too_large(2))));
    // The completed step persists; the failing step's partial change is gone.
    assert_eq!(state.total, 1);
    assert!(
        !step_after_ran,
        "the rest of the block is skipped, not retried"
    );
    assert_eq!(context.completed(), &[1]);
    assert_eq!(context.handlers_run(), 1, "the handler ran exactly once");
}

#[test]
fn a_fatal_failure_skips_the_handler_and_propagates() {
    let mut context = RunContext::new();
    let mut state = State::new();
    run_step(&mut context, 1, &mut state, |s| {
        s.total += 1;
        Ok(())
    })
    .unwrap();
    let budget_failure = Failure::at(2, Reason::StepBudgetExhausted);
    let result = run_try(
        &mut context,
        &mut state,
        |ctx, st| {
            // The body drives a step that exhausts the host step budget.
            run_step(ctx, 2, st, |_s| Err(budget_failure))
        },
        |_failure, _ctx, _st| {
            panic!("a fatal failure must not reach the handler");
        },
    );
    assert_eq!(result, Err(budget_failure));
    assert_eq!(
        context.handlers_run(),
        0,
        "no handler ran for a fatal failure"
    );
    assert_eq!(context.completed(), &[1]);
}

#[test]
fn a_malformed_failure_is_never_caught() {
    let mut context = RunContext::new();
    let mut state = State::new();
    let err = Failure::at(5, Reason::UnclosedBlock);
    let result = run_try(
        &mut context,
        &mut state,
        |_ctx, _st| Err(err),
        |_f, _c, _s| {
            panic!("a malformed program must not reach the handler");
        },
    );
    assert_eq!(result, Err(err));
    assert_eq!(context.handlers_run(), 0);
}

// --- Nested failure propagation -----------------------------------------

#[test]
fn a_fatal_failure_inside_a_nested_try_propagates_out() {
    let mut context = RunContext::new();
    let mut state = State::new();
    let fatal = Failure::at(11, Reason::StepBudgetExhausted);
    let result = run_try(
        &mut context,
        &mut state,
        |ctx, st| {
            // A nested try whose body hits a fatal failure.
            let _nested = run_try(
                ctx,
                st,
                |inner_ctx, inner_st| {
                    run_step(inner_ctx, 10, inner_st, |s| {
                        s.total += 1;
                        Ok(())
                    })?;
                    // The nested failing step is fatal.
                    run_step(inner_ctx, 11, inner_st, |s| {
                        s.total += 5;
                        Err(fatal)
                    })
                },
                |_f, _c, _s| {
                    panic!("the nested handler must not run for a fatal failure");
                },
            )?;
            Ok(())
        },
        |_f, _c, _s| {
            panic!("the outer handler must not run for a fatal failure");
        },
    );
    assert_eq!(result, Err(fatal));
    assert_eq!(
        context.handlers_run(),
        0,
        "no handler at any level runs for a fatal failure"
    );
}

#[test]
fn a_catchable_failure_inside_a_nested_try_recovers_inwards() {
    let mut context = RunContext::new();
    let mut state = State::new();
    let result = run_try(
        &mut context,
        &mut state,
        |ctx, st| {
            // A nested try catches a catchable failure and recovers; the outer
            // body carries on afterwards.
            let nested = run_try(
                ctx,
                st,
                |inner_ctx, inner_st| {
                    run_step(inner_ctx, 10, inner_st, |s| {
                        s.total += 1;
                        Ok(())
                    })?;
                    run_step(inner_ctx, 11, inner_st, |s| {
                        s.total += 5;
                        Err(too_large(11))
                    })
                },
                |failure, _ctx, _st| {
                    assert_eq!(failure.line, 11);
                },
            )?;
            // The nested try recovered; from the outer body's view the block is
            // done, so continue.
            assert_eq!(nested, TryResult::Recovered(too_large(11)));
            // After the nested try recovered, the outer block continues.
            run_step(ctx, 12, st, |s| {
                s.total += 1;
                Ok(())
            })
        },
        |_f, _c, _s| {
            panic!("the outer handler must not run; the nested try recovered");
        },
    );
    assert_eq!(result, Ok(TryResult::Completed));
    assert_eq!(
        state.total, 2,
        "step 10 and step 12 stayed; the failed step 11 was undone"
    );
    assert_eq!(context.handlers_run(), 1, "only the nested handler ran");
}

// --- A handler itself may drive a nested try (a handler runs at most once
// per failure, but a handler that opens its own block is a different block)

#[test]
fn a_handler_opening_its_own_try_runs_that_handler_once() {
    let mut context = RunContext::new();
    let mut state = State::new();
    let result = run_try(
        &mut context,
        &mut state,
        |_ctx, _st| Err(too_large(1)),
        |failure, ctx, st| {
            // The outer handler opens a second, nested try. That nested try
            // completes one step and then hits a catchable failure of its own,
            // so its handler also runs.
            assert_eq!(failure.line, 1);
            let nested = run_try(
                ctx,
                st,
                |inner_ctx, inner_st| {
                    // This step succeeds and stays done.
                    run_step(inner_ctx, 2, inner_st, |s| {
                        s.total += 1;
                        Ok(())
                    })?;
                    // This step fails (catchable) and rolls back.
                    run_step(inner_ctx, 3, inner_st, |s| {
                        s.total += 1;
                        Err(too_large(3))
                    })
                },
                |nested_failure, _c, _s| {
                    assert_eq!(nested_failure.line, 3);
                },
            );
            assert_eq!(nested, Ok(TryResult::Recovered(too_large(3))));
        },
    );
    assert_eq!(result, Ok(TryResult::Recovered(too_large(1))));
    assert_eq!(
        context.handlers_run(),
        2,
        "the outer and the nested handlers each ran once"
    );
    assert_eq!(
        state.total, 1,
        "the nested completed step persisted, its failure rolled back"
    );
}

// --- Persistent state across a recovered run ----------------------------

#[test]
fn completed_steps_survive_a_later_recovery() {
    let mut context = RunContext::new();
    let mut state = State::new();
    // First block: two moves complete, then a risky step is refused.
    let refused = Failure::at(3, Reason::RiskyStepRefused);
    let first = run_try(
        &mut context,
        &mut state,
        |ctx, st| {
            run_step(ctx, 1, st, |s| {
                s.moved.push("a.jpg");
                Ok(())
            })?;
            run_step(ctx, 2, st, |s| {
                s.moved.push("b.jpg");
                Ok(())
            })?;
            // The person answered no to the third risky move.
            run_step(ctx, 3, st, |_s| Err(refused))
        },
        |_f, _c, _s| {},
    );
    assert_eq!(first, Ok(TryResult::Recovered(refused)));
    // The two completed moves persist across the recovery.
    assert_eq!(state.moved, vec!["a.jpg", "b.jpg"]);
    assert_eq!(context.completed(), &[1, 2]);
}
