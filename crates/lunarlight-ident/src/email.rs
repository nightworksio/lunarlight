//! The grammar of an email address's local part that every component
//! reads one by: `atext`, a dot-atom, and which characters beyond ASCII a
//! local part may hold.
//!
//! A form checks an address with `schema`, a mailer sends to it with
//! `mail`, and `prose` finds one in a sentence. Each reads the same
//! dot-atom, and only here is it said why a character that hides or
//! reorders text is no part of one, so that the address a form takes is
//! one the mailer takes too. The domain stays each reader's own: a
//! mailer's is a host name, a schema's may be an address in brackets.

/// The printable ASCII an atom holds besides letters and digits
/// (RFC 5322 §3.2.3, `atext`).
pub const ATEXT: &str = "!#$%&'*+-/=?^_`{|}~";

/// Which characters a local part may hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Characters {
    /// `atext` alone.
    Ascii,
    /// `atext` and any character beyond ASCII but a control, a space and
    /// one that hides or reorders text (RFC 6532 §3.2).
    Utf8,
}

/// Whether `text` is a dot-atom: runs of `atext`, and where `characters`
/// says so of characters beyond ASCII, joined by single dots (RFC 5322
/// §3.2.3, RFC 6532 §3.2).
///
/// ```
/// use lunarlight_ident::email::{Characters, dot_atom};
///
/// assert!(dot_atom("first.last+tag", Characters::Ascii));
/// assert!(!dot_atom("first..last", Characters::Ascii));
/// assert!(dot_atom("josé", Characters::Utf8));
/// assert!(!dot_atom("gpj\u{202e}exe", Characters::Utf8));
/// ```
#[must_use]
pub fn dot_atom(text: &str, characters: Characters) -> bool {
    text.split('.').all(|run| {
        !run.is_empty()
            && run.chars().all(|character| {
                character.is_ascii_alphanumeric()
                    || ATEXT.contains(character)
                    || (characters == Characters::Utf8 && beyond_ascii(character))
            })
    })
}

/// Whether `character` is beyond ASCII and may be written in a local part:
/// no control, space, or format character that hides or reorders text, so
/// an address reads as what it is.
#[must_use]
pub fn beyond_ascii(character: char) -> bool {
    !character.is_ascii()
        && !character.is_control()
        && !character.is_whitespace()
        && !hides(character)
}

/// The characters [`hides`] finds, each range by its first and its last.
pub const HIDDEN: [(char, char); 9] = [
    ('\u{00ad}', '\u{00ad}'),
    ('\u{061c}', '\u{061c}'),
    ('\u{180e}', '\u{180e}'),
    ('\u{200b}', '\u{200f}'),
    ('\u{202a}', '\u{202e}'),
    ('\u{2060}', '\u{206f}'),
    ('\u{feff}', '\u{feff}'),
    ('\u{fff9}', '\u{fffb}'),
    ('\u{e0000}', '\u{e007f}'),
];

/// Whether `character` is a format character that hides or reorders text,
/// so that what is written reads as something it is not, such as a right-
/// to-left override that shows `gpj.exe` as `exe.jpg`: one of [`HIDDEN`].
#[must_use]
pub fn hides(character: char) -> bool {
    HIDDEN
        .iter()
        .any(|&(first, last)| (first..=last).contains(&character))
}

#[cfg(test)]
mod tests {
    use super::{ATEXT, Characters, HIDDEN, beyond_ascii, dot_atom, hides};

    #[test]
    fn a_dot_atom_is_runs_of_atext_joined_by_single_dots() {
        for text in ["a", "a.b", "first.last", ATEXT, "0.9", "a.b.c"] {
            assert!(dot_atom(text, Characters::Ascii), "{text}");
            assert!(dot_atom(text, Characters::Utf8), "{text}");
        }
        for text in [
            "", ".", ".a", "a.", "a..b", "a b", "a@b", "a\"b", "a(b", "a,b", "a\\b",
        ] {
            assert!(!dot_atom(text, Characters::Ascii), "{text}");
            assert!(!dot_atom(text, Characters::Utf8), "{text}");
        }
    }

    #[test]
    fn a_character_beyond_ascii_is_taken_only_where_asked_and_seen() {
        assert!(!dot_atom("josé", Characters::Ascii));
        assert!(dot_atom("josé.名前", Characters::Utf8));
        for unseen in [
            '\u{85}', '\u{a0}', '\u{3000}', '\u{202e}', '\u{200b}', '\u{feff}',
        ] {
            assert!(!beyond_ascii(unseen), "{unseen:?}");
            assert!(
                !dot_atom(&format!("a{unseen}b"), Characters::Utf8),
                "{unseen:?}"
            );
        }
        assert!(!beyond_ascii('a'));
        assert!(beyond_ascii('é'));
    }

    #[test]
    fn what_hides_is_each_range_whole_and_nothing_beside_it() {
        for (first, last) in HIDDEN {
            assert!(hides(first) && hides(last), "{first:?}");
            let before = u32::from(first)
                .checked_sub(1)
                .and_then(char::from_u32)
                .unwrap();
            let after = u32::from(last)
                .checked_add(1)
                .and_then(char::from_u32)
                .unwrap();
            assert!(!hides(before), "{before:?}");
            assert!(!hides(after), "{after:?}");
        }
        assert!(!hides('a') && !hides('é'));
    }
}
