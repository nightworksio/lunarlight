//! What a cassette holds.

use std::fmt;

use jiff::Timestamp;
use lunarlight_http::base::without_login;
use lunarlight_http::{UnansweredKind, UnconnectedKind};
use lunarlight_withheld::without_credentials;

use crate::body::Body;

/// Recorded HTTP exchanges.
///
/// Its `Debug` shows a URL without its credentials, a header by its name and a
/// body by its length: a cassette is scrubbed when it was recorded here, and
/// one that was written elsewhere may not be.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct Cassette {
    /// When the recording was made, in whole seconds. A replay of what is
    /// valid for minutes sets its clock to it. Nothing where the file was
    /// written by hand.
    pub recorded_at: Option<Timestamp>,
    /// Every exchange, in the order the requests were made.
    pub exchanges: Vec<Exchange>,
}

/// The ways a request goes unanswered that the format names, in the order
/// `http` lists them. A request no client sends is never sent, so it is no
/// exchange, and the format has no name for it.
pub(crate) const FAILURES: [UnansweredKind; 4] = [
    UnansweredKind::Refused,
    UnansweredKind::Unconnected,
    UnansweredKind::Broken,
    UnansweredKind::TimedOut,
];

/// One request, and what came of it.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Exchange {
    /// What was asked.
    pub request: Asked,
    /// The response, or how far the request got that nothing answered:
    /// refused, unconnected, broken or timed out. A request no client sends
    /// is never sent, so it is no exchange, and a cassette that holds one
    /// as unsendable is not written.
    pub answer: Result<Answered, UnansweredKind>,
    /// Why no connection was made, where the request went unanswered as
    /// unconnected and the client that sent it told why. Nothing where it
    /// did not: [`UnconnectedKind::Other`] says no more than that, so it is
    /// not written, and a file that holds it is read as one that holds none.
    pub unconnected: Option<UnconnectedKind>,
    /// How many milliseconds the answer took, where the recorder was told to
    /// keep that.
    pub latency_ms: Option<u32>,
}

/// A request, as the code that called the client sent it.
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Asked {
    /// The method, as HTTP spells it: also one that
    /// [`Method`](lunarlight_http::Method) does not have.
    pub method: String,
    /// The absolute URL as it was sent, without a login or a fragment.
    pub url: String,
    /// Each header that was kept, in order.
    pub headers: Vec<(String, String)>,
    /// The body.
    pub body: Body,
}

/// A response, as the client handed it to the code that called it.
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Answered {
    /// The status code.
    pub status: u16,
    /// Each header that was kept, in order.
    pub headers: Vec<(String, String)>,
    /// The body.
    pub body: Body,
}

impl Cassette {
    /// This recording, or the one that was `written` before where both hold
    /// the same exchanges.
    ///
    /// For the file a recording is written to again: the time it was made and
    /// the time each answer took are no reason for a diff.
    #[must_use]
    pub fn over(self, written: Self) -> Self {
        let untimed = |cassette: &Self| -> Vec<Exchange> {
            let exchanges = cassette.exchanges.iter().cloned();
            exchanges
                .map(|exchange| Exchange {
                    latency_ms: None,
                    ..exchange
                })
                .collect()
        };
        if untimed(&self) == untimed(&written) {
            written
        } else {
            self
        }
    }
}

impl Exchange {
    /// Why no connection was made, as the format says it: where no
    /// connection was the failure, and for a reason that tells something.
    pub(crate) fn why(&self) -> Option<UnconnectedKind> {
        self.unconnected
            .filter(|_| matches!(self.answer, Err(UnansweredKind::Unconnected)))
            .filter(|why| *why != UnconnectedKind::Other)
    }
}

impl Asked {
    /// The request in a line, without the credentials in its URL.
    pub(crate) fn shown(&self) -> String {
        format!("{} {}", self.method, without_credentials(&self.url))
    }
}

fn names(headers: &[(String, String)]) -> Vec<&str> {
    headers.iter().map(|(name, _)| name.as_str()).collect()
}

impl fmt::Debug for Asked {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Asked")
            .field("method", &self.method)
            .field("url", &without_credentials(&self.url))
            .field("headers", &names(&self.headers))
            .field("body", &self.body)
            .finish()
    }
}

impl fmt::Debug for Answered {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Answered")
            .field("status", &self.status)
            .field("headers", &names(&self.headers))
            .field("body", &self.body)
            .finish()
    }
}

/// `url` as a cassette holds it: without a login, which is a credential, and
/// without a fragment, which is not sent.
///
/// The login is the one `lunarlight-http` finds in either reading of a URL,
/// and it is left out as it leaves one out. Where it cannot be, so that
/// every reader finds the one host after it, the URL keeps it: no cassette
/// holds an address with a login, so a recording of it is refused, and a
/// request for it matches nothing recorded.
pub(crate) fn address(url: &str) -> String {
    let url = url.split_once('#').map_or(url, |(url, _)| url);
    without_login(url).unwrap_or_else(|| url.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{answered, asked, cassette};

    #[test]
    fn a_recording_replaces_a_file_only_where_the_exchanges_differ() {
        let exchange = |status, latency_ms| Exchange {
            request: asked("https://api.example/"),
            answer: Ok(answered(status, "")),
            unconnected: None,
            latency_ms,
        };
        let written = Cassette {
            recorded_at: Some(Timestamp::UNIX_EPOCH),
            exchanges: vec![exchange(200, Some(3))],
        };
        let same = cassette(vec![exchange(200, Some(4))]);
        assert_eq!(same.over(written.clone()), written);
        let other = cassette(vec![exchange(404, Some(3))]);
        assert_eq!(other.clone().over(written), other);
    }

    #[test]
    fn an_address_has_no_fragment_and_no_login_that_can_be_left_out() {
        for (url, address_of) in [
            ("https://a.example", "https://a.example"),
            (
                "https://u:p@w@a.example/@me?x=@#top",
                "https://a.example/@me?x=@",
            ),
            ("https://u@a.example?q=/", "https://a.example?q=/"),
            ("https://@a.example/", "https://a.example/"),
            ("/relative", "/relative"),
            ("https:u@a.example/#top", "https:u@a.example/"),
            ("https://u@a.example\\x/", "https://u@a.example\\x/"),
        ] {
            assert_eq!(address(url), address_of);
        }
    }

    #[test]
    fn what_may_hold_a_credential_is_not_shown() {
        let mut request = asked("https://u:hunter2@a.example/");
        request.headers = vec![("Authorization".to_owned(), "hunter2".to_owned())];
        request.body = Body::new("hunter2");
        let mut response = answered(200, "hunter2");
        response.headers = vec![("Set-Cookie".to_owned(), "hunter2".to_owned())];
        let shown = format!("{request:?} {response:?}");
        assert_eq!(
            shown,
            "Asked { method: \"GET\", url: \"https://[REDACTED]@a.example/\", headers: [\"Authorization\"], \
             body: 7 bytes } Answered { status: 200, headers: [\"Set-Cookie\"], body: 7 bytes }"
        );
    }
}
