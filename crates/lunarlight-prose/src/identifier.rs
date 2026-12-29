//! A name of code, and the style it is written in.

use lunarlight_named::words;
use lunarlight_unicode::is_lowercase;

use crate::Style;

/// The style `text` is written in, where it is an identifier.
///
/// An identifier is ASCII letters, digits, `_` and `-`, from a letter or
/// an underscore, with a letter in it; or two or more of those with a dot
/// between each two. One word alone, `save`, `Save` or `SAVE`, is a word:
/// a style is told by what joins two words. So an underscore makes snake
/// or SCREAMING case, a hyphen kebab case, and a change of case camel or
/// Pascal case, where `lunarlight-named` finds two words or more. An
/// underscore before or after one word, as in `_private`, is snake case
/// too.
///
/// A brand written as an identifier is one here: `JavaScript` is Pascal
/// case and `iPhone` is camel case.
pub(crate) fn style(text: &str) -> Option<Style> {
    if text.contains('.') {
        return text.split('.').all(is_segment).then_some(Style::Dotted);
    }
    if !is_segment(text) || !text.bytes().any(|byte| byte.is_ascii_alphabetic()) {
        return None;
    }
    let upper = text.bytes().any(|byte| byte.is_ascii_uppercase());
    let lower = text.bytes().any(|byte| byte.is_ascii_lowercase());
    match (text.contains('_'), text.contains('-')) {
        (true, false) if !upper => Some(Style::Snake),
        (true, false) if !lower => Some(Style::Screaming),
        // No hyphen is first, as no segment starts with one, and none is
        // last or beside another.
        (false, true) if !upper && text.split('-').all(|word| !word.is_empty()) => {
            Some(Style::Kebab)
        }
        (false, false) if words(text).len() >= 2 => Some(if text.starts_with(is_lowercase) {
            Style::Camel
        } else {
            Style::Pascal
        }),
        _ => None,
    }
}

/// Whether `segment` is a letter or an underscore, then letters, digits,
/// underscores and hyphens, all ASCII's.
fn is_segment(segment: &str) -> bool {
    segment
        .bytes()
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == b'_')
        && segment
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
}
