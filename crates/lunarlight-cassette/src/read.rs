//! Reading a cassette.

use std::fmt;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use jiff::Timestamp;
use lunarlight_http::base::has_login;
use lunarlight_http::{Headers, UnansweredKind};
use lunarlight_named::{Budget, nearest};
use serde_json::{Map, Value};

use crate::body::{Body, OmittedKind};
use crate::cassette::{Answered, Asked, Cassette, Exchange, FAILURES};
use crate::{Limits, VERSION};

/// Why a cassette could not be read.
///
/// It says where, and never quotes the file: what does not belong in a
/// cassette may be a credential.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ReadError {
    /// It is longer than its [`Limits`] let a file be.
    TooLong {
        /// The most bytes the limits let a file have.
        limit: usize,
    },
    /// It is not JSON.
    NotJson,
    /// It is of another version, or says none.
    Version {
        /// The version the file says, where it says a whole number. Nothing
        /// else in it is quoted, a version that is no number included.
        found: Option<u64>,
    },
    /// It is not what the schema says.
    Invalid {
        /// What is wrong, as a path: `exchanges[0].request.url`.
        at: String,
        /// What it has to be.
        wanted: &'static str,
        /// Where it has to be one of a set of names and is a misspelt one,
        /// the name it most likely meant. It is one of the format's own
        /// names, so it quotes nothing of the file.
        meant: Option<&'static str>,
    },
}

impl ReadError {
    /// The kind of the error, in `snake_case`: the same in every language.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::TooLong { .. } => "too_long",
            Self::NotJson => "not_json",
            Self::Version { .. } => "version",
            Self::Invalid { .. } => "invalid",
        }
    }

    /// Where a name of the format is misspelt, the one it most likely
    /// meant.
    #[must_use]
    pub const fn meant(&self) -> Option<&'static str> {
        match self {
            Self::Invalid { meant, .. } => *meant,
            _ => None,
        }
    }
}

impl fmt::Display for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLong { limit: 1 } => f.write_str("the cassette is longer than 1 byte"),
            Self::TooLong { limit } => write!(f, "the cassette is longer than {limit} bytes"),
            Self::NotJson => f.write_str("the cassette is not JSON"),
            Self::Version { found: Some(found) } => write!(
                f,
                "the cassette is of version {found}, and this reads version {VERSION} only"
            ),
            Self::Version { found: None } => write!(
                f,
                "the cassette says no version that is a whole number, and this reads version {VERSION} only"
            ),
            Self::Invalid {
                at,
                wanted,
                meant: None,
            } => write!(f, "{at} in the cassette is not {wanted}"),
            Self::Invalid {
                at,
                wanted,
                meant: Some(meant),
            } => write!(
                f,
                "{at} in the cassette is not {wanted}; did you mean `{meant}`?"
            ),
        }
    }
}

impl std::error::Error for ReadError {}

/// A value in the file, and where it is.
struct At<'v> {
    value: &'v Value,
    path: String,
}

impl<'v> At<'v> {
    fn wrong<T>(&self, wanted: &'static str) -> Result<T, ReadError> {
        self.misspelt(wanted, None)
    }

    fn misspelt<T>(
        &self,
        wanted: &'static str,
        meant: Option<&'static str>,
    ) -> Result<T, ReadError> {
        Err(ReadError::Invalid {
            at: self.path.clone(),
            wanted,
            meant,
        })
    }

    fn fields(&self) -> Result<&'v Map<String, Value>, ReadError> {
        self.value
            .as_object()
            .map_or_else(|| self.wrong("an object"), Ok)
    }

    /// The field `name`, where there is one.
    fn optional(&self, name: &str) -> Result<Option<Self>, ReadError> {
        let dot = if self.path.is_empty() { "" } else { "." };
        Ok(self.fields()?.get(name).map(|value| Self {
            value,
            path: format!("{}{dot}{name}", self.path),
        }))
    }

    /// The field `name`. One that is missing is read as `null`, which no
    /// field may be.
    fn field(&self, name: &str) -> Result<Self, ReadError> {
        const MISSING: &Value = &Value::Null;
        let dot = if self.path.is_empty() { "" } else { "." };
        Ok(self.optional(name)?.unwrap_or_else(|| Self {
            value: MISSING,
            path: format!("{}{dot}{name}", self.path),
        }))
    }

    fn list<T>(&self, item: impl Fn(&Self) -> Result<T, ReadError>) -> Result<Vec<T>, ReadError> {
        let Some(values) = self.value.as_array() else {
            return self.wrong("a list");
        };
        let values = values.iter().enumerate().map(|(index, value)| Self {
            value,
            path: format!("{}[{index}]", self.path),
        });
        values.map(|value| item(&value)).collect()
    }

    /// The text `read` makes something of.
    fn text<T>(
        &self,
        wanted: &'static str,
        read: impl Fn(&'v str) -> Option<T>,
    ) -> Result<T, ReadError> {
        self.value
            .as_str()
            .and_then(read)
            .map_or_else(|| self.wrong(wanted), Ok)
    }

    /// One of a closed set of names, read by `read`; where the text is none
    /// of them, the refusal names the one `nearest` finds it most likely
    /// meant.
    fn name<T>(
        &self,
        wanted: &'static str,
        read: impl Fn(&str) -> Option<T>,
        nearest: impl Fn(&str) -> Option<&'static str>,
    ) -> Result<T, ReadError> {
        match self.value.as_str() {
            Some(text) => read(text).map_or_else(|| self.misspelt(wanted, nearest(text)), Ok),
            None => self.wrong(wanted),
        }
    }

    /// A whole number. `200.0` is one: JavaScript writes no other.
    fn number<T: std::str::FromStr>(&self, wanted: &'static str) -> Result<T, ReadError> {
        let written = self.value.as_number().map(ToString::to_string);
        written
            .and_then(|number| number.strip_suffix(".0").unwrap_or(&number).parse().ok())
            .map_or_else(|| self.wrong(wanted), Ok)
    }
}

impl Cassette {
    /// The cassette `json` holds, where it is within `limits`.
    ///
    /// Fields it does not know are passed over, as the format asks of every
    /// reader. Its length is checked before it is decoded.
    ///
    /// # Errors
    ///
    /// When `json` is longer than `limits` let it be, or is no cassette of
    /// [`VERSION`].
    pub fn from_json(json: &str, limits: Limits) -> Result<Self, ReadError> {
        if json.len() > limits.most_bytes() {
            return Err(ReadError::TooLong {
                limit: limits.most_bytes(),
            });
        }
        let value: Value = serde_json::from_str(json).or(Err(ReadError::NotJson))?;
        let file = At {
            value: &value,
            path: String::new(),
        };
        let found = file.field("version").and_then(|at| at.number("a version"));
        let found = found.ok();
        if found != Some(u64::from(VERSION)) {
            return Err(ReadError::Version { found });
        }
        let recorded_at = file.optional("recorded_at")?;
        Ok(Self {
            recorded_at: recorded_at
                .map(|at| at.text("a time in UTC and whole seconds", time))
                .transpose()?,
            exchanges: file.field("exchanges")?.list(exchange)?,
        })
    }
}

/// The time `text` names, where it is written as the format writes it:
/// whole seconds in UTC, from a year of four digits. A year before the
/// first is written back with a sign and six digits, as it was read, so
/// the year's first character is asked for apart.
fn time(text: &str) -> Option<Timestamp> {
    let time: Timestamp = text.parse().ok()?;
    let digit = text
        .bytes()
        .next()
        .is_some_and(|first| first.is_ascii_digit());
    (digit && time.to_string() == text && time.subsec_nanosecond() == 0).then_some(time)
}

/// The way to go unanswered the format names `text`, where it names one.
fn failed(text: &str) -> Option<UnansweredKind> {
    FAILURES.into_iter().find(|failure| failure.name() == text)
}

fn exchange(at: &At<'_>) -> Result<Exchange, ReadError> {
    let request = at.field("request")?;
    let answer = match (at.optional("response")?, at.optional("failure")?) {
        (Some(response), None) => Ok(answered(&response)?),
        (None, Some(failure)) => Err(failure.name("a kind of failure", failed, |text| {
            nearest(text, FAILURES.map(UnansweredKind::name), Budget::STANDARD)
        })?),
        _ => return at.wrong("a request with either a response or a failure"),
    };
    let (headers, body) = message(&request)?;
    Ok(Exchange {
        request: Asked {
            method: request.field("method")?.text("a method", method)?,
            url: request
                .field("url")?
                .text("an absolute URL without a login or a fragment", |url| {
                    is_address(url).then(|| url.to_owned())
                })?,
            headers,
            body,
        },
        answer,
        latency_ms: at
            .optional("latency_ms")?
            .map(|latency| latency.number("a number of milliseconds"))
            .transpose()?,
    })
}

fn answered(response: &At<'_>) -> Result<Answered, ReadError> {
    let status = response.field("status")?;
    let code = status.number("a status code")?;
    if !(200..=999).contains(&code) {
        return status.wrong("a final status code");
    }
    let (headers, body) = message(response)?;
    Ok(Answered {
        status: code,
        headers,
        body,
    })
}

fn method(text: &str) -> Option<String> {
    let spelled = |byte: u8| byte.is_ascii_uppercase() || byte == b'-';
    (text.bytes().all(spelled) && !text.is_empty() && !text.starts_with('-'))
        .then(|| text.to_owned())
}

/// Whether `url` is an `https` or `http` URL with a host, and with no login,
/// as `lunarlight-http` finds one, and no fragment or space.
fn is_address(url: &str) -> bool {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .unwrap_or_default();
    let host = rest.split(['/', '?']).next().unwrap_or_default();
    !host.is_empty() && !has_login(url) && !rest.contains(|c: char| c <= ' ' || c == '#')
}

type Message = (Vec<(String, String)>, Body);

/// The headers and the body of a request or a response, which have to fit.
fn message(at: &At<'_>) -> Result<Message, ReadError> {
    let headers = at.field("headers")?;
    let lines = headers.list(|line| line.text("a header, as `Name: value`", header))?;
    let body = at.field("body")?;
    let (held, text) = read_body(&body)?;
    let has = |wanted: &str| {
        let mut names = lines.iter().map(|(name, _)| name);
        names.any(|name| name.eq_ignore_ascii_case(wanted))
    };
    if has("content-length") && held.bytes() != Some(&[]) {
        return headers.wrong("without `Content-Length`, which an empty body alone has");
    }
    if has("content-encoding") && text && held.bytes() != Some(&[]) {
        return headers.wrong("without `Content-Encoding`, which a text has not");
    }
    Ok((lines, held))
}

/// A header, as `Name: value`, where it is one a request or a response can
/// carry, as RFC 9110 says (`Headers::malformed`), and is not the
/// `Transfer-Encoding` of a connection, which a cassette never keeps. A
/// byte past ASCII is taken: a server may answer one, and a recording keep
/// it.
fn header(line: &str) -> Option<(String, String)> {
    let (name, value) = line.split_once(": ")?;
    (Headers::malformed(name, value).is_none() && !name.eq_ignore_ascii_case("transfer-encoding"))
        .then(|| (name.to_owned(), value.to_owned()))
}

/// The body, and whether it was written as text.
fn read_body(at: &At<'_>) -> Result<(Body, bool), ReadError> {
    let scrubbed = match at.optional("scrubbed")? {
        Some(flag) if *flag.value != true => return flag.wrong("`true`"),
        flag => flag.is_some(),
    };
    let forms = (
        at.optional("text")?,
        at.optional("base64")?,
        at.optional("omitted")?,
    );
    Ok(match forms {
        (Some(text), None, None) => {
            let piece = |piece: &'_ str| (!piece.is_empty()).then(|| piece.to_owned());
            let pieces = text.list(|at| at.text("a piece of text", piece))?;
            let bytes = pieces.concat().into_bytes();
            (Body::Held { bytes, scrubbed }, true)
        }
        (None, Some(encoded), None) => {
            let decode = |text: &str| STANDARD.decode(text).ok().filter(|held| !held.is_empty());
            let bytes = encoded.text("bytes in base64", decode)?;
            (Body::Held { bytes, scrubbed }, false)
        }
        (None, None, Some(omitted)) => {
            let why = omitted.name("a reason to leave a body out", OmittedKind::named, |text| {
                OmittedKind::nearest(text).map(OmittedKind::name)
            })?;
            (Body::Omitted(why), false)
        }
        _ => return at.wrong("a body in one of its forms: `text`, `base64` or `omitted`"),
    })
}

#[cfg(test)]
mod tests;
