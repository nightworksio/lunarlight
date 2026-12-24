//! How long a piece of text is, and what its line ends are.

use lunarlight_lines::{Place, Reason};

use crate::{Kind, LineEnd};

/// How long a piece of text is, how many lines end in it, and with what.
///
/// Two pieces side by side are [`then`](Self::then) one another, and what
/// that answers is what the text of both would, a `\r\n` split between them
/// included. So the place of a value is known from the pieces before it,
/// and no text is read for it twice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Extent {
    pub(super) bytes: usize,
    /// How many lines end in it.
    lines: usize,
    /// How its first line that ends in `\n` ends: with `\r\n` or with `\n`.
    pub(super) end: Option<LineEnd>,
    /// Whether it starts with `\n`.
    starts: bool,
    /// Whether it ends in `\r`.
    ends: bool,
}

impl Extent {
    /// The extent of no text.
    pub(super) const NONE: Self = Self {
        bytes: 0,
        lines: 0,
        end: None,
        starts: false,
        ends: false,
    };

    /// The extent of `text`.
    pub(super) fn of(text: &str) -> Self {
        let after = Place::new(text, Kind::ENDS, text.len());
        Self {
            bytes: text.len(),
            lines: after.line().saturating_sub(1),
            end: LineEnd::of(text),
            starts: text.starts_with('\n'),
            ends: text.ends_with('\r'),
        }
    }

    /// The extent of `bytes` bytes in which no line ends.
    pub(super) const fn plain(bytes: usize) -> Self {
        Self {
            bytes,
            ..Self::NONE
        }
    }

    /// The extent of this and `next` after it.
    pub(super) fn then(self, next: Self) -> Self {
        // Nothing starts and ends as what it is beside does.
        if self.bytes == 0 {
            return next;
        }
        if next.bytes == 0 {
            return self;
        }
        let split = self.ends && next.starts;
        Self {
            bytes: self.bytes.saturating_add(next.bytes),
            // The two halves of a `\r\n` are counted as a line's end each.
            lines: self
                .lines
                .saturating_add(next.lines)
                .saturating_sub(usize::from(split)),
            // The first line end of both is that of this, or else the
            // `\r\n` split between them, or else that of `next`.
            end: self
                .end
                .or_else(|| split.then_some(LineEnd::CrLf))
                .or(next.end),
            starts: self.starts,
            ends: next.ends,
        }
    }

    /// The same, with `new` bytes in it in place of `old`, where neither has
    /// a line's end in it and a value is the last of it.
    pub(super) fn resized(self, old: usize, new: usize) -> Self {
        Self {
            bytes: self.bytes.saturating_sub(old).saturating_add(new),
            // A colon may end in space, and the value put after it does not.
            ends: false,
            ..self
        }
    }

    /// The place just after it, where it is all there is before.
    pub(super) fn place(self) -> Place {
        Place::at(self.bytes, self.lines.saturating_add(1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two pieces side by side are measured as the text of both is, wherever
    /// a text is split.
    #[test]
    fn two_pieces_are_measured_as_the_text_of_both() {
        for text in [
            "",
            "a",
            "ab",
            "\n",
            "\r",
            "\r\n",
            "\n\r",
            "\r\r\n\n",
            "a\r\nb",
            "a\rb\nc",
            "\n\r\n\r",
            "a\nb\r\nc",
            "a\r\nb\nc",
        ] {
            let whole = Extent::of(text);
            for at in 0..=text.len() {
                let (one, next) = text.split_at(at);
                assert_eq!(
                    Extent::of(one).then(Extent::of(next)),
                    whole,
                    "{text:?} {at}"
                );
            }
            assert_eq!(whole.place(), Place::new(text, Kind::ENDS, text.len()));
        }
    }

    #[test]
    fn a_piece_says_how_its_lines_end() {
        let end = |text| Extent::of(text).end;
        assert_eq!(end("a\rb"), None);
        assert_eq!(end("a\nb"), Some(LineEnd::Lf));
        assert_eq!(end("a\nb\r\n"), Some(LineEnd::Lf));
        assert_eq!(end("a\r\nb\n"), Some(LineEnd::CrLf));
        assert_eq!(end("a\rb\r\n"), Some(LineEnd::CrLf));
        let split = Extent::of("a\r").then(Extent::of("\nb"));
        assert_eq!(split.end, Some(LineEnd::CrLf));
        let first = Extent::of("a\nb\r").then(Extent::of("\nc"));
        assert_eq!(first.end, Some(LineEnd::Lf));
        let next = Extent::of("a\rb").then(Extent::of("c\nd\r\n"));
        assert_eq!(next.end, Some(LineEnd::Lf));
    }

    #[test]
    fn a_piece_is_resized_by_what_replaces_a_part_of_it() {
        let resized = Extent::of("\n\"ab\"").resized(2, 5);
        assert_eq!(resized, Extent::of("\n\"abcde\""));
        let valued = Extent::of(":\r").resized(0, 1);
        assert_eq!(valued.then(Extent::of("\n")), Extent::of(":\r1\n"));
        assert_eq!(Extent::plain(3), Extent::of("abc"));
    }
}
