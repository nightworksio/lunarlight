//! `Lunarlight\WebPush\Message`, what is pushed, its `Urgency`, and the
//! `Topic` a newer message replaces it under.

use std::time::Duration;

use ext_php_rs::binary::Binary;
use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;

use super::WebPushError;
use crate::php::lossy;
use crate::thrown::never_made;

/// How soon a message is to reach a browser on a device that saves its
/// battery (RFC 8030, section 5.3), by the name its header writes.
#[php_enum]
#[php(name = "Lunarlight\\WebPush\\Urgency")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Urgency {
    /// Only on power and Wi-Fi: an advertisement.
    #[php(value = "very-low")]
    VeryLow,
    /// On power or Wi-Fi: news of a topic.
    #[php(value = "low")]
    Low,
    /// On neither: a chat or a calendar message. A message that names no
    /// urgency is this one.
    #[default]
    #[php(value = "normal")]
    Normal,
    /// Even on a low battery: a call, or an alert that cannot wait.
    #[php(value = "high")]
    High,
}

impl Urgency {
    /// The crate's urgency.
    const fn read(self) -> lunarlight_webpush::Urgency {
        match self {
            Self::VeryLow => lunarlight_webpush::Urgency::VeryLow,
            Self::Low => lunarlight_webpush::Urgency::Low,
            Self::Normal => lunarlight_webpush::Urgency::Normal,
            Self::High => lunarlight_webpush::Urgency::High,
        }
    }
}

/// The name of a message that a newer message under the same name
/// replaces while the first still waits at the push service (RFC 8030,
/// section 5.4). It travels neither sealed nor signed, so it names a kind
/// of message and not what the message says.
#[php_class]
#[php(name = "Lunarlight\\WebPush\\Topic")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Topic(lunarlight_webpush::Topic);

#[php_impl]
impl Topic {
    /// The most characters of a topic.
    const MOST_CHARS: usize = lunarlight_webpush::MOST_TOPIC_CHARS;

    /// Refuses to make one: only the extension does (see `never_made`).
    ///
    /// # Errors
    ///
    /// An `Error`, always.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// The topic `text`.
    ///
    /// # Errors
    ///
    /// A `WebPushError` of `Reason::Topic` where it is empty, longer than
    /// `Topic::MOST_CHARS`, or holds a character that is not a letter, a
    /// digit, `-` or `_`.
    pub fn of(text: BinarySlice<u8>) -> Result<Self, PhpException> {
        let topic = lunarlight_webpush::Topic::new(&lossy(text));
        topic.map(Self).map_err(WebPushError::thrown)
    }

    /// The topic as it was given.
    #[php(getter)]
    pub fn get_text(&self) -> String {
        self.0.as_str().to_owned()
    }
}

/// One message to push: a payload, or none to wake the service worker
/// alone, and how the push service is asked to hold it. The payload may say
/// anything, so it is reached through `payload()` alone, and a dump shows
/// how it is held and not what it says. Each setting answers a new message.
#[php_class]
#[php(name = "Lunarlight\\WebPush\\Message")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[derive(Clone)]
pub struct Message {
    payload: Option<Vec<u8>>,
    ttl: i64,
    urgency: Urgency,
    topic: Option<lunarlight_webpush::Topic>,
    padding: i64,
}

#[php_impl]
impl Message {
    /// The most seconds a push service is asked to keep a message.
    const MOST_TTL: u64 = lunarlight_webpush::MOST_TTL;

    /// Refuses to make one: only the extension does (see `never_made`).
    ///
    /// # Errors
    ///
    /// An `Error`, always.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// A message of `payload`, which the push service keeps for `ttl`
    /// seconds while the browser is away, of normal urgency, under no topic
    /// and not padded. A time that is no time to keep it is refused when its
    /// request is written.
    #[php(sensitive(payload))]
    pub fn of(payload: BinarySlice<u8>, ttl: i64) -> Self {
        Self::held(Some(<&[u8]>::from(payload).to_vec()), ttl)
    }

    /// A message with no payload, kept for `ttl` seconds, which wakes the
    /// service worker alone: nothing it says passes through the push
    /// service, and nothing is sealed.
    pub fn wake(ttl: i64) -> Self {
        Self::held(None, ttl)
    }

    /// The same message, of `urgency`.
    pub fn with_urgency(&self, urgency: Urgency) -> Self {
        Self {
            urgency,
            ..self.clone()
        }
    }

    /// The same message, under `topic`, so that it replaces one under the
    /// same topic that still waits.
    pub fn with_topic(&self, topic: &Topic) -> Self {
        Self {
            topic: Some(topic.0.clone()),
            ..self.clone()
        }
    }

    /// The same message, its payload followed by `bytes` zero bytes inside
    /// the seal, so that its length says less of what it holds. A message
    /// with no payload is not padded, and padding below zero is refused
    /// when a request with a payload is written.
    pub fn padded(&self, bytes: i64) -> Self {
        Self {
            padding: bytes,
            ..self.clone()
        }
    }

    /// The payload, where there is one.
    pub fn payload(&self) -> Option<Binary<u8>> {
        self.payload.clone().map(Binary::from)
    }

    /// How many seconds the push service is asked to keep it.
    #[php(getter)]
    pub fn get_ttl(&self) -> i64 {
        self.ttl
    }

    /// Its urgency.
    #[php(getter)]
    pub fn get_urgency(&self) -> Urgency {
        self.urgency
    }

    /// Its topic, where it has one.
    #[php(getter)]
    pub fn get_topic(&self) -> Option<Topic> {
        self.topic.clone().map(Topic)
    }

    /// How many zero bytes pad its payload.
    #[php(getter)]
    pub fn get_padding(&self) -> i64 {
        self.padding
    }
}

impl Message {
    /// A message of `payload`, or none, kept `ttl` seconds, as a new one is.
    fn held(payload: Option<Vec<u8>>, ttl: i64) -> Self {
        Self {
            payload,
            ttl,
            urgency: Urgency::default(),
            topic: None,
            padding: 0,
        }
    }

    /// The crate's message. A count below zero is no time to keep it, and
    /// no number of bytes to pad it with, so each is asked of the crate as
    /// the most there is, which it refuses as it refuses any past its
    /// bound: a time as `ttl`, and padding as `too_long`.
    pub(super) fn asked(&self) -> lunarlight_webpush::Message<'_> {
        let ttl = Duration::from_secs(u64::try_from(self.ttl).unwrap_or(u64::MAX));
        let padding = usize::try_from(self.padding).unwrap_or(usize::MAX);
        let message = self.payload.as_deref().map_or_else(
            || lunarlight_webpush::Message::wake(ttl),
            |payload| lunarlight_webpush::Message::new(payload, ttl),
        );
        let message = message.with_urgency(self.urgency.read()).padded(padding);
        match &self.topic {
            Some(topic) => message.with_topic(topic.clone()),
            None => message,
        }
    }
}
