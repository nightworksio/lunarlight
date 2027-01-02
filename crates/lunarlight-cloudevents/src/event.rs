//! An event: its attributes, each held to its type as it is given, and its
//! data.

use std::collections::BTreeMap;
use std::fmt;

use jiff::Timestamp;
use lunarlight_http::MediaType;
use lunarlight_http::trace_context::{SpanContext, TRACEPARENT, TRACESTATE};
use lunarlight_json::parse_unique;

use crate::value::{self, Value};
use crate::{Error, Kind, Limits};

/// The one version of the specification this crate reads and writes, as
/// `specversion` says it.
pub const SPEC_VERSION: &str = "1.0";

/// The attribute that says the version, which an event here has by being
/// one.
pub(crate) const VERSION: &str = "specversion";

/// The attributes the specification defines beside the version.
pub(crate) const ID: &str = "id";
pub(crate) const SOURCE: &str = "source";
pub(crate) const TYPE: &str = "type";
pub(crate) const CONTENT_TYPE: &str = "datacontenttype";
pub(crate) const SCHEMA: &str = "dataschema";
pub(crate) const SUBJECT: &str = "subject";
pub(crate) const TIME: &str = "time";

/// The member a document holds the data in, which names no attribute.
pub(crate) const DATA: &str = "data";

/// Every name no extension takes.
const TAKEN: [&str; 9] = [
    VERSION,
    ID,
    SOURCE,
    TYPE,
    CONTENT_TYPE,
    SCHEMA,
    SUBJECT,
    TIME,
    DATA,
];

/// What an event is about, by its producer's word for it.
#[derive(Clone, PartialEq, Eq)]
pub enum Data {
    /// A value of JSON, as the text that writes it: every byte as its
    /// producer wrote it, so a number no double holds and the order of an
    /// object's members come through a hop unchanged.
    Json(String),
    /// A text of another media type, such as an XML document.
    Text(String),
    /// Bytes, which a document in JSON holds as base64.
    Bytes(Vec<u8>),
}

impl Data {
    /// The bytes of the data, as the body of a message carries them.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        match self {
            Self::Json(text) | Self::Text(text) => text.as_bytes(),
            Self::Bytes(bytes) => bytes,
        }
    }
}

/// Its kind and its length: the data is the application's own, and may be
/// or hold a credential.
impl fmt::Debug for Data {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let kind = match self {
            Self::Json(_) => "Json",
            Self::Text(_) => "Text",
            Self::Bytes(_) => "Bytes",
        };
        write!(f, "{kind}({} bytes)", self.as_bytes().len())
    }
}

/// An event of CloudEvents 1.0: what happened, as its required `id`,
/// `source` and `type` say it, its optional attributes, the extensions its
/// producer gave it, and its data.
///
/// Each attribute is held to the specification's rule for it where it is
/// given, so an event there is can be written, in either form.
///
/// ```
/// use lunarlight_cloudevents::{Event, Limits};
///
/// let event = Event::new("7f3a", "/orders", "com.example.order.placed")?
///     .with_subject("order-7")?
///     .with_time("2026-12-26T09:30:00Z")?
///     .with_extension("tenant", "acme")?
///     .with_json(None, r#"{"total":1250}"#, &Limits::new())?;
/// assert_eq!(
///     event.to_json(),
///     concat!(
///         r#"{"specversion":"1.0","id":"7f3a","source":"/orders","#,
///         r#""type":"com.example.order.placed","subject":"order-7","#,
///         r#""time":"2026-12-26T09:30:00Z","tenant":"acme","data":{"total":1250}}"#,
///     )
/// );
/// # Ok::<(), lunarlight_cloudevents::Error>(())
/// ```
#[derive(Clone, PartialEq, Eq)]
pub struct Event {
    id: String,
    source: String,
    named: String,
    content_type: Option<String>,
    schema: Option<String>,
    subject: Option<String>,
    time: Option<String>,
    extensions: BTreeMap<String, Value>,
    data: Option<Data>,
}

impl Event {
    /// The event `id` of `source`, of the type `event_type`: a text that
    /// tells it from every other event of its source, a reference to a URI
    /// that says where it happened, and what happened, by a name that starts
    /// with a domain of whoever defines it, as `com.example.order.placed`.
    ///
    /// # Errors
    ///
    /// An [`Error`] that names the attribute: [`Kind::Empty`],
    /// [`Kind::Characters`], or [`Kind::Uri`] for a source that is no
    /// reference.
    pub fn new(id: &str, source: &str, event_type: &str) -> Result<Self, Error> {
        let id = written(ID, id)?;
        let source = written(SOURCE, source)?;
        value::referenced(SOURCE, &source)?;
        Ok(Self {
            id,
            source,
            named: written(TYPE, event_type)?,
            content_type: None,
            schema: None,
            subject: None,
            time: None,
            extensions: BTreeMap::new(),
            data: None,
        })
    }

    /// The same event, about `subject`: which thing of its source, such as
    /// the name of a file.
    ///
    /// # Errors
    ///
    /// An [`Error`] of [`Kind::Empty`] or [`Kind::Characters`].
    pub fn with_subject(mut self, subject: &str) -> Result<Self, Error> {
        self.subject = Some(written(SUBJECT, subject)?);
        Ok(self)
    }

    /// The same event, which happened at `time`, a moment as RFC 3339
    /// writes one. It is kept as it is written, its offset with it.
    ///
    /// # Errors
    ///
    /// An [`Error`] of [`Kind::Empty`], [`Kind::Characters`] or
    /// [`Kind::Time`].
    pub fn with_time(mut self, time: &str) -> Result<Self, Error> {
        let time = written(TIME, time)?;
        value::timed(TIME, &time)?;
        self.time = Some(time);
        Ok(self)
    }

    /// The same event, which happened at the moment `at`, written in UTC.
    ///
    /// # Errors
    ///
    /// An [`Error`] of [`Kind::Time`] for a moment before the year 0, which
    /// RFC 3339 has no way to write.
    pub fn at(self, at: Timestamp) -> Result<Self, Error> {
        self.with_time(&at.to_string())
    }

    /// The same event, whose data is as the schema at `schema` says: an
    /// absolute URI, which has a scheme and no fragment.
    ///
    /// # Errors
    ///
    /// An [`Error`] of [`Kind::Empty`], [`Kind::Characters`] or
    /// [`Kind::Uri`].
    pub fn with_schema(mut self, schema: &str) -> Result<Self, Error> {
        let schema = written(SCHEMA, schema)?;
        value::absolute(SCHEMA, &schema)?;
        self.schema = Some(schema);
        Ok(self)
    }

    /// The same event with the extension `name`, in place of any it had of
    /// that name.
    ///
    /// # Errors
    ///
    /// An [`Error`] of [`Kind::Name`], where the name is not of lower-case
    /// letters and digits or is an attribute of the specification's own, and
    /// of [`Kind::Characters`] where a text holds a character none may.
    pub fn with_extension(mut self, name: &str, value: impl Into<Value>) -> Result<Self, Error> {
        value::named(name)?;
        if TAKEN.contains(&name) {
            return Err(Error::about(Kind::Name, name));
        }
        let value = value.into();
        if let Value::Text(text) = &value {
            value::spelled(name, text)?;
        }
        self.extensions.insert(name.to_owned(), value);
        Ok(self)
    }

    /// The same event, carrying the context of the span it was made in, as
    /// the distributed tracing extension of CloudEvents has it: a
    /// `traceparent`, and a `tracestate` where the context holds one, each
    /// in place of any it carried.
    ///
    /// The extension is of the trace an event started in. A message that
    /// carries the event over HTTP has the same headers for its own hop,
    /// which are another span's.
    #[must_use]
    pub fn with_trace(mut self, context: &SpanContext) -> Self {
        self.extensions
            .insert(TRACEPARENT.to_owned(), context.traceparent().into());
        if context.state().is_empty() {
            self.extensions.remove(TRACESTATE);
        } else {
            self.extensions
                .insert(TRACESTATE.to_owned(), context.state().to_string().into());
        }
        self
    }

    /// The same event with the value of JSON `text` writes as its data, of
    /// the media type `media`, or of none, which means `application/json`.
    ///
    /// # Errors
    ///
    /// An [`Error`] of [`Kind::MediaType`] where `media` is none, of
    /// [`Kind::Data`] where it is one of something else than JSON or `text`
    /// is no JSON, and of [`Kind::Repeated`], [`Kind::TooLarge`] or
    /// [`Kind::TooDeep`] where `text` names a member twice or passes
    /// `limits`.
    pub fn with_json(
        mut self,
        media: Option<&str>,
        text: &str,
        limits: &Limits,
    ) -> Result<Self, Error> {
        let media = media.map(media_type).transpose()?;
        if !is_json(media.as_deref()) {
            return Err(Error::about(Kind::Data, DATA));
        }
        self.data = Some(json_text(text, limits)?);
        self.content_type = media;
        Ok(self)
    }

    /// The same event with `text` as its data, of the media type `media`,
    /// which is not JSON's.
    ///
    /// # Errors
    ///
    /// An [`Error`] of [`Kind::MediaType`] where `media` is none, and of
    /// [`Kind::Data`] where it is JSON's: what is JSON is given to
    /// [`with_json`](Self::with_json), so that a text is never taken for the
    /// value it writes, or the other way about.
    pub fn with_text(mut self, media: &str, text: impl Into<String>) -> Result<Self, Error> {
        let media = Some(media_type(media)?);
        if is_json(media.as_deref()) {
            return Err(Error::about(Kind::Data, DATA));
        }
        self.data = Some(Data::Text(text.into()));
        self.content_type = media;
        Ok(self)
    }

    /// The same event with `bytes` as its data, of the media type `media`
    /// where they are of one.
    ///
    /// # Errors
    ///
    /// An [`Error`] of [`Kind::MediaType`] where `media` is none.
    pub fn with_bytes(
        mut self,
        media: Option<&str>,
        bytes: impl Into<Vec<u8>>,
    ) -> Result<Self, Error> {
        self.content_type = media.map(media_type).transpose()?;
        self.data = Some(Data::Bytes(bytes.into()));
        Ok(self)
    }

    /// The same event without data, of the media type `media` where one is
    /// said all the same.
    ///
    /// # Errors
    ///
    /// An [`Error`] of [`Kind::MediaType`] where `media` is none.
    pub fn without_data(mut self, media: Option<&str>) -> Result<Self, Error> {
        self.content_type = media.map(media_type).transpose()?;
        self.data = None;
        Ok(self)
    }

    /// What tells it from every other event of its source. Two events of
    /// one source and one id are the same event, sent twice.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Where it happened: a reference to a URI.
    #[must_use]
    pub fn source(&self) -> &str {
        &self.source
    }

    /// What happened: its `type`.
    #[must_use]
    pub fn event_type(&self) -> &str {
        &self.named
    }

    /// The media type of its data, `datacontenttype`, where it says one. An
    /// event read from JSON that says none has data of `application/json`.
    #[must_use]
    pub fn content_type(&self) -> Option<&str> {
        self.content_type.as_deref()
    }

    /// The schema its data is as, `dataschema`.
    #[must_use]
    pub fn schema(&self) -> Option<&str> {
        self.schema.as_deref()
    }

    /// The thing of its source it is about.
    #[must_use]
    pub fn subject(&self) -> Option<&str> {
        self.subject.as_deref()
    }

    /// When it happened, as RFC 3339 writes it and as its producer wrote
    /// it.
    #[must_use]
    pub fn time(&self) -> Option<&str> {
        self.time.as_deref()
    }

    /// When it happened, as a moment, where one can be told: a leap second
    /// is read as the second before it.
    #[must_use]
    pub fn moment(&self) -> Option<Timestamp> {
        value::moment(self.time()?)
    }

    /// The extension `name`.
    #[must_use]
    pub fn extension(&self, name: &str) -> Option<&Value> {
        self.extensions.get(name)
    }

    /// Every extension, in the order of its names' bytes, one nobody here
    /// knows among them: an event is passed on whole.
    pub fn extensions(&self) -> impl Iterator<Item = (&str, &Value)> {
        self.extensions
            .iter()
            .map(|(name, value)| (name.as_str(), value))
    }

    /// Its data, where it has any.
    #[must_use]
    pub const fn data(&self) -> Option<&Data> {
        self.data.as_ref()
    }

    /// The context of the span it was made in, as the distributed tracing
    /// extension carries it. Nothing where it carries none or one that
    /// cannot be read, as W3C Trace Context has a service then begin a trace
    /// of its own; a `tracestate` that cannot be read is passed over.
    #[must_use]
    pub fn trace(&self) -> Option<SpanContext> {
        SpanContext::received([TRACEPARENT, TRACESTATE].into_iter().filter_map(|name| {
            let Value::Text(text) = self.extension(name)? else {
                return None;
            };
            Some((name, text))
        }))
    }

    /// Every attribute but the version, in the order a document and a
    /// message write them: the specification's own, and then the extensions
    /// by name.
    pub(crate) fn attributes(&self) -> impl Iterator<Item = (&str, Value)> {
        let own = [
            (ID, Some(self.id.as_str())),
            (SOURCE, Some(self.source.as_str())),
            (TYPE, Some(self.named.as_str())),
            (CONTENT_TYPE, self.content_type()),
            (SCHEMA, self.schema()),
            (SUBJECT, self.subject()),
            (TIME, self.time()),
        ];
        own.into_iter()
            .filter_map(|(name, text)| Some((name, Value::from(text?))))
            .chain(self.extensions().map(|(name, value)| (name, value.clone())))
    }

    /// The event whose attributes are `held`, each by its name, which is
    /// held to be one, and whose data `data` reads for the media type it is
    /// handed. An attribute is told of in the order of the specification.
    pub(crate) fn assembled(
        mut held: BTreeMap<String, Value>,
        limits: &Limits,
        data: impl FnOnce(Option<&str>) -> Result<Option<Data>, Error>,
    ) -> Result<Self, Error> {
        if required(&mut held, VERSION)? != SPEC_VERSION {
            return Err(Error::about(Kind::SpecVersion, VERSION));
        }
        let id = required(&mut held, ID)?;
        let source = required(&mut held, SOURCE)?;
        let event_type = required(&mut held, TYPE)?;
        let mut event = Self::new(&id, &source, &event_type)?;
        event.content_type = optional(&mut held, CONTENT_TYPE)?
            .map(|media| media_type(&media))
            .transpose()?;
        if let Some(schema) = optional(&mut held, SCHEMA)? {
            event = event.with_schema(&schema)?;
        }
        if let Some(subject) = optional(&mut held, SUBJECT)? {
            event = event.with_subject(&subject)?;
        }
        if let Some(time) = optional(&mut held, TIME)? {
            event = event.with_time(&time)?;
        }
        if held.len() > limits.most_extensions() {
            return Err(Error::new(Kind::TooManyExtensions));
        }
        for (name, value) in held {
            event = event.with_extension(&name, value)?;
        }
        event.data = data(event.content_type())?;
        Ok(event)
    }
}

/// Its id and its type, the names of its other attributes, and what kind of
/// data it has and how long: a source and an extension may hold a login or
/// a signed address, and the data anything.
impl fmt::Debug for Event {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let others: Vec<&str> = self
            .attributes()
            .map(|(name, _)| name)
            .filter(|name| ![ID, TYPE].contains(name))
            .collect();
        f.debug_struct("Event")
            .field(ID, &self.id)
            .field(TYPE, &self.named)
            .field("attributes", &others)
            .field(DATA, &self.data)
            .finish_non_exhaustive()
    }
}

/// `text`, the value of the attribute `name`, held to be there and to hold
/// what a text may.
fn written(name: &str, text: &str) -> Result<String, Error> {
    if text.is_empty() {
        return Err(Error::about(Kind::Empty, name));
    }
    value::spelled(name, text)?;
    Ok(text.to_owned())
}

/// The text of the attribute `name`, taken out of `held`.
fn optional(held: &mut BTreeMap<String, Value>, name: &str) -> Result<Option<String>, Error> {
    match held.remove(name) {
        None => Ok(None),
        Some(Value::Text(text)) => Ok(Some(text)),
        Some(Value::Boolean(_) | Value::Integer(_)) => Err(Error::about(Kind::Type, name)),
    }
}

/// The text of the attribute `name`, taken out of `held`, where every event
/// has one.
fn required(held: &mut BTreeMap<String, Value>, name: &str) -> Result<String, Error> {
    optional(held, name)?.ok_or_else(|| Error::about(Kind::Missing, name))
}

/// `media`, held to be a media type that a header can carry as it is: in
/// ASCII, with no space around it.
fn media_type(media: &str) -> Result<String, Error> {
    let media = written(CONTENT_TYPE, media)?;
    let bare = !media.starts_with(' ') && !media.ends_with(' ');
    if bare && media.is_ascii() && MediaType::parse(&media).is_some() {
        Ok(media)
    } else {
        Err(Error::about(Kind::MediaType, CONTENT_TYPE))
    }
}

/// Whether data of the media type `media` is a value of JSON, as the JSON
/// format tells it: of any type whose subtype is `json` or ends in `+json`,
/// and where no type is said.
pub(crate) fn is_json(media: Option<&str>) -> bool {
    media.is_none_or(|media| {
        MediaType::parse(media)
            .is_some_and(|media| media.subtype() == "json" || media.suffix() == Some("json"))
    })
}

/// The value of JSON that `text` writes, as data: its own bytes, without
/// the space around it.
pub(crate) fn json_text(text: &str, limits: &Limits) -> Result<Data, Error> {
    let document = parse_unique(text, &limits.json()).map_err(|error| {
        let kind = unread(error.reason());
        Error::about(if kind == Kind::Json { Kind::Data } else { kind }, DATA)
    })?;
    Ok(Data::Json(document.root().raw().to_owned()))
}

/// Why a document is not read, of the reasons a reader of JSON gives.
pub(crate) const fn unread(kind: lunarlight_json::Kind) -> Kind {
    match kind {
        lunarlight_json::Kind::TooLarge { .. } => Kind::TooLarge,
        lunarlight_json::Kind::TooDeep { .. } => Kind::TooDeep,
        lunarlight_json::Kind::Repeated => Kind::Repeated,
        // Of an event read by itself: what is no object is none.
        lunarlight_json::Kind::NotAnObject => Kind::NotAnEvent,
        _ => Kind::Json,
    }
}

#[cfg(test)]
mod tests;
