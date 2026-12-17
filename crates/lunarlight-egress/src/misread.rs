//! Whether a client reads a URL as leading where it was judged to.

use lunarlight_url::Url;

/// Why a client that made `read` of the URL `judged` may not send it, or
/// nothing where `read` leads where `judged` does: by the same scheme, to
/// the same host, on the same port.
///
/// The policy judges a URL as this crate reads it, by the URL Standard,
/// and a client reads it again with a reader of its own: reqwest's, or the
/// `Request` of a JavaScript host. Two readers of the standard agree on
/// every URL either was tested with, but a URL they read apart would be
/// judged for one host and sent to another, and every check of the policy
/// passed over. So an adapter hands its client the URL as it was judged,
/// takes back the URL the client made of it, and sends nothing this finds
/// misread, in these words. A text either reader cannot read is misread.
#[must_use]
pub fn misread(judged: &str, read: &str) -> Option<&'static str> {
    let alike = match (Url::parse(judged), Url::parse(read)) {
        (Ok(judged), Ok(read)) => {
            judged.scheme() == read.scheme()
                && judged.host_str() == read.host_str()
                && judged.port_or_known_default() == read.port_or_known_default()
        }
        _ => false,
    };
    (!alike).then_some("its client reads its URL as leading elsewhere than where it was judged to")
}

/// `read`, a client's reading of the URL `judged`, where it leads where
/// `judged` does; or why it is not sent, as [`misread`] says.
///
/// An adapter hands this what its client made of the URL and sends what
/// it hands back, so no adapter holds a branch of its own for a reading
/// that leads elsewhere, which no client it runs with makes of a URL its
/// tests know.
///
/// # Errors
///
/// [`misread`]'s reason, where `read` leads elsewhere than `judged` or
/// either cannot be read.
pub fn as_judged<R: AsRef<str>>(judged: &str, read: R) -> Result<R, &'static str> {
    match misread(judged, read.as_ref()) {
        Some(why) => Err(why),
        None => Ok(read),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MISREAD: Option<&str> =
        Some("its client reads its URL as leading elsewhere than where it was judged to");

    #[test]
    fn a_url_read_as_leading_where_it_was_judged_to_is_sent() {
        for (judged, read) in [
            ("https://api.example/v1?q=1", "https://api.example/v1?q=1"),
            // A path, a query, a fragment or a login is no part of where it
            // leads, and a port written as the scheme's own is that port.
            ("https://api.example/a", "https://api.example/b#c"),
            ("https://api.example/", "https://ana@api.example:443/"),
            ("HTTP://API.example:080/", "http://api.example/"),
            ("http://0x7f.1/", "http://127.0.0.1/"),
            ("http://[0:0::1]:8080/", "http://[::1]:8080/"),
            ("https://bücher.example/", "https://xn--bcher-kva.example/"),
            ("https://api.example\\x", "https://api.example/x"),
        ] {
            assert_eq!(misread(judged, read), None, "{judged} {read}");
        }
    }

    #[test]
    fn a_url_read_as_leading_elsewhere_is_not_sent() {
        for (judged, read) in [
            // Another scheme on the same host and port.
            ("http://api.example:443/", "https://api.example/"),
            // Another host, by a reader that ended it elsewhere.
            (
                "https://api.example\\@evil.example/",
                "https://evil.example/",
            ),
            ("http://127.0.0.1/", "http://127.0.0.2/"),
            // Another port.
            ("https://api.example/", "https://api.example:8443/"),
            ("http://api.example:0443/", "http://api.example:80/"),
        ] {
            assert_eq!(misread(judged, read), MISREAD, "{judged} {read}");
        }
    }

    #[test]
    fn a_reading_is_handed_back_where_it_leads_as_judged_and_refused_where_not() {
        let read = String::from("https://api.example:443/b");
        assert_eq!(as_judged("https://api.example/a", read.clone()), Ok(read));
        assert_eq!(
            as_judged("https://api.example/", "https://evil.example/"),
            Err(MISREAD.unwrap_or_default())
        );
        assert_eq!(
            as_judged("https://api.example/", "not a url"),
            Err(MISREAD.unwrap_or_default())
        );
    }

    #[test]
    fn a_url_either_reader_cannot_read_is_misread() {
        assert_eq!(misread("not a url", "https://api.example/"), MISREAD);
        assert_eq!(misread("https://api.example/", "not a url"), MISREAD);
        assert_eq!(misread("", ""), MISREAD);
    }
}
