//! How text is escaped as HTML is read into Markdown: wherever Markdown
//! would read it as markup, and an `&` only where `CommonMark` would decode
//! a character reference that starts at it.

use crate::escape::{escaped_before, reference_body};

use super::DIGITS;

/// What Markdown reads as markup wherever it is in text: escaped there. An
/// `&` is markup only where it starts a character reference, and is
/// escaped there alone ([`reference`]).
const MARKUP: [char; 11] = ['\\', '`', '*', '_', '[', ']', '<', '>', '#', '~', '|'];
/// The most bytes a character reference `CommonMark` decodes holds after
/// its `&`, its `;` among them: the longest name HTML gives a character,
/// `CounterClockwiseContourIntegral`, is 31 bytes, and a number is at most
/// `#` and seven decimal digits or `#x` and six hexadecimal ones, 8 bytes.
/// No `;` further on ends one, so no `&` is looked past further.
pub(super) const LONGEST: usize = 32;
/// The most digits of a decimal reference `CommonMark` reads, `&#1234567;`.
const DECIMAL: usize = 7;
/// The most digits of a hexadecimal reference `CommonMark` reads, `&#x10FFFF;`.
const HEXADECIMAL: usize = 6;

/// `text` with what Markdown would read as markup escaped. At the start of
/// a block, a `-`, `+` or `=` and the dot or parenthesis after a number are
/// escaped too, since there they would start a list or a heading.
///
/// An `&` is escaped where a reference starts at it in what is written,
/// and any other is left as it is: a `#` is escaped, so no numeric one
/// does. One that text written later ends as a reference, `a &` and
/// `copy;` with an element that adds nothing between them, is escaped once
/// that text is written ([`Writer::text`](super::Writer::text)).
///
/// It follows `CommonMark`: its backslash escapes, its character
/// references and where a block starts. The escapes of ci, xml, yaml, TOML,
/// codegen and shown look alike and each follows the definition of its own
/// reader, so none is shared with another.
pub(super) fn escaped(text: &str, fresh: bool) -> String {
    let mut out = String::with_capacity(text.len());
    let digits = text.chars().take_while(char::is_ascii_digit).count();
    for (index, character) in text.chars().enumerate() {
        let starts = fresh
            && ((index == 0 && matches!(character, '-' | '+' | '='))
                || (index == digits
                    && (1..=DIGITS).contains(&digits)
                    && matches!(character, '.' | ')')));
        if starts || MARKUP.contains(&character) {
            out.push('\\');
        }
        out.push(character);
    }
    escaped_before(&out, reference)
}

/// Whether `after`, what follows an `&`, makes it a character reference
/// that `CommonMark` decodes (section 6.2): a name HTML gives a character,
/// one to seven decimal digits after `#`, or one to six hexadecimal digits
/// after `#x` or `#X`, then a `;`. `CommonMark` decodes no other `&...;`, so
/// `&mystery;` is text as it is written. The `;` is looked for in the
/// [`LONGEST`] bytes a reference takes, so each `&` costs the same however
/// long the text after it.
pub(super) fn reference(after: &str) -> bool {
    let Some(body) = reference_body(after, LONGEST) else {
        return false;
    };
    let within = |digits: &str, most: usize, of: fn(&u8) -> bool| {
        (1..=most).contains(&digits.len()) && digits.as_bytes().iter().all(of)
    };
    match body.strip_prefix('#') {
        Some(number) => match number.strip_prefix(['x', 'X']) {
            Some(hexadecimal) => within(hexadecimal, HEXADECIMAL, u8::is_ascii_hexdigit),
            None => within(number, DECIMAL, u8::is_ascii_digit),
        },
        None => lunarlight_xml::html::is_reference_name(body),
    }
}

/// Whether `after`, what follows an `&` to the end of what is written, is
/// what a reference starts with and no more, so that text written after it
/// could make it one: letters, digits and `#`, short enough for a `;` to
/// come within the [`LONGEST`] bytes a reference takes.
pub(super) fn unfinished(after: &str) -> bool {
    (..LONGEST).contains(&after.len())
        && after
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'#')
}

/// `url` with a backslash before each `&` that starts a character
/// reference `CommonMark` decodes, which it decodes in a link's target as in
/// its text: `?a=1&lt;b` would lead to `?a=1<b`, a place its author did
/// not name. Any other `&` is left as it is, so that a query reads as it
/// was written.
pub(super) fn unreferenced(url: &str) -> String {
    escaped_before(url, reference)
}
