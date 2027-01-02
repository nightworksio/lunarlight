//! `Lunarlight\CloudEvents\Event` and the `Data` it carries.

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::convert::IntoZval;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ClassRef, ZendHashTable, Zval};
use lunarlight_cloudevents as crated;

use super::{CloudEventError, DataKind, Limits};
use crate::failure;
use crate::number::whole;
use crate::php::string;
use crate::refusal::{self, Refusal};

/// What an event is about: a value of JSON, a text or bytes, shown by its
/// kind and its length alone. Only an event hands one over.
#[php_class]
#[php(name = "Lunarlight\\CloudEvents\\Data")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Data(crated::Data);

#[php_impl]
impl Data {
    /// What it is.
    #[php(getter)]
    pub fn get_kind(&self) -> DataKind {
        match self.0 {
            crated::Data::Json(_) => DataKind::Json,
            crated::Data::Text(_) => DataKind::Text,
            crated::Data::Bytes(_) => DataKind::Bytes,
        }
    }

    /// How many bytes it is.
    #[php(getter)]
    pub fn get_length(&self) -> i64 {
        whole(self.0.as_bytes().len())
    }

    /// The text of a value of JSON, as its producer wrote it, or of a text,
    /// and `null` for bytes.
    pub fn text(&self) -> Option<String> {
        match &self.0 {
            crated::Data::Json(text) | crated::Data::Text(text) => Some(text.clone()),
            crated::Data::Bytes(_) => None,
        }
    }

    /// Its bytes, a text's in UTF-8.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the string.
    pub fn bytes(&self) -> Result<Zval, PhpException> {
        string(self.0.as_bytes().to_vec())
    }
}

/// An event of CloudEvents 1.0, each of its attributes held to the
/// specification's rule for it, so an event there is can be written. It
/// shows its id and its type, and everything else is behind a method.
#[php_class]
#[php(name = "Lunarlight\\CloudEvents\\Event")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[derive(Clone)]
pub struct Event(pub(super) crated::Event);

#[php_impl]
impl Event {
    /// The version of the specification an event is written as.
    const SPEC_VERSION: &str = crated::SPEC_VERSION;

    /// The event `id` of `source`, of the type `type`: what tells it from
    /// every other event of its source, a reference to a URI that says where
    /// it happened, and what happened.
    ///
    /// # Errors
    ///
    /// A `CloudEventError` where one is empty or not to its rule.
    #[php(sensitive(source))]
    pub fn __construct(id: &str, source: &str, r#type: &str) -> Result<Self, PhpException> {
        made(crated::Event::new(id, source, r#type))
    }

    /// The event `document` writes in JSON, read within `limits` or the
    /// crate's own.
    ///
    /// # Errors
    ///
    /// A `CloudEventError` where it is not JSON, not an event, or past a
    /// limit.
    #[php(sensitive(document))]
    pub fn from_json(
        document: BinarySlice<u8>,
        limits: Option<&Limits>,
    ) -> Result<Self, PhpException> {
        made(crated::Event::from_json(
            document.into(),
            &Limits::or_own(limits),
        ))
    }

    /// The events of the batch `document` writes in JSON, in their order,
    /// read whole or not at all.
    ///
    /// # Errors
    ///
    /// As `fromJson()`, the refusal naming the place of its event.
    #[php(sensitive(document))]
    pub fn batch_from_json(
        document: BinarySlice<u8>,
        limits: Option<&Limits>,
    ) -> Result<Vec<Self>, PhpException> {
        crated::Event::batch_from_json(document.into(), &Limits::or_own(limits))
            .map(|events| events.into_iter().map(Self).collect())
            .map_err(CloudEventError::thrown)
    }

    /// What is answered for each event of the batch `document` writes in
    /// JSON, in their order: the `Event`, or the `CloudEventError` that says
    /// why it is none, which is answered and not thrown. One that is none
    /// costs no other.
    ///
    /// # Errors
    ///
    /// A `CloudEventError` where there is no batch to read events from: the
    /// document is too large, no JSON around its events or no array, or has
    /// more events than the limits allow.
    #[php(sensitive(document))]
    pub fn each_of_batch(
        document: BinarySlice<u8>,
        limits: Option<&Limits>,
    ) -> Result<Zval, PhpException> {
        let read = crated::Event::each_of_batch(document.into(), &Limits::or_own(limits))
            .map_err(CloudEventError::thrown)?;
        let mut answered = ZendHashTable::new();
        for event in read {
            let event = match event {
                Ok(event) => Self(event).into_zval(false)?,
                Err(error) => refusal::object::<CloudEventError>(Some(error))?,
            };
            answered.push(event)?;
        }
        Ok(answered.into_zval(false)?)
    }

    /// The event as a JSON document, compact.
    pub fn to_json(&self) -> String {
        self.0.to_json()
    }

    /// `events` as the JSON document of a batch.
    ///
    /// # Errors
    ///
    /// A `TypeError` where a member is no `Event`.
    pub fn batch_to_json(events: &ZendHashTable) -> Result<String, PhpException> {
        Ok(crated::Event::batch_to_json(&events_of(events)?))
    }

    /// The same event, about `subject`.
    ///
    /// # Errors
    ///
    /// A `CloudEventError` where it is empty or holds a character none may.
    #[php(sensitive(subject))]
    pub fn with_subject(&self, subject: &str) -> Result<Self, PhpException> {
        made(self.0.clone().with_subject(subject))
    }

    /// The same event, at `time`, written as RFC 3339 writes a moment.
    ///
    /// # Errors
    ///
    /// A `CloudEventError` where it is no such moment.
    pub fn with_time(&self, time: &str) -> Result<Self, PhpException> {
        made(self.0.clone().with_time(time))
    }

    /// The same event, its data as the schema at the URI `schema` has it.
    ///
    /// # Errors
    ///
    /// A `CloudEventError` where it is no absolute URI, or has a fragment.
    #[php(sensitive(schema))]
    pub fn with_schema(&self, schema: &str) -> Result<Self, PhpException> {
        made(self.0.clone().with_schema(schema))
    }

    /// The same event, whose extension `name` is `value`, a boolean, an
    /// integer or a text.
    ///
    /// # Errors
    ///
    /// A `CloudEventError` where `name` is no extension's or `value` holds a
    /// character none may, a `ValueError` where it is an integer that 32
    /// bits do not hold, and a `TypeError` where it is of another type.
    #[php(sensitive(value))]
    pub fn with_extension(&self, name: &str, value: &Zval) -> Result<Self, PhpException> {
        made(self.0.clone().with_extension(name, scalar(value)?))
    }

    /// The same event, whose data is the value of JSON `json` writes, passed
    /// on byte for byte, of the media type `media` or of none, which is
    /// JSON's.
    ///
    /// # Errors
    ///
    /// A `CloudEventError` where `json` is not JSON, writes a name twice or
    /// nests too deep, or `media` is not JSON's.
    #[php(sensitive(json))]
    pub fn with_json(&self, json: &str, media: Option<&str>) -> Result<Self, PhpException> {
        // The application holds the text already, so no length bounds it.
        let limits = crated::Limits::new().bytes(usize::MAX);
        made(self.0.clone().with_json(media, json, &limits))
    }

    /// The same event, whose data is `text`, of the media type `media`.
    ///
    /// # Errors
    ///
    /// A `CloudEventError` where `media` is no media type, or is JSON's.
    #[php(sensitive(text))]
    pub fn with_text(&self, text: &str, media: &str) -> Result<Self, PhpException> {
        made(self.0.clone().with_text(media, text))
    }

    /// The same event, whose data is `bytes`, of the media type `media`
    /// where it is given.
    ///
    /// # Errors
    ///
    /// A `CloudEventError` where `media` is no media type.
    #[php(sensitive(bytes))]
    pub fn with_bytes(
        &self,
        bytes: BinarySlice<u8>,
        media: Option<&str>,
    ) -> Result<Self, PhpException> {
        let bytes: &[u8] = bytes.into();
        made(self.0.clone().with_bytes(media, bytes))
    }

    /// The same event with no data, and with the media type `media` where it
    /// is given.
    ///
    /// # Errors
    ///
    /// A `CloudEventError` where `media` is no media type.
    pub fn without_data(&self, media: Option<&str>) -> Result<Self, PhpException> {
        made(self.0.clone().without_data(media))
    }

    /// What tells it from every other event of its source.
    #[php(getter)]
    pub fn get_id(&self) -> String {
        self.0.id().to_owned()
    }

    /// What happened.
    #[php(getter)]
    pub fn get_type(&self) -> String {
        self.0.event_type().to_owned()
    }

    /// Where it happened: a reference to a URI.
    pub fn source(&self) -> String {
        self.0.source().to_owned()
    }

    /// The media type of its data, or `null` where it says none: data that
    /// is JSON is then `application/json`.
    pub fn content_type(&self) -> Option<String> {
        self.0.content_type().map(str::to_owned)
    }

    /// The schema its data is as, or `null`.
    pub fn schema(&self) -> Option<String> {
        self.0.schema().map(str::to_owned)
    }

    /// The thing of its source it is about, or `null`.
    pub fn subject(&self) -> Option<String> {
        self.0.subject().map(str::to_owned)
    }

    /// When it happened, as its producer wrote it, or `null`.
    pub fn time(&self) -> Option<String> {
        self.0.time().map(str::to_owned)
    }

    /// The extension `name`, or `null` where it has none of that name.
    ///
    /// # Errors
    ///
    /// None in practice: memory for a text.
    pub fn extension(&self, name: &str) -> Result<Zval, PhpException> {
        self.0
            .extension(name)
            .map_or_else(|| Ok(Zval::null()), written)
    }

    /// Each extension, `[$name, $value]`, in the order of their names, one
    /// nobody here knows among them.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the list.
    pub fn extensions(&self) -> Result<Zval, PhpException> {
        let mut extensions = ZendHashTable::new();
        for (name, value) in self.0.extensions() {
            let mut pair = ZendHashTable::new();
            pair.push(name)?;
            pair.push(written(value)?)?;
            extensions.push(pair.into_zval(false)?)?;
        }
        Ok(extensions.into_zval(false)?)
    }

    /// Its data, or `null` where it has none.
    pub fn data(&self) -> Option<Data> {
        self.0.data().cloned().map(Data)
    }
}

/// The event the crate `made`, or its refusal, to be thrown.
fn made(made: Result<crated::Event, crated::Error>) -> Result<Event, PhpException> {
    made.map(Event).map_err(CloudEventError::thrown)
}

/// The events `given` lists.
///
/// # Errors
///
/// A `TypeError` where a member is no `Event`.
pub(super) fn events_of(given: &ZendHashTable) -> Result<Vec<crated::Event>, PhpException> {
    given
        .values()
        .map(|event| {
            event
                .extract::<ClassRef<Event>>()
                .map(|event| event.0.clone())
                .ok_or_else(|| failure::type_error("a list of events was expected"))
        })
        .collect()
}

/// The value of an extension PHP hands over as `value`.
///
/// # Errors
///
/// A `ValueError` where it is an integer that 32 bits do not hold, and a
/// `TypeError` where it is no boolean, integer or text.
fn scalar(value: &Zval) -> Result<crated::Value, PhpException> {
    if let Some(boolean) = value.bool() {
        return Ok(boolean.into());
    }
    if let Some(whole) = value.long() {
        let whole = i32::try_from(whole)
            .map_err(|_| failure::value_error("an integer of an extension is one of 32 bits"))?;
        return Ok(whole.into());
    }
    value
        .str()
        .map(crated::Value::from)
        .ok_or_else(|| failure::type_error("an extension is a bool, an int or a text of UTF-8"))
}

/// `value`, as PHP's.
///
/// # Errors
///
/// None in practice: memory for a text.
fn written(value: &crated::Value) -> Result<Zval, PhpException> {
    let mut answer = Zval::new();
    match value {
        crated::Value::Boolean(boolean) => answer.set_bool(*boolean),
        crated::Value::Integer(whole) => answer.set_long(i64::from(*whole)),
        crated::Value::Text(text) => answer.set_string(text, false)?,
    }
    Ok(answer)
}
