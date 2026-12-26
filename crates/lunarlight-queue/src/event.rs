//! What a queue's messages say of themselves as events of CloudEvents 1.0,
//! and an event as a queue reads one.

use lunarlight_cloudevents::{Data, Error as EventError, Event, Limits};
use lunarlight_crypto::Hash;
use lunarlight_encoding::encode_hex;

use crate::message::{Message, Unreadable, read};
use crate::name::MessageId;

/// The most bytes of a message written as JSON: a mebibyte, which is as
/// much as any host's queue carries. Workers Queues carry an eighth of it.
pub const MOST_MESSAGE_BYTES: usize = 1024 * 1024;

/// The most arrays and objects a message holds open at once.
const MOST_DEPTH: usize = 128;

/// What a message is held to as it is sent.
const WRITTEN: Limits = Limits::new().bytes(MOST_MESSAGE_BYTES).depth(MOST_DEPTH);

/// What an event is held to as it is read: the largest message that is
/// sent, and as much again for its attributes, so that nothing sent is
/// refused for its size; and the depth of a message and the event around
/// it.
const READ: Limits = Limits::new()
    .bytes(MOST_MESSAGE_BYTES * 2)
    .depth(MOST_DEPTH + 1);

/// What each message of a queue says of itself, as an event of
/// CloudEvents 1.0: where it is from, its `source`, and what it says
/// happened or asks for, its `type`.
///
/// The application names both, once for each queue: another system that
/// reads the queue, or writes to it, knows a message by them, so they are
/// a part of its contract and never made up from the name of a Rust type.
/// CloudEvents asks that a source is a URI or a reference to one, and that
/// a type begins with a domain of whoever defines it.
///
/// ```
/// use lunarlight_queue::Envelope;
///
/// let placed = Envelope::new("https://shop.example/orders", "example.shop.order.placed")?;
/// assert_eq!(placed.source(), "https://shop.example/orders");
/// assert!(placed.takes("example.shop.order.placed"));
/// assert!(!placed.takes("example.shop.order.sent"));
/// # Ok::<(), lunarlight_queue::EventError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Envelope {
    source: String,
    named: String,
    also: Vec<String>,
}

impl Envelope {
    /// The events of `source` of the type `event_type`.
    ///
    /// # Errors
    ///
    /// [`EventError`] where either is empty or holds a character none may,
    /// or `source` is no reference to a URI, naming which.
    pub fn new(source: &str, event_type: &str) -> Result<Self, EventError> {
        // An event of the two is made to hold each to its rule. Its id
        // stands for any message's.
        Event::new("0", source, event_type).map(|_| Self {
            source: source.to_owned(),
            named: event_type.to_owned(),
            also: Vec::new(),
        })
    }

    /// The same, a consumer taking events of the type `event_type` as well:
    /// one another system writes, or [`UNREAD`](crate::UNREAD) in a queue
    /// of dead letters. What is sent stays of the one type.
    #[must_use]
    pub fn also(mut self, event_type: &str) -> Self {
        self.also.push(event_type.to_owned());
        self
    }

    /// Where its messages are from.
    #[must_use]
    pub fn source(&self) -> &str {
        &self.source
    }

    /// The type each message is sent as.
    #[must_use]
    pub fn event_type(&self) -> &str {
        &self.named
    }

    /// Whether a consumer takes an event of the type `event_type`.
    #[must_use]
    pub fn takes(&self, event_type: &str) -> bool {
        self.named == event_type || self.also.iter().any(|also| also == event_type)
    }

    /// The event `id` whose data is `json`, a message as JSON.
    pub(crate) fn event(&self, id: &MessageId, json: &str) -> Result<Event, EventError> {
        Event::new(id.as_str(), &self.source, &self.named)?.with_json(None, json, &WRITTEN)
    }

    /// The id `event` is known by in a queue of these messages.
    ///
    /// CloudEvents holds an id to one source, so two systems may each send
    /// an event `1`. An event of this source is known by its own id where a
    /// message may have it. Any other is known by the SHA-256 of its source,
    /// a line feed and its id, in hexadecimal digits: neither attribute can
    /// hold a line feed, so no two events share the text.
    pub(crate) fn identified(&self, event: &Event) -> MessageId {
        let own = MessageId::new(event.id())
            .ok()
            .filter(|_| event.source() == self.source);
        own.unwrap_or_else(|| {
            let told = format!("{}\n{}", event.source(), event.id());
            MessageId::digested(&encode_hex(&Hash::Sha256.digest(told.as_bytes())))
        })
    }
}

/// The event `body` writes, as the JSON format of CloudEvents has it.
pub(crate) fn opened(body: &str) -> Result<Event, Unreadable> {
    Event::from_json(body.as_bytes(), &READ).map_err(Unreadable::new)
}

/// The message `event` holds.
///
/// An event with no data is read as `null`: what it says is in its
/// attributes. Data another system wrote as base64 is read as the JSON its
/// bytes are.
pub(crate) fn held<M: Message>(event: &Event) -> Result<M, Unreadable> {
    let json = match event.data() {
        None => Some("null"),
        Some(Data::Json(json)) => Some(json.as_str()),
        Some(Data::Bytes(bytes)) => std::str::from_utf8(bytes).ok(),
        Some(Data::Text(_)) => None,
    };
    read(json.ok_or_else(|| Unreadable::new("the event's data is no JSON"))?)
}

#[cfg(test)]
mod tests;
