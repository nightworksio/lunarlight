//! How long a session waits before it connects again, and the draws that
//! spread its waits.

use std::time::Duration;

use lunarlight_rand::Random;

/// How long a session waits before it connects again: [`first`](Self::first)
/// after a connection is lost, doubled each time the next one is lost before
/// the platform took the session up, up to [`longest`](Self::longest).
///
/// A connection the platform took up starts the waits from the first again,
/// so a session that was held for an hour and dropped waits as little as one
/// that never dropped. One that the platform keeps refusing is asked less
/// and less often.
///
/// With [`jitter`](Self::jitter), each wait falls between half of it and all
/// of it, so sessions that lost their connections together, because the
/// platform dropped them all, do not all connect again at once. Where it
/// falls is worked out in whole milliseconds from a draw of 16 bits, so every
/// language waits alike for the same draw:
///
/// ```text
/// wait  = first × 2^failures, held to longest, in whole milliseconds
/// half  = wait ÷ 2, rounded down
/// moved = half + half × draw ÷ 65,536, rounded down
/// ```
///
/// where the draw is two random bytes read as a big-endian number. Where no
/// draw can be made, the wait is not moved.
///
/// ```
/// use std::time::Duration;
///
/// use lunarlight_gateway::Backoff;
///
/// let backoff = Backoff { jitter: false, ..Backoff::STANDARD };
/// assert_eq!(backoff.wait(0, None), Duration::from_secs(1));
/// assert_eq!(backoff.wait(3, None), Duration::from_secs(8));
/// assert_eq!(backoff.wait(9, None), Duration::from_mins(1));
/// assert_eq!(Backoff::STANDARD.wait(1, Some(32_768)), Duration::from_millis(1_500));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Backoff {
    /// The wait after a connection is lost that the platform had taken up.
    pub first: Duration,
    /// The longest wait. One shorter than the first is taken as the first.
    pub longest: Duration,
    /// Whether each wait falls between half of it and all of it.
    pub jitter: bool,
}

impl Backoff {
    /// A second at first, a minute at most, jittered: a dropped connection
    /// is back within a second, and a platform that is down is asked once a
    /// minute by each session, spread across the minute.
    pub const STANDARD: Self = Self {
        first: Duration::from_secs(1),
        longest: Duration::from_mins(1),
        jitter: true,
    };

    /// The wait after `failures` connections in a row were lost before the
    /// platform took the session up, the first being 0, moved by `draw` as
    /// the [rule](Self) works it out.
    #[must_use]
    pub fn wait(&self, failures: u32, draw: Option<u16>) -> Duration {
        let longest = self.longest.max(self.first);
        let wait = 2_u32
            .checked_pow(failures)
            .and_then(|times| self.first.checked_mul(times))
            .map_or(longest, |doubled| doubled.min(longest));
        match (self.jitter, draw) {
            (true, Some(draw)) => {
                let half = millis(wait) / 2;
                Duration::from_millis(half.saturating_add(share(half, draw)))
            }
            _ => wait,
        }
    }
}

impl Default for Backoff {
    fn default() -> Self {
        Self::STANDARD
    }
}

/// Two random bytes from `random`, read as a big-endian number, or nothing
/// where the host has none to give: a draw only spreads a wait, so a session
/// that cannot draw waits all of it rather than stopping.
pub(crate) fn draw(random: &impl Random) -> Option<u16> {
    let mut bytes = [0; 2];
    random.fill(&mut bytes).ok()?;
    Some(u16::from_be_bytes(bytes))
}

/// The share of `whole` milliseconds that `draw` is of 65,536, rounded down.
pub(crate) fn share(whole: u64, draw: u16) -> u64 {
    let shared = u128::from(whole)
        .saturating_mul(u128::from(draw))
        .checked_shr(16)
        .unwrap_or_default();
    u64::try_from(shared).unwrap_or(u64::MAX)
}

/// `wait` in whole milliseconds, rounded down.
pub(crate) fn millis(wait: Duration) -> u64 {
    u64::try_from(wait.as_millis()).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use lunarlight_testkit::FakeRandom;

    use super::*;

    const STEADY: Backoff = Backoff {
        first: Duration::from_secs(2),
        longest: Duration::from_secs(5),
        jitter: false,
    };

    #[test]
    fn a_wait_doubles_up_to_the_longest() {
        let waits: Vec<Duration> = (0..4).map(|failures| STEADY.wait(failures, None)).collect();
        assert_eq!(waits, [2, 4, 5, 5].map(Duration::from_secs));
        assert_eq!(STEADY.wait(u32::MAX, Some(0)), Duration::from_secs(5));
        let doubling_past_any_duration = Backoff {
            first: Duration::MAX,
            longest: Duration::MAX,
            jitter: false,
        };
        assert_eq!(doubling_past_any_duration.wait(1, None), Duration::MAX);
    }

    #[test]
    fn a_longest_shorter_than_the_first_is_the_first() {
        let backwards = Backoff {
            longest: Duration::from_secs(1),
            ..STEADY
        };
        assert_eq!(backwards.wait(3, None), Duration::from_secs(2));
    }

    #[test]
    fn a_jittered_wait_falls_between_half_of_it_and_all_of_it() {
        let jittered = Backoff {
            jitter: true,
            ..STEADY
        };
        assert_eq!(jittered.wait(0, Some(0)), Duration::from_secs(1));
        assert_eq!(jittered.wait(0, Some(32_768)), Duration::from_millis(1_500));
        assert_eq!(
            jittered.wait(0, Some(u16::MAX)),
            Duration::from_millis(1_999)
        );
        assert_eq!(jittered.wait(0, None), Duration::from_secs(2));
        assert_eq!(STEADY.wait(0, Some(0)), Duration::from_secs(2));
        let odd = Backoff {
            first: Duration::from_millis(3),
            ..jittered
        };
        assert_eq!(odd.wait(0, Some(u16::MAX)), Duration::from_millis(1));
    }

    #[test]
    fn the_standard_waits_a_second_to_a_minute_jittered() {
        assert_eq!(Backoff::default(), Backoff::STANDARD);
        assert_eq!(
            Backoff::STANDARD,
            Backoff {
                first: Duration::from_secs(1),
                longest: Duration::from_mins(1),
                jitter: true,
            }
        );
    }

    #[test]
    fn a_draw_is_two_bytes_big_endian_or_none_where_the_host_has_none() {
        let random = FakeRandom::of([0x12, 0x34, 0xff]);
        assert_eq!(draw(&random), Some(0x1234));
        assert_eq!(draw(&random), None);
    }

    #[test]
    fn a_share_is_rounded_down_and_never_overflows() {
        assert_eq!(share(1_000, 32_768), 500);
        assert_eq!(share(1_000, 0), 0);
        assert_eq!(share(1_000, u16::MAX), 999);
        assert_eq!(share(u64::MAX, u16::MAX), u64::MAX - (u64::MAX >> 16) - 1);
        assert_eq!(millis(Duration::from_micros(1_999)), 1);
        assert_eq!(millis(Duration::MAX), u64::MAX);
    }
}
