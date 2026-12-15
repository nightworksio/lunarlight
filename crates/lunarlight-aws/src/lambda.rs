//! AWS Lambda's HTTP payload, version 2.0: the request a function URL or an
//! API Gateway HTTP API hands a function as its event, and the response
//! the function answers with.
//!
//! Lambda hands a function no HTTP request, but a JSON event that describes
//! one, and takes back a JSON object that describes the response. Both are
//! read and written here as values, so a function answers through whatever
//! serves its other requests and reads no event of its own.
//!
//! The format moves two things out of the headers, and a reader that does
//! not put them back loses them:
//!
//! - **Cookies.** Lambda takes the request's `Cookie` headers apart into a
//!   `cookies` array, one `name=value` each. [`RequestPayload`] joins them
//!   into one `cookie` header again, as a server reads them, and writes
//!   them back as the array.
//! - **`Set-Cookie`.** A response's headers are an object of one value for
//!   each name, where two `Set-Cookie` lines cannot be joined into one, so
//!   each goes into the response's `cookies` array, which Lambda writes as
//!   a `Set-Cookie` of its own.
//!
//! A body that is not text travels in base64, and `isBase64Encoded` says so.
//! What is read is bounded by [`Limits`]; what is written holds every
//! header's value, every cookie and the body as a secret of a
//! [`SecretText`], so the event is shown without them.

use std::borrow::Cow;
use std::fmt;
use std::net::IpAddr;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use lunarlight_http::{Headers, Method, Response, Target, TargetError};
use lunarlight_json::{Kind, Node, Options, Value, parse_unique, quote_into, quoted};
use lunarlight_secret::{Secret, SecretText};
use zeroize::Zeroizing;

use crate::json::member;

/// The most of an event that is read: how many bytes, and how deep.
///
/// By default 6 MiB, the most Lambda hands a function it invokes and waits
/// for, nested 128 deep, which is as deep as most JSON readers read: an
/// authorizer's claims nest a few levels, and nothing else does. A host
/// that takes smaller requests lowers it.
pub type Limits = lunarlight_lines::Limits<{ 6 * 1024 * 1024 }, 128>;

/// The version of the payload read and written.
pub const VERSION: &str = "2.0";

/// What a function URL names its one route and its one stage.
const DEFAULT: &str = "$default";

/// A request, as a function URL or an HTTP API hands it to a function in
/// payload 2.0.
///
/// Its headers hold every value as a secret, as a request from elsewhere
/// holds them, but those known to carry none. Its `Debug` shows the path
/// with what reads as a credential withheld, as a URL's is shown, the query
/// withheld whole, and the body by its length.
#[derive(Clone, PartialEq, Eq)]
pub struct RequestPayload {
    method: String,
    path: String,
    query: String,
    headers: Headers,
    body: Vec<u8>,
    source_ip: Option<IpAddr>,
    request_id: Option<String>,
}

impl RequestPayload {
    /// The request `event` describes, within the default [`Limits`].
    ///
    /// # Errors
    ///
    /// As [`read_within`](Self::read_within).
    pub fn read(event: &[u8]) -> Result<Self, PayloadError> {
        Self::read_within(event, Limits::new())
    }

    /// The request `event` describes, read within `limits`.
    ///
    /// The method is `requestContext.http.method`; the path and the query
    /// are `rawPath` and `rawQueryString`, as the client sent them; the
    /// headers are `headers`, with the `cookies` joined by `; ` into one
    /// `cookie` header after them, after any `cookie` the headers hold, as
    /// HTTP/2 joins its cookie fields into one (RFC 9113, section 8.2.3);
    /// and the body is `body`, read from base64
    /// where `isBase64Encoded` is `true`. A member that is missing or `null`
    /// is read as Lambda leaves it out: the path as `/`, and the rest as
    /// empty. The source address and the request's id are read from
    /// `requestContext` where they are there; nothing else of it is read.
    ///
    /// # Errors
    ///
    /// [`PayloadError::TooLarge`] where `event` is longer than the limits'
    /// bytes, which is checked before anything is read;
    /// [`PayloadError::Unreadable`] where it is not UTF-8 or not JSON;
    /// [`PayloadError::TooDeep`] where it nests deeper than the limits;
    /// [`PayloadError::Repeated`] where it names a member twice;
    /// [`PayloadError::NotHttp`] where it is no object of `version` `2.0`
    /// with a method, as a scheduled event or another service's is not; and
    /// [`PayloadError::Malformed`] where a member it reads is of another
    /// type than Lambda writes, the method is not written in capital
    /// letters, the source address is no IP address, or a body said to be
    /// base64 is not.
    pub fn read_within(event: &[u8], limits: Limits) -> Result<Self, PayloadError> {
        if event.len() > limits.most_bytes() {
            return Err(PayloadError::TooLarge);
        }
        let source = std::str::from_utf8(event).map_err(|_| PayloadError::Unreadable)?;
        let bounds = lunarlight_json::Limits::default()
            .bytes(limits.most_bytes())
            .depth(limits.most_depth());
        // The text is no longer than the bytes JSON is given, as was checked
        // above, so JSON refuses it for its depth, for a key written twice,
        // or for what it says alone.
        let document = parse_unique(source, &Options::new().limits(bounds)).map_err(|error| {
            match error.reason() {
                Kind::TooDeep { .. } => PayloadError::TooDeep,
                Kind::Repeated => PayloadError::Repeated,
                _ => PayloadError::Unreadable,
            }
        })?;
        let root = document.root();
        let version = member(&root, "version").and_then(|node| node.as_str());
        let context = member(&root, "requestContext");
        let http = context.as_ref().and_then(|context| member(context, "http"));
        let method = http
            .as_ref()
            .and_then(|http| member(http, "method"))
            .and_then(|node| node.as_str());
        let (Some(VERSION), Some(method)) = (version, method) else {
            return Err(PayloadError::NotHttp);
        };
        if method.is_empty() || !method.bytes().all(|byte| byte.is_ascii_uppercase()) {
            return Err(PayloadError::Malformed);
        }
        let (cookie, others): (Vec<_>, Vec<_>) = pairs(&root, "headers")?
            .into_iter()
            .partition(|(name, _)| name.eq_ignore_ascii_case("cookie"));
        let mut cookies: Vec<&str> = cookie.into_iter().map(|(_, value)| value).collect();
        cookies.extend(texts(&root, "cookies")?);
        // The cookies are received as the rest are, as they arrived, and held
        // as a secret: they are read, not sent, and a cookie no header could
        // carry is the sender's to answer for, not one to drop unsaid.
        let joined = (!cookies.is_empty()).then(|| ("cookie", Cow::Owned(cookies.join("; "))));
        let others = others
            .into_iter()
            .map(|(name, value)| (name, Cow::Borrowed(value)));
        let headers = Headers::received(others.chain(joined));
        let body = text(&root, "body")?.unwrap_or_default();
        let body = match member(&root, "isBase64Encoded").map(|node| node.value()) {
            None | Some(Value::Bool(false)) => body.as_bytes().to_vec(),
            Some(Value::Bool(true)) => {
                STANDARD.decode(body).map_err(|_| PayloadError::Malformed)?
            }
            Some(_) => return Err(PayloadError::Malformed),
        };
        let source_ip = match http
            .as_ref()
            .map(|http| text(http, "sourceIp"))
            .transpose()?
        {
            Some(Some(address)) => Some(address.parse().map_err(|_| PayloadError::Malformed)?),
            _ => None,
        };
        let request_id = context
            .as_ref()
            .map(|context| text(context, "requestId"))
            .transpose()?
            .flatten()
            .map(str::to_owned);
        Ok(Self {
            method: method.to_owned(),
            path: text(&root, "rawPath")?.unwrap_or("/").to_owned(),
            query: text(&root, "rawQueryString")?
                .unwrap_or_default()
                .to_owned(),
            headers,
            body,
            source_ip,
            request_id,
        })
    }

    /// The method, as the client sent it, in capitals.
    #[must_use]
    pub fn method(&self) -> &str {
        &self.method
    }

    /// The method, where it is one [`Method`] names: `OPTIONS`, which a
    /// function URL hands on where it answers no CORS itself, is not.
    #[must_use]
    pub fn http_method(&self) -> Option<Method> {
        [
            Method::Get,
            Method::Head,
            Method::Post,
            Method::Put,
            Method::Patch,
            Method::Delete,
        ]
        .into_iter()
        .find(|method| method.as_str() == self.method)
    }

    /// The path, as the client sent it.
    #[must_use]
    pub fn path(&self) -> &str {
        &self.path
    }

    /// The query, as the client sent it, without its `?`; nothing where it
    /// is empty.
    #[must_use]
    pub fn query(&self) -> Option<&str> {
        Some(self.query.as_str()).filter(|query| !query.is_empty())
    }

    /// The path and the query read as one request target, held to the
    /// normal form [`Target`] holds every target to, so a gate that checks
    /// the path reads it as the code that serves it does.
    ///
    /// # Errors
    ///
    /// [`TargetError`], as [`Target::read`] says.
    pub fn target(&self) -> Result<Target, TargetError> {
        match self.query() {
            Some(query) => Target::read(&format!("{}?{query}", self.path)),
            None => Target::read(&self.path),
        }
    }

    /// The headers, the `cookie` header among them.
    #[must_use]
    pub const fn headers(&self) -> &Headers {
        &self.headers
    }

    /// The body, read from base64 where it came in it.
    #[must_use]
    pub fn body(&self) -> &[u8] {
        &self.body
    }

    /// The address of the connection the request came over, as Lambda saw
    /// it: the client's, or the last proxy's in front of it.
    #[must_use]
    pub const fn source_ip(&self) -> Option<IpAddr> {
        self.source_ip
    }

    /// The id Lambda gave the request, which its logs name it by.
    #[must_use]
    pub fn request_id(&self) -> Option<&str> {
        self.request_id.as_deref()
    }

    /// The request written again as the event Lambda would hand over: for
    /// a function that hands a request on to itself, or to another
    /// function, as an event of its own.
    ///
    /// Every header is written once under its name in lower case, its
    /// values joined by `,` as Lambda joins them, but `cookie`, whose pairs
    /// go into `cookies`, one for each `;`. The body is written as text
    /// where it is UTF-8, and in base64 where it is not. The path, the
    /// query, every header's value that holds a secret, every cookie and
    /// the body are secrets of the text.
    #[must_use]
    pub fn written(&self) -> SecretText {
        let mut cookies = Vec::new();
        for value in self.headers.all("cookie") {
            let value = value.expose();
            let pairs = value.split(';').map(|pair| pair.trim_matches([' ', '\t']));
            cookies.extend(pairs.filter(|pair| !pair.is_empty()).map(Secret::new));
        }
        let mut out = SecretText::plain(format!(
            "{{\"version\":\"{VERSION}\",\"routeKey\":\"{DEFAULT}\",\"rawPath\":"
        ))
        .and_secret(quoted_secret(&self.path))
        .and(",\"rawQueryString\":")
        .and_secret(quoted_secret(&self.query));
        out = written_cookies(out, &cookies);
        out = written_headers(out.and(",\"headers\":"), &self.headers, "cookie");
        out = out.and(format!(
            ",\"requestContext\":{{\"http\":{{\"method\":{},\"path\":",
            quoted(&self.method)
        ));
        out = out.and_secret(quoted_secret(&self.path));
        if let Some(address) = self.source_ip {
            out = out.and(format!(",\"sourceIp\":\"{address}\""));
        }
        out = out.and("}");
        if let Some(id) = &self.request_id {
            out = out.and(format!(",\"requestId\":{}", quoted(id)));
        }
        out = out.and(format!(
            ",\"routeKey\":\"{DEFAULT}\",\"stage\":\"{DEFAULT}\"}}"
        ));
        written_body(out, &self.body).and("}")
    }
}

impl fmt::Debug for RequestPayload {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RequestPayload")
            .field("method", &self.method)
            .field("path", &shown_path(&self.path))
            .field("query", &self.query().map(|_| lunarlight_secret::REDACTED))
            .field("headers", &self.headers)
            .field(
                "body",
                &format_args!(
                    "{} {}",
                    self.body.len(),
                    if self.body.len() == 1 {
                        "byte"
                    } else {
                        "bytes"
                    }
                ),
            )
            .field("source_ip", &self.source_ip)
            .field("request_id", &self.request_id)
            .finish()
    }
}

/// `path`, with a segment that names a credential, or reads as one, withheld
/// as it is in a URL that is shown: the path is read as one of a URL.
fn shown_path(path: &str) -> String {
    const ORIGIN: &str = "https://function.invalid";
    let shown = lunarlight_secret::withheld::without_credentials(&format!("{ORIGIN}{path}"));
    shown
        .strip_prefix(ORIGIN)
        .map_or_else(|| lunarlight_secret::REDACTED.to_owned(), str::to_owned)
}

/// `response` written as the payload a function answers a function URL or
/// an HTTP API with.
///
/// Every header is written once under its name in lower case, its values
/// joined by `,`, but `Set-Cookie`, each of which goes into `cookies`,
/// which Lambda writes back as a `Set-Cookie` each. The body is written as
/// text where it is UTF-8, and in base64 where it is not; a response
/// without its body is written with an empty one. Every header's value
/// that holds a secret, every cookie and the body are secrets of the text.
///
/// # Errors
///
/// [`PayloadError::Status`] where the status is not from 100 to 599, which
/// is all Lambda answers with.
pub fn response(response: &Response) -> Result<SecretText, PayloadError> {
    if !(100..=599).contains(&response.status) {
        return Err(PayloadError::Status);
    }
    let cookies: Vec<Secret<String>> = response
        .headers
        .all("set-cookie")
        .map(|value| Secret::new(value.expose().as_str()))
        .collect();
    let out = SecretText::plain(format!("{{\"statusCode\":{},\"headers\":", response.status));
    let out = written_headers(out, &response.headers, "set-cookie");
    let out = written_cookies(out, &cookies);
    let body = response.body.as_deref().unwrap_or_default();
    Ok(written_body(out, body).and("}"))
}

/// The text of the member `name` of `node`, where it has one.
fn text<'a>(node: &Node<'a>, name: &str) -> Result<Option<&'a str>, PayloadError> {
    member(node, name)
        .map(|found| found.as_str().ok_or(PayloadError::Malformed))
        .transpose()
}

/// The texts of the array `name` of `node`, none where it has none.
fn texts<'a>(node: &Node<'a>, name: &str) -> Result<Vec<&'a str>, PayloadError> {
    match member(node, name).map(|found| found.value()) {
        None => Ok(Vec::new()),
        Some(Value::Array(items)) => items
            .items()
            .map(|item| item.as_str().ok_or(PayloadError::Malformed))
            .collect(),
        Some(_) => Err(PayloadError::Malformed),
    }
}

/// The names and texts of the object `name` of `node`, in their order,
/// none where it has none.
fn pairs<'a>(node: &Node<'a>, name: &str) -> Result<Vec<(&'a str, &'a str)>, PayloadError> {
    match member(node, name).map(|found| found.value()) {
        None => Ok(Vec::new()),
        Some(Value::Object(members)) => members
            .members()
            .map(|pair| {
                let value = pair.as_str().ok_or(PayloadError::Malformed)?;
                Ok((pair.name(), value))
            })
            .collect(),
        Some(_) => Err(PayloadError::Malformed),
    }
}

/// `text` written as a JSON string, held as a secret, written first in a
/// buffer of the most room its escapes can take, so a buffer that grows
/// leaves no shorter copy of it behind.
fn quoted_secret(text: &str) -> Secret<String> {
    let room = text.len().saturating_mul(6).saturating_add(2);
    let mut written = Zeroizing::new(String::with_capacity(room));
    quote_into(&mut written, text);
    Secret::new(written.as_str())
}

/// `out`, then a member `cookies` of `cookies`, each a secret, where there
/// is one.
fn written_cookies(out: SecretText, cookies: &[Secret<String>]) -> SecretText {
    if cookies.is_empty() {
        return out;
    }
    let mut out = out.and(",\"cookies\":[");
    for (at, cookie) in cookies.iter().enumerate() {
        if at > 0 {
            out = out.and(",");
        }
        out = out.and_secret(quoted_secret(cookie.expose()));
    }
    out.and("]")
}

/// `out`, then `headers` as one JSON object, but the header `left_out`:
/// each name once in lower case, in the order it first comes, with its
/// values joined by `,`. A value that holds a secret is written as one.
fn written_headers(out: SecretText, headers: &Headers, left_out: &str) -> SecretText {
    let mut names: Vec<String> = Vec::new();
    for (name, _) in headers {
        let lower = name.to_ascii_lowercase();
        if lower != left_out && !names.contains(&lower) {
            names.push(lower);
        }
    }
    let mut out = out.and("{");
    for (at, name) in names.iter().enumerate() {
        let comma = if at > 0 { "," } else { "" };
        out = out.and(format!("{comma}{}:", quoted(name)));
        let values: Vec<&SecretText> = headers.all(name).collect();
        let secret = values.iter().any(|value| value.holds_secret());
        let mut joined = Zeroizing::new(String::new());
        for (at, value) in values.iter().enumerate() {
            if at > 0 {
                joined.push(',');
            }
            joined.push_str(&value.expose());
        }
        out = if secret {
            out.and_secret(quoted_secret(&joined))
        } else {
            out.and(quoted(&joined))
        };
    }
    out.and("}")
}

/// `out`, then the members `body` and `isBase64Encoded` of `body`: as text
/// where it is UTF-8, and in base64 where it is not. The body is a secret
/// of the text, as nobody here knows what it holds.
fn written_body(out: SecretText, body: &[u8]) -> SecretText {
    let (text, encoded) = if let Ok(text) = std::str::from_utf8(body) {
        (Zeroizing::new(text.to_owned()), false)
    } else {
        let room = base64::encoded_len(body.len(), true).unwrap_or_default();
        let mut written = Zeroizing::new(String::with_capacity(room));
        STANDARD.encode_string(body, &mut written);
        (written, true)
    };
    out.and(",\"body\":")
        .and_secret(quoted_secret(&text))
        .and(format!(",\"isBase64Encoded\":{encoded}"))
}

/// Why an event was not read as a request, or a response not written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum PayloadError {
    /// The event is not UTF-8, or not JSON.
    Unreadable,
    /// The event is longer than is read.
    TooLarge,
    /// The event nests deeper than is read.
    TooDeep,
    /// The event names a member twice, which one reader takes as the first
    /// and another as the last, so it means two things.
    Repeated,
    /// The event is no HTTP request of payload 2.0: it has no `version`
    /// `2.0` or no `requestContext.http.method`, as a scheduled event, a
    /// queue's or one of payload 1.0 has none.
    NotHttp,
    /// The event is a request of payload 2.0 not written as Lambda writes
    /// one: a member of another type, a method not in capital letters, a
    /// source address that is no IP address, or a body said to be base64
    /// that is not.
    Malformed,
    /// A response's status is not from 100 to 599.
    Status,
}

impl PayloadError {
    /// The kind of the error, in `snake_case`: the name it has in every
    /// language, whatever its message is worded as.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::Unreadable => "unreadable",
            Self::TooLarge => "too_large",
            Self::TooDeep => "too_deep",
            Self::Repeated => "repeated",
            Self::NotHttp => "not_http",
            Self::Malformed => "malformed",
            Self::Status => "bad_status",
        }
    }
}

impl fmt::Display for PayloadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Unreadable => "the event is not JSON",
            Self::TooLarge => "the event is longer than is read",
            Self::TooDeep => "the event nests deeper than is read",
            Self::Repeated => "the event names a member twice",
            Self::NotHttp => "the event is no HTTP request of payload 2.0",
            Self::Malformed => "the event is not written as Lambda writes a request",
            Self::Status => "a response's status is not from 100 to 599",
        })
    }
}

impl std::error::Error for PayloadError {}

#[cfg(test)]
mod tests;
