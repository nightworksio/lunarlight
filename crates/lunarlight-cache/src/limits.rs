//! How much is kept at one key, and how long one turn lasts.

use std::time::Duration;

/// The bounds of a [`Cache`](crate::Cache).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Limits {
    bytes: usize,
    turn: Duration,
}

impl Limits {
    /// Values of up to 60 000 bytes, which with its first line is under the
    /// 64 KiB the narrowest store takes, and a turn of 30 seconds.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            bytes: 60_000,
            turn: Duration::from_secs(30),
        }
    }

    /// The same bounds, keeping values of up to `bytes` bytes, as their
    /// record writes them. A larger one is served and not kept.
    #[must_use]
    pub const fn bytes(mut self, bytes: usize) -> Self {
        self.bytes = bytes;
        self
    }

    /// The same bounds, with a turn of `turn`: how long the others wait at
    /// most for the one that works a value out, chosen beyond the longest a
    /// value takes. With none nobody waits for another process.
    #[must_use]
    pub const fn turn(mut self, turn: Duration) -> Self {
        self.turn = turn;
        self
    }

    /// The most bytes of a value that is kept.
    #[must_use]
    pub const fn most_bytes(self) -> usize {
        self.bytes
    }

    /// How long one turn lasts.
    #[must_use]
    pub const fn longest_turn(self) -> Duration {
        self.turn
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
    fn each_bound_is_set_alone() {
        let own = Limits::default();
        assert_eq!(own.most_bytes(), 60_000);
        assert_eq!(own.longest_turn(), Duration::from_secs(30));
        let less = own.bytes(5);
        assert_eq!(
            (less.most_bytes(), less.longest_turn()),
            (5, own.longest_turn())
        );
        let short = own.turn(Duration::from_secs(2));
        assert_eq!(short.most_bytes(), own.most_bytes());
        assert_eq!(short.longest_turn(), Duration::from_secs(2));
    }
}
