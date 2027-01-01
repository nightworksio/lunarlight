//! What a client in Rust is written with, whatever its contract: the texts its
//! operations stand among.

/// What `client.rs` holds before its operations: the request, the answer,
/// the transport, the error and the client.
pub(super) const REQUEST: &str = r"/// A request, as a transport sends it. Its `Debug` shows its route in place
/// of its target, and its body by its length: either may hold a credential.
#[derive(Clone, PartialEq, Eq)]
pub struct Request {
    /// Its method, in upper case.
    pub method: &'static str,
    /// The path of its operation as the contract writes it, each parameter
    /// by its name.
    pub route: &'static str,
    /// The media type it accepts in its answer, which the transport sends
    /// as `accept`.
    pub accept: &'static str,
    /// Its path and its query, which the transport joins to the service's
    /// address.
    pub target: String,
    /// Its body, JSON, where it has one.
    pub body: Option<Vec<u8>>,";

/// The field of a request of a guarded contract: its credential.
pub(super) const REQUEST_CREDENTIAL: &str = r"    /// The credential, where the operation is sent with one, which the
    /// transport sends in the header [`Credential::header`] names.
    pub credential: Option<Credential>,";

/// The request's `Debug`, up to the fields a contract may add.
pub(super) const REQUEST_DEBUG: &str = r#"impl ::std::fmt::Debug for Request {
    fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
        f.debug_struct("Request")
            .field("method", &self.method)
            .field("route", &self.route)
            .field("accept", &self.accept)
            .field("body", &self.body.as_ref().map(Vec::len))"#;

/// What `client.rs` holds after the request and before its operations: the
/// answer, the transport and the error.
pub(super) const OPENING: &str = r#"/// An answer, as a transport received it. Its `Debug` shows its headers by
/// name and its body by its length: either may hold a credential.
#[derive(Clone, PartialEq, Eq)]
pub struct Answer {
    /// Its status.
    pub status: u16,
    /// Each of its headers, by its name in lower case.
    pub headers: Vec<(String, String)>,
    /// Its body.
    pub body: Vec<u8>,
}

impl ::std::fmt::Debug for Answer {
    fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
        f.debug_struct("Answer")
            .field("status", &self.status)
            .field("headers", &self.headers.iter().map(|(name, _)| name).collect::<Vec<_>>())
            .field("body", &self.body.len())
            .finish()
    }
}

/// One place of a request's body that is off its type. `Debug` shows it by its
/// lengths, as its texts are the answer's.
#[derive(Clone, PartialEq, Eq)]
pub struct InvalidPlace {
    /// Its JSON Pointer in the body.
    pub pointer: String,
    /// The keyword of the type's schema it does not meet there.
    pub reason: String,
}

/// The places of a request's body that are off its type, as the problem
/// of a `422` names them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Invalid {
    /// Each place the answer names.
    pub errors: Vec<InvalidPlace>,
    /// Whether the body is off at more places than the answer names.
    pub cut: bool,
}

impl Answer {
    /// The places of the request's body that are off its type, where the
    /// answer's body is a problem that names them in `errors` and
    /// `errors_cut`, and none where it is not.
    #[must_use]
    pub fn invalid(&self) -> Option<Invalid> {
        let problem: ::serde_json::Value = ::serde_json::from_slice(&self.body).ok()?;
        let cut = problem.get("errors_cut")?.as_bool()?;
        let errors = problem.get("errors")?.as_array()?.iter().map(|place| {
            Some(InvalidPlace {
                pointer: place.get("pointer")?.as_str()?.to_owned(),
                reason: place.get("reason")?.as_str()?.to_owned(),
            })
        });
        Some(Invalid {
            errors: errors.collect::<Option<Vec<InvalidPlace>>>()?,
            cut,
        })
    }
}

/// What sends a request to the service and receives its answer: the
/// caller's HTTP client.
pub trait Transport {
    /// Why a request was not sent, or its answer not received.
    type Error;

    /// Sends `request`, with `accept` as it says, with
    /// `content-type: application/json` where it has a body, and with the
    /// header of its credential where it holds one, and of each other field
    /// that says one, and answers what the service answered.
    fn send(
        &self,
        request: Request,
    ) -> impl ::std::future::Future<Output = Result<Answer, Self::Error>> + Send;
}

/// Why an operation did not answer as it does.
#[derive(Debug)]
pub enum Error<E> {
    /// The transport did not send the request, or receive its answer.
    Transport(E),
    /// The service answered with a status that is not a success, and a
    /// body, a problem as RFC 9457 writes one.
    Status(Answer),
    /// A body was not written, or an answer not read, as JSON of its type.
    Json(JsonFault),
}

impl<E: ::std::fmt::Display> ::std::fmt::Display for Error<E> {
    fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
        match self {
            Self::Transport(error) => write!(f, "the request was not sent: {error}"),
            Self::Status(answer) => write!(f, "the service answered {}", answer.status),
            Self::Json(fault) => write!(f, "{fault}"),
        }
    }
}

impl<E: ::std::fmt::Debug + ::std::fmt::Display> ::std::error::Error for Error<E> {}"#;

/// The variant of the error that ends its list, after which a refusal's
/// is written.
pub(super) const JSON_VARIANT: &str = "    Json(JsonFault),";

/// The variant of the error of a refusal.
pub(super) const REFUSED_VARIANT: &str = r"    /// The service refused the request with a problem of a code the
    /// operation names, and its answer.
    Refused(Refusal, Answer),";

/// What the error says of a body that is not JSON of its type, after which
/// what it says of a refusal is written.
pub(super) const JSON_SAID: &str = r#"            Self::Json(fault) => write!(f, "{fault}"),"#;

/// What the error says of a refusal.
pub(super) const REFUSED_SAID: &str = r#"            Self::Refused(refusal, _) => write!(f, "the service refused the request: {}", refusal.code()),"#;

/// What a client of an operation that answers with a file in memory
/// writes: the file.
pub(super) const DOWNLOAD: &str = r#"/// A file the service answered with, held in memory. Its `Debug` shows its
/// bytes by their number.
#[derive(Clone, PartialEq, Eq)]
pub struct Download {
    /// Its name, as its `content-disposition` gives it, where it does.
    pub name: Option<String>,
    /// Its content type, where the answer says it.
    pub content_type: Option<String>,
    /// Its bytes.
    pub bytes: Vec<u8>,
}

impl ::std::fmt::Debug for Download {
    fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
        f.debug_struct("Download")
            .field("name", &self.name)
            .field("content_type", &self.content_type)
            .field("bytes", &self.bytes.len())
            .finish()
    }
}"#;

/// What a client of an operation that streams its answer or answers with
/// a file writes: how it reads a header and the name of a file.
pub(super) const HEADERS: &str = r#"/// The value of the header `name` among `headers`, where one is there.
fn header_(headers: &[(String, String)], name: &str) -> Option<String> {
    headers
        .iter()
        .find(|(each, _)| each.eq_ignore_ascii_case(name))
        .map(|(_, value)| value.clone())
}

/// The name of a file, as the header `content-disposition` among `headers`
/// gives it: `filename*`, in UTF-8 and escaped as RFC 8187 writes it,
/// before `filename`.
fn file_name_(headers: &[(String, String)]) -> Option<String> {
    let disposition = header_(headers, "content-disposition")?;
    let parameter = |key: &str| {
        disposition.split(';').find_map(|part| {
            let (name, value) = part.split_once('=')?;
            name.trim().eq_ignore_ascii_case(key).then(|| value.trim().to_owned())
        })
    };
    let escaped = parameter("filename*").and_then(|value| {
        let (charset, escaped) = value.split_once("''")?;
        charset.eq_ignore_ascii_case("utf-8").then(|| unescaped_(escaped))?
    });
    escaped.or_else(|| parameter("filename").map(|value| value.trim_matches('"').to_owned()))
}

/// `escaped`, each `%` and two hex digits in it the byte they write, read
/// as UTF-8, where it is.
fn unescaped_(escaped: &str) -> Option<String> {
    let mut bytes = Vec::new();
    let mut rest = escaped.bytes();
    while let Some(byte) = rest.next() {
        if byte == b'%' {
            let high = char::from(rest.next()?).to_digit(16)?;
            let low = char::from(rest.next()?).to_digit(16)?;
            bytes.push(u8::try_from(high * 16 + low).ok()?);
        } else {
            bytes.push(byte);
        }
    }
    String::from_utf8(bytes).ok()
}"#;

/// What a client of an operation that streams its answer writes: the
/// answer it hands over unread, and the transport that streams one.
pub(super) const STREAMS: &str = r#"/// An answer whose body the transport hands over unread, as it streams it.
/// Its `Debug` shows its headers by name and nothing of its body.
pub struct Opened<S> {
    /// Its status, a success.
    pub status: u16,
    /// Each of its headers, by its name in lower case.
    pub headers: Vec<(String, String)>,
    /// Its body, as the transport streams it.
    pub body: S,
}

impl<S> ::std::fmt::Debug for Opened<S> {
    fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
        f.debug_struct("Opened")
            .field("status", &self.status)
            .field("headers", &self.headers.iter().map(|(name, _)| name).collect::<Vec<_>>())
            .finish_non_exhaustive()
    }
}

impl<S> Opened<S> {
    /// Its content type, where the answer says it.
    pub fn content_type(&self) -> Option<String> {
        header_(&self.headers, "content-type")
    }

    /// The name of the file its body is, as its `content-disposition`
    /// gives it, where it does.
    pub fn file_name(&self) -> Option<String> {
        file_name_(&self.headers)
    }
}

/// What a transport that streams answers with: the answer of a success,
/// its body unread, or any other read whole.
pub type Opening<S> = Result<Opened<S>, Answer>;

/// A transport that also hands over the body of an answer unread, for an
/// operation that streams it.
pub trait Streams: Transport {
    /// The body of an answer, as the transport streams it.
    type Stream;

    /// Sends `request`, and answers a success with its body unread, and
    /// any other answer with its body read whole.
    fn open(
        &self,
        request: Request,
    ) -> impl ::std::future::Future<Output = Result<Opening<Self::Stream>, Self::Error>> + Send;
}"#;

/// What a client of an operation that answers with a stream of events
/// writes: the stream.
pub(super) const EVENTS: &str = r"/// A stream of server-sent events, each one's data JSON of `E`, which
/// `serde_json` reads, handed over unread: how heartbeats and resuming are
/// read is the caller's own.
#[derive(Debug)]
pub struct Events<S, E> {
    /// The answer, whose body is the stream.
    pub opened: Opened<S>,
    event: ::std::marker::PhantomData<fn() -> E>,
}";

/// The function that tells a refusal an operation names from any other
/// error.
pub(super) const REFUSED: &str = r#"/// The error of `answer`, which is not a success the operation names: the
/// refusal among `named` its problem's `code` says, where its status is an
/// error's, and its status otherwise.
fn refused_<E>(answer: Answer, named: &[Refusal]) -> Error<E> {
    let code = ::serde_json::from_slice::<::serde_json::Value>(&answer.body)
        .ok()
        .and_then(|problem| problem.get("code")?.as_str().map(str::to_owned));
    let refusal = named
        .iter()
        .find(|refusal| answer.status >= 400 && code.as_deref() == Some(refusal.code()));
    match refusal {
        Some(refusal) => Error::Refused(*refusal, answer),
        None => Error::Status(answer),
    }
}"#;

/// The function that tells a problem from an answer an operation declines a
/// request with on the same status.
pub(super) const PROBLEM: &str = r#"/// Whether `answer` is a problem, as RFC 9457 writes one, by its content
/// type: an error, though its status is one the operation answers on.
fn problem_(answer: &Answer) -> bool {
    answer.headers.iter().any(|(name, value)| {
        let value = value.trim_start().to_ascii_lowercase();
        name.eq_ignore_ascii_case("content-type") && value.starts_with("application/problem+json")
    })
}"#;

/// The client of a contract of no credential.
pub(super) const CLIENT: &str = r"/// The service's operations, each sent through the transport it holds.
pub struct Client<T>(pub T);";

/// The client of a guarded contract.
pub(super) const GUARDED_CLIENT: &str = r"/// The service's operations, each sent through the transport it holds,
/// and with the credential it holds but a public one.
pub struct Client<T> {
    /// What sends each request.
    pub transport: T,
    /// The credential each operation but a public one is sent with, where
    /// the caller has one.
    pub credential: Option<Credential>,
}";

/// The credential of a guarded contract, before what it is sent as.
pub(super) const CREDENTIAL: &str = r"/// A credential, which nothing prints: each operation but a public one
/// is sent with it, in the header [`header`](Self::header) names.
#[derive(Clone, PartialEq, Eq)]
pub struct Credential(String);

impl Credential {
    /// The credential `text`.
    pub fn new(text: impl Into<String>) -> Self {
        Self(text.into())
    }

    /// The header it is sent in, and its value.";

/// The credential's redacting `Debug`.
pub(super) const CREDENTIAL_DEBUG: &str = r#"impl ::std::fmt::Debug for Credential {
    fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
        f.write_str("Credential([REDACTED])")
    }
}"#;

/// The function that writes a value of a path or a query.
pub(super) const ENCODED: &str = r#"/// `value` as a path's segment or a query's value holds it as itself:
/// every byte of it but a letter, a digit and `-._~` escaped.
fn encoded_(value: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut encoded = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            encoded.push(char::from(byte));
        } else {
            encoded.push('%');
            for digit in [byte >> 4, byte & 15] {
                if let Some(written) = HEX.get(usize::from(digit)) {
                    encoded.push(char::from(*written));
                }
            }
        }
    }
    encoded
}"#;

/// The function that writes a query.
pub(super) const QUERY: &str = r"/// `target` with each value of `pairs` that is given, as a query: each a
/// pair of its own.
fn query_(target: &mut String, pairs: &[(&str, &[&str])]) {
    let mut first = true;
    for (name, values) in pairs {
        for value in *values {
            target.push(if first { '?' } else { '&' });
            target.push_str(&encoded_(name));
            target.push('=');
            target.push_str(&encoded_(value));
            first = false;
        }
    }
}";

/// What each operation's doc says of its errors.
pub(super) const ERRORS: &str = "# Errors\n\n[`Error`] where the request was not sent, the service did not answer with a success, or a body was not JSON of its type.";

/// What the doc of an operation that streams its answer says of its
/// errors.
pub(super) const ERRORS_OF_A_STREAM: &str = "# Errors\n\n[`Error`] where the request was not sent, or the service did not answer with a success.";

/// What the doc of an operation of several successes says of its errors.
pub(super) const ERRORS_OF_SEVERAL: &str = "# Errors\n\n[`Error`] where the request was not sent, the service did not answer as the operation names, or a body was not JSON of its type.";

/// The reason RFC 9110 and the IANA registry give each status of success,
/// and each a request is declined on most, as words a variant is named by.
pub(super) const REASONS: [(u16, &str); 16] = [
    (200, "ok"),
    (201, "created"),
    (202, "accepted"),
    (203, "non authoritative information"),
    (204, "no content"),
    (205, "reset content"),
    (206, "partial content"),
    (207, "multi status"),
    (208, "already reported"),
    (226, "im used"),
    (404, "not found"),
    (409, "conflict"),
    (410, "gone"),
    (412, "precondition failed"),
    (422, "unprocessable content"),
    (423, "locked"),
];
