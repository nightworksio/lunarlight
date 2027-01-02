//! A Durable Object's alarm, apart from the runtime: the instant it is set
//! for as the runtime holds one, what an application is told as it fires, and
//! what its answer has the platform do.

use std::fmt;
use std::time::{Duration, SystemTime};

use lunarlight_queue::WorkError;
use lunarlight_withheld::Quoted;

/// How many times the platform fires an alarm again whose work failed, after
/// waits that double from two seconds.
pub const ALARM_RETRIES: u32 = 6;

/// The last millisecond after the Unix epoch JavaScript's `Date` holds.
const LAST: u128 = 8_640_000_000_000_000;

/// The instant an alarm is set for that is to fire at `at`, where it is `now`,
/// as [`milliseconds`] writes it: a millisecond from now at the least.
///
/// One set for now or earlier from within an alarm's own work may be cleared as
/// that work ends, and never fire.
pub(crate) fn set_for(at: SystemTime, now: SystemTime) -> Option<f64> {
    milliseconds(at.max(now.checked_add(Duration::from_millis(1))?))
}

/// The instant an alarm that is to fire by `at` is set for, where it is `set`
/// already, or none where it is left as it is: it fires by then.
///
/// An object has one alarm, which may be several works' at once. One moved to
/// a later instant would put off the work that set it for the sooner.
pub(crate) fn moved(set: Option<SystemTime>, at: SystemTime) -> Option<SystemTime> {
    set.is_none_or(|set| at < set).then_some(at)
}

/// The milliseconds after the Unix epoch that `at` is, as JavaScript's number,
/// rounded up so that nothing fires before its instant. One before the epoch
/// is the epoch, which has passed as well. None where `Date` holds no such
/// instant.
fn milliseconds(at: SystemTime) -> Option<f64> {
    let since = at
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default();
    let part = since.subsec_nanos().checked_rem(1_000_000)?;
    let whole = since.as_millis().checked_add(u128::from(part > 0))?;
    // Every whole number up to `LAST` is one a double holds, and its decimal
    // writing is read back as it.
    let whole = Some(whole).filter(|whole| *whole <= LAST)?;
    whole.to_string().parse().ok()
}

/// What an application is told as its object's alarm fires.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Woken {
    due: Option<SystemTime>,
    retries: u32,
}

impl Woken {
    /// An alarm set for `due`, fired again `retries` times.
    pub(crate) const fn new(due: Option<SystemTime>, retries: u32) -> Self {
        Self { due, retries }
    }

    /// The instant it was set for, where the platform says it. It fires at
    /// that instant or later, and never before.
    #[must_use]
    pub const fn due(&self) -> Option<SystemTime> {
        self.due
    }

    /// How many times it fired before for the same instant and its work
    /// failed: none for the first.
    #[must_use]
    pub const fn retries(&self) -> u32 {
        self.retries
    }

    /// Whether the platform fires it no more where this work fails too, which
    /// is so after [`ALARM_RETRIES`]: what is still to be done then needs an
    /// alarm set anew.
    #[must_use]
    pub const fn is_last(&self) -> bool {
        self.retries >= ALARM_RETRIES
    }
}

/// What the host does once the work of an alarm answered.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Then {
    /// Nothing: it is done, or will never be.
    Rest,
    /// It throws, so that the platform fires the alarm again after its own
    /// wait.
    Throw,
    /// It sets the alarm after the wait the failure names, where the work set
    /// none itself.
    Again(Duration),
}

/// What `worked` has the host do, and the line it writes of it.
pub(crate) fn decided(worked: Result<(), WorkError>, woken: Woken) -> (Then, Option<String>) {
    let Err(failure) = worked else {
        return (Then::Rest, None);
    };
    let reason = failure.reason();
    match failure.named() {
        Some(wait) => {
            let line = format!("an alarm's work failed, and is done again in {wait:?}: {reason}");
            (Then::Again(wait), Some(line))
        }
        None if !failure.passes() => {
            let line = format!("an alarm's work failed for good: {reason}");
            (Then::Rest, Some(line))
        }
        None if woken.is_last() => {
            let line =
                format!("an alarm's work failed at its last retry, and no alarm is left: {reason}");
            (Then::Throw, Some(line))
        }
        None => {
            let line = format!("an alarm's work failed, and the platform fires it again: {reason}");
            (Then::Throw, Some(line))
        }
    }
}

/// Why an alarm was not set, moved, read or cleared.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum AlarmError {
    /// The instant is past the last a `Date` of JavaScript's holds.
    Untimed,
    /// The object's storage did not keep it, as the runtime said, with every
    /// credential in its words withheld.
    Storage(Quoted),
}

impl AlarmError {
    /// The error's kind, in `snake_case`: `untimed` or `storage`.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Untimed => "untimed",
            Self::Storage(_) => "storage",
        }
    }
}

impl fmt::Display for AlarmError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Untimed => f.write_str("the alarm's instant is past the last one there is"),
            Self::Storage(said) => write!(f, "the object's alarm could not be reached: {said}"),
        }
    }
}

impl std::error::Error for AlarmError {}

#[cfg(test)]
mod tests {
    use super::*;

    /// `milliseconds` and `nanoseconds` after the epoch.
    fn after(milliseconds: u64, nanoseconds: u32) -> SystemTime {
        let nanoseconds = Duration::new(0, nanoseconds);
        let since = Duration::from_millis(milliseconds).checked_add(nanoseconds);
        SystemTime::UNIX_EPOCH.checked_add(since.unwrap()).unwrap()
    }

    #[test]
    fn an_instant_is_rounded_up_to_the_millisecond_and_held_to_what_a_date_holds() {
        let written = |at| milliseconds(at).map(|held| held.to_string());
        assert_eq!(written(after(1_500, 0)).as_deref(), Some("1500"));
        assert_eq!(written(after(1_500, 1)).as_deref(), Some("1501"));
        assert_eq!(written(after(1_500, 999_999)).as_deref(), Some("1501"));
        let before = SystemTime::UNIX_EPOCH.checked_sub(Duration::from_secs(5));
        assert_eq!(written(before.unwrap()).as_deref(), Some("0"));
        let last = 8_640_000_000_000_000;
        assert_eq!(written(after(last, 0)).as_deref(), Some("8640000000000000"));
        assert_eq!(milliseconds(after(last, 1)), None);
    }

    #[test]
    fn an_alarm_is_set_a_millisecond_from_now_at_the_least() {
        let now = after(5_000, 0);
        for (at, set) in [(0, 5_001), (5_000, 5_001), (5_001, 5_001), (9_000, 9_000)] {
            assert_eq!(set_for(after(at, 0), now), milliseconds(after(set, 0)));
        }
    }

    #[test]
    fn an_alarm_is_moved_to_a_sooner_instant_and_put_off_to_none() {
        let at = after(5_000, 0);
        assert_eq!(moved(None, at), Some(at), "none is set");
        assert_eq!(moved(Some(after(9_000, 0)), at), Some(at));
        assert_eq!(moved(Some(after(5_000, 1)), at), Some(at));
        for sooner in [at, after(4_999, 0), after(0, 0)] {
            assert_eq!(moved(Some(sooner), at), None, "{sooner:?}");
        }
    }

    #[test]
    fn an_alarm_says_which_retry_is_its_last() {
        let due = after(1_000, 0);
        let first = Woken::new(Some(due), 0);
        assert_eq!((first.due(), first.retries()), (Some(due), 0));
        assert!(!first.is_last());
        assert!(!Woken::new(None, 5).is_last());
        let last = Woken::new(None, 6);
        assert_eq!((last.retries(), last.is_last()), (6, true));
    }

    #[test]
    fn what_the_work_answers_has_the_platform_or_the_host_do_it_again_or_nobody() {
        let (first, last) = (Woken::new(None, 0), Woken::new(None, ALARM_RETRIES));
        assert_eq!(decided(Ok(()), last), (Then::Rest, None));
        let wait = Duration::from_secs(90);
        for (failure, woken, then, said) in [
            (
                WorkError::again("busy"),
                first,
                Then::Throw,
                "fires it again: busy",
            ),
            (
                WorkError::again("busy"),
                last,
                Then::Throw,
                "no alarm is left: busy",
            ),
            (
                WorkError::after("busy", wait),
                last,
                Then::Again(wait),
                "again in 90s: busy",
            ),
            (
                WorkError::never("gone"),
                first,
                Then::Rest,
                "for good: gone",
            ),
        ] {
            let (decided, line) = decided(Err(failure), woken);
            assert_eq!(decided, then);
            assert!(line.unwrap().ends_with(said), "{said}");
        }
    }

    #[test]
    fn an_alarm_not_set_says_why() {
        let storage = AlarmError::Storage(Quoted::new("password=hunter2 refused"));
        assert_eq!(
            (storage.kind(), AlarmError::Untimed.kind()),
            ("storage", "untimed")
        );
        assert!(!storage.to_string().contains("hunter2"), "{storage}");
        assert!(AlarmError::Untimed.to_string().contains("past the last"));
    }
}
