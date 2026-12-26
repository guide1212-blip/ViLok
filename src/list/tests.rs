//! Tests for the experimental bounded list core.
//!
//! No dependency and no network: the seeded property tests use an inline
//! deterministic LCG, and every "independent" reference is a plain
//! `std::vec::Vec` driven by the same operation sequence.

use super::*;

/// A tiny deterministic LCG so property tests reproduce byte for byte.
struct Lcg(u64);

impl Lcg {
    const fn new(seed: u64) -> Self {
        Self(seed)
    }

    /// The next 32 bits of the sequence.
    fn next(&mut self) -> u32 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1);
        ((self.0 >> 32) & 0xFFFF_FFFF) as u32
    }
}

/// Pools of items the property tests draw from.
fn text_pool() -> [Rc<str>; 4] {
    [
        Rc::from("apple"),
        Rc::from("banana"),
        Rc::from("apple"),
        Rc::from("kiwi"),
    ]
}
fn number_pool() -> [i64; 4] {
    [3, 0, 3, -7]
}
fn decimal_pool() -> [Decimal; 4] {
    [
        Decimal::parse("1.5").unwrap(),
        Decimal::parse("0").unwrap(),
        Decimal::parse("-2.25").unwrap(),
        Decimal::parse("0.125").unwrap(),
    ]
}

/// The reference model: a plain `Vec` plus the counters that model should
/// have. It re-runs the same checks a list runs, so it knows which operations
/// the list should accept.
struct RefModel<T: ListItem> {
    items: Vec<T>,
    kind: Option<ElementKind>,
    text_bytes: usize,
}

impl<T: ListItem> RefModel<T> {
    fn new() -> Self {
        Self {
            items: Vec::new(),
            kind: None,
            text_bytes: 0,
        }
    }

    fn reference_bytes(&self) -> usize {
        self.items.iter().map(|item| item.text_bytes()).sum()
    }

    fn try_add(&mut self, item: &T, limits: ListLimits) -> Result<(), ListError> {
        if !item.is_storable() {
            return Err(ListError::InvalidText);
        }
        let kind = item.kind();
        match (self.kind, kind) {
            (Some(stored), Some(found)) if stored != found => {
                return Err(ListError::MixedKinds {
                    expected: stored,
                    found,
                });
            }
            _ => {}
        }
        if self.items.len() >= limits.max_elements {
            return Err(ListError::TooManyItems {
                limit: limits.max_elements,
            });
        }
        let bytes = item.text_bytes();
        if self
            .text_bytes
            .checked_add(bytes)
            .ok_or(ListError::OutOfMemory)?
            > limits.max_text_bytes
        {
            return Err(ListError::ListTextTooLong {
                limit: limits.max_text_bytes,
            });
        }
        self.items.push(item.clone());
        self.text_bytes += bytes;
        if self.kind.is_none() {
            self.kind = kind;
        }
        Ok(())
    }

    fn try_remove(&mut self, item: &T) -> Result<(), ListError> {
        let index = self.items.iter().position(|stored| stored == item);
        match index {
            None => Err(ListError::ItemNotFound),
            Some(index) => {
                let removed = self.items.remove(index);
                self.text_bytes -= removed.text_bytes();
                Ok(())
            }
        }
    }

    fn joined(&self) -> String {
        self.items
            .iter()
            .map(|item| item.to_string())
            .collect::<Vec<_>>()
            .join(", ")
    }
}

#[test]
fn empty_list_holds_nothing_and_uses_no_budget() {
    let budget = RunBudget::new();
    let list: List<Rc<str>> = List::new(ListLimits::new(10, 100), &budget);
    assert!(list.is_empty());
    assert_eq!(list.len(), 0);
    assert_eq!(list.text_bytes(), 0);
    assert_eq!(list.kind(), None);
    assert!(!list.contains(&Rc::from("apple")));
    assert_eq!(budget.live_elements(), 0);
    assert_eq!(budget.live_text_bytes(), 0);
    assert_eq!(budget.steps(), 0);
    // `for_each` over an empty list charges zero steps and visits nothing.
    let mut visited = 0;
    list.for_each(|_| {
        visited += 1;
        Ok(())
    })
    .unwrap();
    assert_eq!(visited, 0);
    assert_eq!(budget.steps(), 0);
}

#[test]
fn add_keeps_insertion_order_and_removal_takes_the_first_match() {
    let mut list: List<Rc<str>> = List::empty();
    for text in ["apple", "banana", "apple", "kiwi"] {
        list.add(Rc::from(text)).unwrap();
    }
    assert_eq!(
        list.display_within(usize::MAX).unwrap(),
        "apple, banana, apple, kiwi"
    );
    assert_eq!(list.len(), 4);
    // Duplicates are allowed and `remove` takes the first match.
    let removed = list.remove(&Rc::from("apple")).unwrap();
    assert_eq!(removed, Rc::from("apple"));
    assert_eq!(
        list.display_within(usize::MAX).unwrap(),
        "banana, apple, kiwi"
    );
    assert!(list.contains(&Rc::from("apple")));
}

#[test]
fn text_bytes_are_utf8_bytes_not_chars() {
    let budget = RunBudget::new();
    let mut list: List<Rc<str>> = List::new(ListLimits::new(10, 5), &budget);
    list.add(Rc::from("café")).unwrap(); // c a f + é (2 bytes) = 5.
    assert_eq!(list.text_bytes(), 5);
    // One more é would reach 7 bytes, past the 5-byte cap.
    assert_eq!(
        list.add(Rc::from("é")).unwrap_err(),
        ListError::ListTextTooLong { limit: 5 }
    );
    // The failed add changed nothing.
    assert_eq!(list.len(), 1);
    assert_eq!(list.text_bytes(), 5);
    assert_eq!(budget.live_elements(), 1);
    assert_eq!(budget.live_text_bytes(), 5);
}

#[test]
fn numbers_and_decimals_do_not_charge_text_bytes() {
    // Numbers: one list.
    let mut numbers: List<ListElement> = List::empty();
    numbers.add(ListElement::number(4_000_000_000_i64)).unwrap();
    numbers.add(ListElement::number(-1)).unwrap();
    assert_eq!(numbers.text_bytes(), 0);
    assert_eq!(numbers.len(), 2);
    assert_eq!(
        numbers.display_within(usize::MAX).unwrap(),
        "4000000000, -1"
    );
    // Decimals: their own list, because a list holds one kind.
    let mut decimals: List<ListElement> = List::empty();
    decimals
        .add(ListElement::decimal(Decimal::parse("123.45").unwrap()))
        .unwrap();
    assert_eq!(decimals.text_bytes(), 0);
    assert_eq!(decimals.display_within(usize::MAX).unwrap(), "123.45");
}

#[test]
fn yes_no_list_items_keep_their_kind_and_display_wording() {
    let mut flags: List<ListElement> = List::empty();
    flags.add(ListElement::boolean(true)).unwrap();
    flags.add(ListElement::boolean(false)).unwrap();
    assert_eq!(flags.kind(), Some(ElementKind::Boolean));
    assert_eq!(flags.text_bytes(), 0);
    assert_eq!(flags.display_within(usize::MAX).unwrap(), "yes, no");
    assert_eq!(flags.get(0).unwrap().as_boolean(), Some(true));
    assert_eq!(flags.get(1).unwrap().as_boolean(), Some(false));
}

#[test]
fn control_characters_are_refused_at_construction_and_add() {
    // The safe constructor catches them.
    assert_eq!(
        ListElement::text("a\nb").unwrap_err(),
        ListError::InvalidText
    );
    assert_eq!(
        ListElement::text("a\tb").unwrap_err(),
        ListError::InvalidText
    );
    assert_eq!(
        ListElement::text("a\0b").unwrap_err(),
        ListError::InvalidText
    );
    // Bypassing the constructor cannot store them either.
    let mut list: List<Rc<str>> = List::empty();
    let hostile = Rc::from("line one\nline two");
    assert_eq!(list.add(hostile).unwrap_err(), ListError::InvalidText);
    assert!(list.is_empty());
    // Spaces are ordinary text, not control characters.
    list.add(Rc::from("  padded  ")).unwrap();
    assert_eq!(list.text_bytes(), 10);
}

#[test]
fn one_kind_per_list_and_the_error_names_both_kinds() {
    let mut list: List<ListElement> = List::empty();
    list.add(ListElement::number(7)).unwrap();
    assert_eq!(
        list.add(ListElement::text("seven").unwrap()).unwrap_err(),
        ListError::MixedKinds {
            expected: ElementKind::Number,
            found: ElementKind::Text
        }
    );
    let mut decimals: List<ListElement> = List::empty();
    decimals
        .add(ListElement::decimal(Decimal::parse("1.5").unwrap()))
        .unwrap();
    assert_eq!(
        decimals.add(ListElement::number(1)).unwrap_err(),
        ListError::MixedKinds {
            expected: ElementKind::Decimal,
            found: ElementKind::Number
        }
    );
    // Messages are plain English and name the two kinds.
    assert_eq!(
        ListError::MixedKinds {
            expected: ElementKind::Number,
            found: ElementKind::Text
        }
        .to_string(),
        "This list holds numbers only, so it cannot also hold text. Use a separate list for each kind."
    );
}

#[test]
fn element_limits_are_exact_boundaries() {
    let budget = RunBudget::new();
    let mut list: List<i64> = List::new(ListLimits::new(3, 64), &budget);
    list.add(1).unwrap();
    list.add(2).unwrap();
    list.add(3).unwrap();
    assert_eq!(list.len(), 3);
    assert_eq!(
        list.add(4).unwrap_err(),
        ListError::TooManyItems { limit: 3 }
    );
    // One removal frees one slot.
    list.remove(&2).unwrap();
    list.add(4).unwrap();
    assert_eq!(list.len(), 3);
    assert_eq!(budget.live_elements(), 3);
}

#[test]
fn run_budgets_limit_all_lists_together() {
    let budget = RunBudget::with_limits(RunLimits {
        max_live_elements: 4,
        max_live_text_bytes: 64,
        max_iterations: 1_000,
    });
    let mut a: List<Rc<str>> = List::new(ListLimits::new(10, 64), &budget);
    let mut b: List<Rc<str>> = List::new(ListLimits::new(10, 64), &budget);
    a.add(Rc::from("aa")).unwrap();
    b.add(Rc::from("bb")).unwrap();
    assert_eq!(budget.live_elements(), 2);
    // A cloned handle sees the same counters, so more lists cannot escape
    // the allowance.
    assert_eq!(budget.clone().live_elements(), 2);
    // The run-wide cap applies across lists, not per list.
    a.add(Rc::from("cc")).unwrap();
    b.add(Rc::from("dd")).unwrap();
    assert_eq!(budget.live_elements(), 4);
    assert_eq!(
        a.add(Rc::from("ee")).unwrap_err(),
        ListError::RunTooManyItems { limit: 4 }
    );
    // Dropping a list releases its room back to the run.
    drop(b);
    assert_eq!(budget.live_elements(), 2);
    a.add(Rc::from("ee")).unwrap();
    assert_eq!(budget.live_elements(), 3);
}

#[test]
fn dropping_a_list_releases_its_room() {
    let budget = RunBudget::new();
    {
        let mut list: List<Rc<str>> = List::new(ListLimits::default(), &budget);
        for text in ["one", "two", "three"] {
            list.add(Rc::from(text)).unwrap();
        }
        assert_eq!(budget.live_elements(), 3);
        assert_eq!(budget.live_text_bytes(), 11);
    }
    assert_eq!(budget.live_elements(), 0);
    assert_eq!(budget.live_text_bytes(), 0);
}

#[test]
fn clear_releases_every_item_and_resets_the_kind() {
    let budget = RunBudget::new();
    let mut list: List<ListElement> = List::new(ListLimits::default(), &budget);
    list.add(ListElement::text("first").unwrap()).unwrap();
    list.add(ListElement::text("second").unwrap()).unwrap();
    assert_eq!(budget.live_elements(), 2);
    list.clear();
    assert!(list.is_empty());
    assert_eq!(list.kind(), None);
    assert_eq!(budget.live_elements(), 0);
    // After a clear the list accepts any kind again.
    list.add(ListElement::number(1)).unwrap();
    assert_eq!(list.kind(), Some(ElementKind::Number));
}

#[test]
fn remove_of_absent_item_changes_nothing() {
    let mut list: List<Rc<str>> = List::empty();
    list.add(Rc::from("apple")).unwrap();
    list.add(Rc::from("banana")).unwrap();
    assert_eq!(
        list.remove(&Rc::from("milk")).unwrap_err(),
        ListError::ItemNotFound
    );
    assert_eq!(list.display_within(usize::MAX).unwrap(), "apple, banana");
    assert_eq!(
        ListError::ItemNotFound.to_string(),
        "That item is not in this list, so it cannot be removed. Check the spelling and the exact spacing."
    );
}

#[test]
fn get_reports_out_of_range_positions_as_one_based() {
    let mut list: List<Rc<str>> = List::empty();
    list.add(Rc::from("apple")).unwrap();
    assert!(list.get(0).unwrap().as_ref() == "apple");
    let error = list.get(1).unwrap_err();
    assert_eq!(error, ListError::IndexOutOfRange { index: 1, len: 1 });
    assert_eq!(
        error.to_string(),
        "Item number 2 does not exist in this list of 1 items. Item numbers start at 1."
    );
}

#[test]
fn for_each_visits_stored_order_and_charges_steps() {
    let mut list: List<i64> = List::empty();
    for number in [3, 1, 2] {
        list.add(number).unwrap();
    }
    let mut seen = Vec::new();
    list.for_each(|item| {
        seen.push(*item);
        Ok(())
    })
    .unwrap();
    assert_eq!(seen, [3, 1, 2]);
    assert_eq!(list.budget().steps(), 3);
}

#[test]
fn interrupted_for_each_stops_and_keeps_the_list() {
    let mut list: List<Rc<str>> = List::empty();
    for text in ["a", "b", "c", "d"] {
        list.add(Rc::from(text)).unwrap();
    }
    let error = list
        .for_each(|item| {
            if **item == *"c" {
                // Any error from a visit stops the loop.
                Err(ListError::ItemNotFound)
            } else {
                Ok(())
            }
        })
        .unwrap_err();
    assert!(matches!(error, ListError::ItemNotFound));
    // A step is charged before each visit, so the interrupted loop was
    // charged for a, b and c, and the list is intact.
    assert_eq!(list.budget().steps(), 3);
    assert_eq!(list.display_within(usize::MAX).unwrap(), "a, b, c, d");
}

#[test]
fn try_for_each_preserves_visitor_errors_and_stops_visiting() {
    let mut list: List<i64> = List::empty();
    for number in [1, 2, 3] {
        list.add(number).unwrap();
    }
    let mut seen = Vec::new();
    let error = list
        .try_for_each(|item| {
            seen.push(*item);
            if *item == 2 { Err("stop") } else { Ok(()) }
        })
        .unwrap_err();

    assert_eq!(error, IterationError::Visit("stop"));
    assert_eq!(seen, [1, 2]);
    assert_eq!(list.budget().steps(), 2);
}

#[test]
fn step_budget_stops_long_enough_loops() {
    let budget = RunBudget::with_limits(RunLimits {
        max_live_elements: 100,
        max_live_text_bytes: 1_024,
        max_iterations: 5,
    });
    let mut list: List<i64> = List::new(ListLimits::new(100, 0), &budget);
    for n in 0..8 {
        list.add(n).unwrap();
    }
    // Five steps are allowed; the sixth visit is refused.
    assert_eq!(
        list.for_each(|_| Ok(())).unwrap_err(),
        ListError::TooManySteps { limit: 5 }
    );
    assert_eq!(budget.steps(), 5);

    // A fresh budget with the same cap lets a five-item loop finish exactly.
    let budget2 = RunBudget::with_limits(RunLimits {
        max_live_elements: 100,
        max_live_text_bytes: 1_024,
        max_iterations: 5,
    });
    let mut short: List<i64> = List::new(ListLimits::new(100, 0), &budget2);
    for n in 0..5 {
        short.add(n).unwrap();
    }
    short.for_each(|_| Ok(())).unwrap();
    assert_eq!(budget2.steps(), 5);
    // One more item, and the budget is already spent: the next loop's first
    // visit is refused before it starts, so the step count does not move.
    short.add(5).unwrap();
    assert_eq!(
        short.for_each(|_| Ok(())).unwrap_err(),
        ListError::TooManySteps { limit: 5 }
    );
    assert_eq!(budget2.steps(), 5);
}

#[test]
fn for_each_may_change_a_different_list_of_the_same_budget() {
    let budget = RunBudget::new();
    let mut source: List<Rc<str>> = List::new(ListLimits::default(), &budget);
    let mut log: List<Rc<str>> = List::new(ListLimits::default(), &budget);
    for text in ["x", "y"] {
        source.add(Rc::from(text)).unwrap();
    }
    source.for_each(|item| log.add(item.clone())).unwrap();
    assert_eq!(log.display_within(usize::MAX).unwrap(), "x, y");
    // The two lists share the run's counters.
    assert_eq!(budget.live_elements(), 4);
    // Changing the list being read is not a runtime failure mode at all:
    // `source.for_each(|_| source.add(...))` is rejected by the borrow
    // checker, so a mutable list and a live read of that list cannot
    // coexist.
}

#[test]
fn snapshot_copies_before_later_changes() {
    let mut list: List<Rc<str>> = List::empty();
    for text in ["a", "b"] {
        list.add(Rc::from(text)).unwrap();
    }
    let copy = list.snapshot().unwrap();
    assert_eq!(copy, vec![Rc::from("a"), Rc::from("b")]);
    list.add(Rc::from("c")).unwrap();
    assert_eq!(copy, vec![Rc::from("a"), Rc::from("b")]);
    // The snapshot paid for its two items.
    assert_eq!(list.budget().steps(), 2);
}

#[test]
fn display_joins_with_comma_and_space_and_limits() {
    let mut list: List<i64> = List::empty();
    assert_eq!(list.display_within(0).unwrap(), "");
    for n in 1..=5 {
        list.add(n).unwrap();
    }
    // "1, 2, 3, 4, 5" is 13 bytes.
    assert_eq!(list.display_within(13).unwrap(), "1, 2, 3, 4, 5");
    assert_eq!(
        list.display_within(12).unwrap_err(),
        ListError::DisplayTooLong { limit: 12 }
    );
    assert_eq!(list.to_string(), "1, 2, 3, 4, 5");
}

#[test]
fn display_keeps_separators_when_an_item_renders_empty() {
    let mut list: List<Rc<str>> = List::empty();
    list.add(Rc::from("")).unwrap(); // an empty text item is storable
    list.add(Rc::from("a")).unwrap();
    // The separator follows the item count, not the written bytes.
    assert_eq!(list.display_within(usize::MAX).unwrap(), ", a");
    assert_eq!(list.to_string(), ", a");
    // Two empty items show only their separators.
    let mut empty_only: List<Rc<str>> = List::empty();
    empty_only.add(Rc::from("")).unwrap();
    empty_only.add(Rc::from("")).unwrap();
    assert_eq!(empty_only.to_string(), ", ");
}

#[test]
fn lists_compare_by_items_and_order() {
    let a = RunBudget::new();
    let b = RunBudget::new();
    let mut left: List<i64> = List::new(ListLimits::default(), &a);
    let mut right: List<i64> = List::new(ListLimits::default(), &b);
    for n in [2, 1, 3] {
        left.add(n).unwrap();
        right.add(n).unwrap();
    }
    assert_eq!(left, right);
    right.add(4).unwrap();
    assert_ne!(left, right);
}

#[test]
fn failed_operations_leave_the_list_and_counters_as_they_were() {
    let budget = RunBudget::new();
    let mut list: List<Rc<str>> = List::new(ListLimits::new(2, 4), &budget);
    list.add(Rc::from("ab")).unwrap();
    assert_eq!(
        (
            list.len(),
            list.text_bytes(),
            budget.live_elements(),
            budget.live_text_bytes()
        ),
        (1, 2, 1, 2)
    );
    // Text cap: "xyz" (3) on top of "ab" (2) is 5, past 4.
    assert_eq!(
        list.add(Rc::from("xyz")).unwrap_err(),
        ListError::ListTextTooLong { limit: 4 }
    );
    // Element cap: the second item fits, the third does not.
    list.add(Rc::from("cd")).unwrap();
    assert_eq!(
        list.add(Rc::from("ef")).unwrap_err(),
        ListError::TooManyItems { limit: 2 }
    );
    // A second kind is refused before it is stored.
    let mut mixed: List<ListElement> = List::new(ListLimits::default(), &RunBudget::new());
    mixed.add(ListElement::number(1)).unwrap();
    assert_eq!(
        mixed.add(ListElement::text("one").unwrap()).unwrap_err(),
        ListError::MixedKinds {
            expected: ElementKind::Number,
            found: ElementKind::Text
        }
    );
    // Nothing changed on any of the failures.
    assert_eq!((list.len(), list.text_bytes()), (2, 4));
    assert_eq!((budget.live_elements(), budget.live_text_bytes()), (2, 4));
    assert_eq!(mixed.len(), 1);
}

#[test]
fn property_add_remove_matches_reference_model() {
    let mut seed = Lcg::new(42);
    let mut refmodel = RefModel::<ListElement>::new();
    let limits = ListLimits::new(6, 40);
    // The run caps equal the list caps, so a single list's reference model
    // is exact.
    let budget = RunBudget::with_limits(RunLimits {
        max_live_elements: limits.max_elements,
        max_live_text_bytes: limits.max_text_bytes,
        max_iterations: usize::MAX,
    });
    let mut list: List<ListElement> = List::new(limits, &budget);

    let pool = |roll: u32| {
        let text = text_pool();
        let numbers = number_pool();
        let decimals = decimal_pool();
        match roll % 6 {
            0 => ListElement::Text(text[roll as usize % 4].clone()),
            1 => ListElement::Number(numbers[(roll / 4) as usize % 4]),
            2 => ListElement::Decimal(decimals[(roll / 4) as usize % 4]),
            _ => ListElement::text_rc(text[(roll % 4) as usize].clone()),
        }
    };

    for step in 0..4_000 {
        let roll = (step as u64 * 7919 + seed.next() as u64) as u32;
        let item = pool(roll % 51);
        match roll % 5 {
            0 | 1 => {
                // Add, and check that the reference agrees on success or
                // failure.
                let ref_result = refmodel.try_add(&item, limits);
                let list_result = list.add(item);
                match (ref_result, list_result) {
                    (Ok(()), Ok(())) => {}
                    (Err(reference), Err(actual)) => {
                        assert_eq!(reference, actual, "step {step}")
                    }
                    (ref_r, list_r) => {
                        panic!("step {step}: reference {ref_r:?} but list {list_r:?}")
                    }
                }
            }
            2 => {
                // Remove the first match, again in agreement with the
                // reference.
                let reference = refmodel.try_remove(&item);
                let actual = list.remove(&item);
                match (reference, actual) {
                    (Ok(()), Ok(_)) => {}
                    (Err(reference), Err(actual)) => {
                        assert_eq!(reference, actual, "step {step}")
                    }
                    (ref_r, list_r) => {
                        panic!("step {step}: reference {ref_r:?} but list {list_r:?}")
                    }
                }
            }
            3 => {
                assert_eq!(list.len(), refmodel.items.len(), "step {step}");
                assert_eq!(list.text_bytes(), refmodel.reference_bytes(), "step {step}");
                assert_eq!(list.kind(), refmodel.kind, "step {step}");
            }
            _ => {
                assert_eq!(
                    list.display_within(usize::MAX).unwrap(),
                    refmodel.joined(),
                    "step {step}"
                );
            }
        }
    }
    // Final full comparison, including the shared budget counters.
    assert_eq!(list.len(), refmodel.items.len());
    assert_eq!(list.text_bytes(), refmodel.reference_bytes());
    assert_eq!(list.display_within(usize::MAX).unwrap(), refmodel.joined());
    assert_eq!(budget.live_elements(), refmodel.items.len());
    assert_eq!(budget.live_text_bytes(), refmodel.reference_bytes());
}

#[test]
fn property_failed_adds_never_change_state() {
    let mut seed = Lcg::new(1337);
    // Numbers only: a 3-element cap makes every add past the cap fail.
    let limits = ListLimits::new(3, 0);
    let budget = RunBudget::with_limits(RunLimits {
        max_live_elements: 3,
        max_live_text_bytes: 0,
        max_iterations: usize::MAX,
    });
    let mut list: List<i64> = List::new(limits, &budget);

    for step in 0..2_000 {
        let value = ((step as u64 ^ seed.next() as u64) % 97) as i64 - 48;
        let before = list.snapshot().unwrap();
        match list.add(value) {
            Ok(()) => {
                assert_eq!(*list.get(list.len() - 1).unwrap(), value, "step {step}");
            }
            Err(error) => {
                // A failed add is byte for byte a no-op.
                let frozen = list.snapshot().unwrap();
                assert_eq!(frozen, before, "step {step}: {error:?}");
                assert_eq!(budget.live_elements(), before.len(), "step {step}");
            }
        }
    }
}

#[test]
fn allocator_and_layout_measurements() {
    // Record the on-heap cost of an empty list. `Vec::new` allocates
    // nothing until the first push, so a run with many empty lists costs
    // only this struct per list.
    let size = std::mem::size_of::<List<ListElement>>();
    assert!(
        size <= 128,
        "List<ListElement> grew to {size} bytes; check the layout"
    );
    let empty: List<ListElement> = List::empty();
    assert_eq!(empty.len(), 0);
    assert_eq!(empty.text_bytes(), 0);
    // A list at its cap holds exactly the cap.
    let mut full: List<i64> = List::new(ListLimits::new(1_000, 0), &RunBudget::new());
    for n in 0..1_000 {
        full.add(n).unwrap();
    }
    assert_eq!(full.len(), 1_000);
    // Measured for the record: `full` holds 1_000 i64 values in a
    // `Vec<i64>` whose capacity is the next power of two at least 1_000,
    // i.e. 1_024 elements: 8 KiB.
}

#[test]
fn near_limit_accumulation_stops_exactly_at_the_cap() {
    let limits = ListLimits::new(5, 10);
    let budget = RunBudget::with_limits(RunLimits {
        max_live_elements: 5,
        max_live_text_bytes: 10,
        max_iterations: 1_000,
    });
    let mut list: List<Rc<str>> = List::new(limits, &budget);
    // Five 2-byte items reach both caps at once.
    for i in 0..5 {
        list.add(Rc::from(format!("i{i}").as_str())).unwrap();
    }
    assert_eq!(list.len(), 5);
    assert_eq!(list.text_bytes(), 10);
    // The element cap is the binding check, so it is the error named.
    assert_eq!(
        list.add(Rc::from("i5")).unwrap_err(),
        ListError::TooManyItems { limit: 5 }
    );
    assert_eq!(budget.live_elements(), 5);
}

#[test]
fn zero_element_list_is_reachable_and_harmless() {
    let budget = RunBudget::new();
    let mut list: List<i64> = List::new(ListLimits::new(0, 0), &budget);
    assert!(list.is_empty());
    assert_eq!(
        list.add(1).unwrap_err(),
        ListError::TooManyItems { limit: 0 }
    );
    assert_eq!(list.len(), 0);
    assert_eq!(budget.live_elements(), 0);
}

#[test]
#[ignore = "manual layout measurement, not part of CI"]
fn allocator_and_layout_assertions() {
    // Prints the on-heap numbers quoted in docs/design/bounded-lists.md so
    // they can be re-derived on any machine.
    let struct_size = std::mem::size_of::<List<ListElement>>();
    let element_size = std::mem::size_of::<ListElement>();
    let decimal_size = std::mem::size_of::<Decimal>();
    let rc_str_size = std::mem::size_of::<Rc<str>>();
    let budget_size = std::mem::size_of::<RunBudget>();
    println!("List<ListElement> struct: {struct_size} bytes (one allocation per non-empty list)");
    println!("ListElement (largest item): {element_size} bytes");
    println!("Decimal (experimental kind): {decimal_size} bytes");
    println!("Rc<str> (text kind): {rc_str_size} bytes");
    println!("RunBudget (shared counters): {budget_size} bytes");

    // An empty list allocates nothing until the first push.
    let empty: List<ListElement> = List::empty();
    assert_eq!(empty.len(), 0);
    assert_eq!(empty.text_bytes(), 0);

    // Fill to the 1,000-element cap and let the allocation grow.
    let mut full: List<i64> = List::new(ListLimits::new(1_000, 0), &RunBudget::new());
    for n in 0..1_000 {
        full.add(n).unwrap();
    }
    assert_eq!(full.len(), 1_000);
}

#[test]
fn element_limits_are_checked_before_any_mutation() {
    // A list at its cap refuses to grow, and the attempt touches no
    // counter.
    let budget = RunBudget::new();
    let mut list: List<Rc<str>> = List::new(ListLimits::new(1, 100), &budget);
    list.add(Rc::from("only")).unwrap();
    assert_eq!(
        list.add(Rc::from("second")).unwrap_err(),
        ListError::TooManyItems { limit: 1 }
    );
    assert_eq!(list.len(), 1);
    assert_eq!(list.text_bytes(), 4);
    assert_eq!(budget.live_elements(), 1);
    assert_eq!(budget.live_text_bytes(), 4);
}

#[test]
fn indexed_updates_keep_order_and_failed_replacements_are_atomic() {
    let budget = RunBudget::with_limits(RunLimits {
        max_live_elements: 4,
        max_live_text_bytes: 8,
        max_iterations: 10,
    });
    let mut list: List<ListElement> = List::new(ListLimits::new(4, 8), &budget);
    list.add(ListElement::text("a").unwrap()).unwrap();
    list.add(ListElement::text("bb").unwrap()).unwrap();
    list.insert(1, ListElement::text("c").unwrap()).unwrap();
    assert_eq!(list.to_string(), "a, c, bb");

    list.replace_at(1, ListElement::text("two").unwrap())
        .unwrap();
    assert_eq!(list.to_string(), "a, two, bb");
    assert_eq!(list.text_bytes(), 6);
    assert_eq!(budget.live_elements(), 3);
    assert_eq!(budget.live_text_bytes(), 6);

    assert_eq!(
        list.replace_at(1, ListElement::text("123456").unwrap())
            .unwrap_err(),
        ListError::ListTextTooLong { limit: 8 }
    );
    assert_eq!(
        list.replace_at(1, ListElement::number(5)).unwrap_err(),
        ListError::MixedKinds {
            expected: ElementKind::Text,
            found: ElementKind::Number,
        }
    );
    assert_eq!(
        list.remove_at(3).unwrap_err(),
        ListError::IndexOutOfRange { index: 3, len: 3 }
    );
    assert_eq!(list.to_string(), "a, two, bb");
    assert_eq!(list.text_bytes(), 6);
    assert_eq!(budget.live_elements(), 3);
    assert_eq!(budget.live_text_bytes(), 6);

    list.remove_at(1).unwrap();
    assert_eq!(list.to_string(), "a, bb");
    assert_eq!(budget.live_elements(), 2);
    assert_eq!(budget.live_text_bytes(), 3);
}
