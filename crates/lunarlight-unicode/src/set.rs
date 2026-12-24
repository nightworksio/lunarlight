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

/// What each character is, where every character is one of a few kinds: the
/// sets a file holds a line for each of, as runs in order that do not
/// overlap, each with the kind of its line.
#[derive(Debug)]
pub(crate) struct Kinds<T>(Vec<(u32, u32, T)>);

impl<T: Copy> Kinds<T> {
    /// The runs of each line of `written` that a name of `lines` opens,
    /// each as the kind beside the name. No two lines of a file hold one
    /// character, which the tests of the file would show.
    pub(crate) fn lines(written: &str, lines: &[(&str, T)]) -> Self {
        let mut runs: Vec<(u32, u32, T)> = lines
            .iter()
            .flat_map(|(name, kind)| {
                let Set(runs) = Set::line(written, name);
                runs.into_iter()
                    .map(move |(first, last)| (first, last, *kind))
            })
            .collect();
        runs.sort_unstable_by_key(|(first, _, _)| *first);
        Self(runs)
    }

    /// The kind of `character`, or `None` where no line holds it.
    pub(crate) fn of(&self, character: char) -> Option<T> {
        let point = u32::from(character);
        let after = self.0.partition_point(|(_, last, _)| *last < point);
        let (first, _, kind) = self.0.get(after)?;
        (*first <= point).then_some(*kind)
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
    fn a_character_is_of_the_kind_of_the_line_that_holds_it_whatever_the_lines_order() {
        let written = "kinds unicode 1.0.0\nlate 41-5a 7b\nearly 30-39 5b\nnone\nother 21\n";
        let kinds = Kinds::lines(written, &[("late", 'l'), ("early", 'e'), ("none", 'n')]);
        assert_eq!(
            kinds.0,
            [
                (0x30, 0x39, 'e'),
                (0x41, 0x5a, 'l'),
                (0x5b, 0x5b, 'e'),
                (0x7b, 0x7b, 'l')
            ]
        );
        for (character, kind) in [
            ('0', Some('e')),
            ('9', Some('e')),
            ('A', Some('l')),
            ('M', Some('l')),
            ('Z', Some('l')),
            ('[', Some('e')),
            ('{', Some('l')),
            ('\0', None),
            ('/', None),
            (':', None),
            ('@', None),
            ('\\', None),
            ('z', None),
            ('|', None),
            ('!', None),
            (char::MAX, None),
        ] {
            assert_eq!(kinds.of(character), kind, "{character:?}");
        }
        assert_eq!(Kinds::<char>::lines(written, &[]).of('0'), None);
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
