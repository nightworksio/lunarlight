//! How long a session is kept: unused, and at all.

use std::time::Duration;

use lunarlight_clock::whole_seconds;

/// How long a session is kept unused unless the caller says.
pub const IDLE: Duration = Duration::from_hours(2);

/// How long a session is kept from its sign-in, however much it is used,
/// unless the caller says.
pub const ABSOLUTE: Duration = Duration::from_hours(24);

/// How often, at most, a session's last use is written: every request that
/// writes it is a write to the store, and a minute's error is nothing to an
/// idle time of hours. A session kept idle for less is written at half its
/// idle time.
pub const TOUCH: Duration = Duration::from_secs(60);

/// How long a session is kept unused, and how long from its sign-in.
///
/// Each is counted in whole seconds, as a session's times are kept. A
/// session is ended once it is older than its absolute lifetime, and
/// before that once it is left unused for its idle time: both are asked of
/// every request that carries it, by [`standing`](Limits::standing).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    idle: Duration,
    absolute: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Self::new()
    }
}

impl Limits {
    /// Sessions kept [`IDLE`] unused and [`ABSOLUTE`] at most.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            idle: IDLE,
            absolute: ABSOLUTE,
        }
    }

    /// The same, a session kept `idle` unused: one not used for that long
    /// is ended when it is next presented.
    #[must_use]
    pub const fn idle(self, idle: Duration) -> Self {
        Self { idle, ..self }
    }

    /// The same, a session kept `absolute` at most from its sign-in, however
    /// much it is used, and its cookie kept by the browser as long.
    #[must_use]
    pub const fn absolute(self, absolute: Duration) -> Self {
        Self { absolute, ..self }
    }

    /// How long a session is kept unused.
    #[must_use]
    pub const fn most_idle(&self) -> Duration {
        self.idle
    }

    /// How long a session is kept from its sign-in.
    #[must_use]
    pub const fn most_absolute(&self) -> Duration {
        self.absolute
    }

    /// Where a session signed in to at `created` and last written as used
    /// at `seen` stands at `now`, each in whole seconds since the Unix
    /// epoch, as `clock`'s `whole_second` counts one.
    ///
    /// It is [`Standing::Expired`] from its sign-in and its absolute
    /// lifetime on, which is asked first, so a session used all along still
    /// ends; [`Standing::Idle`] from its last use and its idle time on; and
    /// live otherwise, [`Standing::Touch`] where its last use was written
    /// [`TOUCH`] ago or more, or half its idle time where that is less, and
    /// is written again now.
    #[must_use]
    pub fn standing(&self, created: i64, seen: i64, now: i64) -> Standing {
        if now >= created.saturating_add(whole_seconds(self.absolute)) {
            return Standing::Expired;
        }
        if now >= seen.saturating_add(whole_seconds(self.idle)) {
            return Standing::Idle;
        }
        if now.saturating_sub(seen) >= whole_seconds(self.touch()) {
            Standing::Touch
        } else {
            Standing::Live
        }
    }

    /// How long a session signed in to at `created` is kept from `now`,
    /// each in whole seconds, at most: what its cookie's `Max-Age` says,
    /// none where it has expired.
    #[must_use]
    pub fn left(&self, created: i64, now: i64) -> Duration {
        let end = created.saturating_add(whole_seconds(self.absolute));
        let left = end.saturating_sub(now);
        Duration::from_secs(u64::try_from(left).unwrap_or_default())
    }

    /// How long a session goes unused before its use is written again.
    fn touch(&self) -> Duration {
        TOUCH.min(self.idle.checked_div(2).unwrap_or_default())
    }
}

/// Where a session stands when a request carries it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Standing {
    /// It holds, and its last use was written lately.
    Live,
    /// It holds, and its last use is written again now.
    Touch,
    /// It was left unused for its idle time, and is ended.
    Idle,
    /// It is older than its absolute lifetime, and is ended.
    Expired,
}

impl Standing {
    /// Its name, in `snake_case`, as a vector writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Live => "live",
            Self::Touch => "touch",
            Self::Idle => "idle",
            Self::Expired => "expired",
        }
    }

    /// Whether the session holds, written again or not.
    #[must_use]
    pub const fn holds(self) -> bool {
        matches!(self, Self::Live | Self::Touch)
    }
}

#[cfg(test)]
mod tests;
