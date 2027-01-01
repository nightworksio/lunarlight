//! How the messages of a queue a program keeps itself are claimed.

use std::time::Duration;

/// How the messages of a queue a program keeps itself are claimed: for how
/// long, how many at a time, and how long one that is done is known.
///
/// They are the queue's and no host's: every host that keeps one takes them
/// from here, so that an application's messages are held, tried and
/// remembered alike wherever it runs. [`SqlQueue`](crate::SqlQueue) and
/// [`KvQueue`](crate::KvQueue) hold their messages so unless they are told
/// otherwise, but for the while, which each is made with.
///
/// ```
/// use std::time::Duration;
///
/// use lunarlight_queue::Claims;
///
/// let mut claims = Claims::new();
/// assert_eq!(claims.visibility, Duration::from_mins(5));
/// claims.batch = 50;
/// assert_ne!(claims, Claims::default());
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct Claims {
    /// How long a message is claimed for: five minutes unless it is set,
    /// well beyond a handler's longest run and the difference between two
    /// machines' clocks. A message whose consumer stopped is due again once
    /// it is over.
    pub visibility: Duration,
    /// How long the id of a message that is done is remembered, so that one
    /// sent again under it is not done again: a day unless it is set. The
    /// queue lets go of older ones as it is polled.
    pub remembered: Duration,
    /// How many messages of a queue one poll claims at most: ten unless it
    /// is set.
    pub batch: u32,
}

impl Claims {
    /// The claims a queue makes unless it is told otherwise.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            visibility: Duration::from_mins(5),
            remembered: Duration::from_hours(24),
            batch: 10,
        }
    }
}

impl Default for Claims {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_queue_s_claims_are_the_ones_its_documentation_says() {
        let claims = Claims::default();
        assert_eq!(claims.visibility, Duration::from_secs(300));
        assert_eq!(claims.remembered, Duration::from_secs(86_400));
        assert_eq!(claims.batch, 10);
    }
}
