//! What a caller's key is held to.

use std::time::Duration;

use lunarlight_store::OnceBounds;

/// What the key of one caller is held to, as [`Idempotent::bounds`](crate::Idempotent::bounds) reads it at
/// each request: how long it is kept, how long its work is thought to take and how
/// long an answer is kept, as `lunarlight-store`'s [`OnceBounds`] says, and how long
/// one sent again waits for the first.
///
/// ```
/// use std::time::Duration;
///
/// use lunarlight_moth::IdempotencyBounds;
/// use lunarlight_store::OnceBounds;
///
/// let kept = OnceBounds::new().keeping(Duration::from_secs(3_600));
/// let bounds = IdempotencyBounds::new(kept).waiting(Duration::from_secs(10));
/// assert_ne!(bounds, IdempotencyBounds::new(kept));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IdempotencyBounds {
    pub(super) once: OnceBounds,
    pub(super) waiting: Duration,
}

impl IdempotencyBounds {
    /// A key held to `once`, and one sent again not waiting for the first.
    #[must_use]
    pub const fn new(once: OnceBounds) -> Self {
        Self {
            once,
            waiting: Duration::ZERO,
        }
    }

    /// The same, one sent again waiting up to `most` for the first, as
    /// [`Idempotent::waiting`](crate::Idempotent::waiting) says.
    #[must_use]
    pub const fn waiting(mut self, most: Duration) -> Self {
        self.waiting = most;
        self
    }
}
