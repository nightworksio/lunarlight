//! Which characters are written as escapes, and how each language spells
//! one.

use std::fmt::Write as _;

use lunarlight_shown::is_invisible;

use crate::language::Language;

/// The spaces of Unicode 16 (general category `Zs`) other than `U+0020`.
/// Each shows as a space and is not one, so a reader takes a text that
/// holds one for another; written as escapes, they are seen for what they
/// are. Written out, as `lunarlight-shown` writes its list, so every
/// implementation escapes the same ones.
const SPACES: [char; 16] = [
    '\u{a0}', '\u{1680}', '\u{2000}', '\u{2001}', '\u{2002}', '\u{2003}', '\u{2004}', '\u{2005}',
    '\u{2006}', '\u{2007}', '\u{2008}', '\u{2009}', '\u{200a}', '\u{202f}', '\u{205f}', '\u{3000}',
];

/// Whether `character` is written as an escape wherever it stands: a
/// control character (`U+0000` to `U+001F` and `U+007F` to `U+009F`), one
/// that shows as nothing or ends a line without being a line feed
/// (`lunarlight_shown::is_invisible`, which the right-to-left override of
/// a "Trojan Source" attack is among), a space that is not `U+0020`, and,
/// where only ASCII is written, every character beyond it.
pub(crate) fn hidden(character: char, ascii: bool) -> bool {
    character.is_control()
        || is_invisible(character)
        || SPACES.contains(&character)
        || (ascii && !character.is_ascii())
}

/// Writes `character` as `language` escapes it in a string: `\n`, `\r`
/// and `\t` in every language, and any other by its code point, in lower
/// case hexadecimal.
///
/// Rust, PHP and Swift write `\u{…}`, which PHP reads as the character's
/// UTF-8 and never as a byte, as its `\x` would. TypeScript and Python write
/// `\x` up to `U+00FF`, which both read as that code point, then four
/// digits after `\u`; above the basic plane TypeScript writes `\u{…}` and
/// Python eight digits after `\U`. Go writes those eight for any character,
/// and Java four after `\u` for each unit of its UTF-16.
pub(crate) fn spell(language: Language, character: char, into: &mut String) {
    let code = u32::from(character);
    // Writing to a `String` cannot fail, so what `write!` answers is not
    // asked.
    let _ = match (character, language) {
        ('\n', _) => into.write_str("\\n"),
        ('\r', _) => into.write_str("\\r"),
        ('\t', _) => into.write_str("\\t"),
        (_, Language::TypeScript | Language::Python) if code <= 0xff => {
            write!(into, "\\x{code:02x}")
        }
        (_, Language::TypeScript | Language::Python) if code <= 0xffff => {
            write!(into, "\\u{code:04x}")
        }
        (_, Language::Python | Language::Go) => write!(into, "\\U{code:08x}"),
        (_, Language::Java) => character
            .encode_utf16(&mut [0; 2])
            .iter()
            .try_for_each(|unit| write!(into, "\\u{unit:04x}")),
        (_, Language::Rust | Language::Php | Language::TypeScript | Language::Swift) => {
            write!(into, "\\u{{{code:x}}}")
        }
    };
}

/// Writes `character` into the text of a comment, which reads no escape:
/// a tab as it is, any other character [`hidden`] finds as `language`
/// would escape it in a string, so that it is seen and does nothing, and
/// every other character as itself. Java reads `\u` and what follows it
/// before it reads a comment, so there a backslash is written as two, the
/// second of which begins no escape.
pub(crate) fn shown(language: Language, character: char, into: &mut String) {
    if character != '\t' && hidden(character, false) {
        spell(language, character, into);
    } else if character == '\\' && language == Language::Java {
        into.push_str("\\\\");
    } else {
        into.push(character);
    }
}
