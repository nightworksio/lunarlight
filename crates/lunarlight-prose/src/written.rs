//! What a text is written with: white space, letters, digits and marks.
//!
//! The classes are Unicode's own properties, so every script counts: a
//! letter is a character with the `Alphabetic` property, a digit one of the
//! general category `N`, and white space one with `White_Space`.

use lunarlight_unicode::{is_alphabetic, is_alphanumeric};

use crate::Thresholds;

/// Whether `text` holds white space anywhere. No token but a list of class
/// names holds any.
pub(crate) fn spaced(text: &str) -> bool {
    text.chars().any(char::is_whitespace)
}

/// Whether `text` holds no letter and no digit: marks, punctuation, emoji.
pub(crate) fn is_symbol(text: &str) -> bool {
    !text.chars().any(is_alphanumeric)
}

/// Whether `text`, which is no token, has enough letters and words to be
/// called prose.
///
/// A word is a run of characters between white space that holds a letter,
/// so `don't` and `well-known` are one word each, and a script written
/// without spaces counts one word for each run. The share of letters is
/// taken of the characters that are not white space, so that neither a long
/// sentence nor a padded one is favoured.
pub(crate) fn is_prose(text: &str, thresholds: &Thresholds) -> bool {
    let (mut letters, mut visible, mut words) = (0_u32, 0_u32, 0_u32);
    for word in text.split_whitespace() {
        let before = letters;
        for character in word.chars() {
            visible = visible.saturating_add(1);
            letters = letters.saturating_add(u32::from(is_alphabetic(character)));
        }
        words = words.saturating_add(u32::from(letters > before));
    }
    letters >= thresholds.least_letters
        && words >= thresholds.least_words
        && f64::from(letters) >= thresholds.least_letter_share * f64::from(visible)
}
