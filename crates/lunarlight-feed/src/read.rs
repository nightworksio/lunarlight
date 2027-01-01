//! A feed's bytes, read as the format they are in.

use lunarlight_lines::{DecodeError, DecodeKind, Decoded, Decoding, Encoding, Ends, Place};

use crate::error::{Error, Kind};
use crate::feed::Feed;
use crate::options::Options;
use crate::{json, xml};

/// The encodings an XML declaration may name that are read as
/// Windows-1252, matched without case as XML matches an encoding's name.
/// WHATWG's encoding standard reads all three as Windows-1252, as every
/// browser does: it holds every character of ISO-8859-1 and of US-ASCII
/// at the same byte.
const WINDOWS_1252: [&[u8]; 3] = [b"iso-8859-1", b"windows-1252", b"us-ascii"];

/// Reads `bytes` as a feed: RSS 2.0, RSS 1.0 or Atom where they start as
/// XML, JSON Feed where they start as JSON.
///
/// The bytes are read as XML tells its encoding, through
/// `lunarlight_xml::decoding`: UTF-8, or UTF-16 by its byte order mark or
/// by a first `<`. Bytes that are not UTF-8, and whose XML declaration
/// names ISO-8859-1, windows-1252 or US-ASCII, are read as Windows-1252,
/// as an old site's feed often is. JSON is read only as UTF-8, as RFC 8259
/// has it sent. A byte order mark at the start is passed over, and white
/// space after it, which XML allows nowhere before its declaration. Every
/// place an error gives counts in the bytes given, from the first, the
/// mark and the space included, whatever they decode into.
///
/// # Errors
///
/// [`Kind::TooLarge`] for bytes longer than the limits allow, before
/// anything is read, and [`Kind::Encoding`] for bytes in none of those
/// encodings, and for JSON that is not UTF-8. [`Kind::NotAFeed`] for a
/// text that starts as neither, or whose root element or object is no
/// feed's. [`Kind::Xml`] and [`Kind::Json`] for a text that is not whole,
/// [`Kind::TooDeep`] for one that nests deeper than the limits allow around
/// its entries, as an entry that does is passed over and
/// [counted](Feed::unreadable), and
/// [`Kind::TooMany`] for a feed with more entries than the options allow.
pub fn read(bytes: &[u8], options: &Options) -> Result<Feed, Error> {
    let decoded = decode(bytes, options.limits.most_bytes())?;
    let text = decoded.text();
    let start = text.trim_start();
    // What is left once the start is trimmed is the end of the text.
    let at = text.len().saturating_sub(start.len());
    let read = match start.chars().next() {
        Some('<') => {
            let rest = text.trim_start_matches(lunarlight_xml::is_space);
            let passed = text.len().saturating_sub(rest.len());
            xml::read(rest, options).map_err(|error| {
                Error::new(error.reason(), text, passed.saturating_add(error.at()))
            })
        }
        Some('{') if decoded.encoding() == Encoding::Utf8 => json::read(text, options),
        Some('{') => Err(Error::new(Kind::Encoding, text, at)),
        _ => Err(Error::new(Kind::NotAFeed, text, at)),
    };
    read.map_err(|error| placed(&decoded, &error))
}

/// `bytes` read as text, within `most` of them.
fn decode(bytes: &[u8], most: usize) -> Result<Decoded<'_>, Error> {
    let refused = |error: DecodeError| {
        if let Some(place) = error.place() {
            return Error::on(Kind::Encoding, place);
        }
        // Only bytes past the bound have no place: they are refused before
        // one is decoded.
        let read = bytes.get(..most).unwrap_or(bytes);
        Error::in_bytes(Kind::TooLarge { limit: most }, read, most)
    };
    match lunarlight_xml::decoding(most).decode(bytes) {
        Err(error)
            if error.reason() == DecodeKind::NotUtf8
                && declared(bytes).is_some_and(|name| {
                    WINDOWS_1252
                        .iter()
                        .any(|known| name.eq_ignore_ascii_case(known))
                }) =>
        {
            Decoding::new(most)
                .windows_1252()
                .ends(Ends::Newline)
                .decode(bytes)
                .map_err(refused)
        }
        decoded => decoded.map_err(refused),
    }
}

/// The encoding the XML declaration `bytes` open with names, if they open
/// with one that names one, white space before it passed over. It is read
/// in the bytes, before they are text: a declaration is written in ASCII
/// whatever the encoding is.
fn declared(bytes: &[u8]) -> Option<&[u8]> {
    let rest = bytes.trim_ascii_start().strip_prefix(b"<?xml")?;
    // `<?xml-stylesheet` is an instruction, not the declaration.
    if !rest.first()?.is_ascii_whitespace() {
        return None;
    }
    let end = rest.windows(2).position(|pair| pair == b"?>")?;
    let declaration = rest.get(..end)?;
    let name = declaration
        .windows(b"encoding".len())
        .position(|word| word == b"encoding")?;
    let value = declaration
        .get(name.saturating_add(b"encoding".len())..)?
        .trim_ascii_start()
        .strip_prefix(b"=")?
        .trim_ascii_start();
    let (&quote, value) = value.split_first()?;
    if !matches!(quote, b'"' | b'\'') {
        return None;
    }
    value.get(..value.iter().position(|&byte| byte == quote)?)
}

/// `error`, found in the text `decoded` holds, placed in the bytes it was
/// read from. Its line is the same in both: every encoding read here
/// writes a line's end as the one character it is in the text.
fn placed(decoded: &Decoded<'_>, error: &Error) -> Error {
    let place = Place::at(decoded.source_offset(error.at()), error.line());
    Error::on(error.reason(), place)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Format, Limits};

    fn refused(bytes: &[u8], options: &Options) -> (Kind, usize, usize) {
        let error = read(bytes, options).unwrap_err();
        (error.reason(), error.at(), error.line())
    }

    #[test]
    fn a_text_is_read_as_the_language_it_starts_in() {
        let rss = read(b"\xef\xbb\xbf \n<rss><channel/></rss>", &Options::new()).unwrap();
        assert_eq!(rss.format(), Format::Rss);
        let json = br#" {"version": "https://jsonfeed.org/version/1.1", "items": []}"#;
        assert_eq!(read(json, &Options::new()).unwrap().format(), Format::Json);
    }

    #[test]
    fn white_space_before_the_declaration_is_passed_over_and_counted() {
        let rss = "<?xml version=\"1.0\"?>\n<rss><channel><title>A</title></channel></rss>";
        for space in ["", " ", "\n", "\r\n\t ", "\u{feff}", "\u{feff}\n"] {
            assert_eq!(title(format!("{space}{rss}").as_bytes()), "A", "{space:?}");
        }
        let broken = "<?xml version=\"1.0\"?>\n<rss></x>";
        for (space, at, line) in [("", 27, 2), ("\n \n", 30, 4), ("\u{feff}\n", 31, 3)] {
            assert_eq!(
                refused(format!("{space}{broken}").as_bytes(), &Options::new()),
                (Kind::Xml(lunarlight_xml::Kind::Mismatched), at, line),
                "{space:?}"
            );
        }
        // Another space than XML's is text before the root, and is refused
        // where it is.
        assert_eq!(
            refused(format!("\n\u{a0}{rss}").as_bytes(), &Options::new()),
            (Kind::Xml(lunarlight_xml::Kind::OutsideRoot), 1, 2)
        );
    }

    #[test]
    fn a_text_in_neither_language_is_no_feed() {
        for (text, at) in [
            ("", 0),
            ("  \n", 3),
            ("not xml at all", 0),
            ("\u{feff}[1]", 3),
        ] {
            assert_eq!(
                refused(text.as_bytes(), &Options::new()).0,
                Kind::NotAFeed,
                "{text}"
            );
            assert_eq!(refused(text.as_bytes(), &Options::new()).1, at, "{text}");
        }
    }

    #[test]
    fn bytes_that_are_not_utf_8_are_refused_where_they_stop_being_it() {
        assert_eq!(
            refused(b"<rss>\n<title>x\xe9</title></rss>", &Options::new()),
            (Kind::Encoding, 14, 2)
        );
    }

    fn title(bytes: &[u8]) -> String {
        let feed = read(bytes, &Options::new()).unwrap();
        feed.title().unwrap().as_str().to_owned()
    }

    fn utf16le(text: &str) -> Vec<u8> {
        let mut bytes = vec![0xFF, 0xFE];
        bytes.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
        bytes
    }

    #[test]
    fn a_feed_declared_in_latin_1_is_read_as_windows_1252() {
        let rss = "<rss><channel><title>Caf\u{e9} \u{80}</title></channel></rss>";
        for declaration in [
            "<?xml version=\"1.0\" encoding=\"ISO-8859-1\"?>",
            "<?xml version='1.0' encoding='windows-1252'?>",
            "<?xml version=\"1.0\"\nencoding = \"US-ASCII\" ?>",
        ] {
            let mut bytes = declaration.as_bytes().to_vec();
            bytes.extend(
                rss.chars()
                    .map(|char| u8::try_from(u32::from(char)).unwrap()),
            );
            assert_eq!(title(&bytes), "Caf\u{e9} \u{20ac}", "{declaration}");
        }
        // Bytes that are UTF-8 are read as that, whatever is declared.
        let utf8 = "<?xml version=\"1.0\" encoding=\"iso-8859-1\"?><rss><channel><title>Caf\u{e9}</title></channel></rss>";
        assert_eq!(title(utf8.as_bytes()), "Caf\u{e9}");
    }

    #[test]
    fn bytes_that_declare_no_latin_1_are_not_read_as_it() {
        for declaration in [
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>",
            "<?xml-stylesheet encoding=\"iso-8859-1\"?>",
            "<?xml version=\"1.0\" encoding=iso-8859-1?>",
            "<?xml version=\"1.0\" encoding=\"iso-8859-1",
            "<?xml version=\"1.0\" encoding \"iso-8859-1\"?>",
            "<?xml version=\"1.0\" encoding=\"iso-8859-1?>",
            "<?xml?>",
            "<?xml",
        ] {
            let mut bytes = declaration.as_bytes().to_vec();
            bytes.extend(b"<rss>\xe9</rss>");
            assert_eq!(
                refused(&bytes, &Options::new()),
                (Kind::Encoding, declaration.len().saturating_add(5), 1),
                "{declaration}"
            );
        }
    }

    #[test]
    fn the_encoding_named_is_read_from_the_declaration_alone() {
        assert_eq!(
            declared(b"<?xml version=\"1.0\" encoding=\"x\"?><a/>"),
            Some(b"x".as_slice())
        );
        assert_eq!(
            declared(b"<?xml\tencoding='Latin'?>"),
            Some(b"Latin".as_slice())
        );
        assert_eq!(
            declared(b"<?xml version=\"1.0\"?><a encoding=\"x\"/>"),
            None
        );
        assert_eq!(
            declared(b" \r\n<?xml encoding=\"x\"?>"),
            Some(b"x".as_slice())
        );
        assert_eq!(declared(b"x<?xml encoding=\"x\"?>"), None);
    }

    #[test]
    fn a_place_in_a_latin_1_feed_counts_in_its_bytes() {
        let bytes = b"<?xml version=\"1.0\" encoding=\"iso-8859-1\"?>\n<!--\xe9\xe9\xe9-->\n<x/>";
        assert_eq!(
            refused(bytes, &Options::new()),
            (Kind::NotAFeed, bytes.len().saturating_sub(4), 3)
        );
    }

    #[test]
    fn a_feed_in_utf_16_is_read_and_placed_in_its_bytes() {
        let rss = utf16le("<rss><channel><title>Caf\u{e9}</title></channel></rss>");
        assert_eq!(title(&rss), "Caf\u{e9}");
        // Without a mark, its first `<` tells it.
        assert_eq!(title(&rss[2..]), "Caf\u{e9}");
        assert_eq!(
            refused(&utf16le("<!--\u{e9}-->\n<x/>"), &Options::new()),
            (Kind::NotAFeed, 20, 2)
        );
        // Half a pair is no text, and is refused where it is.
        let mut lone = utf16le("<rss>");
        lone.extend([0x00, 0xD8]);
        assert_eq!(refused(&lone, &Options::new()), (Kind::Encoding, 12, 1));
    }

    #[test]
    fn json_is_read_only_as_utf_8() {
        let json = utf16le(r#"{"version": "https://jsonfeed.org/version/1.1", "items": []}"#);
        assert_eq!(refused(&json, &Options::new()), (Kind::Encoding, 2, 1));
    }

    #[test]
    fn a_text_longer_than_the_limits_is_refused_before_it_is_read() {
        let tight = Options::new().limits(Limits::default().bytes(10).depth(8));
        assert_eq!(
            refused(b"<rss>\n<channel/></rss>", &tight),
            (Kind::TooLarge { limit: 10 }, 10, 2)
        );
        assert_eq!(
            refused(b"\n\xe9\xe9\xe9\xe9\xe9\xe9\xe9\xe9\xe9\xe9", &tight),
            (Kind::TooLarge { limit: 10 }, 10, 2)
        );
        let exact = Options::new().limits(Limits::default().bytes(22).depth(8));
        assert!(read(b"<rss>\n<channel/></rss>", &exact).is_ok());
    }
}
