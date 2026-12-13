//! A writer with room for a bound number of bytes, for the test of a writer
//! that writes into another.

use std::fmt::{self, Display, Write};

/// A writer with room for `left` more bytes, which fails past them.
struct Room {
    left: usize,
}

impl Write for Room {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        self.left = self.left.checked_sub(text.len()).ok_or(fmt::Error)?;
        Ok(())
    }
}

/// Whether `written` fits a writer with room for `room` bytes.
///
/// A `Display` that writes into the writer it is handed must hand on that
/// writer's error, and stop: a test asks it to write into one byte less
/// than it needs, and into exactly what it needs.
///
/// ```
/// use lunarlight_testkit::fits;
///
/// assert!(fits(&"four", 4));
/// assert!(!fits(&"four", 3));
/// ```
#[must_use]
pub fn fits(written: &impl Display, room: usize) -> bool {
    write!(Room { left: room }, "{written}").is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Written in three pieces, and each piece's error handed on.
    struct Pieces;

    impl Display for Pieces {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("ab")?;
            f.write_str("")?;
            f.write_str("cde")
        }
    }

    #[test]
    fn what_is_written_fits_only_the_room_it_needs() {
        assert!(fits(&Pieces, 5));
        assert!(fits(&Pieces, 6));
        assert!(!fits(&Pieces, 4));
        assert!(!fits(&Pieces, 1));
        assert!(fits(&"", 0));
        assert!(!fits(&"\u{e9}", 1), "a room is counted in bytes");
    }
}
