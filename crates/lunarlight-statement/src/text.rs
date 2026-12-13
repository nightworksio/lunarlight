//! Turning the bytes of a file into text, and tidying what a bank pads.

use std::borrow::Cow;

use lunarlight_csv::{Limits as CsvLimits, Reading};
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

/// The text of a line-based export, as `lunarlight-csv` reads a file.
///
/// A file that opens with a byte order mark of UTF-16 is UTF-16, as a
/// spreadsheet saves "Unicode text". One that is valid UTF-8 is UTF-8,
/// without its byte order mark. One that is neither was written by a bank
/// still on Windows-1252, and is read as that: every byte has a character
/// there, so the name of a counterparty stays a name instead of becoming
/// replacement marks, and every language decodes it to the same text. The
/// five bytes Windows-1252 leaves undefined keep the control character, as
/// browsers read them.
///
/// No bound is set here: every reader admits its file to its limits first.
///
/// # Errors
///
/// [`Error::NotText`] for UTF-16 with half of a surrogate pair, or half of
/// a code unit, in it: nothing is replaced.
pub(crate) fn decode(bytes: &[u8]) -> Result<Cow<'_, str>, Error> {
    Reading::new()
        .windows_1252()
        .limits(CsvLimits::new().bytes(usize::MAX))
        .decode(bytes)
        .map_err(|_| Error::NotText)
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
/// of the placeholders for "none given", in any case of ASCII: the
/// placeholders are a format's words, and Unicode's capitals would make a
/// dotless `ı` an `I`.
pub(crate) fn reference(candidate: Option<&str>) -> Option<String> {
    let given = stated(candidate?)?;
    (!NO_REFERENCE.contains(&given.to_ascii_uppercase().as_str())).then_some(given)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf8_is_read_as_utf8_without_its_byte_order_mark() {
        assert_eq!(decode("Café Plein".as_bytes()).as_deref(), Ok("Café Plein"));
        assert_eq!(decode(b"\xEF\xBB\xBFDatum").as_deref(), Ok("Datum"));
        assert_eq!(utf8(b"\xEF\xBB\xBFDatum"), Ok(Cow::Borrowed("Datum")));
        assert_eq!(utf8(b"Caf\xE9"), Err(Error::NotText));
    }

    #[test]
    fn a_file_that_is_not_utf8_is_read_as_windows_1252() {
        assert_eq!(decode(b"Caf\xE9 Plein").as_deref(), Ok("Café Plein"));
        assert_eq!(
            decode(b"\x80 5,00 \x96 \x93ok\x94 \xFF").as_deref(),
            Ok("€ 5,00 – “ok” ÿ")
        );
        assert_eq!(
            decode(b"\x81\x9F\x7F\xA0").as_deref(),
            Ok("\u{0081}Ÿ\u{007F}\u{00A0}")
        );
        // A mark of UTF-8 before bytes that are not UTF-8 is three bytes of
        // Windows-1252.
        assert_eq!(decode(b"\xEF\xBB\xBF\xE9").as_deref(), Ok("ï»¿é"));
    }

    #[test]
    fn a_file_that_opens_with_a_mark_of_utf16_is_utf16() {
        assert_eq!(decode(b"\xFF\xFEa\x00\xE9\x00").as_deref(), Ok("aé"));
        assert_eq!(decode(b"\xFE\xFF\x00a\x00\xE9").as_deref(), Ok("aé"));
        // Half of a pair, or of a code unit, is no text, and nothing is
        // replaced.
        assert_eq!(decode(b"\xFF\xFE\x00\xD8"), Err(Error::NotText));
        assert_eq!(decode(b"\xFF\xFEa"), Err(Error::NotText));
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
        assert_eq!(
            reference(Some("notprov\u{131}ded")).as_deref(),
            Some("notprov\u{131}ded")
        );
        assert_eq!(reference(Some("NONREF-1")).as_deref(), Some("NONREF-1"));
        assert_eq!(reference(Some("  ")), None);
        assert_eq!(reference(None), None);
    }
}
