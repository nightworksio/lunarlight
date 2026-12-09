//! Turning the bytes of a file into text, and tidying what a bank pads.

use std::borrow::Cow;

use lunarlight_lines::{Decoded, Decoding, Ends};

use crate::error::Error;

/// The text of a format that is UTF-8 alone, as ISO 20022 writes CAMT,
/// without the byte order mark it may open with.
///
/// No bound is set here: every reader admits its file to its limits first.
pub(crate) fn utf8(bytes: &[u8]) -> Result<Cow<'_, str>, Error> {
    Decoding::new(usize::MAX)
        .decode(bytes)
        .map(Decoded::into_text)
        .map_err(|_| Error::NotText)
}

/// The text of a line-based export.
///
/// A file that is valid UTF-8 is UTF-8, without its byte order mark. One
/// that is not was written by a bank still on Windows-1252, and is read as
/// that: every byte has a character there, so the name of a counterparty
/// stays a name instead of becoming replacement marks, and every language
/// decodes it to the same text. The five bytes Windows-1252 leaves
/// undefined keep the control character, as browsers read them.
///
/// No bound is set here, since every reader admits its file to its limits
/// first, and every byte is a character of Windows-1252, so nothing is
/// refused.
pub(crate) fn decode(bytes: &[u8]) -> Cow<'_, str> {
    Decoding::new(usize::MAX)
        .windows_1252()
        .decode(bytes)
        .map(Decoded::into_text)
        .unwrap_or_default()
}

/// `text` with every run of whitespace made one space, and none at either
/// end. A narrative arrives padded to a column width and broken over lines.
pub(crate) fn collapse(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `text` without the whitespace around it, or `None` when nothing is left.
/// A field a bank left blank states nothing, which is not the empty string.
pub(crate) fn stated(text: &str) -> Option<String> {
    let trimmed = text.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_owned())
}

/// The line `offset` bytes into `text` is on, counted from one.
///
/// A line ends at `\n`, and `\r\n` is one line end, as in the lines
/// `lunarlight-xml` gives a refused document: one file has one count of its
/// lines, whichever of the two finds the fault.
pub(crate) fn line_of(text: &str, offset: usize) -> usize {
    lunarlight_lines::line_of(text, Ends::Newline, offset)
}

/// What a bank writes in a reference field that carries no reference.
/// Kept, the placeholder becomes a key two unrelated entries share.
const NO_REFERENCE: [&str; 2] = ["NOTPROVIDED", "NONREF"];

/// `candidate` when it is a reference, and `None` when it is blank or one
/// of the placeholders for "none given".
pub(crate) fn reference(candidate: Option<&str>) -> Option<String> {
    let given = stated(candidate?)?;
    (!NO_REFERENCE.contains(&given.to_uppercase().as_str())).then_some(given)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf8_is_read_as_utf8_without_its_byte_order_mark() {
        assert_eq!(decode("Café Plein".as_bytes()), "Café Plein");
        assert_eq!(decode(b"\xEF\xBB\xBFDatum"), "Datum");
        assert_eq!(utf8(b"\xEF\xBB\xBFDatum"), Ok(Cow::Borrowed("Datum")));
        assert_eq!(utf8(b"Caf\xE9"), Err(Error::NotText));
    }

    #[test]
    fn a_file_that_is_not_utf8_is_read_as_windows_1252() {
        assert_eq!(decode(b"Caf\xE9 Plein"), "Café Plein");
        assert_eq!(decode(b"\x80 5,00 \x96 \x93ok\x94 \xFF"), "€ 5,00 – “ok” ÿ");
        assert_eq!(decode(b"\x81\x9F\x7F\xA0"), "\u{0081}Ÿ\u{007F}\u{00A0}");
        // A mark of UTF-8 before bytes that are not UTF-8 is three bytes of
        // Windows-1252, and a mark of UTF-16 two.
        assert_eq!(decode(b"\xEF\xBB\xBF\xE9"), "ï»¿é");
        assert_eq!(decode(b"\xFF\xFEa\x00"), "ÿþa\u{0}");
    }

    #[test]
    fn whitespace_runs_collapse_to_one_space() {
        assert_eq!(
            collapse("  Europese   incasso:\r\n factuur\t7 "),
            "Europese incasso: factuur 7"
        );
        assert_eq!(collapse(" \n "), "");
    }

    #[test]
    fn a_blank_field_states_nothing() {
        assert_eq!(stated("  Bakkerij  "), Some("Bakkerij".to_owned()));
        assert_eq!(stated("   "), None);
        assert_eq!(stated(""), None);
    }

    #[test]
    fn a_byte_offset_is_on_the_line_its_newlines_put_it_on() {
        assert_eq!(line_of("a\nb\nc", 0), 1);
        assert_eq!(line_of("a\nb\nc", 2), 2);
        assert_eq!(line_of("a\nb\nc", 4), 3);
        assert_eq!(line_of("a\nb\nc", 400), 3);
    }

    #[test]
    fn a_carriage_return_alone_ends_no_line() {
        assert_eq!(line_of("a\r\nb\rc", 4), 2);
        assert_eq!(line_of("a\r\nb\rc", 6), 2);
        assert_eq!(line_of("a\r\nb\rc", 2), 1);
    }

    #[test]
    fn a_placeholder_for_no_reference_is_no_reference() {
        assert_eq!(reference(Some(" REF-1 ")).as_deref(), Some("REF-1"));
        assert_eq!(reference(Some("NOTPROVIDED")), None);
        assert_eq!(reference(Some("notprovided")), None);
        assert_eq!(reference(Some(" NonRef ")), None);
        assert_eq!(reference(Some("NONREF-1")).as_deref(), Some("NONREF-1"));
        assert_eq!(reference(Some("  ")), None);
        assert_eq!(reference(None), None);
    }
}
