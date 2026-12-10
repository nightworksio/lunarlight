//! Text as RFC 5545 escapes it in a value, and as RFC 6868 encodes it in a
//! parameter.
//!
//! A value ends at the end of its line, so a line break in a text, written
//! as it is, ends the value and starts a line the text chose: a title typed
//! as `x\r\nATTENDEE:mailto:someone` invites someone. RFC 5545 writes a
//! line break in a text as `\n`, and `,` and `;`, which separate the parts
//! of some values, as `\,` and `\;`; RFC 6868 writes one in a parameter as
//! `^n`. Every other control character but the tab is no part of a text
//! RFC 5545 reads, so it is left out rather than written for a reader to
//! trip on.

/// Whether `character` is a control character RFC 5545 allows nowhere: any
/// of `U+0000` to `U+001F` but the tab, and `U+007F`.
pub(crate) const fn control(character: char) -> bool {
    matches!(character, '\u{0}'..='\u{8}' | '\u{a}'..='\u{1f}' | '\u{7f}')
}

/// The characters of `text`, each line break, `\r\n`, `\r` or `\n`, as
/// `None`, and every other control character but the tab left out.
fn pieces(text: &str) -> impl Iterator<Item = Option<char>> + '_ {
    let mut characters = text.chars().peekable();
    std::iter::from_fn(move || {
        loop {
            match characters.next()? {
                '\r' => {
                    characters.next_if_eq(&'\n');
                    return Some(None);
                }
                '\n' => return Some(None),
                other if control(other) => {}
                other => return Some(Some(other)),
            }
        }
    })
}

/// `text` as a TEXT value is written: `\` as `\\`, `;` as `\;`, `,` as
/// `\,`, each line break as `\n`, and every other control character but the
/// tab left out.
///
/// ```
/// assert_eq!(lunarlight_ical::escaped("a;b,c\\d\r\ne"), "a\\;b\\,c\\\\d\\ne");
/// ```
#[must_use]
pub fn escaped(text: &str) -> String {
    let mut written = String::with_capacity(text.len());
    for piece in pieces(text) {
        match piece {
            None => written.push_str("\\n"),
            Some(character @ ('\\' | ';' | ',')) => {
                written.push('\\');
                written.push(character);
            }
            Some(character) => written.push(character),
        }
    }
    written
}

/// The text a TEXT value says: `\\`, `\;`, `\,`, and `\n` or `\N` as a line
/// break. `\:` is a colon, as writers that escape one mean it and as other
/// readers take it. A backslash before anything else, or at the end, is kept
/// as it is written, as RFC 5545 gives it no other meaning.
///
/// ```
/// assert_eq!(lunarlight_ical::unescaped("a\\;b\\,c\\\\d\\Ne\\:f\\t"), "a;b,c\\d\ne:f\\t");
/// ```
#[must_use]
pub fn unescaped(value: &str) -> String {
    let mut text = String::with_capacity(value.len());
    let mut characters = value.chars();
    while let Some(character) = characters.next() {
        if character != '\\' {
            text.push(character);
            continue;
        }
        match characters.next() {
            Some(escaped @ ('\\' | ';' | ',' | ':')) => text.push(escaped),
            Some('n' | 'N') => text.push('\n'),
            Some(other) => {
                text.push('\\');
                text.push(other);
            }
            None => text.push('\\'),
        }
    }
    text
}

/// The texts a list of TEXT values says, cut at each `,` no backslash
/// escapes, each unescaped.
pub(crate) fn unescaped_list(value: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut start = 0;
    let mut escaping = false;
    for (at, character) in value.char_indices() {
        match character {
            _ if escaping => escaping = false,
            '\\' => escaping = true,
            ',' => {
                parts.push(unescaped(value.get(start..at).unwrap_or_default()));
                // A comma is one byte, and `at` is before the end.
                start = at.saturating_add(1);
            }
            _ => {}
        }
    }
    parts.push(unescaped(value.get(start..).unwrap_or_default()));
    parts
}

/// `value` as a parameter's value is written: each line break as `^n`, `"`
/// as `^'` and `^` as `^^`, as RFC 6868 writes them, every other control
/// character but the tab left out, and the whole quoted where it holds `;`,
/// `:` or `,`.
pub(crate) fn param_written(value: &str) -> String {
    let mut written = String::with_capacity(value.len());
    for piece in pieces(value) {
        match piece {
            None => written.push_str("^n"),
            Some('"') => written.push_str("^'"),
            Some('^') => written.push_str("^^"),
            Some(character) => written.push(character),
        }
    }
    if written.contains([';', ':', ',']) {
        format!("\"{written}\"")
    } else {
        written
    }
}

/// The text a parameter's value says, its quotes already taken off: `^n` as
/// a line break, `^'` as `"` and `^^` as `^`, as RFC 6868 reads them. A `^`
/// before anything else is kept as it is written.
pub(crate) fn param_read(value: &str) -> String {
    let mut text = String::with_capacity(value.len());
    let mut characters = value.chars().peekable();
    while let Some(character) = characters.next() {
        if character != '^' {
            text.push(character);
            continue;
        }
        match characters.peek() {
            Some('n') => text.push('\n'),
            Some('\'') => text.push('"'),
            Some('^') => text.push('^'),
            _ => {
                text.push('^');
                continue;
            }
        }
        characters.next();
    }
    text
}

#[cfg(test)]
mod tests;
