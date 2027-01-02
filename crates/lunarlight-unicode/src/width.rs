//! How many columns of a terminal a text takes, by one table.
//!
//! A terminal draws an ideograph and most emoji in two columns, a mark over
//! the character before it, and everything else in one. No standard says
//! what every terminal does: UAX #11's `East_Asian_Width` says which
//! characters are wide, and what a terminal makes of several characters
//! joined into one is its own. So where two terminals differ, the larger of
//! the two is counted here, and a text held to a width by it never passes
//! the edge.

use std::sync::OnceLock;

use crate::grapheme::clusters;
use crate::set::Kinds;

const WRITTEN: &str = include_str!("../data/width.txt");

/// Each line of the file, by its name, with the columns its characters
/// take. A character on neither takes one.
const LINES: [(&str, usize); 2] = [("none", 0), ("wide", 2)];

/// The variation selector that has the character before it drawn as an
/// emoji, which is two columns wide whatever the character was.
const EMOJI: char = '\u{fe0f}';

/// How many columns of a terminal `text` takes, on one line.
///
/// An ideograph, a syllable of Hangul and an emoji take two, a combining
/// mark and a format character none (but the soft hyphen, which a terminal
/// draws), and any other character one. A character of ambiguous width,
/// such as `…`, takes one, as it does outside the old encodings of East
/// Asia. The characters of one grapheme cluster
/// are counted each, so a family of emoji joined into one is as wide as its
/// members, as a terminal that does not join them draws it.
///
/// A control character is counted as one column, and what a terminal does
/// with it no count says: a text from elsewhere is written as
/// `lunarlight-shown` writes it first, which leaves none in it.
///
/// ```
/// use lunarlight_unicode::columns;
///
/// assert_eq!(columns("cafe\u{301}"), 4);
/// assert_eq!(columns("名前"), 4);
/// assert_eq!((columns("\u{2764}"), columns("\u{2764}\u{fe0f}")), (1, 2));
/// ```
#[must_use]
pub fn columns(text: &str) -> usize {
    clusters(text).fold(0_usize, |sum, cluster| {
        let each = cluster.chars().map(of).fold(0_usize, usize::saturating_add);
        let least = if cluster.contains(EMOJI) { 2 } else { 0 };
        sum.saturating_add(each.max(least))
    })
}

/// How many columns `character` takes alone, by the file, read the first
/// time one is asked.
fn of(character: char) -> usize {
    static READ: OnceLock<Kinds<usize>> = OnceLock::new();
    READ.get_or_init(|| Kinds::lines(WRITTEN, &LINES))
        .of(character)
        .unwrap_or(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{edges, runs, within};

    #[test]
    fn a_character_takes_no_column_one_or_two() {
        for (text, wide) in [
            ("", 0),
            ("a", 1),
            ("\u{e9}", 1),
            ("\u{2026}", 1),
            ("\u{ad}", 1),
            ("\u{301}", 0),
            ("\u{200b}", 0),
            ("\u{202e}", 0),
            ("\u{540d}", 2),
            ("\u{ff21}", 2),
            ("\u{ff71}", 1),
            ("\u{1f600}", 2),
            ("\u{1b}", 1),
            ("\u{ac00}", 2),
        ] {
            assert_eq!(columns(text), wide, "{text:?}");
        }
    }

    #[test]
    fn a_text_takes_the_columns_of_each_of_its_characters() {
        assert_eq!(columns("cafe\u{301} \u{540d}\u{524d}!"), 10);
        // A letter and its vowel sign, which stands beside it.
        assert_eq!(columns("\u{915}\u{93e}"), 2);
        // A syllable of Hangul as its jamo, in the block of the first.
        assert_eq!(columns("\u{1112}\u{1161}\u{11ab}"), 2);
        // A flag is two halves, and a family is each of its members.
        assert_eq!(columns("\u{1f1f3}\u{1f1f1}"), 2);
        assert_eq!(columns("\u{1f469}\u{200d}\u{1f467}"), 4);
        assert_eq!(columns("\u{1f44d}\u{1f3fd}"), 4);
    }

    #[test]
    fn a_character_drawn_as_an_emoji_takes_two_columns() {
        assert_eq!(columns("\u{2764}"), 1);
        assert_eq!(columns("\u{2764}\u{fe0f}"), 2);
        assert_eq!(columns("\u{2764}\u{fe0e}"), 1);
        assert_eq!(columns("1\u{fe0f}\u{20e3}"), 2);
        // One that is wide already is no wider, and the next is its own.
        assert_eq!(columns("\u{1f600}\u{fe0f}"), 2);
        assert_eq!(columns("\u{2764}\u{fe0f}a"), 3);
    }

    #[test]
    fn every_run_of_the_file_is_read_and_ends_where_it_is_written() {
        let (none, wide) = (runs(WRITTEN, "none "), runs(WRITTEN, "wide "));
        for written in [&none, &wide] {
            assert!(written.windows(2).all(|pair| pair[0].1 < pair[1].0));
            assert!(written.iter().all(|(first, last)| first <= last));
        }
        for character in edges(&none).into_iter().chain(edges(&wide)) {
            let (no, two) = (within(&none, character), within(&wide, character));
            assert!(!(no && two), "{character:?} is on two lines");
            let expected = match (no, two) {
                (true, _) => 0,
                (_, true) => 2,
                _ => 1,
            };
            assert_eq!(of(character), expected, "{character:?}");
        }
    }
}
