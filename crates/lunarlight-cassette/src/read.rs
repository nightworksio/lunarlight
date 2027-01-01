//! Reading a cassette.

use jiff::Timestamp;
use lunarlight_encoding::decode_base64;
use lunarlight_http::base::has_login;
use lunarlight_http::{Headers, UnansweredKind, UnconnectedKind};
use lunarlight_named::{Budget, nearest};
use serde_json::{Map, Value};

use crate::body::{Body, OmittedKind};
use crate::cassette::{Answered, Asked, Cassette, Exchange, FAILURES};
use crate::messages;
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
        wanted: Wanted,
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

impl ReadError {
    pub(crate) fn message(&self) -> lunarlight_said::Message<'_> {
        match self {
            Self::TooLong { limit } => messages::read_too_long(*limit),
            Self::NotJson => messages::read_not_json(),
            Self::Version { found: Some(found) } => messages::read_version(*found, VERSION),
            Self::Version { found: None } => messages::read_no_version(VERSION),
            Self::Invalid { at, wanted, meant } => {
                let what = messages::read_invalid(at, wanted);
                match meant {
                    Some(meant) => messages::read_meant(&what, meant).into_owned(),
                    None => what,
                }
            }
        }
    }
}

lunarlight_said::says!(ReadError);

impl std::error::Error for ReadError {}

/// What a part of a cassette has to be, where it is something else.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Wanted {
    /// An object.
    Object,
    /// A list.
    List,
    /// A time in UTC and whole seconds.
    Time,
    /// The name of a way a request goes unanswered.
    Failure,
    /// A request with its response or its failure, and not both.
    Answer,
    /// A method of HTTP.
    Method,
    /// A URL with a host, and with no login and no fragment.
    Url,
    /// A whole number of milliseconds.
    Milliseconds,
    /// A status code.
    Status,
    /// A status code from 200 on.
    FinalStatus,
    /// A header in one line.
    Header,
    /// Headers without `Content-Length`, where a body is held.
    NoLength,
    /// Headers without `Content-Encoding`, where the body is text.
    NoEncoding,
    /// `true`, and no other value.
    True,
    /// A text that is not empty.
    Piece,
    /// Bytes in base64, one at least.
    Base64,
    /// The name of a reason a body is left out for.
    Omitted,
    /// A body in one of its forms, and in no other.
    Body,
}

impl Wanted {
    /// Every one of them, so that a twin that names them knows each.
    pub const ALL: [Self; 18] = [
        Self::Object,
        Self::List,
        Self::Time,
        Self::Failure,
        Self::Answer,
        Self::Method,
        Self::Url,
        Self::Milliseconds,
        Self::Status,
        Self::FinalStatus,
        Self::Header,
        Self::NoLength,
        Self::NoEncoding,
        Self::True,
        Self::Piece,
        Self::Base64,
        Self::Omitted,
        Self::Body,
    ];

    /// The name it has in every language, in `snake_case`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Object => "object",
            Self::List => "list",
            Self::Time => "time",
            Self::Failure => "failure",
            Self::Answer => "answer",
            Self::Method => "method",
            Self::Url => "url",
            Self::Milliseconds => "milliseconds",
            Self::Status => "status",
            Self::FinalStatus => "final_status",
            Self::Header => "header",
            Self::NoLength => "no_length",
            Self::NoEncoding => "no_encoding",
            Self::True => "true",
            Self::Piece => "piece",
            Self::Base64 => "base64",
            Self::Omitted => "omitted",
            Self::Body => "body",
        }
    }

    const fn message(self) -> lunarlight_said::Message<'static> {
        match self {
            Self::Object => messages::wanted_object(),
            Self::List => messages::wanted_list(),
            Self::Time => messages::wanted_time(),
            Self::Failure => messages::wanted_failure(),
            Self::Answer => messages::wanted_answer(),
            Self::Method => messages::wanted_method(),
            Self::Url => messages::wanted_url(),
            Self::Milliseconds => messages::wanted_milliseconds(),
            Self::Status => messages::wanted_status(),
            Self::FinalStatus => messages::wanted_final_status(),
            Self::Header => messages::wanted_header(),
            Self::NoLength => messages::wanted_no_length(),
            Self::NoEncoding => messages::wanted_no_encoding(),
            Self::True => messages::wanted_true(),
            Self::Piece => messages::wanted_piece(),
            Self::Base64 => messages::wanted_base64(),
            Self::Omitted => messages::wanted_omitted(),
            Self::Body => messages::wanted_body(),
        }
    }
}

lunarlight_said::says!(Wanted);

/// A value in the file, and where it is.
struct At<'v> {
    value: &'v Value,
    path: String,
}

impl<'v> At<'v> {
    fn wrong<T>(&self, wanted: Wanted) -> Result<T, ReadError> {
        self.misspelt(wanted, None)
    }

    fn misspelt<T>(&self, wanted: Wanted, meant: Option<&'static str>) -> Result<T, ReadError> {
        Err(ReadError::Invalid {
            at: self.path.clone(),
            wanted,
            meant,
        })
    }

    fn fields(&self) -> Result<&'v Map<String, Value>, ReadError> {
        self.value
            .as_object()
            .map_or_else(|| self.wrong(Wanted::Object), Ok)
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
            return self.wrong(Wanted::List);
        };
        let values = values.iter().enumerate().map(|(index, value)| Self {
            value,
            path: format!("{}[{index}]", self.path),
        });
        values.map(|value| item(&value)).collect()
    }

    /// The text `read` makes something of.
    fn text<T>(&self, wanted: Wanted, read: impl Fn(&'v str) -> Option<T>) -> Result<T, ReadError> {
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
        wanted: Wanted,
        read: impl Fn(&str) -> Option<T>,
        nearest: impl Fn(&str) -> Option<&'static str>,
    ) -> Result<T, ReadError> {
        match self.value.as_str() {
            Some(text) => read(text).map_or_else(|| self.misspelt(wanted, nearest(text)), Ok),
            None => self.wrong(wanted),
        }
    }

    /// A whole number. `200.0` is one: JavaScript writes no other.
    fn number<T: std::str::FromStr>(&self, wanted: Wanted) -> Result<T, ReadError> {
        self.whole().map_or_else(|| self.wrong(wanted), Ok)
    }

    /// The whole number it is, where it is one that fits.
    fn whole<T: std::str::FromStr>(&self) -> Option<T> {
        let written = self.value.as_number()?.to_string();
        written.strip_suffix(".0").unwrap_or(&written).parse().ok()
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
        let found = file.field("version").ok().and_then(|at| at.whole());
        if found != Some(u64::from(VERSION)) {
            return Err(ReadError::Version { found });
        }
        let recorded_at = file.optional("recorded_at")?;
        Ok(Self {
            recorded_at: recorded_at
                .map(|at| at.text(Wanted::Time, time))
                .transpose()?,
            exchanges: file.field("exchanges")?.list(exchange)?,
        })
    }
}

/// The time `text` names, where it is written as the format writes it:
/// whole seconds in UTC, from a year of four digits. A year before the
/// first is written back with a sign and six digits, as it was read, so
/// the year's first character is asked for apart.
pub(crate) fn time(text: &str) -> Option<Timestamp> {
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
        (None, Some(failure)) => Err(failure.name(Wanted::Failure, failed, |text| {
            nearest(text, FAILURES.map(UnansweredKind::name), Budget::STANDARD)
        })?),
        _ => return at.wrong(Wanted::Answer),
    };
    let unconnected = at
        .optional("unconnected")?
        .and_then(|why| unmade(why.value));
    let (headers, body) = message(&request)?;
    let mut exchange = Exchange {
        request: Asked {
            method: request.field("method")?.text(Wanted::Method, method)?,
            url: request
                .field("url")?
                .text(Wanted::Url, |url| is_address(url).then(|| url.to_owned()))?,
            headers,
            body,
        },
        answer,
        unconnected,
        latency_ms: at
            .optional("latency_ms")?
            .map(|latency| latency.number(Wanted::Milliseconds))
            .transpose()?,
    };
    // Beside any other answer it says nothing.
    exchange.unconnected = exchange.why();
    Ok(exchange)
}

/// Why no connection was made, where `said` names a reason this knows. The
/// format gains reasons as `lunarlight-http` does, and a reader that refused
/// one it does not know would refuse a file of its own version, so such a
/// one is passed over as a field it does not know is.
fn unmade(said: &Value) -> Option<UnconnectedKind> {
    UnconnectedKind::named(said.as_str()?)
}

fn answered(response: &At<'_>) -> Result<Answered, ReadError> {
    let status = response.field("status")?;
    let code = status.number(Wanted::Status)?;
    if !(200..=999).contains(&code) {
        return status.wrong(Wanted::FinalStatus);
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
    let lines = headers.list(|line| line.text(Wanted::Header, header))?;
    let body = at.field("body")?;
    let (held, text) = read_body(&body)?;
    let has = |wanted: &str| {
        let mut names = lines.iter().map(|(name, _)| name);
        names.any(|name| name.eq_ignore_ascii_case(wanted))
    };
    if has("content-length") && held.bytes() != Some(&[]) {
        return headers.wrong(Wanted::NoLength);
    }
    if has("content-encoding") && text && held.bytes() != Some(&[]) {
        return headers.wrong(Wanted::NoEncoding);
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
        Some(flag) if *flag.value != true => return flag.wrong(Wanted::True),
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
            let pieces = text.list(|at| at.text(Wanted::Piece, piece))?;
            let bytes = pieces.concat().into_bytes();
            (Body::Held { bytes, scrubbed }, true)
        }
        (None, Some(encoded), None) => {
            let decode = |text: &str| decode_base64(text).filter(|held| !held.is_empty());
            let bytes = encoded.text(Wanted::Base64, decode)?;
            (Body::Held { bytes, scrubbed }, false)
        }
        (None, None, Some(omitted)) => {
            let why = omitted.name(Wanted::Omitted, OmittedKind::named, |text| {
                OmittedKind::nearest(text).map(OmittedKind::name)
            })?;
            (Body::Omitted(why), false)
        }
        _ => return at.wrong(Wanted::Body),
    })
}

#[cfg(test)]
mod tests;
