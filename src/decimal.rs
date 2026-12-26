//! Exact base-ten number core used by ViLok's source interpreter.
//!
//! Source syntax supports decimal literals, arithmetic, division, number
//! input and explicit rounding. The storage range, trailing-zero display and
//! other implementation choices remain documented proposals in
//! [`docs/design/exact-decimals.md`](../docs/design/exact-decimals.md).
//!
//! The implementation is a checked native Rust coefficient plus decimal scale
//! (`i128` with at most 18 decimal places), with exact 256-bit intermediates
//! only where multiplication or division would otherwise overflow `i128`.
//! There is no binary floating point, no `unsafe`, no dependency and no
//! attacker-controlled allocation or recursion.
//!
//! Provisional range: `-9223372036854775808` up to but not including
//! `9223372036854775808`, preserving the existing whole-number overflow edges.
//! Values are stored in canonical form, so `1`, `1.0` and `1.00` are the same
//! value and there is no negative zero.

use std::cmp::Ordering;
use std::fmt;
use std::str::FromStr;

/// Most decimal places a stored value can have. Provisional pending approval.
pub const MAX_SCALE: u8 = 18;

/// Decimal places kept by `/`. The approved policy applies only to division.
pub const DIVISION_SCALE: u8 = 10;

/// Exclusive positive bound and inclusive negative bound: 2^63.
const BOUND: u128 = 1u128 << 63;

/// Exact powers of ten from 10^0 to 10^36, used by checked intermediates.
fn pow10(exp: u8) -> u128 {
    const TABLE: [u128; 37] = {
        let mut table = [0u128; 37];
        let mut index = 0;
        let mut value = 1u128;
        while index < 37 {
            table[index] = value;
            value *= 10;
            index += 1;
        }
        table
    };
    debug_assert!(exp < 37, "exponent is bounded by the caller");
    TABLE[usize::from(exp)]
}

/// Whether `text` has the shape `-?digits(.digits)?[eE][+-]?digits`, so an
/// exponent gets its specific help message while a word such as `hello`
/// still gets the normal format message.
fn looks_like_exponent(text: &str) -> bool {
    let Some(index) = text.find(['e', 'E']) else {
        return false;
    };
    let mantissa = text[..index].strip_prefix('-').unwrap_or(&text[..index]);
    let exponent = &text[index + 1..];
    let (mantissa_whole, mantissa_fraction) = match mantissa.split_once('.') {
        Some((whole, fraction)) => (whole, Some(fraction)),
        None => (mantissa, None),
    };
    let exponent = exponent.strip_prefix(['+', '-']).unwrap_or(exponent);
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
    digits(mantissa_whole) && mantissa_fraction.is_none_or(digits) && digits(exponent)
}

/// A checked decimal failure. Messages are plain English for future
/// integration with the normal checker and runner diagnostics.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecimalError {
    /// No characters were supplied.
    Empty,
    /// The text is not `-?digits(.digits)?`.
    InvalidFormat,
    /// Exponent notation such as `1e3` was supplied.
    ExponentNotSupported,
    /// A literal needs more fractional digits than [`MAX_SCALE`].
    TooManyFractionDigits,
    /// A literal is at or above 2^63.
    LiteralTooLarge,
    /// A literal is below -2^63.
    LiteralTooSmall,
    /// A divisor was zero.
    DivisionByZero,
    /// A divisor was zero while finding a remainder.
    RemainderByZero,
    /// A result is at or above 2^63.
    ResultTooLarge,
    /// A result is below -2^63.
    ResultTooSmall,
    /// An exact result needs more fractional digits than [`MAX_SCALE`].
    ResultNeedsTooManyPlaces,
    /// Explicit rounding asked for more places than [`MAX_SCALE`].
    InvalidRoundPlaces,
}

impl fmt::Display for DecimalError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => formatter.write_str("Enter a number, like 5, -3 or 2.50."),
            Self::InvalidFormat => formatter.write_str(
                "Write a number like 5, -3 or 2.50, with digits on both sides of the decimal point.",
            ),
            Self::ExponentNotSupported => formatter.write_str(
                "Exponents are not supported. Write the number in full, like 2500 instead of 2.5e3.",
            ),
            Self::TooManyFractionDigits => write!(
                formatter,
                "This number has more than {MAX_SCALE} decimal places."
            ),
            Self::LiteralTooLarge => formatter
                .write_str("This number is too large. Numbers stay below 9223372036854775808."),
            Self::LiteralTooSmall => formatter
                .write_str("This number is too small. The smallest number is -9223372036854775808."),
            Self::DivisionByZero => formatter.write_str("You cannot divide by zero."),
            Self::RemainderByZero => {
                formatter.write_str("You cannot find a remainder after dividing by zero.")
            }
            Self::ResultTooLarge => formatter.write_str("The result is too large."),
            Self::ResultTooSmall => formatter.write_str("The result is too small."),
            Self::ResultNeedsTooManyPlaces => write!(
                formatter,
                "The result needs more than {MAX_SCALE} decimal places."
            ),
            Self::InvalidRoundPlaces => write!(
                formatter,
                "Round to between 0 and {MAX_SCALE} decimal places."
            ),
        }
    }
}

impl std::error::Error for DecimalError {}

/// An exact base-ten number: `coefficient / 10^scale`.
///
/// Fields stay private so every value keeps the canonical invariant: `scale`
/// is at most [`MAX_SCALE`], zero is `{ coefficient: 0, scale: 0 }`, and a
/// non-zero value with `scale > 0` has a coefficient that is not divisible by
/// ten.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Decimal {
    coefficient: i128,
    scale: u8,
}

impl Decimal {
    /// Canonical zero.
    pub const ZERO: Self = Self {
        coefficient: 0,
        scale: 0,
    };

    /// Parses a base-ten literal in the form `-?digits(.digits)?`.
    ///
    /// Leading zeros are accepted and trailing fractional zeros are removed.
    /// Exponents, a leading plus sign, surrounding spaces and incomplete forms
    /// such as `.5` or `5.` are refused with a specific message.
    pub fn parse(text: &str) -> Result<Self, DecimalError> {
        if text.is_empty() {
            return Err(DecimalError::Empty);
        }
        if looks_like_exponent(text) {
            return Err(DecimalError::ExponentNotSupported);
        }
        let (negative, unsigned) = match text.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, text),
        };
        let bytes = unsigned.as_bytes();
        if bytes.is_empty() {
            return Err(DecimalError::InvalidFormat);
        }

        let mut dot = None;
        for (index, &byte) in bytes.iter().enumerate() {
            if byte == b'.' {
                if dot.is_some() {
                    return Err(DecimalError::InvalidFormat);
                }
                dot = Some(index);
            } else if !byte.is_ascii_digit() {
                return Err(DecimalError::InvalidFormat);
            }
        }
        let (integer_part, fractional_part) = match dot {
            Some(index) => (&bytes[..index], &bytes[index + 1..]),
            None => (bytes, &bytes[0..0]),
        };
        if integer_part.is_empty() || (dot.is_some() && fractional_part.is_empty()) {
            return Err(DecimalError::InvalidFormat);
        }

        // Trailing fractional zeros do not make a literal need that scale.
        let effective_fraction = fractional_part
            .iter()
            .rposition(|&byte| byte != b'0')
            .map_or(0, |index| index + 1);
        if effective_fraction > usize::from(MAX_SCALE) {
            return Err(DecimalError::TooManyFractionDigits);
        }

        let integer_start = integer_part
            .iter()
            .position(|&byte| byte != b'0')
            .unwrap_or(integer_part.len());
        let mut magnitude = 0u128;
        for &byte in integer_part[integer_start..]
            .iter()
            .chain(fractional_part[..effective_fraction].iter())
        {
            let digit = u128::from(byte - b'0');
            let out_of_range = if negative {
                DecimalError::LiteralTooSmall
            } else {
                DecimalError::LiteralTooLarge
            };
            magnitude = magnitude
                .checked_mul(10)
                .and_then(|value| value.checked_add(digit))
                .ok_or(out_of_range)?;
        }

        let scale =
            u8::try_from(effective_fraction).map_err(|_| DecimalError::TooManyFractionDigits)?;
        let limit = BOUND * pow10(scale);
        if negative {
            if magnitude > limit {
                return Err(DecimalError::LiteralTooSmall);
            }
        } else if magnitude >= limit {
            return Err(DecimalError::LiteralTooLarge);
        }
        if magnitude == 0 {
            return Ok(Self::ZERO);
        }
        let signed = i128::try_from(magnitude).map_err(|_| {
            if negative {
                DecimalError::LiteralTooSmall
            } else {
                DecimalError::LiteralTooLarge
            }
        })?;
        Ok(Self {
            coefficient: if negative { -signed } else { signed },
            scale,
        })
    }

    /// The canonical number of decimal places stored.
    pub fn scale(self) -> u8 {
        self.scale
    }

    /// Whether this value is zero.
    pub fn is_zero(self) -> bool {
        self.coefficient == 0
    }

    /// Whether this value is below zero.
    pub fn is_negative(self) -> bool {
        self.coefficient < 0
    }

    /// Converts this value to `i64` when it is a whole number in range.
    pub fn to_i64(self) -> Option<i64> {
        if self.scale != 0 {
            return None;
        }
        i64::try_from(self.coefficient).ok()
    }

    /// Whether this value is a whole number.
    pub fn is_whole(self) -> bool {
        self.scale == 0
    }

    fn check_range(coefficient: i128, scale: u8) -> Result<(), DecimalError> {
        let limit = BOUND * pow10(scale);
        let magnitude = coefficient.unsigned_abs();
        if coefficient < 0 {
            if magnitude > limit {
                return Err(DecimalError::ResultTooSmall);
            }
        } else if magnitude >= limit {
            return Err(DecimalError::ResultTooLarge);
        }
        Ok(())
    }

    fn from_parts(mut coefficient: i128, mut scale: u8) -> Result<Self, DecimalError> {
        if coefficient == 0 {
            return Ok(Self::ZERO);
        }
        while scale > 0 && coefficient % 10 == 0 {
            coefficient /= 10;
            scale -= 1;
        }
        if scale > MAX_SCALE {
            return Err(DecimalError::ResultNeedsTooManyPlaces);
        }
        Self::check_range(coefficient, scale)?;
        Ok(Self { coefficient, scale })
    }

    fn align(coefficient: i128, scale: u8, target: u8) -> Result<i128, DecimalError> {
        debug_assert!(scale <= target);
        let factor = pow10(target - scale) as i128;
        coefficient.checked_mul(factor).ok_or(if coefficient < 0 {
            DecimalError::ResultTooSmall
        } else {
            DecimalError::ResultTooLarge
        })
    }

    /// Checked exact addition.
    pub fn checked_add(self, other: Self) -> Result<Self, DecimalError> {
        let scale = self.scale.max(other.scale);
        let left = Self::align(self.coefficient, self.scale, scale)?;
        let right = Self::align(other.coefficient, other.scale, scale)?;
        let sum = left.checked_add(right).ok_or(if left < 0 && right < 0 {
            DecimalError::ResultTooSmall
        } else {
            DecimalError::ResultTooLarge
        })?;
        Self::from_parts(sum, scale)
    }

    /// Checked exact subtraction.
    pub fn checked_sub(self, other: Self) -> Result<Self, DecimalError> {
        let scale = self.scale.max(other.scale);
        let left = Self::align(self.coefficient, self.scale, scale)?;
        let right = Self::align(other.coefficient, other.scale, scale)?;
        let difference = left.checked_sub(right).ok_or(if left < 0 {
            DecimalError::ResultTooSmall
        } else {
            DecimalError::ResultTooLarge
        })?;
        Self::from_parts(difference, scale)
    }

    /// Checked exact multiplication.
    ///
    /// Uses an exact 256-bit product for the two coefficients before removing
    /// trailing zeros, so a representable result is not rejected merely
    /// because a narrower intermediate would overflow.
    pub fn checked_mul(self, other: Self) -> Result<Self, DecimalError> {
        if self.coefficient == 0 || other.coefficient == 0 {
            return Ok(Self::ZERO);
        }
        let negative = (self.coefficient < 0) ^ (other.coefficient < 0);
        let left = self.coefficient.unsigned_abs();
        let right = other.coefficient.unsigned_abs();
        let mut scale = self.scale + other.scale;
        if let Some(mut product) = left.checked_mul(right) {
            // For scale up to 19 the range limit fits in u128. At scale 20 or
            // more, every u128 product is already below 2^63 * 10^scale.
            let beyond = scale <= 19 && {
                let limit = BOUND * pow10(scale);
                if negative {
                    product > limit
                } else {
                    product >= limit
                }
            };
            if beyond {
                return Err(Self::range_error(negative));
            }
            while scale > 0 && product % 10 == 0 {
                product /= 10;
                scale -= 1;
            }
            if scale > MAX_SCALE {
                return Err(DecimalError::ResultNeedsTooManyPlaces);
            }
            let signed = i128::try_from(product).map_err(|_| Self::range_error(negative))?;
            let coefficient = if negative { -signed } else { signed };
            return Self::from_parts(coefficient, scale);
        }

        // The coefficient product needs more than 128 bits. Keep it exact in
        // 256 bits before trailing zeros are removed.
        let mut product = U256::mul_u128(left, right);
        let limit = U256::mul_u128(BOUND, pow10(scale));
        let beyond = if negative {
            product > limit
        } else {
            product >= limit
        };
        if beyond {
            return Err(Self::range_error(negative));
        }
        while scale > 0 {
            let (quotient, remainder) = product.div_rem_small(10);
            if remainder != 0 {
                break;
            }
            product = quotient;
            scale -= 1;
        }
        if scale > MAX_SCALE {
            return Err(DecimalError::ResultNeedsTooManyPlaces);
        }
        let magnitude = product.to_u128().ok_or(Self::range_error(negative))?;
        let signed = i128::try_from(magnitude).map_err(|_| Self::range_error(negative))?;
        let coefficient = if negative { -signed } else { signed };
        Self::from_parts(coefficient, scale)
    }

    fn range_error(negative: bool) -> DecimalError {
        if negative {
            DecimalError::ResultTooSmall
        } else {
            DecimalError::ResultTooLarge
        }
    }

    fn finish_division(rounded: u128, negative: bool) -> Result<Self, DecimalError> {
        let limit = BOUND * pow10(DIVISION_SCALE);
        let beyond = if negative {
            rounded > limit
        } else {
            rounded >= limit
        };
        if beyond {
            return Err(Self::range_error(negative));
        }
        let signed = i128::try_from(rounded).map_err(|_| Self::range_error(negative))?;
        let coefficient = if negative { -signed } else { signed };
        Self::from_parts(coefficient, DIVISION_SCALE)
    }

    /// Checked division, rounded only at the result to at most
    /// [`DIVISION_SCALE`] decimal places. Ties round away from zero.
    pub fn checked_div(self, other: Self) -> Result<Self, DecimalError> {
        if other.coefficient == 0 {
            return Err(DecimalError::DivisionByZero);
        }
        if self.coefficient == 0 {
            return Ok(Self::ZERO);
        }
        let negative = (self.coefficient < 0) ^ (other.coefficient < 0);
        let dividend = self.coefficient.unsigned_abs();
        let divisor = other.coefficient.unsigned_abs();
        let exponent = i32::from(other.scale) + i32::from(DIVISION_SCALE) - i32::from(self.scale);

        if exponent >= 0 {
            let exponent = u8::try_from(exponent).map_err(|_| Self::range_error(negative))?;
            let factor = pow10(exponent);
            if let Some(numerator) = dividend.checked_mul(factor) {
                let quotient = numerator / divisor;
                let remainder = numerator % divisor;
                let rounded = if remainder >= divisor - remainder {
                    quotient.checked_add(1).ok_or(Self::range_error(negative))?
                } else {
                    quotient
                };
                return Self::finish_division(rounded, negative);
            }

            // The scaled dividend needs more than 128 bits.
            let numerator = U256::mul_u128(dividend, factor);
            let (quotient, remainder) = numerator.div_rem_u128(divisor);
            let rounded = if remainder >= divisor - remainder {
                quotient.add_one()
            } else {
                quotient
            };
            let limit = U256::from_u128(BOUND * pow10(DIVISION_SCALE));
            let beyond = if negative {
                rounded > limit
            } else {
                rounded >= limit
            };
            if beyond {
                return Err(Self::range_error(negative));
            }
            let magnitude = rounded.to_u128().ok_or(Self::range_error(negative))?;
            let signed = i128::try_from(magnitude).map_err(|_| Self::range_error(negative))?;
            let coefficient = if negative { -signed } else { signed };
            return Self::from_parts(coefficient, DIVISION_SCALE);
        }

        let exponent = u8::try_from(-exponent).map_err(|_| Self::range_error(negative))?;
        let denominator = divisor
            .checked_mul(pow10(exponent))
            .ok_or_else(|| Self::range_error(negative))?;
        let quotient = dividend / denominator;
        let remainder = dividend % denominator;
        let rounded = if remainder >= denominator - remainder {
            quotient.checked_add(1).ok_or(Self::range_error(negative))?
        } else {
            quotient
        };
        Self::finish_division(rounded, negative)
    }

    /// Exact remainder with the sign of the dividend.
    pub fn checked_rem(self, other: Self) -> Result<Self, DecimalError> {
        if other.coefficient == 0 {
            return Err(DecimalError::RemainderByZero);
        }
        let scale = self.scale.max(other.scale);
        let left = Self::align(self.coefficient, self.scale, scale)?;
        let right = Self::align(other.coefficient, other.scale, scale)?;
        let remainder = left
            .checked_rem(right)
            .ok_or(DecimalError::ResultTooLarge)?;
        Self::from_parts(remainder, scale)
    }

    /// Explicit rounding to `places` decimal places, ties away from zero.
    pub fn round_to(self, places: u32) -> Result<Self, DecimalError> {
        if places > u32::from(MAX_SCALE) {
            return Err(DecimalError::InvalidRoundPlaces);
        }
        let places = places as u8;
        if self.scale <= places {
            return Ok(self);
        }
        let drop = self.scale - places;
        let divisor = pow10(drop);
        let magnitude = self.coefficient.unsigned_abs();
        let quotient = magnitude / divisor;
        let remainder = magnitude % divisor;
        let rounded = if remainder * 2 >= divisor {
            quotient + 1
        } else {
            quotient
        };
        let signed = i128::try_from(rounded).map_err(|_| {
            if self.coefficient < 0 {
                DecimalError::ResultTooSmall
            } else {
                DecimalError::ResultTooLarge
            }
        })?;
        let coefficient = if self.coefficient < 0 {
            -signed
        } else {
            signed
        };
        Self::from_parts(coefficient, places)
    }

    /// Checked negation.
    pub fn checked_neg(self) -> Result<Self, DecimalError> {
        if self.coefficient == 0 {
            return Ok(Self::ZERO);
        }
        let coefficient = self
            .coefficient
            .checked_neg()
            .ok_or(DecimalError::ResultTooLarge)?;
        Self::from_parts(coefficient, self.scale)
    }

    /// Absolute value, checked against ViLok's positive range.
    pub fn checked_abs(self) -> Result<Self, DecimalError> {
        if self.coefficient < 0 {
            self.checked_neg()
        } else {
            Ok(self)
        }
    }
}

impl From<i64> for Decimal {
    fn from(value: i64) -> Self {
        Self {
            coefficient: i128::from(value),
            scale: 0,
        }
    }
}

impl FromStr for Decimal {
    type Err = DecimalError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::parse(text)
    }
}

impl Ord for Decimal {
    fn cmp(&self, other: &Self) -> Ordering {
        let scale = self.scale.max(other.scale);
        // Canonical bounds guarantee both aligned coefficients fit in i128:
        // at scale 18 the largest coefficient is below 2^63 * 10^18 < i128::MAX.
        let left = self.coefficient * pow10(scale - self.scale) as i128;
        let right = other.coefficient * pow10(scale - other.scale) as i128;
        left.cmp(&right)
    }
}

impl PartialOrd for Decimal {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for Decimal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.coefficient == 0 {
            return formatter.write_str("0");
        }
        if self.coefficient < 0 {
            formatter.write_str("-")?;
        }
        let digits = self.coefficient.unsigned_abs().to_string();
        let scale = usize::from(self.scale);
        if scale == 0 {
            return formatter.write_str(&digits);
        }
        if digits.len() > scale {
            let split = digits.len() - scale;
            formatter.write_str(&digits[..split])?;
            formatter.write_str(".")?;
            formatter.write_str(&digits[split..])
        } else {
            formatter.write_str("0.")?;
            for _ in 0..(scale - digits.len()) {
                formatter.write_str("0")?;
            }
            formatter.write_str(&digits)
        }
    }
}

/// Small fixed-width unsigned helper for exact intermediate products and
/// division. Four 64-bit limbs, little-endian, no allocation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct U256([u64; 4]);

impl U256 {
    const ZERO: Self = Self([0; 4]);

    fn from_u128(value: u128) -> Self {
        Self([value as u64, (value >> 64) as u64, 0, 0])
    }

    fn to_u128(self) -> Option<u128> {
        if self.0[2] != 0 || self.0[3] != 0 {
            return None;
        }
        Some(u128::from(self.0[0]) | (u128::from(self.0[1]) << 64))
    }

    fn bit(self, bit: usize) -> u64 {
        (self.0[bit / 64] >> (bit % 64)) & 1
    }

    fn set_bit(&mut self, bit: usize) {
        self.0[bit / 64] |= 1u64 << (bit % 64);
    }

    fn add_shifted(limbs: &mut [u64; 4], start: usize, value: u128) {
        let mut carry = value;
        let mut index = start;
        while carry != 0 {
            debug_assert!(index < 4, "product of two u128 values fits in U256");
            if index >= 4 {
                return;
            }
            let sum = u128::from(limbs[index]) + (carry & u128::from(u64::MAX));
            limbs[index] = sum as u64;
            carry = (carry >> 64) + (sum >> 64);
            index += 1;
        }
    }

    fn mul_u128(left: u128, right: u128) -> Self {
        let left = [left as u64, (left >> 64) as u64];
        let right = [right as u64, (right >> 64) as u64];
        let mut limbs = [0u64; 4];
        for (left_index, &left_limb) in left.iter().enumerate() {
            for (right_index, &right_limb) in right.iter().enumerate() {
                let product = u128::from(left_limb) * u128::from(right_limb);
                Self::add_shifted(&mut limbs, left_index + right_index, product);
            }
        }
        Self(limbs)
    }

    fn add_one(mut self) -> Self {
        for limb in &mut self.0 {
            let (value, overflow) = limb.overflowing_add(1);
            *limb = value;
            if !overflow {
                return self;
            }
        }
        debug_assert!(false, "quotient is bounded well below U256::MAX");
        self
    }

    fn div_rem_small(self, divisor: u64) -> (Self, u64) {
        debug_assert!(divisor != 0);
        let divisor = u128::from(divisor);
        let mut quotient = [0u64; 4];
        let mut remainder = 0u128;
        for index in (0..4).rev() {
            let current = (remainder << 64) | u128::from(self.0[index]);
            quotient[index] = (current / divisor) as u64;
            remainder = current % divisor;
        }
        (Self(quotient), remainder as u64)
    }

    fn div_rem_u128(self, divisor: u128) -> (Self, u128) {
        debug_assert!(divisor != 0);
        let mut quotient = Self::ZERO;
        let mut remainder = 0u128;
        for bit in (0..256).rev() {
            let overflow = remainder >> 127;
            let shifted = (remainder << 1) | u128::from(self.bit(bit));
            if overflow != 0 || shifted >= divisor {
                // When overflow is set, the true value is 2^128 + shifted.
                // Subtracting modulo 2^128 yields the exact remainder, which is
                // below divisor and therefore fits in u128.
                remainder = shifted.wrapping_sub(divisor);
                quotient.set_bit(bit);
            } else {
                remainder = shifted;
            }
        }
        (quotient, remainder)
    }
}

impl Ord for U256 {
    fn cmp(&self, other: &Self) -> Ordering {
        for index in (0..4).rev() {
            match self.0[index].cmp(&other.0[index]) {
                Ordering::Equal => {}
                ordering => return ordering,
            }
        }
        Ordering::Equal
    }
}

impl PartialOrd for U256 {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[cfg(test)]
mod tests;
