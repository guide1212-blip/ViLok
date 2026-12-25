use super::*;

fn text(value: &str) -> RecordValue {
    RecordValue::text(value).expect("valid text")
}

#[test]
fn field_names_have_checked_boundaries() {
    let limits = RecordLimits::new(4, 64, 3);
    assert_eq!(
        Record::field("", text("x")).unwrap_err(),
        RecordError::EmptyFieldName
    );
    let mut record = Record::flexible(limits, &RecordRunBudget::new());
    assert_eq!(
        record.set_field("abcd", text("x")),
        Err(RecordError::FieldNameTooLong { limit: 3 })
    );
    assert_eq!(
        record.set_field("a\nb", text("x")),
        Err(RecordError::InvalidText)
    );
    assert_eq!(record.len(), 0);
}

#[test]
fn fixed_schema_rejects_duplicates_and_unknown_fields() {
    let duplicate = [
        FieldSpec::new("name", FieldKind::Text),
        FieldSpec::new("name", FieldKind::Text),
    ];
    assert_eq!(
        RecordSchema::new(&duplicate),
        Err(RecordError::DuplicateField {
            name: "name".into()
        })
    );

    let schema = RecordSchema::new(&[
        FieldSpec::new("amount", FieldKind::Decimal),
        FieldSpec::new("name", FieldKind::Text),
    ])
    .unwrap();
    let mut record = Record::fixed(schema, RecordLimits::default(), &RecordRunBudget::new());
    assert_eq!(
        record.set_field("other", text("x")),
        Err(RecordError::UnknownField {
            name: "other".into()
        })
    );
    assert_eq!(record.len(), 0);
}

#[test]
fn fixed_schema_rejects_wrong_types_without_mutation() {
    let schema = RecordSchema::new(&[FieldSpec::new("amount", FieldKind::Decimal)]).unwrap();
    let mut record = Record::fixed(schema, RecordLimits::default(), &RecordRunBudget::new());
    assert_eq!(
        record.set_field("amount", text("12.50")),
        Err(RecordError::TypeMismatch {
            name: "amount".into(),
            expected: FieldKind::Decimal,
            found: FieldKind::Text,
        })
    );
    assert!(record.is_empty());
    assert_eq!(record.len(), 0);
}

#[test]
fn fixed_schema_build_requires_every_field() {
    let schema = RecordSchema::new(&[FieldSpec::new("name", FieldKind::Text)]).unwrap();
    assert_eq!(
        Record::build_fixed(
            schema,
            &[],
            RecordLimits::default(),
            &RecordRunBudget::new()
        ),
        Err(RecordError::MissingField {
            name: "name".into()
        })
    );
}

#[test]
fn build_rejects_duplicate_fields() {
    let first = Record::field("name", text("Ada")).unwrap();
    let second = Record::field("name", text("Grace")).unwrap();
    assert_eq!(
        Record::build_flexible(
            &[first, second],
            RecordLimits::default(),
            &RecordRunBudget::new()
        ),
        Err(RecordError::DuplicateField {
            name: "name".into()
        })
    );
}

#[test]
fn text_values_and_field_names_reject_control_characters() {
    assert_eq!(
        RecordValue::text("two\nlines"),
        Err(RecordError::InvalidText)
    );
}

#[test]
fn field_count_boundary_is_exact() {
    let limits = RecordLimits::new(2, 100, 128);
    let budget = RecordRunBudget::new();
    let mut record = Record::flexible(limits, &budget);
    record.set_field("one", text("1")).unwrap();
    record.set_field("two", text("2")).unwrap();
    assert_eq!(
        record.set_field("three", text("3")),
        Err(RecordError::TooManyFields { limit: 2 })
    );
    assert_eq!(record.len(), 2);
}

#[test]
fn record_text_boundary_counts_names_and_text_values() {
    let limits = RecordLimits::new(10, 8, 128);
    let mut record = Record::flexible(limits, &RecordRunBudget::new());
    record.set_field("ab", text("cd")).unwrap();
    assert_eq!(record.text_bytes(), 4);
    assert_eq!(
        record.set_field("ef", text("ghij")),
        Err(RecordError::RecordTextTooLong { limit: 8 })
    );
    assert_eq!(record.len(), 1);
    assert_eq!(record.text_bytes(), 4);
}

#[test]
fn iteration_is_sorted_by_exact_field_name() {
    let mut record = Record::empty();
    record.set_field("zebra", text("last")).unwrap();
    record.set_field("alpha", text("first")).unwrap();
    record.set_field("middle", text("middle")).unwrap();
    let names: Vec<&str> = record.iter().map(RecordField::name).collect();
    assert_eq!(names, vec!["alpha", "middle", "zebra"]);
}

#[test]
fn snapshot_is_sorted_and_stable() {
    let mut record = Record::empty();
    record.set_field("b", RecordValue::number(2)).unwrap();
    record.set_field("a", text("one")).unwrap();
    let snapshot = record.snapshot().unwrap();
    assert_eq!(snapshot[0].name(), "a");
    assert_eq!(snapshot[1].name(), "b");
    record.set_field("c", RecordValue::boolean(true)).unwrap();
    assert_eq!(snapshot.len(), 2);
}

#[test]
fn atomic_updates_leave_existing_value_and_budget_unchanged() {
    let schema = RecordSchema::new(&[FieldSpec::new("amount", FieldKind::Decimal)]).unwrap();
    let budget = RecordRunBudget::new();
    let mut record = Record::fixed(schema, RecordLimits::default(), &budget);
    let decimal = Decimal::parse("12.50").unwrap();
    record
        .set_field("amount", RecordValue::decimal(decimal))
        .unwrap();
    let before_fields = budget.live_fields();
    let before_text = budget.live_text_bytes();
    assert_eq!(
        record.set_field("amount", text("12.50")),
        Err(RecordError::TypeMismatch {
            name: "amount".into(),
            expected: FieldKind::Decimal,
            found: FieldKind::Text,
        })
    );
    assert_eq!(record.get("amount"), Some(&RecordValue::Decimal(decimal)));
    assert_eq!(budget.live_fields(), before_fields);
    assert_eq!(budget.live_text_bytes(), before_text);
}

#[test]
fn replacing_a_text_field_is_atomic_and_uses_only_the_delta() {
    let budget = RecordRunBudget::new();
    let mut record = Record::empty();
    record.set_field("name", text("Ada")).unwrap();
    let before_fields = budget.live_fields();
    let before_text = budget.live_text_bytes();
    record.set_field("name", text("Grace")).unwrap();
    assert_eq!(budget.live_fields(), before_fields);
    assert_eq!(budget.live_text_bytes(), before_text);
}

#[test]
fn replacing_text_can_fail_at_record_limit_without_mutation() {
    let limits = RecordLimits::new(10, 8, 128);
    let mut record = Record::flexible(limits, &RecordRunBudget::new());
    record.set_field("name", text("Ada")).unwrap();
    assert_eq!(
        record.set_field("name", text("Alexander")),
        Err(RecordError::RecordTextTooLong { limit: 8 })
    );
    assert_eq!(record.get("name"), Some(&text("Ada")));
}

#[test]
fn replacement_can_fail_at_run_text_limit_without_mutation() {
    let limits = RecordLimits::new(10, 100, 128);
    let run_limits = RecordRunLimits::new(10, 8, 100);
    let budget = RecordRunBudget::with_limits(run_limits);
    let mut record = Record::flexible(limits, &budget);
    record.set_field("name", text("Ada")).unwrap();
    assert_eq!(
        record.set_field("name", text("Alexander")),
        Err(RecordError::RunTextTooLong { limit: 8 })
    );
    assert_eq!(record.get("name"), Some(&text("Ada")));
}

#[test]
fn shared_run_accounting_tracks_fields_across_records() {
    let limits = RecordLimits::new(10, 100, 128);
    let run_limits = RecordRunLimits::new(2, 100, 100);
    let budget = RecordRunBudget::with_limits(run_limits);
    let mut left = Record::flexible(limits, &budget);
    let mut right = Record::flexible(limits, &budget);
    left.set_field("left", text("L")).unwrap();
    right.set_field("right", text("R")).unwrap();
    assert_eq!(budget.live_fields(), 2);
    assert_eq!(
        left.set_field("extra", text("X")),
        Err(RecordError::RunTooManyFields { limit: 2 })
    );
    left.clear();
    assert_eq!(budget.live_fields(), 1);
    right.clear();
    assert_eq!(budget.live_fields(), 0);
}

#[test]
fn dropping_records_releases_live_accounting() {
    let limits = RecordLimits::new(10, 100, 128);
    let budget = RecordRunBudget::new();
    {
        let mut record = Record::flexible(limits, &budget);
        record.set_field("a", text("abc")).unwrap();
        assert_eq!(budget.live_fields(), 1);
    }
    assert_eq!(budget.live_fields(), 0);
    assert_eq!(budget.live_text_bytes(), 0);
}

#[test]
fn run_field_boundary_is_exact() {
    let limits = RecordLimits::new(10, 100, 128);
    let budget = RecordRunBudget::with_limits(RecordRunLimits::new(1, 100, 100));
    let mut one = Record::flexible(limits, &budget);
    let mut two = Record::flexible(limits, &budget);
    one.set_field("a", text("A")).unwrap();
    assert_eq!(
        two.set_field("b", text("B")),
        Err(RecordError::RunTooManyFields { limit: 1 })
    );
}

#[test]
fn run_text_boundary_is_exact() {
    let limits = RecordLimits::new(10, 100, 128);
    let budget = RecordRunBudget::with_limits(RecordRunLimits::new(10, 4, 100));
    let mut record = Record::flexible(limits, &budget);
    record.set_field("ab", text("c")).unwrap();
    assert_eq!(record.text_bytes(), 3);
    assert_eq!(
        record.set_field("d", text("ef")),
        Err(RecordError::RunTextTooLong { limit: 4 })
    );
}

#[test]
fn record_step_boundary_and_failed_visits_are_checked() {
    let budget = RecordRunBudget::with_limits(RecordRunLimits::new(100, 100, 2));
    let mut record = Record::flexible(RecordLimits::default(), &budget);
    record.set_field("a", text("A")).unwrap();
    record.set_field("b", text("B")).unwrap();
    record.set_field("c", text("C")).unwrap();
    let result = record.for_each(|_| Ok(()));
    assert_eq!(result, Err(RecordError::TooManySteps { limit: 2 }));
    assert_eq!(budget.steps(), 2);
}

#[test]
fn exact_decimals_keep_canonical_numeric_values() {
    let decimal = Decimal::parse("12.50").unwrap();
    let mut record = Record::empty();
    record
        .set_field("amount", RecordValue::decimal(decimal))
        .unwrap();
    assert_eq!(record.get("amount"), Some(&RecordValue::Decimal(decimal)));
    assert_eq!(Decimal::parse("12.5").unwrap(), decimal);
}

#[test]
fn display_is_deterministic_and_bounded() {
    let mut record = Record::empty();
    record.set_field("name", text("Ada")).unwrap();
    record
        .set_field(
            "amount",
            RecordValue::decimal(Decimal::parse("12.50").unwrap()),
        )
        .unwrap();
    assert_eq!(
        record.display_within(100).unwrap(),
        "amount=12.5, name=\"Ada\""
    );
    assert_eq!(
        record.display_within(10),
        Err(RecordError::DisplayTooLong { limit: 10 })
    );
}

#[test]
fn equality_compares_fields_and_values_not_layout_cap() {
    let mut left = Record::empty();
    left.set_field("b", text("two")).unwrap();
    left.set_field("a", text("one")).unwrap();
    let mut right = Record::empty();
    right.set_field("a", text("one")).unwrap();
    right.set_field("b", text("two")).unwrap();
    assert_eq!(left, right);
}

#[test]
fn fixed_schema_field_order_is_deterministic() {
    let schema = RecordSchema::new(&[
        FieldSpec::new("zebra", FieldKind::Text),
        FieldSpec::new("alpha", FieldKind::Text),
    ])
    .unwrap();
    let names: Vec<&str> = schema.iter().map(|field| field.name.as_ref()).collect();
    assert_eq!(names, vec!["alpha", "zebra"]);
}

#[test]
fn clear_releases_fields_and_text_for_reuse() {
    let budget = RecordRunBudget::with_limits(RecordRunLimits::new(1, 16, 100));
    let mut record = Record::flexible(RecordLimits::new(10, 100, 128), &budget);
    record.set_field("name", text("Ada")).unwrap();
    assert_eq!(budget.live_fields(), 1);
    record.clear();
    assert_eq!(budget.live_fields(), 0);
    assert_eq!(budget.live_text_bytes(), 0);
    record.set_field("name", text("Grace")).unwrap();
    assert_eq!(budget.live_fields(), 1);
}
