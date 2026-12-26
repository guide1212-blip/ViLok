use super::*;

fn d(text: &str) -> Decimal {
    Decimal::parse(text).unwrap_or_else(|error| panic!("{text}: {error}"))
}

fn shown(text: &str) -> String {
    d(text).to_string()
}

#[test]
fn literals_parse_exactly_and_normalize() {
    for (input, expected) in [
        ("0", "0"),
        ("-0", "0"),
        ("-0.000", "0"),
        ("007", "7"),
        ("007.50", "7.5"),
        ("2.50", "2.5"),
        ("0.1", "0.1"),
        ("0.10", "0.1"),
        ("100.000", "100"),
        ("-0.05", "-0.05"),
        ("-12.3400", "-12.34"),
        ("0.000000000000000001", "0.000000000000000001"),
        ("123.456789012345678901", "123.456789012345678901"),
        (
            "9223372036854775807.999999999999999999",
            "9223372036854775807.999999999999999999",
        ),
        ("-9223372036854775808", "-9223372036854775808"),
        ("-9223372036854775808.0", "-9223372036854775808"),
    ] {
        assert_eq!(shown(input), expected, "{input}");
    }
    let mut value: Decimal = "123.4500".parse().unwrap();
    assert_eq!(value.scale(), 2);
    assert!(!value.is_zero());
    assert!(!value.is_negative());
    assert!(!value.is_whole());
    value = "1.00".parse().unwrap();
    assert_eq!(value.scale(), 0);
    assert!(value.is_whole());
    assert_eq!(value, Decimal::from(1i64));
    assert!(d("-0.0").is_zero());
    assert!(!d("-0.0").is_negative());
}

#[test]
fn invalid_literals_have_clear_errors() {
    assert_eq!(Decimal::parse(""), Err(DecimalError::Empty));
    assert_eq!(
        DecimalError::Empty.to_string(),
        "Enter a number, like 5, -3 or 2.50."
    );
    for bad in [
        "-",
        ".",
        ".5",
        "5.",
        "1.2.3",
        "+1",
        " 1",
        "1 ",
        "1,5",
        "1_000",
        "abc",
        "--1",
        "1..2",
        "١٫٥",
        "１.５",
        "1\u{00a0}0",
    ] {
        assert_eq!(
            Decimal::parse(bad),
            Err(DecimalError::InvalidFormat),
            "{bad}"
        );
    }
    assert!(
        DecimalError::InvalidFormat
            .to_string()
            .contains("digits on both sides")
    );
    for bad in ["1e3", "1E3", "-1e0", "2.5E2", "0.5e-2", "1e+3"] {
        assert_eq!(
            Decimal::parse(bad),
            Err(DecimalError::ExponentNotSupported),
            "{bad}"
        );
    }
    assert!(
        DecimalError::ExponentNotSupported
            .to_string()
            .contains("Exponents are not supported")
    );
    // Words containing 'e' are format errors, not exponent notation.
    for word in ["hello", "one", "between", "e", "1e", "1e3x", "e3"] {
        assert_eq!(
            Decimal::parse(word),
            Err(DecimalError::InvalidFormat),
            "{word}"
        );
    }

    let nineteen_places = format!("0.{}1", "0".repeat(18));
    assert_eq!(
        Decimal::parse(&nineteen_places),
        Err(DecimalError::TooManyFractionDigits)
    );
    assert!(
        DecimalError::TooManyFractionDigits
            .to_string()
            .contains("18")
    );
    // Trailing zeros do not consume the scale budget.
    assert_eq!(d("0.100000000000000000000000"), d("0.1"));
    assert_eq!(d("1.000000000000000000000000"), d("1"));

    for (bad, error) in [
        ("9223372036854775808", DecimalError::LiteralTooLarge),
        ("-9223372036854775809", DecimalError::LiteralTooSmall),
        ("-9223372036854775808.1", DecimalError::LiteralTooSmall),
    ] {
        assert_eq!(Decimal::parse(bad), Err(error), "{bad}");
    }
    assert!(
        DecimalError::LiteralTooLarge
            .to_string()
            .contains("too large")
    );
    assert!(
        DecimalError::LiteralTooSmall
            .to_string()
            .contains("too small")
    );
}

#[test]
fn approved_examples_work_exactly() {
    let tenth = d("0.1");
    let fifth = d("0.2");
    assert_eq!(tenth.checked_add(fifth).unwrap(), d("0.3"));
    assert_eq!(tenth.checked_add(fifth).unwrap().to_string(), "0.3");
    assert_ne!(tenth.checked_add(fifth).unwrap(), d("0.30000000000000004"));
    assert_eq!(shown("0.1"), "0.1");
    assert_eq!(d("7").checked_div(d("2")).unwrap().to_string(), "3.5");
    assert_eq!(
        d("2").checked_div(d("3")).unwrap().to_string(),
        "0.6666666667"
    );
    assert_eq!(
        d("-2").checked_div(d("3")).unwrap().to_string(),
        "-0.6666666667"
    );
    assert_eq!(d("1.005").round_to(2).unwrap().to_string(), "1.01");
    assert_eq!(d("-1.005").round_to(2).unwrap().to_string(), "-1.01");
}

#[test]
fn division_covers_exact_repeating_negative_and_zero() {
    for (left, right, expected) in [
        ("1", "8", "0.125"),
        ("1", "3", "0.3333333333"),
        ("1", "6", "0.1666666667"),
        ("1", "7", "0.1428571429"),
        ("1", "-3", "-0.3333333333"),
        ("-1", "-3", "0.3333333333"),
        ("7", "-2", "-3.5"),
        ("-7", "2", "-3.5"),
        ("-7", "-2", "3.5"),
        ("-2", "-3", "0.6666666667"),
        ("2", "-3", "-0.6666666667"),
        ("0.1", "0.3", "0.3333333333"),
        ("0.000000000000000001", "1", "0"),
        ("1", "0.000000000000000001", "1000000000000000000"),
        ("7", "0.000000000000000001", "7000000000000000000"),
        (
            "1000000000000",
            "0.000001000000000001",
            "999999999999000000.000001",
        ),
        ("1.000000000000000001", "2", "0.5"),
        ("1.00000000015", "1", "1.0000000002"),
        ("-1.00000000015", "1", "-1.0000000002"),
        ("-9223372036854775808", "1", "-9223372036854775808"),
        ("-9223372036854775807", "-1", "9223372036854775807"),
        ("1", "-9223372036854775808", "0"),
        ("0", "-9223372036854775808", "0"),
    ] {
        assert_eq!(
            d(left).checked_div(d(right)).unwrap().to_string(),
            expected,
            "{left} / {right}"
        );
    }
    for (left, right) in [
        ("1", "0"),
        ("0", "0"),
        ("0", "-0"),
        ("1", "1 - 1"),
        ("-1", "0.000"),
    ] {
        let right = if right == "1 - 1" {
            d("1").checked_sub(d("1")).unwrap()
        } else {
            d(right)
        };
        let error = d(left).checked_div(right).unwrap_err();
        assert_eq!(error, DecimalError::DivisionByZero, "{left} / {right}");
        assert_eq!(error.to_string(), "You cannot divide by zero.");
    }
}

#[test]
fn remainder_and_absolute_value_are_exact_and_checked() {
    for (left, right, expected) in [
        ("17", "5", "2"),
        ("-17", "5", "-2"),
        ("17", "-5", "2"),
        ("-17", "-5", "-2"),
        ("1.25", "0.5", "0.25"),
        ("-1.25", "0.5", "-0.25"),
        ("0.3", "0.1", "0"),
        ("1", "0.000000000000000001", "0"),
    ] {
        assert_eq!(
            d(left).checked_rem(d(right)).unwrap().to_string(),
            expected,
            "{left} remainder {right}"
        );
    }
    assert_eq!(
        d("5").checked_rem(d("0")),
        Err(DecimalError::RemainderByZero)
    );
    assert_eq!(d("0").checked_abs().unwrap(), d("0"));
    assert_eq!(d("5").checked_abs().unwrap(), d("5"));
    assert_eq!(d("-5.25").checked_abs().unwrap(), d("5.25"));
    assert_eq!(
        d("-9223372036854775808").checked_abs(),
        Err(DecimalError::ResultTooLarge)
    );
}

#[test]
fn division_rounds_ties_away_from_zero_and_keeps_exact_values() {
    for (left, right, expected) in [
        ("1", "20000000000", "0.0000000001"),
        ("-1", "20000000000", "-0.0000000001"),
        ("1", "2048", "0.0004882813"),
        ("-1", "2048", "-0.0004882813"),
        ("3", "20000000000", "0.0000000002"),
        ("-3", "20000000000", "-0.0000000002"),
        ("9.99999999995", "1", "10"),
        ("-9.99999999995", "1", "-10"),
        ("1.00000000005", "1", "1.0000000001"),
        ("-1.00000000005", "1", "-1.0000000001"),
        ("0.00000000004", "1", "0"),
        ("-0.00000000004", "1", "0"),
        ("0.00000000005", "1", "0.0000000001"),
        ("-0.00000000005", "1", "-0.0000000001"),
    ] {
        let result = d(left).checked_div(d(right)).unwrap();
        assert_eq!(result.to_string(), expected, "{left} / {right}");
        assert!(!(result.is_zero() && result.is_negative()));
    }

    // Ten-place rounding belongs to division, not to literals or other maths.
    let exact = d("1.00000000005");
    assert_eq!(exact.scale(), 11);
    assert_eq!(
        exact.checked_add(d("0")).unwrap().to_string(),
        "1.00000000005"
    );
    assert_eq!(
        exact.checked_mul(d("1")).unwrap().to_string(),
        "1.00000000005"
    );

    // Division by a value made zero by subtraction still fails.
    let divisor = d("0.3").checked_sub(d("0.30")).unwrap();
    assert_eq!(divisor, Decimal::ZERO);
    assert_eq!(
        d("5").checked_div(divisor),
        Err(DecimalError::DivisionByZero)
    );
}

#[test]
fn rounding_covers_ties_carries_and_places() {
    for (value, places, expected) in [
        ("1.005", 2, "1.01"),
        ("-1.005", 2, "-1.01"),
        ("2.675", 2, "2.68"),
        ("-2.675", 2, "-2.68"),
        ("9.995", 2, "10"),
        ("-9.995", 2, "-10"),
        ("0.995", 2, "1"),
        ("-0.995", 2, "-1"),
        ("99.99", 1, "100"),
        ("-99.99", 1, "-100"),
        ("1.004999", 2, "1"),
        ("1.0051", 2, "1.01"),
        ("0.5", 0, "1"),
        ("-0.5", 0, "-1"),
        ("0.49", 0, "0"),
        ("-0.49", 0, "0"),
        ("0.00000000004", 10, "0"),
        ("-0.00000000004", 10, "0"),
        ("0.00000000005", 10, "0.0000000001"),
        ("-0.00000000005", 10, "-0.0000000001"),
        ("1.234", 5, "1.234"),
        ("1.234567890123456789", 18, "1.234567890123456789"),
    ] {
        let result = d(value).round_to(places).unwrap();
        assert_eq!(result.to_string(), expected, "{value} to {places}");
        assert!(!(result.is_zero() && result.is_negative()));
    }
    assert_eq!(d("1.5").round_to(19), Err(DecimalError::InvalidRoundPlaces));
    assert!(
        DecimalError::InvalidRoundPlaces
            .to_string()
            .contains("0 and 18")
    );
}

#[test]
fn comparisons_ignore_trailing_zeros_and_avoid_negative_zero() {
    assert_eq!(d("1"), d("1.0"));
    assert_eq!(d("1.0"), d("1.00"));
    assert_eq!(d("0"), d("-0.000"));
    assert_eq!(d("0.000"), Decimal::ZERO);
    assert_eq!(d("-0.10"), d("-0.1"));

    assert!(d("0.1") < d("0.2"));
    assert!(d("-0.2") < d("-0.1"));
    assert!(d("1.5") > d("1.499999999999999999"));
    assert!(d("1.999") < d("2"));
    assert!(d("-9223372036854775808") < d("-9223372036854775807.999999999999999999"));
    assert!(d("9223372036854775807.999999999999999999") > d("9223372036854775807"));
    assert_eq!(d("1").cmp(&d("1.000")), std::cmp::Ordering::Equal);
    assert_eq!(
        d("7").partial_cmp(&d("2")),
        Some(std::cmp::Ordering::Greater)
    );
}

#[test]
fn range_edges_overflow_and_underflow_are_checked() {
    let largest = d("9223372036854775807.999999999999999999");
    let smallest = d("-9223372036854775808");
    let unit = d("0.000000000000000001");

    assert_eq!(largest.checked_add(unit), Err(DecimalError::ResultTooLarge));
    assert_eq!(
        smallest.checked_sub(unit),
        Err(DecimalError::ResultTooSmall)
    );
    assert_eq!(
        largest.checked_mul(d("2")),
        Err(DecimalError::ResultTooLarge)
    );
    assert_eq!(
        smallest.checked_mul(d("2")),
        Err(DecimalError::ResultTooSmall)
    );
    assert_eq!(
        smallest.checked_mul(d("-1")),
        Err(DecimalError::ResultTooLarge)
    );
    assert_eq!(
        smallest.checked_sub(d("1")),
        Err(DecimalError::ResultTooSmall)
    );
    assert_eq!(
        smallest.checked_div(d("-1")),
        Err(DecimalError::ResultTooLarge)
    );
    assert_eq!(
        d("10").checked_div(d("0.000000000000000001")),
        Err(DecimalError::ResultTooLarge)
    );
    assert_eq!(
        d("-10").checked_div(d("0.000000000000000001")),
        Err(DecimalError::ResultTooSmall)
    );
    assert_eq!(smallest.checked_neg(), Err(DecimalError::ResultTooLarge));
    assert_eq!(Decimal::ZERO.checked_neg().unwrap(), Decimal::ZERO);

    assert_eq!(largest.checked_sub(largest).unwrap(), Decimal::ZERO);
    assert_eq!(
        smallest.checked_add(largest).unwrap().to_string(),
        "-0.000000000000000001"
    );
    assert_eq!(
        d("9223372036854775807")
            .checked_add(d("0.999999999999999999"))
            .unwrap(),
        largest
    );
    assert_eq!(
        smallest
            .checked_add(d("0.000000000000000001"))
            .unwrap()
            .to_string(),
        "-9223372036854775807.999999999999999999"
    );
    assert_eq!(smallest.checked_mul(d("1")).unwrap(), smallest);
    assert_eq!(largest.checked_mul(d("1")).unwrap(), largest);

    // Existing whole-number overflow edges stay intact.
    let max_i64 = Decimal::from(i64::MAX);
    let min_i64 = Decimal::from(i64::MIN);
    assert_eq!(max_i64.to_string(), "9223372036854775807");
    assert_eq!(min_i64.to_string(), "-9223372036854775808");
    assert_eq!(
        max_i64.checked_add(Decimal::from(1)),
        Err(DecimalError::ResultTooLarge)
    );
    assert_eq!(
        min_i64.checked_sub(Decimal::from(1)),
        Err(DecimalError::ResultTooSmall)
    );
    assert_eq!(
        min_i64.checked_mul(Decimal::from(-1)),
        Err(DecimalError::ResultTooLarge)
    );
    assert_eq!(
        DecimalError::ResultTooLarge.to_string(),
        "The result is too large."
    );
    assert_eq!(
        DecimalError::ResultTooSmall.to_string(),
        "The result is too small."
    );
}

#[test]
fn multiplication_uses_exact_intermediates_without_false_overflow() {
    // Coefficients product is about 1.07e39, above i128::MAX, but the exact
    // answer has 30 trailing zeros and is representable as 1073.741824.
    let left = d("1.152921504606846976");
    let right = d("931.322574615478515625");
    assert_eq!(left.checked_mul(right).unwrap().to_string(), "1073.741824");
    assert_eq!(
        left.checked_neg()
            .unwrap()
            .checked_mul(right)
            .unwrap()
            .to_string(),
        "-1073.741824"
    );
    assert_eq!(
        d("1073.741824").checked_div(right).unwrap().to_string(),
        "1.1529215046" // division rounds to ten places, unlike exact multiplication
    );

    // Results that truly need more than 18 places fail instead of truncating.
    assert_eq!(
        d("0.000000000000000001").checked_mul(d("0.1")),
        Err(DecimalError::ResultNeedsTooManyPlaces)
    );
    assert_eq!(
        d("1.000000000000000001").checked_mul(d("1.000000000000000001")),
        Err(DecimalError::ResultNeedsTooManyPlaces)
    );
    assert!(
        DecimalError::ResultNeedsTooManyPlaces
            .to_string()
            .contains("18")
    );
}

#[test]
fn failed_operations_leave_existing_values_unchanged() {
    let price = d("120.00");
    let quantity = d("2");
    let subtotal = price.checked_mul(quantity).unwrap();
    let people = d("0.0");
    let share = subtotal.checked_div(people);
    assert_eq!(share, Err(DecimalError::DivisionByZero));
    assert_eq!(price.to_string(), "120");
    assert_eq!(quantity.to_string(), "2");
    assert_eq!(subtotal.to_string(), "240");
}

#[test]
fn independent_reference_vectors_match_python_decimal() {
    // Fixed seed 20261226 generated with Python's decimal module at 80 digits,
    // ROUND_HALF_UP for division (away from zero on ties). Columns are
    // left, right, add, subtract, multiply, divide (rounded to 10 places).
    let vectors = [
        (
            "-2378.7050",
            "-3202.490",
            "-5581.1950",
            "823.7850",
            "7617778.9754500",
            "0.7427673467",
        ),
        (
            "-3728.1606",
            "-1672",
            "-5400.1606",
            "-2056.1606",
            "6233484.5232",
            "2.2297611244",
        ),
        (
            "4833",
            "2575.724",
            "7408.724",
            "2257.276",
            "12448474.092",
            "1.8763656354",
        ),
        (
            "4319.1",
            "-3291",
            "1028.1",
            "7610.1",
            "-14214158.1",
            "-1.3123974476",
        ),
        (
            "2979.2971",
            "3976.8724",
            "6956.1695",
            "-997.5753",
            "11848284.40839004",
            "0.7491558190",
        ),
        (
            "3620",
            "3643.9",
            "7263.9",
            "-23.9",
            "13190918.0",
            "0.9934410933",
        ),
        ("-2491", "-3778", "-6269", "1287", "9410998", "0.6593435680"),
        (
            "-4947.36",
            "3818.2",
            "-1129.16",
            "-8765.56",
            "-18890009.952",
            "-1.2957309727",
        ),
        (
            "-4301.4",
            "2165.9709",
            "-2135.4291",
            "-6467.3709",
            "-9316707.22926",
            "-1.9858992565",
        ),
        (
            "-2891.7",
            "3259.057",
            "367.357",
            "-6150.757",
            "-9424215.1269",
            "-0.8872811982",
        ),
        (
            "3505.469",
            "4127.41",
            "7632.879",
            "-621.941",
            "14468507.80529",
            "0.8493144611",
        ),
        (
            "4138.3833",
            "-2952",
            "1186.3833",
            "7090.3833",
            "-12216507.5016",
            "-1.4018913618",
        ),
        (
            "82.5212",
            "-3307",
            "-3224.4788",
            "3389.5212",
            "-272897.6084",
            "-0.0249534926",
        ),
        (
            "928.3446",
            "-4820.6",
            "-3892.2554",
            "5748.9446",
            "-4475177.97876",
            "-0.1925786417",
        ),
        (
            "3183.0",
            "-1886.494",
            "1296.506",
            "5069.494",
            "-6004710.4020",
            "-1.6872568903",
        ),
        (
            "1919.8",
            "4968.781",
            "6888.581",
            "-3048.981",
            "9539065.7638",
            "0.3863724322",
        ),
        (
            "-3133.03",
            "-3815.3",
            "-6948.33",
            "682.27",
            "11953449.359",
            "0.8211752680",
        ),
        (
            "-1170.6",
            "4484.849",
            "3314.249",
            "-5655.449",
            "-5249964.2394",
            "-0.2610121322",
        ),
        (
            "1830.16",
            "-1974.498",
            "-144.338",
            "3804.658",
            "-3613647.25968",
            "-0.9268988877",
        ),
        (
            "3285.8730",
            "-4015.598",
            "-729.7250",
            "7301.4710",
            "-13194745.0470540",
            "-0.8182773774",
        ),
        (
            "-565.557",
            "-3349.5697",
            "-3915.1267",
            "2784.0127",
            "1894372.5908229",
            "0.1688446728",
        ),
        (
            "-1235",
            "-4830.1123",
            "-6065.1123",
            "3595.1123",
            "5965188.6905",
            "0.2556876369",
        ),
        (
            "566.82",
            "2898.48",
            "3465.30",
            "-2331.66",
            "1642916.4336",
            "0.1955576716",
        ),
        (
            "-2217.6676",
            "3133.0629",
            "915.3953",
            "-5350.7305",
            "-6948092.08209204",
            "-0.7078273468",
        ),
    ];
    for (left, right, add, subtract, multiply, divide) in vectors {
        let left = d(left);
        let right = d(right);
        let check = |actual: Decimal, expected: &str| {
            let expected = d(expected);
            assert_eq!(actual, expected);
            assert_eq!(actual.to_string(), expected.to_string());
        };
        check(left.checked_add(right).unwrap(), add);
        check(left.checked_sub(right).unwrap(), subtract);
        check(left.checked_mul(right).unwrap(), multiply);
        check(left.checked_div(right).unwrap(), divide);
    }
}

#[test]
fn oversized_inputs_are_rejected_without_panicking() {
    let huge_integer = "9".repeat(100_000);
    assert_eq!(
        Decimal::parse(&huge_integer),
        Err(DecimalError::LiteralTooLarge)
    );
    let huge_negative = format!("-{huge_integer}");
    assert_eq!(
        Decimal::parse(&huge_negative),
        Err(DecimalError::LiteralTooSmall)
    );
    let huge_fraction = format!("0.{}1", "0".repeat(100_000));
    assert_eq!(
        Decimal::parse(&huge_fraction),
        Err(DecimalError::TooManyFractionDigits)
    );
    let huge_zeros = format!("0.{}", "0".repeat(100_000));
    assert_eq!(Decimal::parse(&huge_zeros), Ok(Decimal::ZERO));
    let invalid_long = format!("1{}x", "0".repeat(100_000));
    assert_eq!(
        Decimal::parse(&invalid_long),
        Err(DecimalError::InvalidFormat)
    );
    let huge_leading_zeros = format!("{}1.25", "0".repeat(100_000));
    assert_eq!(d(&huge_leading_zeros).to_string(), "1.25");
}

#[test]
fn u256_multiplication_and_division_are_exact() {
    assert_eq!(U256::from_u128(0).to_u128(), Some(0));
    assert_eq!(U256::from_u128(u128::MAX).to_u128(), Some(u128::MAX));
    assert_eq!(
        U256::mul_u128(123_456_789, 987_654_321).to_u128(),
        Some(121_932_631_112_635_269)
    );
    let max_product = U256::mul_u128(u128::MAX, u128::MAX);
    assert_eq!(
        max_product.0,
        [
            0x0000_0000_0000_0001,
            0x0000_0000_0000_0000,
            0xffff_ffff_ffff_fffe,
            0xffff_ffff_ffff_ffff,
        ]
    );
    assert_eq!(max_product.to_u128(), None);
    // Checked against Python's arbitrary-precision integers.
    assert_eq!(
        max_product.div_rem_small(10),
        (
            U256([
                0x6666_6666_6666_6666,
                0x6666_6666_6666_6666,
                0x9999_9999_9999_9999,
                0x1999_9999_9999_9999,
            ]),
            5,
        )
    );

    let left = 12_345_678_901_234_567_890u128;
    let right = 98_765_432_109_876_543_210u128;
    let product = U256::mul_u128(left, right);
    assert_eq!(
        product.0,
        [
            0x1279_89c1_a6df_3ff4,
            0x9551_b49b_f4f8_a3a2,
            0x0000_0000_0000_0003,
            0,
        ]
    );
    let (quotient, remainder) = product.div_rem_u128(1_234_567);
    assert_eq!(
        quotient.to_u128(),
        Some(987_655_033_198_050_775_889_412_078_170_940)
    );
    assert_eq!(remainder, 643_920);

    // Division where the running remainder uses the top bit of u128.
    let high = U256::mul_u128(u128::MAX, u128::MAX);
    let divisor = u128::MAX - 1;
    let (quotient, remainder) = high.div_rem_u128(divisor);
    assert_eq!(quotient, U256([0, 0, 1, 0]));
    assert_eq!(remainder, 1);
}

#[test]
fn deterministic_property_laws_hold_for_generated_values() {
    fn next(state: &mut u64) -> u64 {
        let mut value = *state;
        value ^= value << 13;
        value ^= value >> 7;
        value ^= value << 17;
        *state = value;
        value
    }

    fn generated(state: &mut u64) -> Decimal {
        let whole = (next(state) % 2001) as i64 - 1000;
        let scale = (next(state) % 5) as usize;
        let mut text = whole.to_string();
        if scale > 0 {
            let fraction = next(state) % 10u64.pow(scale as u32);
            text.push('.');
            text.push_str(&format!("{fraction:0width$}", width = scale));
        }
        let value = d(&text);
        assert_eq!(d(&value.to_string()), value);
        value
    }

    let mut state = 0x9e37_79b9_7f4a_7c15u64;
    for _ in 0..500 {
        let a = generated(&mut state);
        let b = generated(&mut state);
        let c = generated(&mut state);
        assert!(a.scale() <= 4 && b.scale() <= 4 && c.scale() <= 4);

        if let Ok(sum) = a.checked_add(b) {
            assert_eq!(sum, b.checked_add(a).unwrap());
            assert_eq!(sum.checked_sub(b), Ok(a));
        }
        if let Ok(difference) = a.checked_sub(b) {
            assert_eq!(b.checked_add(difference), Ok(a));
        }
        let sum = a.checked_add(b).unwrap();
        let product = a.checked_mul(b).unwrap();
        assert_eq!(product, b.checked_mul(a).unwrap());
        assert!(product.scale() <= MAX_SCALE);
        assert_eq!(product.is_zero(), a.is_zero() || b.is_zero());

        // Distributivity and associativity hold here because generated values
        // keep every exact intermediate in range and within MAX_SCALE.
        assert_eq!(
            sum.checked_mul(c).unwrap(),
            a.checked_mul(c)
                .unwrap()
                .checked_add(b.checked_mul(c).unwrap())
                .unwrap()
        );
        assert_eq!(
            product.checked_mul(c).unwrap(),
            a.checked_mul(b.checked_mul(c).unwrap()).unwrap()
        );

        let difference = a.checked_sub(b).unwrap();
        match a.cmp(&b) {
            std::cmp::Ordering::Less => assert!(difference.is_negative()),
            std::cmp::Ordering::Equal => assert!(difference.is_zero()),
            std::cmp::Ordering::Greater => {
                assert!(!difference.is_negative() && !difference.is_zero())
            }
        }

        for places in 0..=6 {
            let rounded = a.round_to(places).unwrap();
            assert!(rounded.scale() <= places as u8);
            assert_eq!(rounded.round_to(places).unwrap(), rounded);
            assert_eq!(
                a.checked_neg().unwrap().round_to(places).unwrap(),
                rounded.checked_neg().unwrap()
            );
            let threshold = d(&format!("0.{}5", "0".repeat(places as usize)));
            let mut error = a.checked_sub(rounded).unwrap();
            if error.is_negative() {
                error = error.checked_neg().unwrap();
            }
            assert!(error <= threshold, "{a} round {places} -> {rounded}");
        }

        if !a.is_zero() {
            assert_eq!(a.checked_div(a).unwrap(), d("1"));
        }
        if !b.is_zero() {
            let quotient = a.checked_div(b).unwrap();
            assert!(quotient.scale() <= DIVISION_SCALE);
            let mut remainder = a.checked_sub(quotient.checked_mul(b).unwrap()).unwrap();
            if remainder.is_negative() {
                remainder = remainder.checked_neg().unwrap();
            }
            let mut magnitude = b;
            if magnitude.is_negative() {
                magnitude = magnitude.checked_neg().unwrap();
            }
            let half_unit = d("0.00000000005");
            let threshold = magnitude.checked_mul(half_unit).unwrap();
            assert!(remainder <= threshold, "{a} / {b} -> {quotient}");
        }
    }
}

#[test]
fn values_are_fixed_size() {
    assert_eq!(std::mem::size_of::<Decimal>(), 32);
    assert_eq!(std::mem::align_of::<Decimal>(), 16);
}

#[test]
#[ignore = "manual timing benchmark; run in release with -- --ignored --nocapture"]
fn benchmark_workload() {
    use std::hint::black_box;
    use std::time::Instant;

    let a = d("123.45");
    let b = d("0.07");
    let three = d("3");
    let seven = d("7");
    let text = "12345.6789";
    let iterations = 200_000u32;
    let mut samples = Vec::new();
    let mut digest = 0i128;

    for _ in 0..5 {
        let start = Instant::now();
        let mut checksum = 0i128;
        for _ in 0..iterations {
            let added = black_box(a).checked_add(black_box(b)).unwrap();
            let multiplied = black_box(added).checked_mul(black_box(three)).unwrap();
            let divided = black_box(multiplied).checked_div(black_box(seven)).unwrap();
            let rounded = black_box(divided).round_to(2).unwrap();
            let subtracted = black_box(rounded).checked_sub(black_box(b)).unwrap();
            checksum = checksum.wrapping_add(black_box(subtracted.coefficient & 0xffff));
            let parsed = Decimal::parse(black_box(text)).unwrap();
            checksum = checksum.wrapping_add(black_box(parsed.coefficient & 0xffff));
        }
        samples.push(start.elapsed());
        digest = checksum;
    }
    samples.sort();
    let median = samples[samples.len() / 2];
    let per_iteration = median.as_nanos() as f64 / f64::from(iterations);
    println!(
        "decimal workload: {iterations} iterations, median {median:?} ({per_iteration:.1} ns/iteration, 5 arithmetic ops + 1 parse each), digest {digest}"
    );

    let start_a = 123i64;
    let start_b = 7i64;
    let start_three = 3i64;
    let start_seven = 7i64;
    let start_text = "12345";
    let mut baseline_samples = Vec::new();
    let mut baseline_digest = 0i64;
    for _ in 0..5 {
        let start = Instant::now();
        let mut checksum = 0i64;
        for _ in 0..iterations {
            let added = black_box(start_a).checked_add(black_box(start_b)).unwrap();
            let multiplied = black_box(added)
                .checked_mul(black_box(start_three))
                .unwrap();
            let divided = black_box(multiplied)
                .checked_div(black_box(start_seven))
                .unwrap();
            let subtracted = black_box(divided).checked_sub(black_box(start_b)).unwrap();
            checksum = checksum.wrapping_add(black_box(subtracted) & 0xffff);
            let parsed = black_box(start_text).parse::<i64>().unwrap();
            checksum = checksum.wrapping_add(black_box(parsed) & 0xffff);
        }
        baseline_samples.push(start.elapsed());
        baseline_digest = checksum;
    }
    baseline_samples.sort();
    let baseline_median = baseline_samples[baseline_samples.len() / 2];
    let baseline_per_iteration = baseline_median.as_nanos() as f64 / f64::from(iterations);
    println!(
        "whole-number baseline: {iterations} iterations, median {baseline_median:?} ({baseline_per_iteration:.1} ns/iteration, 4 arithmetic ops + 1 parse each), digest {baseline_digest}"
    );
}
