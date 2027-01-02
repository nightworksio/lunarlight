//! Layer 0, base: a double cut to a whole number, and a whole number's
//! nearest double, each exactly and without a cast.
//!
//! A cast with `as` between a double and an `i64` saturates, rounds or
//! wraps and does not say which, and the pedantic lints the workspace holds
//! every crate to refuse one. What a crate wants instead is one of two
//! answers, and both are worked out here from the bits of a double, so each
//! is the same on every target:
//!
//! - [`whole`]: a double without what follows its point, and none where it
//!   is no number or is past what an `i64` holds.
//! - [`double`]: the double nearest a whole number, which is the number
//!   itself up to two to the fifty-third.
//!
//! ```
//! use lunarlight_number::{double, whole};
//!
//! assert_eq!(whole(-2.75), Some(-2));
//! assert_eq!(whole(1e19), None);
//! assert_eq!(whole(f64::NAN), None);
//! assert_eq!(double(-4_294_967_297), -4_294_967_297.0);
//! assert_eq!(double(9_007_199_254_740_993), 9_007_199_254_740_992.0);
//! ```
//!
//! `promql` counts lengths of time, moments, `topk`'s number and the bits
//! of its operators with them, and `exposition` writes a whole sample as a
//! double. A crate that only wants a double cut to an `i64` takes this one
//! and nothing of a format.
//!
//! No dependencies, and no vectors: every other language has numbers of
//! its own, and no twin carries these.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is saturating, and each shift is by less than the bits it shifts.
#![deny(clippy::arithmetic_side_effects)]

/// `value` without what follows its point; none where it is no number, or
/// past what an `i64` holds.
///
/// ```
/// use lunarlight_number::whole;
///
/// assert_eq!(whole(-2.75), Some(-2));
/// assert_eq!(whole(-9_223_372_036_854_775_808.0), Some(i64::MIN));
/// assert_eq!(whole(9_223_372_036_854_775_808.0), None);
/// ```
#[must_use]
pub fn whole(value: f64) -> Option<i64> {
    /// How many bits of a double hold its digits, below its power of two.
    const DIGITS: u32 = 52;
    /// How many bits are left above those and the first digit.
    const ABOVE: u32 = 11;
    let bits = value.to_bits();
    let power = u32::try_from((bits >> DIGITS) & 0x7ff).ok()?;
    // The first digit of a double is always 1, and is not written.
    let digits = (bits & 0x000f_ffff_ffff_ffff).saturating_add(0x0010_0000_0000_0000);
    // A double is its digits times two to its power, whose bias is 1023.
    let size = match power.checked_sub(1023) {
        None => 0,
        // From the top of the 64 bits down to where the power has them.
        Some(up) if up < 63 => (digits << ABOVE) >> 63_u32.saturating_sub(up),
        Some(63) if bits == (-9_223_372_036_854_775_808.0_f64).to_bits() => {
            return Some(i64::MIN);
        }
        Some(_) => return None,
    };
    let size = i64::try_from(size).ok()?;
    Some(if value.is_sign_negative() {
        size.saturating_neg()
    } else {
        size
    })
}

/// The double nearest to `value`, which is `value` itself up to two to the
/// fifty-third.
///
/// ```
/// use lunarlight_number::double;
///
/// assert_eq!(double(1_767_225_600_123), 1_767_225_600_123.0);
/// assert_eq!(double(i64::MAX), 9_223_372_036_854_775_808.0);
/// ```
#[must_use]
pub fn double(value: i64) -> f64 {
    /// How many times the high half counts.
    const HIGH: f64 = 4_294_967_296.0;
    // Each half is a double exactly, so their sum is rounded once.
    let high = i32::try_from(value >> 32).unwrap_or_default();
    let low = u32::try_from(value & 0xffff_ffff).unwrap_or_default();
    f64::from(high) * HIGH + f64::from(low)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_double_is_cut_to_a_whole_number_exactly() {
        for (value, cut) in [
            (0.0, 0),
            (-0.0, 0),
            (0.999, 0),
            (-0.999, 0),
            (1.0, 1),
            (1.999, 1),
            (-7.5, -7),
            (4_503_599_627_370_496.0, 4_503_599_627_370_496),
            (4_503_599_627_370_497.0, 4_503_599_627_370_497),
            (9_007_199_254_740_992.0, 9_007_199_254_740_992),
            (4_611_686_018_427_387_904.0, 4_611_686_018_427_387_904),
            (-4_611_686_018_427_387_904.0, -4_611_686_018_427_387_904),
            (-9_223_372_036_854_775_808.0, i64::MIN),
        ] {
            assert_eq!(whole(value), Some(cut), "{value}");
        }
        for value in [
            9_223_372_036_854_775_808.0,
            -1e19,
            f64::NAN,
            f64::INFINITY,
            f64::NEG_INFINITY,
        ] {
            assert_eq!(whole(value), None, "{value}");
        }
    }

    #[test]
    fn a_whole_number_is_the_nearest_double() {
        for (value, nearest) in [
            (0, 0.0),
            (-1, -1.0),
            (1_767_225_600_123, 1_767_225_600_123.0),
            (-4_294_967_297, -4_294_967_297.0),
            (9_007_199_254_740_993, 9_007_199_254_740_992.0),
            (9_007_199_254_740_995, 9_007_199_254_740_996.0),
            (i64::MAX, 9_223_372_036_854_775_808.0),
            (i64::MIN, -9_223_372_036_854_775_808.0),
        ] {
            assert_eq!(Some(double(value)), Some(nearest), "{value}");
        }
    }
}
