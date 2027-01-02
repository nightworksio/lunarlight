//! An event over HTTP: the binary mode, whose attributes are headers and
//! whose data is the body, and the structured and the batched mode, whose
//! body is a document (CloudEvents' HTTP protocol binding, section 3).

use std::collections::BTreeMap;
use std::fmt;

use lunarlight_encoding::percent::{Kept, decode, encode};
use lunarlight_http::{Headers, MediaType, Request};

use crate::document::{BATCH_JSON, EVENT_JSON};
use crate::event::{CONTENT_TYPE, DATA, Data, Event, SPEC_VERSION, VERSION, is_json, json_text};
use crate::value::{self, Value};
use crate::{Error, Kind, Limits};

/// What the header of an attribute starts with.
pub const HEADER_PREFIX: &str = "ce-";

/// The header the media type of a body is in, which is the data's in the
/// binary mode.
const CONTENT_TYPE_HEADER: &str = "content-type";

/// What the media type of every event format starts with.
const FORMATS: &str = "application/cloudevents";

/// The media type of data that is a value of JSON and says no other.
const JSON: &str = "application/json";

/// The characters of an attribute a header carries as they are: those of
/// ASCII that print, but the space, the double quote and the percent sign.
const KEPT: Kept = Kept::UNRESERVED.with(b"!#$&'()*+,/:;<=>?@[\\]^`{|}");

/// How a message carries events.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Mode {
    /// One event, its attributes in headers and its data the body.
    Binary,
    /// One event, whole in the body as a document.
    Structured,
    /// Any number of events, in the body as one document. A sender uses it
    /// only where its receiver asked for it.
    Batched,
}

impl Mode {
    /// The mode's name: `binary`, `structured` or `batched`, the same in
    /// every language.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Binary => "binary",
            Self::Structured => "structured",
            Self::Batched => "batched",
        }
    }

    /// The mode of a message whose `Content-Type` is `content_type`, or
    /// that has none, as the binding has a receiver tell them apart.
    ///
    /// # Errors
    ///
    /// An [`Error`] of [`Kind::Mode`] for an event format that is not JSON.
    pub fn of(content_type: Option<&str>) -> Result<Self, Error> {
        let Some(written) = content_type else {
            return Ok(Self::Binary);
        };
        let essence = MediaType::parse(written).map(|media| media.essence().to_owned());
        match essence.as_deref() {
            Some(EVENT_JSON) => Ok(Self::Structured),
            Some(BATCH_JSON) => Ok(Self::Batched),
            _ if written
                .trim_start_matches([' ', '\t'])
                .to_ascii_lowercase()
                .starts_with(FORMATS) =>
            {
                Err(Error::new(Kind::Mode))
            }
            _ => Ok(Self::Binary),
        }
    }
}

/// The headers and the body that carry events, for a request or a response
/// alike.
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Message {
    /// The headers: the media type of the body, and in the binary mode each
    /// attribute.
    pub headers: Headers,
    /// The body.
    pub body: Vec<u8>,
}

impl Message {
    /// `event` in the binary mode. Its data is the body, and data that says
    /// no media type and is a value of JSON is said to be
    /// `application/json`, as it was in JSON without a word.
    ///
    /// # Errors
    ///
    /// An [`Error`] of [`Kind::Mode`] where the media type of the data is an
    /// event format's: whoever receives the message tells its mode by that
    /// type alone, and would read the data as the event, so such an event is
    /// sent in the structured mode. An [`Error`] of [`Kind::Charset`] where
    /// the data is a text whose media type names a character encoding other
    /// than UTF-8: the body would be bytes of another one than it says. A
    /// value of JSON is in UTF-8 whatever its type names, as RFC 8259 has it
    /// (sections 8.1 and 11).
    pub fn binary(event: &Event) -> Result<Self, Error> {
        let implied = matches!(event.data(), Some(Data::Json(_))).then_some(JSON);
        let media = event.content_type().or(implied);
        if Mode::of(media) != Ok(Mode::Binary) {
            return Err(Error::about(Kind::Mode, CONTENT_TYPE));
        }
        let mut headers = vec![(header(VERSION), SPEC_VERSION.to_owned())];
        for (name, value) in event.attributes() {
            if name != CONTENT_TYPE {
                headers.push((header(name), encode(value.text().as_bytes(), KEPT)));
            }
        }
        if let Some(media) = media {
            headers.push((CONTENT_TYPE_HEADER.to_owned(), media.to_owned()));
        }
        if let (Some(Data::Text(text)), Some(media)) = (event.data(), event.content_type())
            && !carries(media, text)
        {
            return Err(Error::about(Kind::Charset, CONTENT_TYPE));
        }
        Ok(Self {
            headers: Headers::received(headers),
            body: event
                .data()
                .map(Data::as_bytes)
                .unwrap_or_default()
                .to_vec(),
        })
    }

    /// `event` in the structured mode: the document it writes, whole in the
    /// body.
    #[must_use]
    pub fn structured(event: &Event) -> Self {
        Self::of_document(EVENT_JSON, event.to_json())
    }

    /// `events` in the batched mode: the document of the batch in the body.
    /// It is sent only to a receiver that asked for batches.
    #[must_use]
    pub fn batched(events: &[Event]) -> Self {
        Self::of_document(BATCH_JSON, Event::batch_to_json(events))
    }

    /// The message whose body is `document`, of the media type `media`.
    fn of_document(media: &str, document: String) -> Self {
        Self {
            headers: Headers::received([(CONTENT_TYPE_HEADER, media)]),
            body: document.into_bytes(),
        }
    }

    /// `request` carrying the message: its body, and each of its headers in
    /// place of any the request had of that name. The body is sealed, so the
    /// request shows it by its length alone.
    #[must_use]
    pub fn onto(self, request: Request) -> Request {
        self.headers
            .iter()
            .fold(request, |request, (name, value)| {
                request.replacing(name, value.clone())
            })
            .sealed_body(self.body)
    }
}

/// The names of its headers, and the length of its body.
impl fmt::Debug for Message {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names: Vec<&str> = self.headers.iter().map(|(name, _)| name.as_str()).collect();
        f.debug_struct("Message")
            .field("headers", &names)
            .field("body", &self.body.len())
            .finish()
    }
}

/// The events a message carried, and how.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Received {
    /// How the message carried them.
    pub mode: Mode,
    /// The events, in their order: one, unless they came as a batch.
    pub events: Vec<Event>,
}

impl Received {
    /// The events of the message `headers` and `body` are, a request or a
    /// response, in whichever mode it is.
    ///
    /// In the binary mode an empty body is no data, and a body of a media
    /// type that is not JSON's is bytes. A header whose name does not start
    /// with [`HEADER_PREFIX`] is none of the event's, and is passed over.
    ///
    /// # Errors
    ///
    /// An [`Error`], which names the attribute it is about.
    pub fn read(headers: &Headers, body: &[u8], limits: &Limits) -> Result<Self, Error> {
        let mut types = headers.all(CONTENT_TYPE_HEADER);
        let content_type = types.next().map(|value| value.expose().to_string());
        if types.next().is_some() {
            return Err(Error::about(Kind::Repeated, CONTENT_TYPE));
        }
        let mode = Mode::of(content_type.as_deref())?;
        let events = match mode {
            Mode::Binary => vec![binary(headers, content_type.as_deref(), body, limits)?],
            Mode::Structured => vec![Event::from_json(body, limits)?],
            Mode::Batched => Event::batch_from_json(body, limits)?,
        };
        Ok(Self { mode, events })
    }
}

/// The name of the header the attribute `name` is in.
fn header(name: &str) -> String {
    format!("{HEADER_PREFIX}{name}")
}

/// The event of a message in the binary mode.
fn binary(
    headers: &Headers,
    content_type: Option<&str>,
    body: &[u8],
    limits: &Limits,
) -> Result<Event, Error> {
    let mut size = body.len();
    let mut held = BTreeMap::new();
    for (name, value) in headers {
        let name = name.to_ascii_lowercase();
        let Some(name) = name.strip_prefix(HEADER_PREFIX) else {
            continue;
        };
        value::named(name)?;
        // The media type of the data is the body's own header, and the
        // binding has no other say it.
        if [CONTENT_TYPE, DATA].contains(&name) {
            return Err(Error::about(Kind::Name, name));
        }
        let value = value.expose();
        size = size.saturating_add(name.len()).saturating_add(value.len());
        let text = unescaped(&value).ok_or_else(|| Error::about(Kind::Escape, name))?;
        if held.insert(name.to_owned(), Value::Text(text)).is_some() {
            return Err(Error::about(Kind::Repeated, name));
        }
    }
    if size > limits.most_bytes() {
        return Err(Error::new(Kind::TooLarge));
    }
    if let Some(media) = content_type {
        let media = media.trim_matches([' ', '\t']);
        held.insert(CONTENT_TYPE.to_owned(), media.into());
    }
    Event::assembled(held, limits, |media| {
        if body.is_empty() {
            return Ok(None);
        }
        // A body that says no media type is bytes: what a document leaves
        // out for JSON, the binding asks to be said.
        if media.is_none() || !is_json(media) {
            return Ok(Some(Data::Bytes(body.to_vec())));
        }
        let text = std::str::from_utf8(body).map_err(|_| Error::about(Kind::Data, DATA))?;
        json_text(text, limits).map(Some)
    })
}

/// The text the value `value` of an attribute's header writes, or nothing
/// where it writes none: its quoted strings read first, each `\` in one
/// taking the character after it as it is, and then its escapes once.
///
/// This crate quotes nothing, and neither does any writer of version 1.0.2
/// of the binding. An earlier version wrote a value with a space in it as a
/// quoted string, and a receiver reads those still.
fn unescaped(value: &str) -> Option<String> {
    let mut plain = String::with_capacity(value.len());
    let mut quoted = false;
    let mut characters = value.trim_matches([' ', '\t']).chars();
    while let Some(character) = characters.next() {
        match character {
            '"' => quoted = !quoted,
            '\\' if quoted => plain.push(characters.next().filter(char::is_ascii)?),
            _ if character.is_ascii() => plain.push(character),
            _ => return None,
        }
    }
    if quoted {
        return None;
    }
    String::from_utf8(decode(&plain)).ok()
}

/// Whether a text of the media type `media` is carried by its bytes of
/// UTF-8: where the type names no character encoding or that one, or names
/// ASCII and the text is within it.
fn carries(media: &str, text: &str) -> bool {
    let named = MediaType::parse(media)
        .and_then(|media| media.parameter("charset").map(str::to_ascii_lowercase));
    match named.as_deref() {
        None | Some("utf-8") => true,
        Some("us-ascii") => text.is_ascii(),
        Some(_) => false,
    }
}

#[cfg(test)]
mod tests;
