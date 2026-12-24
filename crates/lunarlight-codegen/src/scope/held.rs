//! The characters beyond ASCII that a name cannot leave out.

use std::sync::OnceLock;

/// Every combining mark of Unicode, as `data/README.md` says the file
/// holds them.
const WRITTEN: &str = include_str!("../../data/marks.txt");

/// The first character of `text` that a name of ASCII would lose the
/// meaning of: beyond ASCII, a letter of any script, a number, or a
/// combining mark.
///
/// A name is cased from the words of a text, and a word ends at every
/// character that is no ASCII letter or digit. That is what a full stop, a
/// dash or a no-break space is for, in ASCII or beyond it. A letter is
/// another matter: `café` would be named `caf`, and a name in Cyrillic
/// alone would be nothing. A mark is too, since `é` written as `e` and
/// U+0301 would pass as `cafe`, and so is a digit of another script.
///
/// A letter is what Unicode calls Alphabetic, a number its general
/// categories Nd, Nl and No, and a mark Mn, Mc and Me. The first two are
/// the standard library's, of the Unicode it was built with, and the marks
/// are of the version `data/marks.txt` names.
pub(super) fn held(text: &str) -> Option<char> {
    text.chars().find(|character| {
        !character.is_ascii()
            && (character.is_alphabetic() || character.is_numeric() || mark(*character))
    })
}

/// Whether `character` is a combining mark.
fn mark(character: char) -> bool {
    static MARKS: OnceLock<Vec<(u32, u32)>> = OnceLock::new();
    let marks = MARKS.get_or_init(|| runs(WRITTEN));
    let point = u32::from(character);
    let after = marks.partition_point(|(_, last)| *last < point);
    marks.get(after).is_some_and(|(first, _)| *first <= point)
}

/// The runs of marks `written` lists, in its order, each by its first and
/// its last code point. The file is this crate's own, and a word that is
/// no run is left out, which the tests of the table would show.
fn runs(written: &str) -> Vec<(u32, u32)> {
    written
        .lines()
        .filter_map(|line| line.strip_prefix("mark "))
        .flat_map(|line| line.split(' '))
        .filter_map(run)
        .collect()
}

/// A run written `first-last`, or one code point alone, in hexadecimal.
fn run(word: &str) -> Option<(u32, u32)> {
    let (first, last) = word.split_once('-').unwrap_or((word, word));
    Some((
        u32::from_str_radix(first, 16).ok()?,
        u32::from_str_radix(last, 16).ok()?,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_of_ascii_holds_nothing_a_name_would_lose() {
        for text in [
            "",
            "a",
            "Z",
            "user id",
            "a.b-c_d",
            "9",
            "~\u{7f}",
            "It's done...",
        ] {
            assert_eq!(held(text), None, "{text}");
        }
    }

    #[test]
    fn a_letter_beyond_ascii_is_held_in_any_script() {
        assert_eq!(held("café"), Some('é'));
        assert_eq!(held("имя"), Some('и'));
        assert_eq!(held("名前"), Some('名'));
        assert_eq!(held("a\u{1d400}"), Some('\u{1d400}'));
        // The first character beyond ASCII, and the first letter of all.
        assert_eq!(held("\u{80}"), None);
        assert_eq!(held("\u{aa}"), Some('\u{aa}'));
    }

    #[test]
    fn a_number_beyond_ascii_is_held() {
        // A digit, a letter that is a number and a number that is neither.
        assert_eq!(held("a\u{661}"), Some('\u{661}'));
        assert_eq!(held("\u{2167}"), Some('\u{2167}'));
        assert_eq!(held("\u{bd}"), Some('\u{bd}'));
    }

    #[test]
    fn a_combining_mark_is_held() {
        assert_eq!(held("cafe\u{301}"), Some('\u{301}'));
        // One that is no letter, at each end of a run of the table and
        // alone in one, and what stands at each side of a run.
        for mark in [
            '\u{20d0}',
            '\u{20e0}',
            '\u{20f0}',
            '\u{9bc}',
            '\u{300}',
            '\u{e01ef}',
        ] {
            assert!(!mark.is_alphabetic() && !mark.is_numeric(), "{mark:?}");
            assert_eq!(held(&format!("a{mark}")), Some(mark), "{mark:?}");
        }
        for other in ['\u{20cf}', '\u{20f1}', '\u{2ff}', '\u{e01f0}'] {
            assert_eq!(held(&format!("a{other}")), None, "{other:?}");
        }
    }

    #[test]
    fn what_ends_a_word_beyond_ascii_is_not_held() {
        for text in [
            "It\u{2019}s done\u{2026}",
            "a \u{2013} b",
            "a\u{a0}b",
            "\u{201c}a\u{201d}",
            "a\u{20ac}",
            "a\u{2192}b",
            "a\u{200b}b",
        ] {
            assert_eq!(held(text), None, "{text}");
        }
    }

    #[test]
    fn the_first_of_several_is_the_one_held() {
        assert_eq!(held("a\u{301}é\u{661}"), Some('\u{301}'));
        assert_eq!(held("\u{661}é"), Some('\u{661}'));
        assert_eq!(held("a…бé"), Some('б'));
    }

    #[test]
    fn every_run_of_the_file_is_read() {
        let marks = runs(WRITTEN);
        let words = WRITTEN.lines().nth(1).unwrap().split(' ').skip(1);
        assert_eq!(marks.len(), words.count());
        assert_eq!(marks.first(), Some(&(0x300, 0x36f)));
        assert_eq!(marks.last(), Some(&(0xe0100, 0xe01ef)));
        assert!(marks.contains(&(0x9bc, 0x9bc)));
        // In order and apart, as the search of them needs.
        assert!(marks.windows(2).all(|pair| pair[0].1 < pair[1].0));
        assert!(marks.iter().all(|(first, last)| first <= last));
        assert_eq!(WRITTEN.lines().next(), Some("marks unicode 17.0.0"));
    }

    #[test]
    fn a_run_is_two_code_points_or_one() {
        assert_eq!(run("300-36f"), Some((0x300, 0x36f)));
        assert_eq!(run("9bc"), Some((0x9bc, 0x9bc)));
        assert_eq!(run("mark"), None);
        assert_eq!(run("300-"), None);
        assert_eq!(run("-36f"), None);
        assert_eq!(
            runs("marks unicode 1.0.0\nother 1 2\nmark 1-2 x 5\n"),
            [(1, 2), (5, 5)]
        );
    }
}
