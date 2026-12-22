//! Where a reader found a fault, and the limits it reads within.

use std::fmt;

use crate::split::{Ends, line_of};

/// Where in a text something is wrong: the byte, and the line it is on.
///
/// A reader that refuses a text says where, and never what the text says
/// there: a text may hold anything its author wrote, a credential included,
/// and an error is the thing most often printed. A place is two numbers, so
/// it may be printed anywhere. It is written `line 3`, and an error that
/// holds one starts its message with it: `line 3: the text ends early`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Place {
    offset: usize,
    line: usize,
}

impl Place {
    /// The place `offset` bytes into `text`, on the line `ends` puts it on.
    ///
    /// An offset past the end is kept as it is, on the last line: a reader
    /// that stops at a limit says where the limit is.
    #[must_use]
    pub fn new(text: &str, ends: Ends, offset: usize) -> Self {
        Self {
            offset,
            line: line_of(text, ends, offset),
        }
    }

    /// The place `offset` bytes in, on the line `line`: where the line was
    /// counted in text other than the bytes the offset is into, as in the
    /// text read from bytes before a fault in them, or is known from what
    /// counted it while the text was edited.
    #[must_use]
    pub const fn at(offset: usize, line: usize) -> Self {
        Self { offset, line }
    }

    /// The byte, from the start of the text.
    #[must_use]
    pub const fn offset(self) -> usize {
        self.offset
    }

    /// The line, from 1.
    #[must_use]
    pub const fn line(self) -> usize {
        self.line
    }
}

/// `line 3`.
impl fmt::Display for Place {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}", self.line)
    }
}

/// The most a reader of a text takes on: how many bytes, and how deep.
///
/// What a byte and a level of depth are, and how much is enough, belong to
/// each reader, so the defaults are its own: `BYTES` and `DEPTH` are what
/// [`Default`] gives. A reader names its limits as a type of its own with
/// them, `type Limits = lunarlight_lines::Limits<{ 1024 * 1024 }, 128>`, and
/// says there why they are what they are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Limits<const BYTES: usize, const DEPTH: usize> {
    bytes: usize,
    depth: usize,
}

impl<const BYTES: usize, const DEPTH: usize> Limits<BYTES, DEPTH> {
    /// The reader's own limits: `BYTES` bytes, `DEPTH` deep.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            bytes: BYTES,
            depth: DEPTH,
        }
    }

    /// The same limits, reading at most `bytes` bytes.
    #[must_use]
    pub const fn bytes(mut self, bytes: usize) -> Self {
        self.bytes = bytes;
        self
    }

    /// The same limits, reading at most `depth` deep.
    #[must_use]
    pub const fn depth(mut self, depth: usize) -> Self {
        self.depth = depth;
        self
    }

    /// The most bytes read.
    #[must_use]
    pub const fn most_bytes(self) -> usize {
        self.bytes
    }

    /// The deepest read.
    #[must_use]
    pub const fn most_depth(self) -> usize {
        self.depth
    }
}

/// `BYTES` bytes, `DEPTH` deep.
impl<const BYTES: usize, const DEPTH: usize> Default for Limits<BYTES, DEPTH> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_is_a_byte_on_its_line() {
        let place = Place::new("a\nb\rc", Ends::All, 4);
        assert_eq!((place.offset(), place.line()), (4, 3));
        assert_eq!(place.to_string(), "line 3");
        let newline = Place::new("a\nb\rc", Ends::Newline, 4);
        assert_eq!((newline.offset(), newline.line()), (4, 2));
        let past = Place::new("a\nb", Ends::All, 99);
        assert_eq!((past.offset(), past.line()), (99, 2));
        assert_eq!(format!("{past:?}"), "Place { offset: 99, line: 2 }");
    }

    #[test]
    fn limits_default_to_the_reader_s_own() {
        type Reader = Limits<1024, 16>;
        let limits = Reader::default();
        assert_eq!((limits.most_bytes(), limits.most_depth()), (1024, 16));
        assert_eq!(Reader::new(), limits);
        let set = Reader::new().bytes(3).depth(4);
        assert_eq!((set.most_bytes(), set.most_depth()), (3, 4));
        assert_eq!(set.depth(5).most_depth(), 5);
        assert_eq!(format!("{set:?}"), "Limits { bytes: 3, depth: 4 }");
    }
}
