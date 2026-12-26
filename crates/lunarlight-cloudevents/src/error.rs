//! Why an event is not read, or not made.

use std::fmt;

/// What is wrong.
///
/// None holds a part of what was read: an event may carry anything its
/// producer wrote, a credential included, and an error is the thing most
/// often printed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Kind {
    /// The document is not JSON.
    Json,
    /// A name is given twice: a member of an object of the document, or a
    /// header of an attribute. Readers differ on which of two they keep.
    Repeated,
    /// The document, or the message with its attributes, is longer than the
    /// limits allow.
    TooLarge,
    /// The document nests deeper than the limits allow.
    TooDeep,
    /// The event has more extension attributes than the limits allow.
    TooManyExtensions,
    /// The batch has more events than the limits allow.
    TooManyEvents,
    /// The document of an event is no JSON object.
    NotAnEvent,
    /// The document of a batch is no JSON array.
    NotABatch,
    /// The message is in a content mode, or an event format, that is not
    /// read, or would be read in another than it is written in.
    Mode,
    /// A required attribute is not there.
    Missing,
    /// An attribute that says something where it is there is empty.
    Empty,
    /// The event is of another version of the specification than `1.0`.
    SpecVersion,
    /// The name of an attribute is not of lower-case letters and digits
    /// alone, is longer than [`MOST_NAME_BYTES`](crate::MOST_NAME_BYTES), or
    /// is one CloudEvents keeps to itself.
    Name,
    /// The value of an attribute is of a type the attribute does not have,
    /// or of none an attribute has.
    Type,
    /// The value of an attribute holds a character none may hold: a control
    /// character, or a code point that is no character.
    Characters,
    /// The value of a header is not written as one of an attribute is: a
    /// character past ASCII unescaped, a quoted string that does not end, or
    /// escapes that are no UTF-8.
    Escape,
    /// The attribute is no URI, or no reference to one, as its type asks.
    Uri,
    /// The attribute is no media type.
    MediaType,
    /// The attribute is no moment of RFC 3339.
    Time,
    /// The data is not of its media type: no JSON where the type says it is
    /// JSON, or no text where the type says it is something else.
    Data,
    /// The event holds both `data` and `data_base64`.
    BothData,
    /// The data in `data_base64` is not base64.
    Base64,
    /// The data is a text in a character encoding that is not written.
    Charset,
}

impl Kind {
    /// Every kind, in the order they are declared.
    pub const ALL: [Self; 23] = [
        Self::Json,
        Self::Repeated,
        Self::TooLarge,
        Self::TooDeep,
        Self::TooManyExtensions,
        Self::TooManyEvents,
        Self::NotAnEvent,
        Self::NotABatch,
        Self::Mode,
        Self::Missing,
        Self::Empty,
        Self::SpecVersion,
        Self::Name,
        Self::Type,
        Self::Characters,
        Self::Escape,
        Self::Uri,
        Self::MediaType,
        Self::Time,
        Self::Data,
        Self::BothData,
        Self::Base64,
        Self::Charset,
    ];

    /// The kind's name, in `snake_case`: what a caller matches on, whatever
    /// the message is worded as, and what a vector expects.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Json => "json",
            Self::Repeated => "repeated",
            Self::TooLarge => "too_large",
            Self::TooDeep => "too_deep",
            Self::TooManyExtensions => "too_many_extensions",
            Self::TooManyEvents => "too_many_events",
            Self::NotAnEvent => "not_an_event",
            Self::NotABatch => "not_a_batch",
            Self::Mode => "mode",
            Self::Missing => "missing",
            Self::Empty => "empty",
            Self::SpecVersion => "spec_version",
            Self::Name => "name",
            Self::Type => "type",
            Self::Characters => "characters",
            Self::Escape => "escape",
            Self::Uri => "uri",
            Self::MediaType => "media_type",
            Self::Time => "time",
            Self::Data => "data",
            Self::BothData => "both_data",
            Self::Base64 => "base64",
            Self::Charset => "charset",
        }
    }
}

/// What is wrong, without where: `a required attribute is missing`.
impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Json => "the document is not JSON",
            Self::Repeated => "a name is given twice",
            Self::TooLarge => "the event is longer than is read",
            Self::TooDeep => "the document nests deeper than is read",
            Self::TooManyExtensions => "the event has more extensions than are read",
            Self::TooManyEvents => "the batch has more events than are read",
            Self::NotAnEvent => "the document is no JSON object",
            Self::NotABatch => "the document is no JSON array",
            Self::Mode => "the message is in a mode or a format that is not read",
            Self::Missing => "a required attribute is missing",
            Self::Empty => "the attribute is empty",
            Self::SpecVersion => "the event is of another version than 1.0",
            Self::Name => "an attribute's name is not one CloudEvents allows",
            Self::Type => "the attribute is of a type it does not have",
            Self::Characters => "the attribute holds a character none may hold",
            Self::Escape => "the header's value is not escaped as an attribute's is",
            Self::Uri => "the attribute is no URI as RFC 3986 writes one",
            Self::MediaType => "the attribute is no media type",
            Self::Time => "the attribute is no moment as RFC 3339 writes one",
            Self::Data => "the data is not of its media type",
            Self::BothData => "the event holds its data twice",
            Self::Base64 => "the data is not base64",
            Self::Charset => "the data is in a character encoding that is not written",
        })
    }
}

/// Why an event was not read or not made, the attribute it is about where
/// it is about one, and in a batch which event.
///
/// It names an attribute and never says its value.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Error {
    kind: Kind,
    attribute: Option<String>,
    event: Option<usize>,
}

impl Error {
    /// The error of `kind`, about no attribute.
    pub(crate) const fn new(kind: Kind) -> Self {
        Self {
            kind,
            attribute: None,
            event: None,
        }
    }

    /// The error of `kind`, about the attribute `name`, which is one of the
    /// specification's or an extension's whose name was held to its rule.
    pub(crate) fn about(kind: Kind, name: &str) -> Self {
        Self {
            attribute: Some(name.to_owned()),
            ..Self::new(kind)
        }
    }

    /// The same error, of the event at `place` in a batch.
    pub(crate) fn of_event(self, place: usize) -> Self {
        Self {
            event: Some(place),
            ..self
        }
    }

    /// What is wrong.
    #[must_use]
    pub const fn reason(&self) -> Kind {
        self.kind
    }

    /// What is wrong, in `snake_case`: the [`name`](Kind::name) of the
    /// [`reason`](Self::reason), the same in every language.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.kind.name()
    }

    /// The name of the attribute it is about, or `data` or `data_base64`
    /// where it is about the data. Nothing where it is about the document or
    /// the message, or about a name that is none: that is the producer's
    /// text, and not repeated.
    #[must_use]
    pub fn attribute(&self) -> Option<&str> {
        self.attribute.as_deref()
    }

    /// The place in its batch of the event it is about, the first being 0,
    /// where a batch was read.
    #[must_use]
    pub const fn event(&self) -> Option<usize> {
        self.event
    }
}

/// `event 2: time: the attribute is no moment as RFC 3339 writes one`.
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(event) = self.event {
            write!(f, "event {event}: ")?;
        }
        if let Some(attribute) = &self.attribute {
            write!(f, "{attribute}: ")?;
        }
        self.kind.fmt(f)
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_error_says_which_event_and_which_attribute() {
        let bare = Error::new(Kind::Json);
        assert_eq!(bare.to_string(), "the document is not JSON");
        assert_eq!((bare.attribute(), bare.event()), (None, None));
        assert_eq!((bare.kind(), bare.reason()), ("json", Kind::Json));

        let about = Error::about(Kind::Time, "time").of_event(2);
        assert_eq!(
            about.to_string(),
            "event 2: time: the attribute is no moment as RFC 3339 writes one"
        );
        assert_eq!((about.attribute(), about.event()), (Some("time"), Some(2)));
        let boxed: Box<dyn std::error::Error> = Box::new(about);
        assert!(boxed.to_string().starts_with("event 2: "));
    }

    #[test]
    fn no_two_kinds_share_a_name_or_their_words() {
        let mut names: Vec<_> = Kind::ALL.map(Kind::name).to_vec();
        let mut words: Vec<_> = Kind::ALL.iter().map(ToString::to_string).collect();
        names.sort_unstable();
        names.dedup();
        words.sort_unstable();
        words.dedup();
        assert_eq!((names.len(), words.len()), (23, 23));
    }
}
