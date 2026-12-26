//! The escapes of a TOML basic string, read as a TOML reader reads them,
//! for the key paths `Scan` reads and the values the document reads alike.

/// A basic string's text, its escapes read as a TOML reader reads them: a
/// `\` before what escapes nothing is kept, with what follows it read as
/// itself, and a code too short or of no character is U+FFFD.
///
/// It follows TOML's escapes of a basic string, `\e` and `\x` of TOML 1.1
/// among them. The escapes of ci, markdown, xml, yaml, codegen and shown
/// look alike and each follows the definition of its own reader, so none is
/// shared with another.
pub(super) fn unescaped(written: &str) -> String {
    let mut text = String::with_capacity(written.len());
    let mut characters = written.chars();
    while let Some(character) = characters.next() {
        if character != '\\' {
            text.push(character);
            continue;
        }
        let mut ahead = characters.clone();
        let escaped = match ahead.next() {
            Some('b') => Some('\u{8}'),
            Some('e') => Some('\u{1b}'),
            Some('f') => Some('\u{c}'),
            Some('n') => Some('\n'),
            Some('r') => Some('\r'),
            Some('t') => Some('\t'),
            Some('\\') => Some('\\'),
            Some('"') => Some('"'),
            Some('x') => Some(code(&mut ahead, 2)),
            Some('u') => Some(code(&mut ahead, 4)),
            Some('U') => Some(code(&mut ahead, 8)),
            _ => None,
        };
        match escaped {
            Some(escaped) => {
                text.push(escaped);
                characters = ahead;
            }
            None => text.push('\\'),
        }
    }
    text
}

/// The character of the next `digits` hexadecimal digits of `characters`,
/// as many as there are taken: U+FFFD where there are fewer, or where
/// they are no character's.
fn code(characters: &mut std::str::Chars<'_>, digits: usize) -> char {
    let mut value: u32 = 0;
    for _ in 0..digits {
        let mut ahead = characters.clone();
        let Some(digit) = ahead.next().and_then(|character| character.to_digit(16)) else {
            return '\u{fffd}';
        };
        // Eight hexadecimal digits are 32 bits, so nothing is lost.
        value = value.wrapping_mul(16).wrapping_add(digit);
        *characters = ahead;
    }
    char::from_u32(value).unwrap_or('\u{fffd}')
}
