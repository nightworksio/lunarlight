//! A token held in memory until shortly before it ends.

use std::sync::{PoisonError, RwLock};
use std::time::Duration;

use jiff::{SignedDuration, Timestamp};
use lunarlight_clock::Clock;
use lunarlight_secret::Secret;

use crate::token::Token;

/// The access token the last request gave, and the instant it is let go
/// at.
///
/// A token is asked for once and sent until a margin before it ends, so a
/// request that is slow to arrive, or a clock that is a little behind the
/// service's, never sends one that has ended. One that lasts no longer than
/// the margin, or whose end was not said, is sent once and not held. The
/// time is read through [`Clock`], so a test moves it as it likes.
///
/// It is held in memory alone, and is shown as its redaction. Several
/// callers may share one: each that finds none asks for one, and the last
/// one kept is held.
#[derive(Debug)]
pub struct Held {
    margin: Duration,
    longest: Duration,
    slot: RwLock<Option<(Secret<String>, Timestamp)>>,
}

impl Held {
    /// How long before its end a token is no longer sent, by default.
    pub const MARGIN: Duration = Duration::from_secs(300);

    /// The longest a token is held, by default, whatever it says it lasts:
    /// an hour, as long as most services let one last, so a lifetime a
    /// service wrote wrongly is not trusted for long.
    pub const LONGEST: Duration = Duration::from_secs(3600);

    /// Nothing held, under [`MARGIN`](Self::MARGIN) and
    /// [`LONGEST`](Self::LONGEST).
    #[must_use]
    pub const fn new() -> Self {
        Self {
            margin: Self::MARGIN,
            longest: Self::LONGEST,
            slot: RwLock::new(None),
        }
    }

    /// It, letting a token go `margin` before its end.
    #[must_use]
    pub const fn margin(mut self, margin: Duration) -> Self {
        self.margin = margin;
        self
    }

    /// It, holding a token for at most `longest` from when it is kept.
    #[must_use]
    pub const fn longest(mut self, longest: Duration) -> Self {
        self.longest = longest;
        self
    }

    /// The access token it holds at the clock's now, where it holds one
    /// still to be sent: as [`current_at`](Self::current_at) answers at that
    /// instant.
    #[must_use]
    pub fn current<C: Clock + ?Sized>(&self, clock: &C) -> Option<Secret<String>> {
        self.current_at(clock.now())
    }

    /// The access token it holds at `now`, where it holds one still to be
    /// sent then: for a caller that read the time itself, and has no
    /// [`Clock`] to hand over. A token is sent until the instant it is let
    /// go at, and not at that instant.
    #[must_use]
    pub fn current_at(&self, now: Timestamp) -> Option<Secret<String>> {
        self.slot
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .as_ref()
            .filter(|(_, until)| now < *until)
            .map(|(token, _)| token.clone())
    }

    /// It, holding `token`'s access token from the clock's now until its
    /// margin before its end; or holding nothing, where it lasts no longer
    /// than the margin or did not say. Whether it is held.
    pub fn keep<C: Clock + ?Sized>(&self, token: &Token, clock: &C) -> bool {
        let until = token
            .expires_in()
            .map(|lasts| lasts.min(self.longest))
            .and_then(|lasts| lasts.checked_sub(self.margin))
            .filter(|left| !left.is_zero())
            .and_then(|left| SignedDuration::try_from(left).ok())
            .and_then(|left| clock.now().checked_add(left).ok());
        let mut slot = self.slot.write().unwrap_or_else(PoisonError::into_inner);
        *slot = until.map(|until| (token.access_token().clone(), until));
        slot.is_some()
    }

    /// It, holding `token` until `until`, the instant it is let go at: for
    /// a token the caller read itself, whose margin and longest time it
    /// worked out. Neither this one's margin nor its longest time is taken
    /// off, so a token is held exactly as long as the caller says, and one
    /// whose instant has passed is held for no instant at all.
    pub fn keep_until(&self, token: Secret<String>, until: Timestamp) {
        *self.slot.write().unwrap_or_else(PoisonError::into_inner) = Some((token, until));
    }

    /// It, holding nothing: for a token the service refused before its
    /// end, which is asked for again.
    pub fn forget(&self) {
        *self.slot.write().unwrap_or_else(PoisonError::into_inner) = None;
    }
}

impl Default for Held {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests;
