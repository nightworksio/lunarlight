//! How text is escaped as HTML is read into Markdown: wherever Markdown
//! would read it as markup, and an `&` only where `CommonMark` would decode
//! a character reference that starts at it. Before that, the characters a
//! browser shows otherwise than Markdown reads them are made what it shows.

use std::borrow::Cow;

use crate::escape::{escaped_before, reference_body};

use super::MOST_NUMBER_DIGITS;

/// What Markdown reads as markup wherever it is in text: escaped there. An
/// `&` is markup only where it starts a character reference, and is
/// escaped there alone ([`reference`]).
const MARKUP: [char; 11] = ['\\', '`', '*', '_', '[', ']', '<', '>', '#', '~', '|'];
/// The most bytes a character reference `CommonMark` decodes holds after
/// its `&`, its `;` among them: the longest name HTML gives a character,
/// `CounterClockwiseContourIntegral`, is 31 bytes, and a number is at most
/// `#` and seven decimal digits or `#x` and six hexadecimal ones, 8 bytes.
/// No `;` further on ends one, so no `&` is looked past further.
pub(super) const MOST_REFERENCE_BYTES: usize = 32;
/// The most digits of a decimal reference `CommonMark` reads, `&#1234567;`.
const MOST_DECIMAL_DIGITS: usize = 7;
/// The most digits of a hexadecimal reference `CommonMark` reads, `&#x10FFFF;`.
const MOST_HEXADECIMAL_DIGITS: usize = 6;

/// `text` as a browser shows it, where what is written would be read
/// otherwise, in every element alike, and in plain text with no control a
/// terminal acts on.
///
/// The reader makes each carriage return the HTML holds a line feed, but
/// one a character reference gives, `&#13;` or `&#xd`, reaches the text as
/// it is. A browser shows it as a space: CSS Text treats a carriage return
/// as a space in all respects, in preformatted text too. Markdown reads it
/// as a line's end, wherever it is, so in a fence or a code span the line
/// it starts could end the fence, leave the span's backtick unmatched, open
/// a quote or underline a heading, and a tag in the text after it would be
/// read as HTML. It is written as a space, then, and never as a line break,
/// which would break a line the HTML shows whole, and in plain text would
/// take a terminal back to the start of the line.
///
/// A NUL is left out, as a browser's tree builder leaves it out of a body,
/// where Markdown would read it as U+FFFD and plain text would carry it to
/// whatever stops at one; a reference to it, `&#0;`, is U+FFFD already. No
/// other character a reference gives is read otherwise than as it is
/// written into Markdown: a form feed, a vertical tab, U+0085 and U+2028
/// end no line in Markdown, and everything else is escaped as any text is.
///
/// Plain text, `plain`, is printed to a terminal or a log as it is, where
/// an escape (U+001B or U+009B) starts a sequence that moves the cursor,
/// clears the screen or sets a window's title, and a backspace or a bell
/// acts too. So every other C0 and C1 control is left out of it but a tab
/// and a line feed, which it keeps, and a form feed, which HTML reads as
/// white space and is a space here, as a carriage return is. The controls
/// of direction, such as U+202E and U+2066, are kept: they are how a text
/// in Arabic or Hebrew is shown as its author wrote it, and a reader that
/// shows the text to a person judges them as it judges any other.
pub(super) fn shown(text: &str, plain: bool) -> Cow<'_, str> {
    let left = |character: char| {
        character == '\0'
            || (plain
                && character.is_control()
                && !matches!(character, '\t' | '\n' | '\x0c' | '\r'))
    };
    let spaced = |character: char| character == '\r' || (plain && character == '\x0c');
    if !text.contains(|character: char| left(character) || spaced(character)) {
        return Cow::Borrowed(text);
    }
    let shown = text
        .chars()
        .filter(|character| !left(*character))
        .map(|character| if spaced(character) { ' ' } else { character })
        .collect();
    Cow::Owned(shown)
}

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
                    && (1..=MOST_NUMBER_DIGITS).contains(&digits)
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
/// [`MOST_REFERENCE_BYTES`] bytes a reference takes, so each `&` costs the same however
/// long the text after it.
pub(super) fn reference(after: &str) -> bool {
    let Some(body) = reference_body(after, MOST_REFERENCE_BYTES) else {
        return false;
    };
    let within = |digits: &str, most: usize, of: fn(&u8) -> bool| {
        (1..=most).contains(&digits.len()) && digits.as_bytes().iter().all(of)
    };
    match body.strip_prefix('#') {
        Some(number) => match number.strip_prefix(['x', 'X']) {
            Some(hexadecimal) => {
                within(hexadecimal, MOST_HEXADECIMAL_DIGITS, u8::is_ascii_hexdigit)
            }
            None => within(number, MOST_DECIMAL_DIGITS, u8::is_ascii_digit),
        },
        None => lunarlight_xml::html::is_reference_name(body),
    }
}

/// Whether `after`, what follows an `&` to the end of what is written, is
/// what a reference starts with and no more, so that text written after it
/// could make it one: letters, digits and `#`, short enough for a `;` to
/// come within the [`MOST_REFERENCE_BYTES`] bytes a reference takes.
pub(super) fn unfinished(after: &str) -> bool {
    (..MOST_REFERENCE_BYTES).contains(&after.len())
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
