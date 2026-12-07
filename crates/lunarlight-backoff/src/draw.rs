//! The share of a wait a draw is.

use std::time::Duration;

/// The share of `whole` that `draw` is of 65,536, in whole milliseconds,
/// rounded down: from nothing for a draw of 0 to just short of all of it
/// for one of 65,535.
#[must_use]
pub fn share(whole: Duration, draw: u16) -> Duration {
    Duration::from_millis(share_millis(millis(whole), draw))
}

/// The share of `whole` milliseconds that `draw` is of 65,536, rounded
/// down.
pub(crate) fn share_millis(whole: u64, draw: u16) -> u64 {
    let shared = u128::from(whole)
        .saturating_mul(u128::from(draw))
        .checked_shr(16)
        .unwrap_or_default();
    u64::try_from(shared).unwrap_or(u64::MAX)
}

/// `wait` in whole milliseconds, rounded down, and the most there are
/// where it is longer.
pub(crate) fn millis(wait: Duration) -> u64 {
    u64::try_from(wait.as_millis()).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_share_is_rounded_down_and_never_overflows() {
        assert_eq!(share_millis(1_000, 32_768), 500);
        assert_eq!(share_millis(1_000, 0), 0);
        assert_eq!(share_millis(1_000, u16::MAX), 999);
        assert_eq!(
            share_millis(u64::MAX, u16::MAX),
            u64::MAX - (u64::MAX >> 16) - 1
        );
        assert_eq!(millis(Duration::from_micros(1_999)), 1);
        assert_eq!(millis(Duration::MAX), u64::MAX);
        assert_eq!(
            share(Duration::from_micros(41_250_900), 32_768),
            Duration::from_millis(20_625)
        );
    }
}
