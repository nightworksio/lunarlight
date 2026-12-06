//! The parts of a request as Signature Version 4 writes them.
//!
//! AWS reads the request it was sent and writes each part again in one
//! canonical form before it checks the signature, so the signer writes the
//! same form from the same parts. A part written the way the sender meant it
//! but not the way AWS rewrites it is a signature that does not match, with
//! no word of which part differed.

use url::Url;

use crate::error::Error;

/// What a request's URL says that is signed: the host the client sends, and
/// the path and the query as the URL writes them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Target<'a> {
    /// The host, in lower case, with its port where that is not its scheme's.
    pub(crate) host: String,
    /// The path, empty where the URL has none.
    pub(crate) path: &'a str,
    /// The query, without its `?`.
    pub(crate) query: &'a str,
}

/// The parts of `url` that are signed.
///
/// The host is read by the parser every client of this workspace reads a
/// URL with, so it is the host the client sends. The path and the query are
/// taken from the text as it is, so a path that is signed as it is written,
/// dots and doubled slashes included, can be. A `\` before the query is a
/// `/`, as that parser reads it.
pub(crate) fn target(url: &str) -> Result<Target<'_>, Error> {
    let read = Url::parse(url).map_err(|_| Error::Url)?;
    let host = read
        .host_str()
        .filter(|_| matches!(read.scheme(), "http" | "https"))
        .ok_or(Error::Url)?;
    let host = match read.port() {
        Some(port) => format!("{host}:{port}"),
        None => host.to_owned(),
    };
    let (_, rest) = url.split_once("://").ok_or(Error::Url)?;
    let rest = rest.split_once('#').map_or(rest, |(before, _)| before);
    let rest = rest
        .find(['/', '\\', '?'])
        .and_then(|at| rest.get(at..))
        .unwrap_or_default();
    let (path, query) = rest.split_once('?').unwrap_or((rest, ""));
    Ok(Target { host, path, query })
}

/// `bytes` with every byte that is not unreserved written as `%` and two
/// capital hexadecimal digits, as RFC 3986 and AWS write them.
pub(crate) fn encoded(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789ABCDEF";
    let mut text = String::with_capacity(bytes.len());
    for &byte in bytes {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            text.push(char::from(byte));
        } else {
            let digit = |at: u8| DIGITS.get(usize::from(at)).copied().map_or('0', char::from);
            text.extend(['%', digit(byte >> 4), digit(byte & 0x0f)]);
        }
    }
    text
}

/// `text` with every `%` and two hexadecimal digits read as the byte they
/// write. A `%` that is not followed by two is itself, and `+` is a plus:
/// AWS reads neither as anything else.
pub(crate) fn decoded(text: &str) -> Vec<u8> {
    let hex = |byte: u8| {
        char::from(byte)
            .to_digit(16)
            .and_then(|digit| u8::try_from(digit).ok())
    };
    let mut bytes = Vec::with_capacity(text.len());
    let mut rest = text.as_bytes();
    while let Some((&byte, after)) = rest.split_first() {
        let written = match after {
            [high, low, more @ ..] if byte == b'%' => hex(*high)
                .zip(hex(*low))
                .map(|(high, low)| ((high << 4) | low, more)),
            _ => None,
        };
        let (byte, more) = written.unwrap_or((byte, after));
        bytes.push(byte);
        rest = more;
    }
    bytes
}

/// A segment of a path, as it is signed: read, and written again once, or
/// twice where the service asks for that.
fn segment(segment: &[u8], twice: bool) -> String {
    let once = encoded(segment);
    if twice {
        encoded(once.as_bytes())
    } else {
        once
    }
}

/// The path `raw`, as it is signed.
///
/// Each segment is read and written again, so a path is signed the same
/// however its sender escaped it. Normalised, a `.` segment and an empty
/// one are dropped and a `..` drops the segment before it, as a server
/// resolves them; a path that ended in a `/` or a dot segment keeps its
/// last `/`. Otherwise every segment is signed as it is, as S3 signs a key.
pub(crate) fn path(raw: &str, normalize: bool, twice: bool) -> String {
    let raw = raw.replace('\\', "/");
    let mut parts = raw.split('/').map(decoded);
    if !normalize {
        let written: Vec<String> = parts.map(|part| segment(&part, twice)).collect();
        let written = written.join("/");
        return if written.is_empty() {
            "/".to_owned()
        } else {
            written
        };
    }
    // The text before the first `/`, which is nothing.
    parts.next();
    let parts: Vec<Vec<u8>> = parts.collect();
    let trailing = parts
        .last()
        .is_some_and(|last| matches!(last.as_slice(), b"" | b"." | b".."));
    let mut kept: Vec<&[u8]> = Vec::with_capacity(parts.len());
    for part in &parts {
        match part.as_slice() {
            b"" | b"." => {}
            b".." => drop(kept.pop()),
            part => kept.push(part),
        }
    }
    let written: Vec<String> = kept.iter().map(|part| segment(part, twice)).collect();
    let end = if trailing && !kept.is_empty() {
        "/"
    } else {
        ""
    };
    format!("/{}{end}", written.join("/"))
}

/// The query `raw`, as it is signed: each name and value read and written
/// again, a name without `=` given an empty value, and the pairs in the
/// order of their names and then of their values.
pub(crate) fn query(raw: &str) -> String {
    let mut pairs: Vec<(String, String)> = raw
        .split('&')
        .filter(|pair| !pair.is_empty())
        .map(|pair| {
            let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
            (encoded(&decoded(name)), encoded(&decoded(value)))
        })
        .collect();
    pairs.sort();
    let pairs: Vec<String> = pairs
        .into_iter()
        .map(|(name, value)| format!("{name}={value}"))
        .collect();
    pairs.join("&")
}

/// A header's value as it is signed: without the white space around it,
/// and with each run of white space within it, a folded line's included,
/// one space.
pub(crate) fn value(raw: &str) -> String {
    let words: Vec<&str> = raw.split_ascii_whitespace().collect();
    words.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn targeted(url: &str) -> Result<(String, &str, &str), Error> {
        target(url).map(|target| (target.host, target.path, target.query))
    }

    #[test]
    fn a_url_is_signed_for_the_host_the_client_sends_and_its_own_path() {
        for (url, host, path, query) in [
            (
                "https://example.amazonaws.com",
                "example.amazonaws.com",
                "",
                "",
            ),
            (
                "https://Example.Amazonaws.com:443/",
                "example.amazonaws.com",
                "/",
                "",
            ),
            (
                "http://localhost:8000/a/../b?x=1#y",
                "localhost:8000",
                "/a/../b",
                "x=1",
            ),
            ("http://[::1]:8000?x", "[::1]:8000", "", "x"),
            ("https://h.example#top", "h.example", "", ""),
            ("https://h.example/a b?c d", "h.example", "/a b", "c d"),
            ("https://h.example\\a\\b", "h.example", "\\a\\b", ""),
        ] {
            assert_eq!(targeted(url), Ok((host.to_owned(), path, query)), "{url}");
        }
        for url in [
            "",
            "example.amazonaws.com/",
            "data:,x",
            "ftp://h.example/",
            "https:h.example/",
        ] {
            assert_eq!(target(url), Err(Error::Url), "{url}");
        }
    }

    #[test]
    fn a_byte_that_is_not_unreserved_is_escaped_in_capitals() {
        let unreserved = "-._~0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
        assert_eq!(encoded(unreserved.as_bytes()), unreserved);
        assert_eq!(encoded(b" /+%=&?\x00\x7f"), "%20%2F%2B%25%3D%26%3F%00%7F");
        assert_eq!(encoded("ሴ".as_bytes()), "%E1%88%B4");
        assert_eq!(encoded(&[0xff, 0x0a]), "%FF%0A");
    }

    #[test]
    fn an_escape_is_read_as_its_byte_and_anything_else_as_itself() {
        assert_eq!(decoded("a%20b%2fc%2F"), b"a b/c/");
        assert_eq!(decoded("%E1%88%B4"), "ሴ".as_bytes());
        assert_eq!(decoded("%e1%88%b4"), "ሴ".as_bytes());
        assert_eq!(decoded("a+b"), b"a+b");
        for unread in ["%", "%2", "%zz", "%2g", "%g2", "100%"] {
            assert_eq!(decoded(unread), unread.as_bytes(), "{unread}");
        }
        assert_eq!(decoded("%%41"), b"%A");
        assert_eq!(decoded("%FF"), [0xff]);
    }

    #[test]
    fn a_normalised_path_resolves_its_dots_and_drops_its_empty_segments() {
        for (raw, signed) in [
            ("", "/"),
            ("/", "/"),
            ("//", "/"),
            ("/./", "/"),
            ("/example/..", "/"),
            ("/example1/example2/../..", "/"),
            ("/./example", "/example"),
            ("//example//", "/example/"),
            ("/a/b/..", "/a/"),
            ("/a/b/.", "/a/b/"),
            ("/a/./b/../c", "/a/c"),
            ("/../a", "/a"),
            ("/a/%2e%2e/b", "/b"),
            ("/example space/", "/example%20space/"),
            ("/a%2Fb", "/a%2Fb"),
            ("\\a\\b", "/a/b"),
        ] {
            assert_eq!(path(raw, true, false), signed, "{raw}");
        }
    }

    #[test]
    fn a_path_that_is_not_normalised_is_signed_segment_by_segment() {
        for (raw, signed) in [
            ("", "/"),
            ("/", "/"),
            ("//", "//"),
            ("/./", "/./"),
            ("/example/..", "/example/.."),
            ("//example//", "//example//"),
            ("/example space/", "/example%20space/"),
            ("/a%2fb", "/a%2Fb"),
        ] {
            assert_eq!(path(raw, false, false), signed, "{raw}");
        }
    }

    #[test]
    fn a_path_encoded_twice_escapes_its_escapes() {
        let twice = path("/documents and settings/", true, true);
        assert_eq!(twice, "/documents%2520and%2520settings/");
        assert_eq!(path("/a%20b/..", false, true), "/a%2520b/..");
        assert_eq!(path("/plain", true, true), "/plain");
    }

    #[test]
    fn a_query_is_sorted_by_name_and_value_and_written_again() {
        for (raw, signed) in [
            ("", ""),
            ("Param1=value1", "Param1=value1"),
            ("Param2=value2&Param1=value1", "Param1=value1&Param2=value2"),
            (
                "Param-3=Value3&Param=Value2&%E1%88%B4=Value1",
                "%E1%88%B4=Value1&Param=Value2&Param-3=Value3",
            ),
            ("b=2&a=2&a=1", "a=1&a=2&b=2"),
            ("a&b=", "a=&b="),
            ("&&a=1&", "a=1"),
            ("a=b=c", "a=b%3Dc"),
            ("a+b=c d", "a%2Bb=c%20d"),
            ("ሴ=bar", "%E1%88%B4=bar"),
        ] {
            assert_eq!(query(raw), signed, "{raw}");
        }
    }

    #[test]
    fn a_value_is_trimmed_and_its_runs_of_space_made_one() {
        assert_eq!(value(" value1 "), "value1");
        assert_eq!(value("\"a   b   c\""), "\"a b c\"");
        assert_eq!(
            value("value1\n  value2\n     value3"),
            "value1 value2 value3"
        );
        assert_eq!(value("a\tb"), "a b");
        assert_eq!(value("   "), "");
    }
}
