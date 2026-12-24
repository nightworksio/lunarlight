//! The lines of a file, each with and without its line end.

use std::ops::Range;

use lunarlight_lines::{Ends, first_end, split};

use crate::{Error, Kind, Limits};

/// One line of a file: where it starts, where its text ends, before its
/// line end, and where the next line starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Line {
    pub(crate) start: usize,
    pub(crate) content: usize,
    pub(crate) end: usize,
}

/// Every line of `text` that holds a byte, its line end among them. A line
/// ends at `\n`, a `\r` before which is part of the line end; a lone `\r`
/// is a character of its line, as Compose and Qt read one. A text that
/// ends in a line end has no empty line after it.
///
/// # Errors
///
/// [`Kind::TooLarge`] for a text longer than `limits` allow, and
/// [`Kind::TooManyLines`] at the first line past them.
pub(crate) fn lines(text: &str, limits: Limits) -> Result<Vec<Line>, Error> {
    if text.len() > limits.most_bytes() {
        let kind = Kind::TooLarge {
            limit: limits.most_bytes(),
        };
        return Err(Error::new(kind, text, limits.most_bytes()));
    }
    let mut lines = Vec::new();
    for line in split(text, Ends::Newline).filter(|line| !line.whole.is_empty()) {
        if lines.len() == limits.most_lines() {
            let kind = Kind::TooManyLines {
                limit: limits.most_lines(),
            };
            return Err(Error::new(kind, text, line.whole.start));
        }
        lines.push(Line {
            start: line.whole.start,
            content: line.content.end,
            end: line.whole.end,
        });
    }
    Ok(lines)
}

/// The line end the text's first line ends with, `\r\n` or `\n`, or `\n`
/// for a text of one line. A line a file is added is written with it.
pub(crate) fn line_end(text: &str) -> &'static str {
    // A lone `\r` is a character of its line, in every format here.
    first_end(text, Ends::Newline).unwrap_or_default().text()
}

/// Whether `text` holds a line end of any kind, which a value or a name
/// written into one line cannot.
pub(crate) fn breaks(text: &str) -> bool {
    text.contains(['\n', '\r'])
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
        assert_eq!(taken("B=1\nA=2\nA=3", [4..8, 8..11]), "B=1");
        assert_eq!(taken("A=1\r\nB=2", iter::once(5..8)), "A=1");
        assert_eq!(taken("A=1\nB=2\nA=3", [0..4, 8..11]), "B=2");
        assert_eq!(taken("A=1\nB=2\n", iter::once(0..4)), "B=2\n");
        assert_eq!(taken("B", iter::once(0..1)), "");
        assert_eq!(taken("", iter::empty()), "");
    }

    #[test]
    fn a_text_is_its_lines_with_no_empty_one_after_the_last_line_end() {
        let all = lines("a\r\nb\rc\n\nd", Limits::new()).unwrap();
        let spans: Vec<(usize, usize, usize)> = all
            .iter()
            .map(|line| (line.start, line.content, line.end))
            .collect();
        assert_eq!(spans, [(0, 1, 3), (3, 6, 7), (7, 7, 8), (8, 9, 9)]);
        assert_eq!(lines("", Limits::new()).unwrap(), []);
        assert_eq!(lines("a\n", Limits::new()).unwrap().len(), 1);
    }

    #[test]
    fn a_text_past_a_bound_is_refused_where_it_passes() {
        let refused = lines("abc", Limits::new().bytes(2)).unwrap_err();
        assert_eq!((refused.kind(), refused.at()), ("too_large", Some(2)));
        let refused = lines("a\nb\nc\n", Limits::new().lines(2)).unwrap_err();
        assert_eq!(
            (refused.kind(), refused.at(), refused.line()),
            ("too_many_lines", Some(4), Some(3))
        );
        assert!(lines("a\nb\n", Limits::new().lines(2)).is_ok());
    }

    #[test]
    fn a_line_end_is_the_first_line_s() {
        assert_eq!(line_end("a\r\nb\n"), "\r\n");
        assert_eq!(line_end("a\nb\r\n"), "\n");
        assert_eq!(line_end("a"), "\n");
        // A lone `\r` ends no line, and the one before a `\n` is its end's.
        assert_eq!(line_end("a\rb\n"), "\n");
        assert_eq!(line_end("a\rb\r\n"), "\r\n");
        assert_eq!(line_end("a\r"), "\n");
        assert!(breaks("a\rb") && breaks("a\n") && !breaks("ab"));
    }
}
