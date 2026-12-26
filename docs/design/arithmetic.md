# Arithmetic and money

[Issue #6](https://github.com/sazid63/ViLok/issues/6) separates what the preview runs, the approved 0.3 plan, and choices for later releases. See [recorded decisions](../decisions.md).

## What can I run?

The source interpreter supports signed whole numbers, exact decimals,
`+`, `-`, `*`, `/`, and explicit rounding. For money, keep the unit in the
name. Here is a working example.

```text
set cents to 125 + 250
show cents
```

It prints `375`, meaning 3 dollars and 75 cents if the unit is US cents.

## Approved whole-number rules

The [build plan](build-0.3.md) records the checked arithmetic rules used by the
interpreter.

| Example | Expected result |
| --- | --- |
| `set change to 500 - 375` | 125 |
| `set balance to 100 - 125` | -25 |
| `set cost to 125 * 3` | 375 |
| `set due to (125 * 3) + 25` | 400 |
| `set due to 125 * 3 + 25` | Ask for brackets to show which operation comes first. |
| `set share to 7 / 2` | 3.5 |

A negative literal such as `-3` has no space after the sign. Overflow stops the calculation rather than wrapping to an unrelated number.

## Approved decimal rules

See [the decision](../decisions.md#decimal-arithmetic). The interpreter
implements these rules. Ten places is the default for division only. Exact
literals and other operations do not inherit that rounding rule.

| Question | Chosen behavior | Alternative and trade-off |
| --- | --- | --- |
| How should decimals add? | `0.1 + 0.2` gives exactly `0.3`. | Whole cents work today but require manual unit conversion. Binary floating point can introduce small errors. |
| What does division mean? | `7 / 2` gives `3.5`. Round a longer result to at most ten places, so `2 / 3` gives `0.6666666667`. | Whole-number division would lose the half unless users also handled a remainder. |
| How should ties round? | `round x to 2 places` takes `1.005` to `1.01` and `-1.005` to `-1.01`. | Rounding ties to even would give `1.00` and `-1.00`. |
| What about zero? | If `people` is zero, `set share to total / people` stops before changing `share`. | A made-up zero result would hide an error. |

For a divisor named `people`, the error could read “Line 4: You cannot divide by zero. Check the value of people.” Keep prior output, include the normal completed-step count and skip later statements.

For a bill of 10.00 split three ways, division gives 3.3333333333. Rounding each share to 3.33 leaves 0.01 unpaid. A program can allocate cents as 334, 333 and 333 to preserve the total. ViLok should never silently decide who pays the extra cent.

Decimal literals, arithmetic, number input and rounding are implemented in the source interpreter. The storage range, display of trailing zeros, rounding-expression placement and dependency choice remain open. See [the exact decimals study](exact-decimals.md) for the core's provisional rules and historical measurements.

## Numeric helper syntax (open proposal)

The `work/numeric-operations-draft` branch connects these candidate forms to
the interpreter. They are not part of the approved guide or specification.

```text
set magnitude to absolute value of balance
set remainder to remainder of cents divided by 100
set lower to smaller of price, limit
set higher to larger of price, limit
set amount to number from answer
set label to text from amount
if (price + tax) is more than limit
    show label
end if
```

`remainder` is exact and keeps the sign of its left number; a zero divisor is
an error. `absolute value` respects the existing asymmetric number range, so
the absolute value of the smallest supported number is too large. `smaller of`
and `larger of` take two numbers separated by a comma. `number from` trims
surrounding whitespace, accepts at most 64 bytes and parses the same exact
decimal format as a number literal; invalid text fails at run time with a
correction hint. The small input cap keeps repeated conversions bounded.
`text from` uses the canonical number display, without trailing zeroes.
Comparisons can evaluate full expressions, and `and`/`or` retain their
existing short-circuit rule.

The keyword forms, comma separator and remainder sign rule need maintainer
approval before they are described as stable language behavior.

## Repeat-count expressions (open proposal)

The `work/repeat-expression-counts-draft` branch also lets `repeat` evaluate a
full checked numeric expression once when the loop starts:

```text
repeat 1 + (1 + 1) times
    show "tick"
end repeat
```

The result must be a whole number; a fractional result stops before the loop
body runs. Negative counts keep the existing error, and zero still skips the
body. Existing literal and stored-name counts continue to work. This extension
is not yet part of the approved guide or specification.
