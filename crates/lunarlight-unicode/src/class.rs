//! The classes a word is read by: letters, small letters, numbers and
//! white space, each read once from its file of `data/`.
//!
//! Rust's standard library answers the same questions by the Unicode it
//! was built with, which is another in another toolchain, and so does the
//! engine of every other language. A component whose answer has to be one
//! in each of them asks these, which are of the version every table is of.

use crate::set::Table;

const ALPHABETIC: &str = include_str!("../data/alphabetic.txt");
const LOWERCASE: &str = include_str!("../data/lowercase.txt");
const NUMERIC: &str = include_str!("../data/numeric.txt");
const WHITE_SPACE: &str = include_str!("../data/white-space.txt");

static LETTERS: Table = Table::new(ALPHABETIC, "Alphabetic");
static SMALL: Table = Table::new(LOWERCASE, "Lowercase");
static NUMBERS: Table = Table::new(NUMERIC, "N");
static SPACES: Table = Table::new(WHITE_SPACE, "White_Space");

/// Whether `character` is alphabetic, as Unicode's derived property
/// Alphabetic says: a letter of any script, a letter number such as `Ⅷ`,
/// or a mark that is a part of a letter, such as the vowel signs of the
/// scripts of India.
///
/// ```
/// use lunarlight_unicode::is_alphabetic;
///
/// assert!(is_alphabetic('é') && is_alphabetic('名'));
/// assert!(!is_alphabetic('9') && !is_alphabetic('\u{301}'));
/// ```
#[must_use]
pub fn is_alphabetic(character: char) -> bool {
    LETTERS.contains(character)
}

/// Whether `character` is a small letter, as Unicode's derived property
/// Lowercase says. Every small letter is alphabetic.
///
/// ```
/// use lunarlight_unicode::is_lowercase;
///
/// assert!(is_lowercase('é') && is_lowercase('ß'));
/// assert!(!is_lowercase('É') && !is_lowercase('名'));
/// ```
#[must_use]
pub fn is_lowercase(character: char) -> bool {
    SMALL.contains(character)
}

/// Whether `character` is a number of any kind: its general category is
/// Nd, Nl or No, so a digit of any script, a letter number such as `Ⅷ` and
/// a fraction such as `½` are numbers, and `一` is a letter.
///
/// ```
/// use lunarlight_unicode::is_numeric;
///
/// assert!(is_numeric('9') && is_numeric('\u{661}') && is_numeric('½'));
/// assert!(!is_numeric('a') && !is_numeric('一'));
/// ```
#[must_use]
pub fn is_numeric(character: char) -> bool {
    NUMBERS.contains(character)
}

/// Whether `character` is alphabetic or a number of any kind.
///
/// ```
/// use lunarlight_unicode::is_alphanumeric;
///
/// assert!(is_alphanumeric('é') && is_alphanumeric('9'));
/// assert!(!is_alphanumeric('_') && !is_alphanumeric(' '));
/// ```
#[must_use]
pub fn is_alphanumeric(character: char) -> bool {
    is_alphabetic(character) || is_numeric(character)
}

/// Whether `character` is white space, as Unicode's property `White_Space`
/// says: the space, the tab, the ends of a line, the no-break space and
/// the spaces of other widths. A zero width space is none, and neither is
/// U+FEFF.
///
/// ```
/// use lunarlight_unicode::is_white_space;
///
/// assert!(is_white_space(' ') && is_white_space('\u{a0}'));
/// assert!(!is_white_space('\u{200b}') && !is_white_space('a'));
/// ```
#[must_use]
pub fn is_white_space(character: char) -> bool {
    SPACES.contains(character)
}

#[cfg(test)]
mod tests;
