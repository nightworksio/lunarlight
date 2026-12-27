//! Where spans, metrics and log records are sent, the request that sends
//! them, and what came of it.

use std::fmt;

use lunarlight_http::{HttpError, Method, Request, Response, UnansweredKind};
use lunarlight_secret::{Misdirected, Secret, SecretText};
use serde_json::Value as Json;

use crate::grpc::{self, GRPC, OK, STATUS};
use crate::otlp::proto::{self, PROTOBUF};

/// The most bytes of a collector's answer that are read: its partial
/// success, or the words of its refusal, which are a few hundred.
pub const MOST_ANSWER: usize = 64 << 10;

/// The media type of OTLP over HTTP in JSON.
pub const JSON: &str = "application/json";

/// What a service says of its work, as OTLP sends each apart: to its own
/// address, as a request of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Signal {
    /// Spans.
    Traces,
    /// Metrics and their points.
    Metrics,
    /// Log records.
    Logs,
}

impl Signal {
    /// Every signal, in the order OTLP numbers them.
    pub const ALL: [Self; 3] = [Self::Traces, Self::Metrics, Self::Logs];

    /// Its word, the same in every language: the last part of the path OTLP
    /// over HTTP sends it to, `/v1/<name>`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Traces => "traces",
            Self::Metrics => "metrics",
            Self::Logs => "logs",
        }
    }

    /// What a collector counts of it, as an error names what was lost.
    #[must_use]
    pub const fn records(self) -> &'static str {
        match self {
            Self::Traces => "spans",
            Self::Metrics => "data points",
            Self::Logs => "log records",
        }
    }

    /// The member of a partial success, in OTLP's JSON, that says how many
    /// it did not take.
    pub(crate) const fn rejected(self) -> &'static str {
        match self {
            Self::Traces => "rejectedSpans",
            Self::Metrics => "rejectedDataPoints",
            Self::Logs => "rejectedLogRecords",
        }
    }
}

/// How what is sent is written, and so how a collector's answer is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Encoding {
    /// OTLP over HTTP in JSON.
    Json,
    /// OTLP over HTTP in binary protobuf.
    Protobuf,
    /// OTLP over gRPC: binary protobuf in a gRPC frame, over HTTP/2.
    Grpc,
}

impl Encoding {
    /// Every encoding.
    pub const ALL: [Self; 3] = [Self::Json, Self::Protobuf, Self::Grpc];

    /// Its word, the same in every language.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Json => "json",
            Self::Protobuf => "protobuf",
            Self::Grpc => "grpc",
        }
    }

    /// The media type a request of it says its body is.
    #[must_use]
    pub const fn media_type(self) -> &'static str {
        match self {
            Self::Json => JSON,
            Self::Protobuf => PROTOBUF,
            Self::Grpc => GRPC,
        }
    }
}

/// A collector's address for one signal, how what is sent to it is
/// written, and the headers each request to it carries, such as the key it
/// is let in by.
///
/// A collector's address often carries a token, in its query or before
/// its host, and its headers the key it lets a service in by, so the whole
/// address is held as a secret, however it was handed over, and so is
/// each header's value. It shows its encoding and its host alone.
///
/// A secret of its address or of a header that is bound to hosts stays bound
/// to them, so a client sends no export elsewhere, and
/// [`misdirected`](Self::misdirected) says so before there is one.
#[derive(Clone)]
pub struct Endpoint {
    url: SecretText,
    encoding: Encoding,
    host: String,
    headers: Vec<(String, SecretText)>,
}

impl Endpoint {
    /// The collector at `url`, the whole address what is held is posted to
    /// as OTLP in JSON, as `https://collector.example/v1/traces`. The whole
    /// of it is held as a secret, which a request shows redacted.
    #[must_use]
    pub fn json(url: impl Into<SecretText>) -> Self {
        Self::of(&url.into(), "", Encoding::Json)
    }

    /// The collector at `url`, the whole address what is held is posted to
    /// as OTLP in binary protobuf, as `https://collector.example/v1/traces`:
    /// the encoding every collector takes, and the smaller. The whole of it
    /// is held as a secret.
    #[must_use]
    pub fn protobuf(url: impl Into<SecretText>) -> Self {
        Self::of(&url.into(), "", Encoding::Protobuf)
    }

    /// The collector at `origin`, as `https://collector.example:4317`,
    /// called over gRPC at the path of the service that takes `signal`: a
    /// request that only a client of HTTP/2 that hands back an answer's
    /// trailers sends, as `lunarlight-trace-grpc`'s does. The whole address
    /// is held as a secret.
    #[must_use]
    pub fn grpc(origin: impl Into<SecretText>, signal: Signal) -> Self {
        Self::of(&origin.into(), grpc::path(signal), Encoding::Grpc)
    }

    /// The collector at `url` with `path` after it, written in `encoding`.
    fn of(url: &SecretText, path: &str, encoding: Encoding) -> Self {
        let mut whole = url.expose().to_string();
        whole.push_str(path);
        let host = host_of(&whole).to_owned();
        // Under the name of the one bound secret the address held, so that a
        // refusal says which it is; of several, no one name is the right one.
        let mut bound = url.carried();
        let name = match (bound.next(), bound.next()) {
            (Some(only), None) => only.name().map(str::to_owned),
            _ => None,
        };
        let whole: Secret<String> = Secret::named_if(name.as_deref(), whole);
        Self {
            host,
            url: SecretText::secret(match url.bound() {
                Some(bound) => whole.bound_to(bound),
                None => whole,
            }),
            encoding,
            headers: Vec::new(),
        }
    }

    /// How what is sent to it is written.
    #[must_use]
    pub const fn encoding(&self) -> Encoding {
        self.encoding
    }

    /// The host its address names, without its port, the one part of it
    /// that is shown.
    #[must_use]
    pub fn host(&self) -> &str {
        &self.host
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

    /// The bound secret an export would take where it may not go, of the
    /// address or of a header, and the host, or nothing where each may go to
    /// the collector.
    ///
    /// A client asks it of every request it sends. This asks it of the
    /// endpoint, for whoever hands an export to a client that does not. The
    /// address, held whole as a secret, has the name of the one bound secret in
    /// it, and none where it holds several.
    #[must_use]
    pub fn misdirected(&self) -> Option<Misdirected> {
        self.request(Vec::new()).misdirected()
    }

    /// The export of `records` records of `signal`, `body` the request
    /// that sends them.
    pub(crate) fn export(&self, signal: Signal, records: usize, body: Vec<u8>) -> Export {
        Export {
            signal,
            records,
            host: self.host.clone(),
            request: self.request(body),
        }
    }

    /// The request that posts `body`, written in its encoding: framed, and
    /// saying that it reads the answer's trailers, over gRPC.
    fn request(&self, body: Vec<u8>) -> Request {
        let grpc = self.encoding == Encoding::Grpc;
        let body = if grpc { grpc::framed(&body) } else { body };
        let mut request = Request::new(Method::Post, self.url.clone()).header(
            "content-type",
            SecretText::plain(self.encoding.media_type()),
        );
        if grpc {
            request = request.header("te", SecretText::plain("trailers"));
        }
        let request = request.body(body).at_most(MOST_ANSWER);
        self.headers.iter().fold(request, |request, (name, value)| {
            request.header(name.clone(), value.clone())
        })
    }
}

/// Its encoding and its host alone: the rest of its address and its
/// headers may each carry a credential.
impl fmt::Debug for Endpoint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Endpoint")
            .field("encoding", &self.encoding)
            .field("host", &self.host)
            .finish_non_exhaustive()
    }
}

/// The host `url` names: what stands after its scheme and before its path,
/// its query or its fragment, without what comes before an `@`, which is a
/// user and may be a password, or its port. Empty where it names none.
fn host_of(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host = authority
        .rsplit_once('@')
        .map_or(authority, |(_, host)| host);
    if host.starts_with('[') {
        return host.split_inclusive(']').next().unwrap_or_default();
    }
    host.split(':').next().unwrap_or_default()
}

/// What came of a tracer's spans, a logger's records or a meter's points
/// so far.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Counts {
    /// Records that ended and were kept to be sent.
    pub ended: u64,
    /// Records that ended while as many were held as the limits allow, and
    /// were not kept.
    pub dropped: u64,
    /// Spans that were not begun, as the host gave no random bytes to draw
    /// their ids from.
    pub undrawn: u64,
    /// Records the collector took.
    pub sent: u64,
    /// Records the collector answered that it did not take, of a request
    /// it took in part.
    pub rejected: u64,
    /// Records of a request the collector did not answer, or refused
    /// whole, or whose send was cut before it answered.
    pub failed: u64,
}

impl Counts {
    /// Counts what `settled` says came of `records` records sent.
    pub(crate) fn settle(&mut self, records: usize, settled: &Result<usize, ExportError>) {
        let records = count(records);
        match settled {
            Ok(taken) => {
                let taken = count(*taken);
                self.sent = self.sent.saturating_add(taken);
                self.rejected = self.rejected.saturating_add(records.saturating_sub(taken));
            }
            Err(_) => self.failed = self.failed.saturating_add(records),
        }
    }

    /// Counts `records` as failed: taken to be sent, and cut before the
    /// collector answered.
    pub(crate) fn cut(&mut self, records: usize) {
        self.failed = self.failed.saturating_add(count(records));
    }
}

/// `records` as a count, which no number of records held in memory passes.
pub(crate) fn count(records: usize) -> u64 {
    u64::try_from(records).unwrap_or(u64::MAX)
}

/// Records taken from a tracer, a logger or a meter and written as the
/// request that sends them.
pub struct Export {
    signal: Signal,
    records: usize,
    host: String,
    request: Request,
}

impl Export {
    /// What it sends.
    #[must_use]
    pub const fn signal(&self) -> Signal {
        self.signal
    }

    /// How many records it sends: spans, data points or log records.
    #[must_use]
    pub const fn records(&self) -> usize {
        self.records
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

/// What and how many it sends, and the host it sends them to: its
/// request's address and headers may each carry a credential.
impl fmt::Debug for Export {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Export")
            .field("signal", &self.signal)
            .field("records", &self.records)
            .field("host", &self.host)
            .finish_non_exhaustive()
    }
}

/// Why records sent to a collector were not taken. They are counted as
/// failed, and not sent again: a trace is worth less than the memory that
/// would hold it until the collector is back.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ExportError {
    /// The collector did not answer.
    Unanswered {
        /// What was sent.
        signal: Signal,
        /// Why, as the client says.
        unanswered: UnansweredKind,
        /// How many records the request sent.
        records: usize,
    },
    /// The collector answered with a status other than a success.
    Refused {
        /// What was sent.
        signal: Signal,
        /// The status it answered with.
        status: u16,
        /// How many records the request sent.
        records: usize,
    },
    /// The collector answered over gRPC with a status other than `OK`.
    Failed {
        /// What was sent.
        signal: Signal,
        /// The gRPC status it answered with.
        status: u32,
        /// How many records the request sent.
        records: usize,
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
            Self::Failed { .. } => "failed",
        }
    }

    /// What was sent.
    #[must_use]
    pub const fn signal(&self) -> Signal {
        match self {
            Self::Unanswered { signal, .. }
            | Self::Refused { signal, .. }
            | Self::Failed { signal, .. } => *signal,
        }
    }

    /// How many records were lost.
    #[must_use]
    pub const fn records(&self) -> usize {
        match self {
            Self::Unanswered { records, .. }
            | Self::Refused { records, .. }
            | Self::Failed { records, .. } => *records,
        }
    }

    /// Whether the next request may fare better, as OTLP says of a
    /// collector that is busy or unreached: one that was never made, timed
    /// out or broke off, was refused with `429`, `502`, `503` or `504`, or
    /// failed with a gRPC status OTLP says may be retried.
    /// A caller waits before it flushes again where it may.
    #[must_use]
    pub const fn may_pass(&self) -> bool {
        match self {
            Self::Unanswered { unanswered, .. } => matches!(
                unanswered,
                UnansweredKind::Unconnected | UnansweredKind::Broken | UnansweredKind::TimedOut
            ),
            Self::Refused { status, .. } => matches!(status, 429 | 502 | 503 | 504),
            // Those `grpc::RETRYABLE` lists.
            Self::Failed { status, .. } => matches!(status, 1 | 4 | 8 | 10 | 11 | 14 | 15),
        }
    }
}

/// What happened, and how many records were lost; never the collector's
/// address, which may carry a credential.
impl fmt::Display for ExportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let lost = self.signal().records();
        match self {
            Self::Unanswered {
                unanswered,
                records,
                ..
            } => write!(
                f,
                "the collector did not answer ({}), and {records} {lost} were lost",
                unanswered.name()
            ),
            Self::Refused {
                status, records, ..
            } => write!(
                f,
                "the collector answered {status}, and {records} {lost} were lost"
            ),
            Self::Failed {
                status, records, ..
            } => write!(
                f,
                "the collector answered with gRPC status {status}, and {records} {lost} were lost"
            ),
        }
    }
}

impl std::error::Error for ExportError {}

/// What `answer` says came of `records` records of `signal` sent: how
/// many the collector took, which is all of them but those its partial
/// success says it did not.
///
/// An answer is read as it says it is written: a gRPC answer, which says
/// its status in `grpc-status`, by that status and the message it frames;
/// one in protobuf as protobuf; any other as JSON. A collector answers in
/// the encoding it was sent, so the endpoint need not be asked.
pub(crate) fn settled(
    signal: Signal,
    records: usize,
    answer: &Result<Response, HttpError>,
) -> Result<usize, ExportError> {
    let response = match answer {
        Err(error) => {
            return Err(ExportError::Unanswered {
                signal,
                unanswered: error.unanswered(),
                records,
            });
        }
        Ok(response) if !response.succeeded() => {
            return Err(ExportError::Refused {
                signal,
                status: response.status,
                records,
            });
        }
        Ok(response) => response,
    };
    let body = response.body.as_deref().unwrap_or_default();
    let said = |name: &str| response.headers.get(name).map(SecretText::expose);
    let media = said("content-type").map(|media| media.to_ascii_lowercase());
    let media = media.as_deref().unwrap_or_default();
    let grpc_status = said(STATUS);
    let rejected = if grpc_status.is_some() || media.starts_with(GRPC) {
        let status = grpc::status(grpc_status.as_deref().map(String::as_str));
        if status != OK {
            // Its `grpc-message` is the collector's words, which are not
            // kept: they may say back what was sent.
            return Err(ExportError::Failed {
                signal,
                status,
                records,
            });
        }
        grpc::unframed(body).map_or(0, proto::rejected)
    } else if media.starts_with(PROTOBUF) {
        proto::rejected(body)
    } else {
        json_rejected(signal, body)
    };
    let rejected = usize::try_from(rejected).unwrap_or(usize::MAX);
    Ok(records.saturating_sub(rejected))
}

/// How many records a collector's answer in JSON says it did not take: its
/// `partialSuccess`'s count of those rejected, a number or a number in a
/// string as proto3's JSON writes one; none where it says nothing that can
/// be read.
fn json_rejected(signal: Signal, body: &[u8]) -> u64 {
    let read: Option<Json> = serde_json::from_slice(body).ok();
    let rejected = read.as_ref().and_then(|read| {
        read.get("partialSuccess")
            .and_then(|partial| partial.get(signal.rejected()))
    });
    rejected
        .and_then(|rejected| {
            rejected
                .as_u64()
                .or_else(|| rejected.as_str().and_then(|text| text.parse().ok()))
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests;
