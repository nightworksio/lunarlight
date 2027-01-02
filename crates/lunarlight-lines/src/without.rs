//! A text with some of it taken out, as an editor takes lines out of a
//! file.

use std::ops::Range;

use crate::{Ends, Error};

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
/// let text = "a = 1\nb = 2\nc = 3\n";
/// assert_eq!(without(text, Ends::Newline, [6..12]).unwrap(), "a = 1\nc = 3\n");
/// // The last line has no line end: the one before it goes with it.
/// assert_eq!(without("a = 1\r\nb = 2", Ends::Newline, [7..12]).unwrap(), "a = 1");
/// ```
///
/// # Errors
///
/// A range that names no part of the text is refused, and nothing is taken
/// out: [`Error::OutOfOrder`] where it ends before it starts, or starts
/// before the one before it; [`Error::PastEnd`] where it ends past the end
/// of the text; and [`Error::InsideCharacter`] where it starts or ends
/// inside a character, which would leave a part of it.
pub fn without(
    text: &str,
    ends: Ends,
    ranges: impl IntoIterator<Item = Range<usize>>,
) -> Result<String, Error> {
    let mut left = String::with_capacity(text.len());
    let mut kept = 0;
    let mut after = 0;
    for range in ranges {
        let Range { start, end } = range;
        named(text, start, end, after)?;
        after = start;
        left.push_str(text.get(kept..start).unwrap_or_default());
        kept = kept.max(end);
    }
    let rest = text.get(kept..).unwrap_or_default();
    if rest.is_empty() && content_end(text, ends) == text.len() {
        left.truncate(content_end(&left, ends));
    }
    left.push_str(rest);
    Ok(left)
}

/// `ranges` in order, those that overlap or touch made one: as [`without`]
/// takes them, whatever order they were found in.
///
/// ```
/// use lunarlight_lines::merged;
///
/// assert_eq!(merged(vec![5..7, 0..2, 2..3, 6..9]), [0..3, 5..9]);
/// ```
#[must_use]
pub fn merged(mut ranges: Vec<Range<usize>>) -> Vec<Range<usize>> {
    ranges.sort_by_key(|range| range.start);
    let mut all: Vec<Range<usize>> = Vec::with_capacity(ranges.len());
    for range in ranges {
        match all.last_mut() {
            Some(last) if range.start <= last.end => last.end = last.end.max(range.end),
            _ => all.push(range),
        }
    }
    all
}

/// Whether `start..end` names a part of `text`, of whole characters,
/// starting at or after `after`, where the range before it starts.
fn named(text: &str, start: usize, end: usize, after: usize) -> Result<(), Error> {
    if end < start {
        return Err(Error::OutOfOrder {
            start: end,
            after: start,
        });
    }
    if start < after {
        return Err(Error::OutOfOrder { start, after });
    }
    let length = text.len();
    if end > length {
        return Err(Error::PastEnd {
            offset: end,
            length,
        });
    }
    match [start, end]
        .into_iter()
        .find(|&at| !text.is_char_boundary(at))
    {
        Some(inside) => Err(Error::InsideCharacter {
            start: text.floor_char_boundary(inside),
        }),
        None => Ok(()),
    }
}

/// Where `text` ends before the line end it ends in, if it ends in one.
fn content_end(text: &str, ends: Ends) -> usize {
    ends.content_end(text.as_bytes(), &(0..text.len()))
}

#[cfg(test)]
mod tests {
    use std::iter;

    use super::*;

    /// What is left, where every range names a part of the text.
    fn left(text: &str, ends: Ends, ranges: impl IntoIterator<Item = Range<usize>>) -> String {
        without(text, ends, ranges).unwrap()
    }

    #[test]
    fn what_is_taken_out_leaves_the_rest_as_it_was() {
        for ends in [Ends::All, Ends::Newline] {
            assert_eq!(left("a\nb\nc\n", ends, iter::once(2..4)), "a\nc\n");
            assert_eq!(left("a\nb\nc\n", ends, [0..2, 4..6]), "b\n");
            assert_eq!(left("a\nb\nc", ends, iter::once(0..2)), "b\nc");
            assert_eq!(left("abc", ends, iter::empty()), "abc");
            assert_eq!(left("a\nb", ends, iter::empty()), "a\nb");
            assert_eq!(left("", ends, iter::empty()), "");
            // A part of a line, and a range that holds nothing.
            assert_eq!(left("a\nbc", ends, iter::once(2..3)), "a\nc");
            assert_eq!(left("a\nb\n", ends, iter::once(2..2)), "a\nb\n");
        }
    }

    #[test]
    fn a_last_line_with_no_end_takes_the_line_end_before_what_is_left() {
        for ends in [Ends::All, Ends::Newline] {
            assert_eq!(left("b\na\na", ends, [2..4, 4..5]), "b");
            assert_eq!(left("a\r\nb", ends, iter::once(3..4)), "a");
            assert_eq!(left("a\nb\na", ends, [0..2, 4..5]), "b");
            assert_eq!(left("b", ends, iter::once(0..1)), "");
            // Only the one line end, and only at the end of what is left.
            assert_eq!(left("a\n\nb", ends, iter::once(3..4)), "a\n");
            assert_eq!(left("\na\nb", ends, iter::once(3..4)), "\na");
        }
    }

    #[test]
    fn a_text_that_ends_in_a_line_end_keeps_the_one_before_what_is_taken() {
        for ends in [Ends::All, Ends::Newline] {
            assert_eq!(left("a\nb\n", ends, iter::once(2..4)), "a\n");
            assert_eq!(left("a\r\nb\r\n", ends, iter::once(3..6)), "a\r\n");
            assert_eq!(left("a\n", ends, iter::once(0..2)), "");
        }
    }

    #[test]
    fn a_lone_carriage_return_is_a_line_end_only_where_it_ends_lines() {
        // The text ends in one, so the one before what is taken stays.
        assert_eq!(left("a\rb\r", Ends::All, iter::once(2..4)), "a\r");
        // It ends in a character, and what is left ends in one too.
        assert_eq!(left("a\rb\r", Ends::Newline, iter::once(2..4)), "a\r");
        assert_eq!(left("a\rb", Ends::All, iter::once(2..3)), "a");
        assert_eq!(left("a\rb", Ends::Newline, iter::once(2..3)), "a\r");
        assert_eq!(left("a\n\rb", Ends::All, iter::once(3..4)), "a\n");
        assert_eq!(left("a\n\rb", Ends::Newline, iter::once(3..4)), "a\n\r");
    }

    #[test]
    fn ranges_that_overlap_are_taken_out_as_the_one_they_make() {
        assert_eq!(left("abcdef", Ends::All, [0..4, 1..2]), "ef");
        assert_eq!(left("abcdef", Ends::All, [0..2, 1..4]), "ef");
        assert_eq!(left("abcdef", Ends::All, [1..3, 3..5]), "af");
        // One that reaches the end twice over is the end once.
        assert_eq!(left("a\nbc", Ends::All, [2..4, 3..4]), "a");
    }

    #[test]
    fn a_range_that_names_no_part_of_the_text_is_refused_and_nothing_is_taken() {
        // `é` is the two bytes 1 and 2.
        let text = "a\u{e9}\nb";
        let refusals = [
            (vec![(2, 1)], Error::OutOfOrder { start: 1, after: 2 }),
            (
                vec![(3, 5), (0, 1)],
                Error::OutOfOrder { start: 0, after: 3 },
            ),
            (
                vec![(0, 6)],
                Error::PastEnd {
                    offset: 6,
                    length: 5,
                },
            ),
            (
                vec![(0, 1), (6, 7)],
                Error::PastEnd {
                    offset: 7,
                    length: 5,
                },
            ),
            (vec![(2, 4)], Error::InsideCharacter { start: 1 }),
            (vec![(0, 2)], Error::InsideCharacter { start: 1 }),
        ];
        for (ranges, refused) in refusals {
            let named = ranges.iter().map(|&(start, end)| start..end);
            assert_eq!(without(text, Ends::All, named), Err(refused), "{ranges:?}");
        }
        // The edges of the text and of each character are named.
        assert_eq!(left(text, Ends::All, [0..1, 1..3, 3..5]), "");
        assert_eq!(left(text, Ends::All, std::iter::once(5..5)), text);
        assert_eq!(left(text, Ends::All, [1..3, 1..3]), "a\nb");
    }

    #[test]
    fn ranges_that_overlap_or_touch_are_one() {
        assert_eq!(
            merged(vec![5..7, 0..2, 2..3, 6..9, 10..11]),
            [0..3, 5..9, 10..11]
        );
        assert_eq!(merged(vec![3..4, 0..10]), vec![0..10]);
        assert_eq!(merged(Vec::new()), Vec::<Range<usize>>::new());
    }
}
