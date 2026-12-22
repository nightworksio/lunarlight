//! A text with some of it taken out, as an editor takes lines out of a
//! file.

use std::ops::Range;

use crate::Ends;

/// `text` without the bytes of each of `ranges`, which name whole
/// characters of it, each range starting at or after the one before it;
/// ranges that overlap are taken out as the one they make.
///
/// An editor that takes lines out of a file names each with its line end,
/// and the last line of a file may have none. So where what is taken
/// reaches the end of a text whose last line has no line end, the line end
/// before it goes too, and no empty line is left at the end: that line end
/// is the one what is left ends in, as `ends` ends lines, however many
/// lines taken out come after it. A text that ends in a line end keeps the
/// one before what is taken, which is its own from then on.
///
/// ```
/// use lunarlight_lines::{Ends, without};
///
/// assert_eq!(without("a = 1\nb = 2\nc = 3\n", Ends::Newline, [6..12]), "a = 1\nc = 3\n");
/// // The last line has no line end: the one before it goes with it.
/// assert_eq!(without("a = 1\r\nb = 2", Ends::Newline, [7..12]), "a = 1");
/// ```
#[must_use]
pub fn without(text: &str, ends: Ends, ranges: impl IntoIterator<Item = Range<usize>>) -> String {
    let mut left = String::with_capacity(text.len());
    let mut kept = 0;
    for range in ranges {
        left.push_str(text.get(kept..range.start).unwrap_or_default());
        kept = kept.max(range.end);
    }
    let rest = text.get(kept..).unwrap_or_default();
    if rest.is_empty() && content_end(text, ends) == text.len() {
        left.truncate(content_end(&left, ends));
    }
    left.push_str(rest);
    left
}

/// Where `text` ends before the line end it ends in, if it ends in one.
fn content_end(text: &str, ends: Ends) -> usize {
    ends.content_end(text.as_bytes(), &(0..text.len()))
}

#[cfg(test)]
mod tests {
    use std::iter;

    use super::*;

    #[test]
    fn what_is_taken_out_leaves_the_rest_as_it_was() {
        for ends in [Ends::All, Ends::Newline] {
            assert_eq!(without("a\nb\nc\n", ends, iter::once(2..4)), "a\nc\n");
            assert_eq!(without("a\nb\nc\n", ends, [0..2, 4..6]), "b\n");
            assert_eq!(without("a\nb\nc", ends, iter::once(0..2)), "b\nc");
            assert_eq!(without("abc", ends, iter::empty()), "abc");
            assert_eq!(without("a\nb", ends, iter::empty()), "a\nb");
            assert_eq!(without("", ends, iter::empty()), "");
            // A part of a line, and a range that holds nothing.
            assert_eq!(without("a\nbc", ends, iter::once(2..3)), "a\nc");
            assert_eq!(without("a\nb\n", ends, iter::once(2..2)), "a\nb\n");
        }
    }

    #[test]
    fn a_last_line_with_no_end_takes_the_line_end_before_what_is_left() {
        for ends in [Ends::All, Ends::Newline] {
            assert_eq!(without("b\na\na", ends, [2..4, 4..5]), "b");
            assert_eq!(without("a\r\nb", ends, iter::once(3..4)), "a");
            assert_eq!(without("a\nb\na", ends, [0..2, 4..5]), "b");
            assert_eq!(without("b", ends, iter::once(0..1)), "");
            // Only the one line end, and only at the end of what is left.
            assert_eq!(without("a\n\nb", ends, iter::once(3..4)), "a\n");
            assert_eq!(without("\na\nb", ends, iter::once(3..4)), "\na");
        }
    }

    #[test]
    fn a_text_that_ends_in_a_line_end_keeps_the_one_before_what_is_taken() {
        for ends in [Ends::All, Ends::Newline] {
            assert_eq!(without("a\nb\n", ends, iter::once(2..4)), "a\n");
            assert_eq!(without("a\r\nb\r\n", ends, iter::once(3..6)), "a\r\n");
            assert_eq!(without("a\n", ends, iter::once(0..2)), "");
        }
    }

    #[test]
    fn a_lone_carriage_return_is_a_line_end_only_where_it_ends_lines() {
        // The text ends in one, so the one before what is taken stays.
        assert_eq!(without("a\rb\r", Ends::All, iter::once(2..4)), "a\r");
        // It ends in a character, and what is left ends in one too.
        assert_eq!(without("a\rb\r", Ends::Newline, iter::once(2..4)), "a\r");
        assert_eq!(without("a\rb", Ends::All, iter::once(2..3)), "a");
        assert_eq!(without("a\rb", Ends::Newline, iter::once(2..3)), "a\r");
        assert_eq!(without("a\n\rb", Ends::All, iter::once(3..4)), "a\n");
        assert_eq!(without("a\n\rb", Ends::Newline, iter::once(3..4)), "a\n\r");
    }

    #[test]
    fn ranges_that_overlap_are_taken_out_as_the_one_they_make() {
        assert_eq!(without("abcdef", Ends::All, [0..4, 1..2]), "ef");
        assert_eq!(without("abcdef", Ends::All, [0..2, 1..4]), "ef");
        assert_eq!(without("abcdef", Ends::All, [1..3, 3..5]), "af");
        // One that reaches the end twice over is the end once.
        assert_eq!(without("a\nbc", Ends::All, [2..4, 3..4]), "a");
    }
}
