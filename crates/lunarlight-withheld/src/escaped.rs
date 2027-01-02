//! What a percent-encoded text stands for.
//!
//! A rule of an address asks for ASCII alone, a `/`, a `:`, an `@` or the
//! letters of a key, and each may be written as an escape, as
//! `bot<id>%3A<token>` is. So a rule reads what the text stands for, and what
//! it withholds is found again in the text as it is written.

use std::borrow::Cow;

/// The byte the escape at `at` of `text` stands for, or nothing where none
/// stands there.
fn byte(text: &[u8], at: usize) -> Option<u8> {
    let &[b'%', high, low] = text.get(at..)?.first_chunk()? else {
        return None;
    };
    let digit = |digit: u8| char::from(digit).to_digit(16);
    u8::try_from(digit(high)?.saturating_mul(16).saturating_add(digit(low)?)).ok()
}

/// The ASCII character the escape at `at` of `text` stands for, or nothing
/// where none stands there. A byte past ASCII is a part of a character, and
/// stays an escape.
fn escape(text: &[u8], at: usize) -> Option<char> {
    byte(text, at).filter(u8::is_ascii).map(char::from)
}

/// The length of an escape.
const ESCAPE: usize = "%3A".len();

/// What `text` stands for: each percent-encoded ASCII character as the
/// character, once, so `%253A` is `%3A`. Most texts hold no escape, and are
/// what they stand for.
pub(super) fn read(text: &str) -> Cow<'_, str> {
    if !text.contains('%') {
        return Cow::Borrowed(text);
    }
    let mut read = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('%') {
        let (plain, from) = rest.split_at(at);
        read.push_str(plain);
        let (character, length) =
            escape(from.as_bytes(), 0).map_or(('%', 1), |character| (character, ESCAPE));
        read.push(character);
        rest = from.get(length..).unwrap_or_default();
    }
    read.push_str(rest);
    Cow::Owned(read)
}

/// `text`, which was read, with a space for each byte past ASCII that is
/// written as an escape: it is a part of a letter, as in `Universit%C3%A9`, and
/// its digits are none of the text's.
pub(super) fn parted(text: &str) -> Cow<'_, str> {
    if !text.contains('%') {
        return Cow::Borrowed(text);
    }
    let mut parted = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('%') {
        let (plain, from) = rest.split_at(at);
        parted.push_str(plain);
        let foreign = byte(from.as_bytes(), 0).is_some_and(|byte| !byte.is_ascii());
        parted.push(if foreign { ' ' } else { '%' });
        rest = from
            .get(if foreign { ESCAPE } else { 1 }..)
            .unwrap_or_default();
    }
    parted.push_str(rest);
    Cow::Owned(parted)
}

/// Where in `text` the byte stands that is `read_at` past the one at `from`, in
/// what the text stands for.
pub(super) fn written_at(text: &str, read_at: usize, from: usize) -> usize {
    let text = text.as_bytes();
    (0..read_at).fold(from, |at, _| {
        let escaped = escape(text, at).is_some();
        at.saturating_add(if escaped { ESCAPE } else { 1 })
    })
}
