//! What a provider answered, held until it nears its expiry.

use std::fmt;
use std::time::Duration;

use lunarlight_clock::Clock;
use lunarlight_lock::Lock;

use super::{CredentialsError, Dated, Provide};

/// How long before they expire credentials are asked for again: five
/// minutes, as the AWS SDKs ask, which is longer than a request signed with
/// them takes to arrive, and short beside the hour they last at least.
pub const MARGIN: Duration = Duration::from_secs(5 * 60);

/// What `P` answered, held until [`MARGIN`] before it expires, the time
/// told by `C`.
///
/// A provider that asks an endpoint is asked once an hour so, and not once
/// a request. Those who ask at once while it is asked wait for its one
/// answer, in the order they came, and no runtime is named:
/// `lunarlight_lock`'s lock holds the turn. Where it cannot be asked, the
/// credentials it held are answered while they still hold, and its refusal
/// once they do not: a source that fails for a minute fails nothing.
///
/// Its `Debug` shows its margin, and neither the credentials nor the
/// provider.
pub struct Kept<P, C> {
    provider: P,
    clock: C,
    margin: Duration,
    held: Lock<Option<Dated>>,
}

impl<P, C> Kept<P, C> {
    /// What `provider` answers, held until [`MARGIN`] before it expires at
    /// the time `clock` tells.
    #[must_use]
    pub const fn new(provider: P, clock: C) -> Self {
        Self {
            provider,
            clock,
            margin: MARGIN,
            held: Lock::new(None),
        }
    }

    /// The same, asking again `margin` before what it holds expires.
    #[must_use]
    pub fn with_margin(self, margin: Duration) -> Self {
        Self { margin, ..self }
    }
}

impl<P, C> fmt::Debug for Kept<P, C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Kept")
            .field("margin", &self.margin)
            .finish_non_exhaustive()
    }
}

impl<P: Provide, C: Clock> Provide for Kept<P, C> {
    async fn credentials(&self) -> Result<Dated, CredentialsError> {
        let mut turn = self.held.lock().await;
        let now = self.clock.now();
        // Read in a statement of its own, so the standard library's guard
        // is let go of before anything is waited for.
        let held: Option<Dated> = turn.value().clone();
        if let Some(fresh) = held
            .as_ref()
            .filter(|held| held.holds_for(now, self.margin))
        {
            return Ok(fresh.clone());
        }
        match self.provider.credentials().await {
            Ok(fresh) => {
                *turn.value() = Some(fresh.clone());
                Ok(fresh)
            }
            Err(error) => held.filter(|held| held.holds_at(now)).ok_or(error),
        }
    }
}
