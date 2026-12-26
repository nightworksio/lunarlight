//! `Lunarlight\CloudEvents\Message` and `Received`: events over HTTP.

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use lunarlight_cloudevents as crated;

use super::event::events_of;
use super::{CloudEventError, Event, Limits, Mode};
use crate::http::refusal::Refusal;
use crate::http::{Headers, Request, held};
use crate::php::string;

/// The headers and the body that carry events, for a request or a response
/// alike.
#[php_class]
#[php(name = "Lunarlight\\CloudEvents\\Message")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Message(crated::Message);

#[php_impl]
impl Message {
    /// The media type of one event in JSON.
    const EVENT_JSON: &str = crated::EVENT_JSON;
    /// The media type of a batch of events in JSON.
    const BATCH_JSON: &str = crated::BATCH_JSON;
    /// What the header of an attribute starts with.
    const HEADER_PREFIX: &str = crated::HEADER_PREFIX;

    /// `event` in the binary mode: its attributes in headers, its data the
    /// body.
    ///
    /// # Errors
    ///
    /// A `CloudEventError` of `Reason::Mode` where the media type of its
    /// data is an event format's, which would be read as the event, and of
    /// `Reason::Charset` where its data is a text whose media type names a
    /// character encoding other than UTF-8.
    pub fn binary(event: &Event) -> Result<Self, PhpException> {
        crated::Message::binary(&event.0)
            .map(Self)
            .map_err(CloudEventError::thrown)
    }

    /// `event` in the structured mode: the document it writes in the body.
    pub fn structured(event: &Event) -> Self {
        Self(crated::Message::structured(&event.0))
    }

    /// `events` in the batched mode, which is sent only to a receiver that
    /// asked for batches.
    ///
    /// # Errors
    ///
    /// A `TypeError` where a member is no `Event`.
    pub fn batched(events: &ZendHashTable) -> Result<Self, PhpException> {
        Ok(Self(crated::Message::batched(&events_of(events)?)))
    }

    /// Its headers: the media type of the body, and in the binary mode each
    /// attribute.
    pub fn headers(&self) -> Headers {
        Headers(self.0.headers.clone())
    }

    /// Its body.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the string.
    pub fn body(&self) -> Result<Zval, PhpException> {
        string(self.0.body.clone())
    }

    /// `request` carrying the message: its body, and each of its headers in
    /// place of any the request had of that name. The request shows the body
    /// by its length alone.
    ///
    /// # Errors
    ///
    /// None in practice: a request is made with its constructor.
    pub fn onto(&self, request: &Request) -> Result<Request, PhpException> {
        let request = held(request.0.as_ref())?.clone();
        Ok(Request(Some(self.0.clone().onto(request))))
    }
}

/// What a message carried: the mode it was in, and its events. Only the
/// extension makes one.
#[php_class]
#[php(name = "Lunarlight\\CloudEvents\\Received")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Received(crated::Received);

#[php_impl]
impl Received {
    /// The events of the message whose headers are `headers` and whose body
    /// is `body`, a request's or a response's, in whichever mode it is, read
    /// within `limits` or the crate's own. A header that is no event's is
    /// passed over.
    ///
    /// # Errors
    ///
    /// A `CloudEventError` where they are no event of CloudEvents 1.0, or
    /// past a limit.
    #[php(sensitive(body))]
    pub fn read(
        headers: &Headers,
        body: BinarySlice<u8>,
        limits: Option<&Limits>,
    ) -> Result<Self, PhpException> {
        crated::Received::read(&headers.0, body.into(), &Limits::or_own(limits))
            .map(Self)
            .map_err(CloudEventError::thrown)
    }

    /// The mode the message was in.
    #[php(getter)]
    pub fn get_mode(&self) -> Mode {
        Mode::of_read(self.0.mode)
    }

    /// The events, in their order: one, unless they came as a batch.
    pub fn events(&self) -> Vec<Event> {
        self.0.events.iter().cloned().map(Event).collect()
    }
}
