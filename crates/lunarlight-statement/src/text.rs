//! Turning the bytes of a file into text, and tidying what a bank pads.

use std::borrow::Cow;

use lunarlight_lines::Ends;

/// The byte order mark some exports open with. It is not part of the first
/// field.
const BOM: &str = "\u{FEFF}";

/// What the bytes `0x80` to `0x9F` are in Windows-1252, where Latin-1 has
/// control characters. The five that Windows-1252 leaves undefined keep the
/// control character, as browsers read them.
const WINDOWS_1252: [char; 32] = [
    '\u{20AC}', '\u{0081}', '\u{201A}', '\u{0192}', '\u{201E}', '\u{2026}', '\u{2020}', '\u{2021}',
    '\u{02C6}', '\u{2030}', '\u{0160}', '\u{2039}', '\u{0152}', '\u{008D}', '\u{017D}', '\u{008F}',
    '\u{0090}', '\u{2018}', '\u{2019}', '\u{201C}', '\u{201D}', '\u{2022}', '\u{2013}', '\u{2014}',
    '\u{02DC}', '\u{2122}', '\u{0161}', '\u{203A}', '\u{0153}', '\u{009D}', '\u{017E}', '\u{0178}',
];

/// `text` without the byte order mark it may open with.
pub(crate) fn without_bom(text: &str) -> &str {
    text.strip_prefix(BOM).unwrap_or(text)
}

/// The text of a line-based export.
///
/// A file that is valid UTF-8 is UTF-8. One that is not was written by a
/// bank still on Windows-1252, and is read as that: every byte has a
/// character there, so the name of a counterparty stays a name instead of
/// becoming replacement marks, and every language decodes it to the same
/// text.
pub(crate) fn decode(bytes: &[u8]) -> Cow<'_, str> {
    match std::str::from_utf8(bytes) {
        Ok(text) => Cow::Borrowed(without_bom(text)),
        Err(_) => Cow::Owned(bytes.iter().map(|byte| windows_1252(*byte)).collect()),
    }
}

fn windows_1252(byte: u8) -> char {
    byte.checked_sub(0x80)
        .and_then(|high| WINDOWS_1252.get(usize::from(high)))
        .map_or(char::from(byte), |mapped| *mapped)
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
        assert_eq!(without_bom("Datum"), "Datum");
    }

    #[test]
    fn a_file_that_is_not_utf8_is_read_as_windows_1252() {
        assert_eq!(decode(b"Caf\xE9 Plein"), "Café Plein");
        assert_eq!(decode(b"\x80 5,00 \x96 \x93ok\x94 \xFF"), "€ 5,00 – “ok” ÿ");
        assert_eq!(decode(b"\x81\x9F\x7F\xA0"), "\u{0081}Ÿ\u{007F}\u{00A0}");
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
