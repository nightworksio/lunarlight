//! The bound a caller sets on a lock for each key.

/// The most keys a [`Keyed`](crate::Keyed) holds or waits for at once,
/// unless its [`Limits`] say otherwise.
///
/// A key costs a line and each wait in it a waker, so a thousand keys are
/// a few hundred kilobytes at the worst, and more keys in use at one
/// moment than a host serves requests at one moment.
pub const MOST_KEYS: usize = 1024;

/// The bounds of a [`Keyed`](crate::Keyed).
///
/// A key often comes from a request: a path, an account, a repository.
/// Each one held or waited for is kept until it is let go of, so without
/// a bound whoever sends the requests chooses how much is kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Limits {
    keys: usize,
}

impl Limits {
    /// The lock's own limits: at most [`MOST_KEYS`] keys held or waited
    /// for at once.
    #[must_use]
    pub const fn new() -> Self {
        Self { keys: MOST_KEYS }
    }

    /// The same limits, with at most `keys` keys held or waited for at
    /// once. With none, every key is refused.
    #[must_use]
    pub const fn keys(mut self, keys: usize) -> Self {
        self.keys = keys;
        self
    }

    /// The most keys held or waited for at once.
    #[must_use]
    pub const fn most_keys(self) -> usize {
        self.keys
    }
}

impl Default for Limits {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_locks_own_limits_are_its_constant() {
        assert_eq!(MOST_KEYS, 1024);
        assert_eq!(Limits::new().most_keys(), MOST_KEYS);
        assert_eq!(Limits::default(), Limits::new());
    }

    #[test]
    fn a_bound_is_set_and_answered_by_its_name() {
        assert_eq!(Limits::new().keys(3).most_keys(), 3);
        assert_eq!(Limits::new().keys(0).most_keys(), 0);
        assert_ne!(Limits::new().keys(3), Limits::new());
    }
}
