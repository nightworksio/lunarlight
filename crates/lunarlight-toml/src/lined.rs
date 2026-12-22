//! The lines of a file: how many it has within its bounds, the line end a
//! line added to it takes, and its text with some of them taken out.

use std::ops::Range;

use lunarlight_lines::{Ends, split};

use crate::{Error, Kind, Limits};

/// Holds `text` to `limits`: its bytes, and every line of it that holds a
/// byte, its line end among them. A line ends at `\n`, a `\r` before
/// which is part of the line end, and a text that ends in a line end has
/// no empty line after it.
///
/// # Errors
///
/// [`Kind::TooLarge`] for a text longer than `limits` allow, and
/// [`Kind::TooManyLines`] at the first line past them.
pub(crate) fn bounded(text: &str, limits: Limits) -> Result<(), Error> {
    if text.len() > limits.most_bytes() {
        let kind = Kind::TooLarge {
            limit: limits.most_bytes(),
        };
        return Err(Error::new(kind, text, limits.most_bytes()));
    }
    let mut held = split(text, Ends::Newline).filter(|line| !line.whole.is_empty());
    match held.nth(limits.most_lines()) {
        Some(line) => {
            let kind = Kind::TooManyLines {
                limit: limits.most_lines(),
            };
            Err(Error::new(kind, text, line.whole.start))
        }
        None => Ok(()),
    }
}

/// The line end the text's first line ends with, `\r\n` or `\n`, or `\n`
/// for a text of one line. A line a file is added is written with it.
pub(crate) fn line_end(text: &str) -> &'static str {
    match text.find('\n') {
        Some(at) if text.get(..at).is_some_and(|before| before.ends_with('\r')) => "\r\n",
        _ => "\n",
    }
}

/// `text` with the bytes of each of `ranges`, in order and apart from one
/// another, taken out. Where the last ends a text with no line end after
/// its last line, the line end before it goes too, so that no empty line is
/// left at the end; that line end is the one before what is left of the
/// text, however many lines taken out come between.
pub(crate) fn taken(text: &str, ranges: impl IntoIterator<Item = Range<usize>>) -> String {
    let mut left = String::with_capacity(text.len());
    let mut kept = 0;
    for range in ranges {
        left.push_str(text.get(kept..range.start).unwrap_or_default());
        kept = range.end;
    }
    if kept == text.len() && !text.ends_with('\n') {
        let cut = left
            .strip_suffix("\r\n")
            .or_else(|| left.strip_suffix('\n'))
            .map(str::len);
        if let Some(cut) = cut {
            left.truncate(cut);
        }
    }
    left.push_str(text.get(kept..).unwrap_or_default());
    left
}

#[cfg(test)]
mod tests {
    use std::iter;

    use super::*;

    #[test]
    fn a_last_line_with_no_end_takes_the_line_end_before_what_is_left() {
        assert_eq!(taken("b = 1\na = 2\na = 3", [6..12, 12..17]), "b = 1");
        assert_eq!(taken("a = 1\r\nb = 2", iter::once(7..12)), "a = 1");
        assert_eq!(taken("a = 1\nb = 2\na = 3", [0..6, 12..17]), "b = 2");
        assert_eq!(taken("a = 1\nb = 2\n", iter::once(0..6)), "b = 2\n");
        assert_eq!(taken("b", iter::once(0..1)), "");
        assert_eq!(taken("", iter::empty()), "");
    }

    #[test]
    fn a_text_past_a_bound_is_refused_where_it_passes() {
        let refused = bounded("abc", Limits::new().bytes(2)).unwrap_err();
        assert_eq!(
            (refused.reason(), refused.at()),
            (Kind::TooLarge { limit: 2 }, Some(2))
        );
        // A text of as many bytes as the bound is within it.
        assert!(bounded("abc", Limits::new().bytes(3)).is_ok());
        assert!(bounded("abc", Limits::new().bytes(4)).is_ok());
        assert!(bounded("", Limits::new().bytes(0)).is_ok());
        let refused = bounded("a\nb\nc\n", Limits::new().lines(2)).unwrap_err();
        assert_eq!(
            (refused.reason(), refused.at(), refused.line()),
            (Kind::TooManyLines { limit: 2 }, Some(4), Some(3))
        );
        assert!(bounded("a\nb\n", Limits::new().lines(2)).is_ok());
        assert!(bounded("a\nb", Limits::new().lines(2)).is_ok());
        assert!(bounded("a\r\nb\rc\n\nd", Limits::new().lines(4)).is_ok());
        assert!(bounded("a\r\nb\rc\n\nd", Limits::new().lines(3)).is_err());
        assert!(bounded("", Limits::new().lines(0)).is_ok());
    }

    #[test]
    fn a_line_end_is_the_first_line_s() {
        assert_eq!(line_end("a\r\nb\n"), "\r\n");
        assert_eq!(line_end("a\nb\r\n"), "\n");
        assert_eq!(line_end("a"), "\n");
    }
}
