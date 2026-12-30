//! The lines of a file, each with and without its line end.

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
/// As [`within`] for these line ends.
pub(crate) fn lines(text: &str, limits: Limits) -> Result<Vec<Line>, Error> {
    within(text, limits, Ends::Newline)?;
    Ok(split(text, Ends::Newline)
        .filter(|line| !line.whole.is_empty())
        .map(|line| Line {
            start: line.whole.start,
            content: line.content.end,
            end: line.whole.end,
        })
        .collect())
}

/// Holds `text` to `limits`, its lines counted as its format's `ends` end
/// them, the ends its errors are placed on too: so a file's lines are one
/// count to the bound and to every error about it.
///
/// # Errors
///
/// [`Kind::TooLarge`] for a text longer than `limits` allow, and
/// [`Kind::TooManyLines`] at the first line past them.
pub(crate) fn within(text: &str, limits: Limits, ends: Ends) -> Result<(), Error> {
    if text.len() > limits.most_bytes() {
        let kind = Kind::TooLarge {
            limit: limits.most_bytes(),
        };
        return Err(Error::placed(kind, text, ends, limits.most_bytes()));
    }
    let past = split(text, ends)
        .filter(|line| !line.whole.is_empty())
        .nth(limits.most_lines());
    if let Some(line) = past {
        let kind = Kind::TooManyLines {
            limit: limits.most_lines(),
        };
        return Err(Error::placed(kind, text, ends, line.whole.start));
    }
    Ok(())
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

#[cfg(test)]
mod tests {
    use super::*;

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
    fn a_format_s_lines_are_one_count_to_the_bound_and_to_its_errors() {
        // A lone `\r` ends a line where the format says so, and not where
        // it does not.
        let text = "a\rb\rc";
        let refused = within(text, Limits::new().lines(2), Ends::All).unwrap_err();
        assert_eq!(
            (refused.kind(), refused.at(), refused.line()),
            ("too_many_lines", Some(4), Some(3))
        );
        assert!(within(text, Limits::new().lines(3), Ends::All).is_ok());
        assert!(within(text, Limits::new().lines(1), Ends::Newline).is_ok());
        let refused = within("a\rbc", Limits::new().bytes(3), Ends::All).unwrap_err();
        assert_eq!(
            (refused.kind(), refused.at(), refused.line()),
            ("too_large", Some(3), Some(2))
        );
        let refused = within("a\rbc", Limits::new().bytes(3), Ends::Newline).unwrap_err();
        assert_eq!(refused.line(), Some(1));
        assert!(within("abc", Limits::new().bytes(3), Ends::All).is_ok());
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
