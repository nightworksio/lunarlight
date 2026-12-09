use lunarlight_lines::Encoding;

use super::*;
use crate::{Options, parse};

/// A document as a translation tool exports one, its lines ended by
/// `\r\n`.
const EXPORTED: &str = "<?xml version=\"1.0\" encoding=\"UTF-16\"?>\r\n<tmx version=\"1.4\">\r\n<body><tu><tuv xml:lang=\"nl-NL\"><seg>Klik op Opslaan</seg></tuv></tu></body>\r\n</tmx>";

/// `text` as UTF-16, the low byte first where `low` says so.
fn utf16(text: &str, low: bool) -> Vec<u8> {
    text.encode_utf16()
        .flat_map(|unit| {
            if low {
                unit.to_le_bytes()
            } else {
                unit.to_be_bytes()
            }
        })
        .collect()
}

/// The root of the document `bytes` hold, and the encoding they were read
/// in.
fn root(bytes: &[u8]) -> (String, Encoding) {
    let decoded = decoding(1024).decode(bytes).unwrap();
    let document = parse(decoded.text(), Options::new(16)).unwrap();
    (document.root().local().to_owned(), decoded.encoding())
}

#[test]
fn a_document_is_read_from_utf16_with_or_without_its_mark() {
    let low = utf16(EXPORTED, true);
    let high = utf16(EXPORTED, false);
    for (bytes, encoding) in [
        ([&b"\xFF\xFE"[..], &low].concat(), Encoding::Utf16Le),
        ([&b"\xFE\xFF"[..], &high].concat(), Encoding::Utf16Be),
        (low, Encoding::Utf16Le),
        (high, Encoding::Utf16Be),
    ] {
        assert_eq!(root(&bytes), ("tmx".to_owned(), encoding));
    }
}

#[test]
fn a_document_is_read_from_utf8_with_or_without_its_mark() {
    let marked = [&b"\xEF\xBB\xBF"[..], EXPORTED.as_bytes()].concat();
    assert_eq!(root(&marked), ("tmx".to_owned(), Encoding::Utf8));
    assert_eq!(
        root(EXPORTED.as_bytes()),
        ("tmx".to_owned(), Encoding::Utf8)
    );
}

#[test]
fn bytes_that_are_neither_utf8_nor_utf16_are_refused_where_they_stop_being_text() {
    let refused = |bytes: &[u8]| {
        let error = decoding(1024).decode(bytes).unwrap_err();
        (error.kind(), error.at(), error.line())
    };
    assert_eq!(refused(b"\xC3\x28"), ("not_utf8", Some(0), Some(1)));
    assert_eq!(
        refused(b"\xFF\xFE\x00\xD8"),
        ("lone_surrogate", Some(2), Some(1))
    );
    assert_eq!(refused(b"\xFF\xFE<\x00?"), ("odd_length", Some(4), Some(1)));
    // Lines end at `\n`, as the reader's errors count them.
    assert_eq!(refused(b"<a>\r\r\n\xE9"), ("not_utf8", Some(6), Some(2)));
    // A document declared in another encoding is not read in it.
    let latin = b"<?xml version=\"1.0\" encoding=\"ISO-8859-1\"?><a>\xE9</a>";
    assert_eq!(refused(latin).0, "not_utf8");
    assert_eq!(decoding(1024).most(), 1024);
    assert_eq!(decoding(3).decode(b"<a/>").unwrap_err().kind(), "too_large");
}
