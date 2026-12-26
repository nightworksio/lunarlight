//! When a subscriber that keeps failing is sent nothing more.

use std::time::Duration;

/// When a subscriber is switched off: once it failed so many times in a
/// row, and the first of them was so long ago.
///
/// Both have to hold. A subscriber that is sent a thousand webhooks a
/// minute fails a thousand times in a minute's outage, and one that is sent
/// one a month fails once in a month. One webhook it takes ends the row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rule {
    /// How many times it fails in a row, each try counted.
    pub failures: u32,
    /// How long it has failed for.
    pub over: Duration,
}

impl Rule {
    /// Ten failures in a row over three days: longer than a weekend, after
    /// which somebody would have seen it.
    pub const STANDARD: Self = Self {
        failures: 10,
        over: Duration::from_hours(72),
    };

    /// Never, however long it fails. One that answers `410 Gone` is
    /// switched off all the same, as it asked for that itself.
    pub const NEVER: Self = Self {
        failures: u32::MAX,
        over: Duration::MAX,
    };

    /// Whether a subscriber that failed `failures` times in a row over
    /// `millis` milliseconds is switched off.
    pub(crate) fn ends(&self, failures: u32, millis: i64) -> bool {
        failures >= self.failures
            && u128::try_from(millis).is_ok_and(|millis| millis >= self.over.as_millis())
    }
}

impl Default for Rule {
    fn default() -> Self {
        Self::STANDARD
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_is_switched_off_that_failed_often_enough_for_long_enough() {
        let rule = Rule {
            failures: 3,
            over: Duration::from_secs(5),
        };
        assert!(rule.ends(3, 5_000));
        assert!(rule.ends(4, 5_001));
        assert!(!rule.ends(2, 5_000), "too few");
        assert!(!rule.ends(3, 4_999), "too soon");
        assert!(!rule.ends(3, -1), "a clock that went back tells nothing");
        assert!(!Rule::NEVER.ends(u32::MAX, i64::MAX));
        assert_eq!(Rule::default(), Rule::STANDARD);
        assert!(Rule::STANDARD.ends(10, 3 * 24 * 60 * 60 * 1_000));
    }
}
