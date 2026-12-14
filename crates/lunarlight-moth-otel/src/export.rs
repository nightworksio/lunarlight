//! Where spans are sent, the request that sends them, and what came of it.

use std::fmt;

use lunarlight_http::{HttpError, Method, Request, Response, UnansweredKind};
use lunarlight_secret::{Secret, SecretText};
use serde_json::Value as Json;

/// The most bytes of a collector's answer that are read: its partial
/// success, or the words of its refusal, which are a few hundred.
const MOST_ANSWER: usize = 64 << 10;

/// The media type of OTLP over HTTP in JSON.
const JSON: &str = "application/json";

/// A collector's address for traces, OTLP over HTTP, and the headers each
/// request to it carries, such as the key it is let in by.
///
/// Its address and its headers may each carry a credential, so each is a
/// `SecretText`, and it shows the names of its headers alone.
#[derive(Clone)]
pub struct Endpoint {
    url: SecretText,
    headers: Vec<(String, SecretText)>,
}

impl Endpoint {
    /// The collector at `url`, the whole address spans are posted to, as
    /// `https://collector.example/v1/traces`; a key it carries is a secret
    /// of the `SecretText`, which a request shows redacted.
    #[must_use]
    pub fn new(url: impl Into<SecretText>) -> Self {
        Self {
            url: url.into(),
            headers: Vec::new(),
        }
    }

    /// The same, each request carrying the header `name` of `value` beside
    /// the others, which a request shows redacted wherever it is shown, as
    /// a collector's header is the key it lets a service in by.
    #[must_use]
    pub fn header(mut self, name: &str, value: Secret<String>) -> Self {
        self.headers
            .push((name.to_owned(), SecretText::secret(value)));
        self
    }

    /// The request that posts `body`, spans written as OTLP in JSON.
    pub(crate) fn request(&self, body: String) -> Request {
        let request = Request::new(Method::Post, self.url.clone())
            .header("content-type", SecretText::plain(JSON))
            .body(body)
            .at_most(MOST_ANSWER);
        self.headers.iter().fold(request, |request, (name, value)| {
            request.header(name.clone(), value.clone())
        })
    }
}

/// The names of its headers: its address and their values may each carry a
/// credential.
impl fmt::Debug for Endpoint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names: Vec<&str> = self.headers.iter().map(|(name, _)| name.as_str()).collect();
        f.debug_struct("Endpoint")
            .field("headers", &names)
            .finish_non_exhaustive()
    }
}

/// What came of a tracer's spans so far.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Counts {
    /// Spans that ended and were kept to be sent.
    pub ended: u64,
    /// Spans that ended while as many were held as the limits allow, and
    /// were not kept.
    pub dropped: u64,
    /// Spans that were not begun, as the host gave no random bytes to draw
    /// their ids from.
    pub undrawn: u64,
    /// Spans the collector took.
    pub sent: u64,
    /// Spans the collector answered that it did not take, of a request it
    /// took in part.
    pub rejected: u64,
    /// Spans of a request the collector did not answer, or refused whole,
    /// or whose send was cut before it answered.
    pub failed: u64,
}

impl Counts {
    /// Counts what `settled` says came of `spans` spans sent.
    pub(crate) fn settle(&mut self, spans: usize, settled: &Result<usize, ExportError>) {
        let spans = count(spans);
        match settled {
            Ok(taken) => {
                let taken = count(*taken);
                self.sent = self.sent.saturating_add(taken);
                self.rejected = self.rejected.saturating_add(spans.saturating_sub(taken));
            }
            Err(_) => self.failed = self.failed.saturating_add(spans),
        }
    }

    /// Counts `spans` as failed: taken to be sent, and cut before the
    /// collector answered.
    pub(crate) fn cut(&mut self, spans: usize) {
        self.failed = self.failed.saturating_add(count(spans));
    }
}

/// `spans` as a count, which no number of spans held in memory passes.
fn count(spans: usize) -> u64 {
    u64::try_from(spans).unwrap_or(u64::MAX)
}

/// Spans taken from a tracer and written as the request that sends them.
pub struct Export {
    spans: usize,
    request: Request,
}

impl Export {
    /// The export of `spans` spans by `request`.
    pub(crate) const fn new(spans: usize, request: Request) -> Self {
        Self { spans, request }
    }

    /// How many spans it sends.
    #[must_use]
    pub const fn spans(&self) -> usize {
        self.spans
    }

    /// The request that sends them.
    #[must_use]
    pub const fn request(&self) -> &Request {
        &self.request
    }

    /// The request that sends them, to send.
    #[must_use]
    pub fn into_request(self) -> Request {
        self.request
    }
}

/// How many spans it sends, and its request as a request shows itself,
/// without a credential.
impl fmt::Debug for Export {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Export")
            .field("spans", &self.spans)
            .field("request", &self.request)
            .finish()
    }
}

/// Why spans sent to a collector were not taken. They are counted as
/// failed, and not sent again: a trace is worth less than the memory that
/// would hold it until the collector is back.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ExportError {
    /// The collector did not answer.
    Unanswered {
        /// Why, as the client says.
        unanswered: UnansweredKind,
        /// How many spans the request sent.
        spans: usize,
    },
    /// The collector answered with a status other than a success.
    Refused {
        /// The status it answered with.
        status: u16,
        /// How many spans the request sent.
        spans: usize,
    },
}

impl ExportError {
    /// Its kind, in `snake_case`: what a caller matches on, whatever the
    /// message is worded as.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Unanswered { .. } => "unanswered",
            Self::Refused { .. } => "refused",
        }
    }

    /// How many spans were lost.
    #[must_use]
    pub const fn spans(&self) -> usize {
        match self {
            Self::Unanswered { spans, .. } | Self::Refused { spans, .. } => *spans,
        }
    }

    /// Whether the next request may fare better, as OTLP says of a
    /// collector that is busy or unreached: one that was never made, timed
    /// out or broke off, or was refused with `429`, `502`, `503` or `504`.
    /// A caller waits before it flushes again where it may.
    #[must_use]
    pub const fn may_pass(&self) -> bool {
        match self {
            Self::Unanswered { unanswered, .. } => matches!(
                unanswered,
                UnansweredKind::Unconnected | UnansweredKind::Broken | UnansweredKind::TimedOut
            ),
            Self::Refused { status, .. } => matches!(status, 429 | 502 | 503 | 504),
        }
    }
}

/// What happened, and how many spans were lost; never the collector's
/// address, which may carry a credential.
impl fmt::Display for ExportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unanswered { unanswered, spans } => write!(
                f,
                "the collector did not answer ({}), and {spans} spans were lost",
                unanswered.name()
            ),
            Self::Refused { status, spans } => write!(
                f,
                "the collector answered {status}, and {spans} spans were lost"
            ),
        }
    }
}

impl std::error::Error for ExportError {}

/// What `answer` says came of `spans` spans sent: how many the collector
/// took, which is all of them but those its partial success says it did
/// not.
pub(crate) fn settled(
    spans: usize,
    answer: &Result<Response, HttpError>,
) -> Result<usize, ExportError> {
    match answer {
        Err(error) => Err(ExportError::Unanswered {
            unanswered: error.unanswered(),
            spans,
        }),
        Ok(response) if !response.succeeded() => Err(ExportError::Refused {
            status: response.status,
            spans,
        }),
        Ok(response) => Ok(spans.saturating_sub(rejected(response))),
    }
}

/// How many spans a collector's answer says it did not take: its
/// `partialSuccess`'s `rejectedSpans`, a number or a number in a string as
/// proto3's JSON writes one; none where it says nothing that can be read.
fn rejected(response: &Response) -> usize {
    let read: Option<Json> = response
        .body
        .as_deref()
        .and_then(|body| serde_json::from_slice(body).ok());
    let rejected = read
        .as_ref()
        .and_then(|read| read.pointer("/partialSuccess/rejectedSpans"));
    rejected
        .and_then(|rejected| {
            rejected
                .as_u64()
                .or_else(|| rejected.as_str().and_then(|text| text.parse().ok()))
        })
        .and_then(|rejected| usize::try_from(rejected).ok())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests;
