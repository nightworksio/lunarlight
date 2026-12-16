//! A request in the parts `wasi:http` takes one in.

use std::time::Duration;

use lunarlight_egress::{counted, held_to_addresses};
use lunarlight_http::{HttpError, Method, Request, UnansweredKind};
use lunarlight_url::{Position, Url};

/// A request in the parts `wasi:http` takes one in. It holds them with their
/// secrets in them, so it has no `Debug`.
pub(crate) struct Asked {
    /// Whether it is sent over TLS.
    pub(crate) secure: bool,
    /// The host and the port.
    pub(crate) authority: String,
    /// The path and the query.
    pub(crate) path: String,
    /// The headers.
    pub(crate) headers: Vec<(String, Vec<u8>)>,
}

impl Asked {
    /// `request` in its parts, or why it cannot be sent: first what no
    /// client sends, as [`Request::unsendable`] says, such as a header that
    /// cannot be written as one header, which the host would refuse in words
    /// of its own; then what this host cannot keep or read.
    pub(crate) fn of(request: &Request) -> Result<Self, HttpError> {
        if let Some(refused) = request.unsendable() {
            return Err(refused);
        }
        let refused = |why: &str| HttpError::new(UnansweredKind::Refused, &request.url, why);
        if let Some(why) = held_to_addresses(request.addresses.as_deref()) {
            return Err(refused(why));
        }
        let url =
            Url::parse(&request.url.expose()).map_err(|_| refused("its URL cannot be read"))?;
        let mut headers: Vec<(String, Vec<u8>)> = request
            .headers
            .iter()
            .map(|(name, value)| (name.clone(), value.expose().as_bytes().to_vec()))
            .collect();
        // The host sends a body whose length is not said in chunks, which a
        // service may refuse.
        let sized = request.method != Method::Get || !request.body.is_empty();
        if sized && request.headers.get("content-length").is_none() {
            let length = request.body.len().to_string();
            headers.push(("content-length".to_owned(), length.into_bytes()));
        }
        Ok(Self {
            secure: url.scheme() == "https",
            // Neither run holds the login, which the URL alone shows.
            authority: shown(&url, Position::BeforeHost..Position::AfterPort),
            path: shown(&url, Position::BeforePath..Position::AfterQuery),
            headers,
        })
    }
}

/// The run of `url` between two places, which holds no login.
fn shown(url: &Url, run: std::ops::Range<Position>) -> String {
    url.slice(run).unwrap_or_default().to_owned()
}

/// `limit` in the nanoseconds a host counts in.
pub(crate) fn nanoseconds(limit: Duration) -> u64 {
    counted(limit.as_nanos(), u64::MAX)
}

#[cfg(test)]
mod tests {
    use std::net::{IpAddr, Ipv4Addr};

    use lunarlight_secret::SecretText;
    use lunarlight_testkit::exchange::refusal;

    use super::*;

    fn request(method: Method, url: &str) -> Request {
        Request::new(method, SecretText::plain(url))
    }

    /// Why `request` is refused, where it is, as a refusal.
    fn refused(request: &Request) -> Option<String> {
        refusal(Asked::of(request))
    }

    #[test]
    fn a_url_is_taken_apart_as_it_was_read() {
        for (url, secure, authority, path) in [
            ("https://api.example/", true, "api.example", "/"),
            (
                "http://api.example:8080/a b?c=d#e",
                false,
                "api.example:8080",
                "/a%20b?c=d",
            ),
            ("https://[2000::7]:8443/x", true, "[2000::7]:8443", "/x"),
        ] {
            let asked = Asked::of(&request(Method::Get, url)).ok().unwrap();
            assert_eq!(asked.secure, secure, "{url}");
            assert_eq!(asked.authority, authority);
            assert_eq!(asked.path, path);
            assert_eq!(asked.headers, []);
        }
    }

    #[test]
    fn a_body_has_its_length_said_once() {
        let said = |request: Request| Asked::of(&request).ok().unwrap().headers;
        let url = "https://api.example/";
        let length = |name: &str, length: &str| (name.to_owned(), length.as_bytes().to_vec());
        assert_eq!(
            said(request(Method::Post, url).body("{}")),
            [length("content-length", "2")]
        );
        assert_eq!(
            said(request(Method::Get, url).body("{}")),
            [length("content-length", "2")]
        );
        assert_eq!(
            said(request(Method::Delete, url)),
            [length("content-length", "0")]
        );
        let given = request(Method::Post, url).header("Content-Length", SecretText::plain("2"));
        assert_eq!(said(given.body("{}")), [length("Content-Length", "2")]);
    }

    #[test]
    fn what_the_host_cannot_keep_or_cannot_read_is_refused() {
        let held = Request {
            addresses: Some(vec![IpAddr::V4(Ipv4Addr::LOCALHOST)]),
            ..request(Method::Get, "https://api.example/")
        };
        assert_eq!(
            refused(&held).as_deref(),
            Some("it is held to addresses, and this host looks names up itself")
        );
        assert_eq!(
            refused(&request(Method::Get, "/path")).as_deref(),
            Some("its URL cannot be read")
        );
        // What no client sends is refused as every client refuses it, first.
        for unsent in [
            Request {
                addresses: Some(Vec::new()),
                ..request(Method::Get, "/path").header("X-Test", SecretText::plain("a\r\nb"))
            },
            Request {
                addresses: Some(Vec::new()),
                ..request(Method::Get, "/path")
            },
        ] {
            assert_eq!(Asked::of(&unsent).err(), unsent.unsendable(), "{unsent}");
        }
    }

    #[test]
    fn a_limit_past_what_a_host_counts_is_the_longest_it_does() {
        assert_eq!(nanoseconds(Duration::from_secs(1)), 1_000_000_000);
        assert_eq!(nanoseconds(Duration::MAX), u64::MAX);
    }
}
