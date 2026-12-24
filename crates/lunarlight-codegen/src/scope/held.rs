//! The characters beyond ASCII that a name cannot leave out.

use lunarlight_unicode::{is_alphabetic, is_mark, is_numeric};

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
/// categories Nd, Nl and No, and a mark Mn, Mc and Me. Each is
/// `lunarlight-unicode`'s, of the version its `UNICODE` names, so a text
/// is refused alike whatever toolchain builds this, and in every language.
pub(super) fn held(text: &str) -> Option<char> {
    text.chars().find(|character| {
        !character.is_ascii()
            && (is_alphabetic(*character) || is_numeric(*character) || is_mark(*character))
    })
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
            assert!(!is_alphabetic(mark) && !is_numeric(mark), "{mark:?}");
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
}
