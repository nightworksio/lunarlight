//! A set of code points as a table writes it: runs in order, each
//! `first-last` in hexadecimal or one code point alone.

use std::sync::OnceLock;

/// A set of code points, as runs in order that do not overlap.
#[derive(Debug, Default)]
pub(crate) struct Set(Vec<(u32, u32)>);

impl Set {
    /// The runs of `words`, each `first-last` or one code point alone. The
    /// files are this crate's own, and a word that is no run is left out,
    /// which the tests of the tables would show.
    pub(crate) fn read<'w>(words: impl Iterator<Item = &'w str>) -> Self {
        Self(words.filter_map(run).collect())
    }

    /// The runs of the line of `written` that `name` opens. A file's first
    /// line names the file and its version, in a word no set is named.
    pub(crate) fn line(written: &str, name: &str) -> Self {
        Self::read(
            written
                .lines()
                .filter_map(|line| line.strip_prefix(name)?.strip_prefix(' '))
                .flat_map(|line| line.split(' ')),
        )
    }

    /// Whether it holds `character`.
    pub(crate) fn contains(&self, character: char) -> bool {
        let point = u32::from(character);
        let after = self.0.partition_point(|(_, last)| *last < point);
        self.0.get(after).is_some_and(|(first, _)| *first <= point)
    }
}

/// One set of characters as a file of `data/` writes it, read the first
/// time a character is asked of it, so a set never asked of reads nothing.
pub(crate) struct Table {
    written: &'static str,
    name: &'static str,
    read: OnceLock<Set>,
}

impl Table {
    /// The set the line of `written` that `name` opens holds.
    pub(crate) const fn new(written: &'static str, name: &'static str) -> Self {
        Self {
            written,
            name,
            read: OnceLock::new(),
        }
    }

    /// Whether the set holds `character`.
    pub(crate) fn contains(&self, character: char) -> bool {
        self.read
            .get_or_init(|| Set::line(self.written, self.name))
            .contains(character)
    }
}

/// A run written `first-last`, or one code point alone.
pub(crate) fn run(word: &str) -> Option<(u32, u32)> {
    let (first, last) = word.split_once('-').unwrap_or((word, word));
    Some((point(first)?, point(last)?))
}

/// A code point written in hexadecimal.
pub(crate) fn point(word: &str) -> Option<u32> {
    u32::from_str_radix(word, 16).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_run_is_two_code_points_or_one() {
        assert_eq!(run("300-36f"), Some((0x300, 0x36f)));
        assert_eq!(run("9bc"), Some((0x9bc, 0x9bc)));
        assert_eq!(run("mark"), None);
        assert_eq!(run("300-"), None);
        assert_eq!(run("-36f"), None);
        assert_eq!(run(""), None);
        assert_eq!(point("10ffff"), Some(0x0010_ffff));
        assert_eq!(point("g"), None);
    }

    #[test]
    fn a_word_that_is_no_run_is_left_out() {
        let set = Set::read(["x", "10-y", "20", "30-31"].into_iter());
        assert_eq!(set.0, [(0x20, 0x20), (0x30, 0x31)]);
    }

    #[test]
    fn a_set_holds_each_run_s_ends_and_nothing_beside_them() {
        let set = Set::read(["20", "30-31", "33-40"].into_iter());
        for held in ['\u{20}', '\u{30}', '\u{31}', '\u{33}', '\u{34}', '\u{40}'] {
            assert!(set.contains(held), "{held:?}");
        }
        for other in [
            '\0',
            '\u{1f}',
            '\u{21}',
            '\u{2f}',
            '\u{32}',
            '\u{41}',
            char::MAX,
        ] {
            assert!(!set.contains(other), "{other:?}");
        }
        assert!(!Set::default().contains('\u{20}'));
    }

    #[test]
    fn only_the_line_a_name_opens_is_read() {
        let written = "marks unicode 1.0.0\nother 1 2\nmarker 7\nmark 31-32 x 35\nmark\n";
        let set = Set::line(written, "mark");
        assert_eq!(set.0, [(0x31, 0x32), (0x35, 0x35)]);
        assert_eq!(Set::line(written, "other").0, [(1, 1), (2, 2)]);
        assert_eq!(Set::line(written, "marke").0, Vec::<(u32, u32)>::new());
        assert_eq!(Set::line(written, "none").0, Vec::<(u32, u32)>::new());
    }

    #[test]
    fn a_table_holds_what_its_line_does_however_often_it_is_asked() {
        let table = Table::new("set unicode 1.0.0\nset 31-32 35\nmore 39\n", "set");
        for _ in 0..2 {
            assert!(table.contains('1') && table.contains('2') && table.contains('5'));
            assert!(!table.contains('0') && !table.contains('3') && !table.contains('9'));
        }
    }
}
