//! A wait moved by a share of it either way.

use std::time::Duration;

use crate::MOST_INSTANT_MS;

/// How far, as a share of it, a wait is moved at random, shorter or
/// longer: a tenth moves a wait of a second to anywhere from 900 to 1,100
/// milliseconds.
///
/// Many clients that failed at the same moment, because the service they
/// share went down, would otherwise all ask again at the same moment, and
/// again after the same doubled wait, each time all at once. Moved apart at
/// random, they reach the service spread out as it comes back.
///
/// It is for a wait the client chose. One the service named, in
/// `Retry-After` or anywhere else, is best waited as it is: shorter would
/// ask before the service said to, and the service has already spread its
/// clients as it chose.
///
/// The move is worked out in whole milliseconds from a draw of 16 bits, so
/// every language moves a wait alike for the same draw:
///
/// ```text
/// base   = the wait in whole milliseconds, rounded down
/// spread = base × percent ÷ 100, rounded down
/// moved  = base − spread + (2 × spread × draw) ÷ 65,536, rounded down,
///          held to the longer of base and 2^53 − 1
/// ```
///
/// where the draw is two random bytes read as a big-endian number, from 0
/// to 65,535. The moved wait is at least `base − spread` and less than
/// `base + spread`, and on average `base`. A wait of no more than
/// [`MOST_INSTANT_MS`], the most milliseconds every language counts
/// exactly, is moved to no more than it, as a twin that counts in doubles
/// moves it; a longer one is never moved longer, and one past 2^64 − 1
/// milliseconds, some 585 million years, comes out at that, whatever the
/// percent.
///
/// ```
/// use std::time::Duration;
///
/// use lunarlight_backoff::Jitter;
///
/// let second = Duration::from_secs(1);
/// assert_eq!(Jitter::TENTH.spread(second, 0), Duration::from_millis(900));
/// assert_eq!(Jitter::TENTH.spread(second, 32_768), second);
/// assert_eq!(Jitter::TENTH.spread(second, 65_535), Duration::from_millis(1_099));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Jitter(u8);

impl Jitter {
    /// A tenth of the wait either way: enough to spread clients that failed
    /// together, and too little to change how long a run waits in all.
    pub const TENTH: Self = Self(10);

    /// `percent` of the wait either way, where that is no more than all of
    /// it: a wait is never moved to below nothing.
    #[must_use]
    pub const fn percent(percent: u8) -> Option<Self> {
        if percent <= 100 {
            Some(Self(percent))
        } else {
            None
        }
    }

    /// The share of the wait it moves it by, in percent.
    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }

    /// `wait`, moved as `draw` says, as the [rule](Self) works it out.
    #[must_use]
    pub fn spread(self, wait: Duration, draw: u16) -> Duration {
        let base = wait.as_millis();
        // A wait's milliseconds fit in 128 bits, but a product of them may
        // not: each step is checked, and one that cannot be made leaves the
        // milliseconds as they were.
        let moved = base
            .checked_mul(u128::from(self.0))
            .map(|spread| spread / 100)
            .and_then(|spread| {
                let within = spread
                    .checked_mul(2)?
                    .checked_mul(u128::from(draw))?
                    .checked_shr(16)?;
                base.checked_sub(spread)?.checked_add(within)
            })
            .unwrap_or(base);
        let most = base.max(u128::from(MOST_INSTANT_MS));
        Duration::from_millis(u64::try_from(moved.min(most)).unwrap_or(u64::MAX))
    }
}

#[cfg(test)]
mod tests;
