//! A feed's bytes, read as the format they are in.

use crate::error::{Error, Kind};
use crate::feed::Feed;
use crate::options::Options;
use crate::{json, xml};

/// Reads `bytes` as a feed: RSS 2.0, RSS 1.0 or Atom where they start as
/// XML, JSON Feed where they start as JSON.
///
/// The bytes are UTF-8, as JSON always is and nearly every XML feed is. A
/// byte order mark at the start is passed over, and every place an error
/// gives counts from the first byte, the mark included.
///
/// # Errors
///
/// [`Kind::TooLarge`] for bytes longer than the limits allow, before
/// anything is read, and [`Kind::Encoding`] for bytes that are not UTF-8.
/// [`Kind::NotAFeed`] for a text that starts as neither, or whose root
/// element or object is no feed's. [`Kind::Xml`] and [`Kind::Json`] for a
/// text that is not whole, [`Kind::TooDeep`] for one that nests deeper than
/// the limits allow, and [`Kind::TooMany`] for a feed with more entries than
/// the options allow.
pub fn read(bytes: &[u8], options: &Options) -> Result<Feed, Error> {
    let most = options.limits.most_bytes();
    if bytes.len() > most {
        let read = bytes.get(..most).unwrap_or(bytes);
        return Err(Error::new(
            Kind::TooLarge { limit: most },
            valid(read),
            most,
        ));
    }
    let text = std::str::from_utf8(bytes)
        .map_err(|error| Error::new(Kind::Encoding, valid(bytes), error.valid_up_to()))?;
    let start = text.trim_start_matches('\u{feff}').trim_start();
    match start.chars().next() {
        Some('<') => xml::read(text, options),
        Some('{') => json::read(text, options),
        // What is left once the start is trimmed is the end of the text.
        _ => Err(Error::new(
            Kind::NotAFeed,
            text,
            text.len().saturating_sub(start.len()),
        )),
    }
}

/// The longest start of `bytes` that is UTF-8, which the line of an error
/// is counted in.
fn valid(bytes: &[u8]) -> &str {
    match std::str::from_utf8(bytes) {
        Ok(text) => text,
        Err(error) => bytes
            .get(..error.valid_up_to())
            .and_then(|valid| std::str::from_utf8(valid).ok())
            .unwrap_or_default(),
    }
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

    #[test]
    fn the_valid_start_of_bytes_is_what_is_utf_8() {
        assert_eq!(valid(b"ab"), "ab");
        assert_eq!(valid(b"a\nb\xffc"), "a\nb");
    }
}
