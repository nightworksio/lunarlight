//! The characters a name is made of.

use icu_normalizer::ComposingNormalizerBorrowed;

/// Marks that only say in which direction to read.
pub(crate) fn is_bidi(character: char) -> bool {
    matches!(
        character,
        '\u{61C}' | '\u{200E}' | '\u{200F}' | '\u{2066}'..='\u{2069}'
    )
}

/// The white space of MF2.
pub(crate) fn is_space(character: char) -> bool {
    matches!(character, ' ' | '\t' | '\r' | '\n' | '\u{3000}')
}

/// Whether a name may start with it.
pub(crate) fn starts_name(character: char) -> bool {
    match character {
        '+' | '_' => true,
        '\0'..='\u{A0}' => character.is_ascii_alphabetic(),
        '\u{61C}'
        | '\u{1680}'
        | '\u{2000}'..='\u{200A}'
        | '\u{200E}'..='\u{200F}'
        | '\u{2028}'..='\u{202F}'
        | '\u{205F}'
        | '\u{2066}'..='\u{2069}'
        | '\u{3000}'
        | '\u{FDD0}'..='\u{FDEF}' => false,
        // The last two of every plane are not characters.
        other => u32::from(other) & 0xFFFE != 0xFFFE,
    }
}

/// Whether it may be in a name, or in a value without quotes.
pub(crate) fn in_name(character: char) -> bool {
    starts_name(character) || matches!(character, '0'..='9' | '-' | '.')
}

/// `text` in the one form (NFC) of the texts that only differ in how their
/// characters are put together, which are the same name and the same key.
pub(crate) fn normal(text: &str) -> String {
    ComposingNormalizerBorrowed::new_nfc()
        .normalize(text)
        .into_owned()
}
