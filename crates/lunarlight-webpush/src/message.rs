//! What is pushed, and how the push service is asked to hold it (RFC 8030,
//! section 5).

use std::fmt;
use std::time::Duration;

use crate::error::{Error, Kind};

/// The longest a push service is asked to keep a message, in seconds: 2^31,
/// the most RFC 8030 has a push service read a `TTL` as, so that no two
/// services read a longer one two ways. Each service keeps a message for
/// as long as it chooses below that, and says so in its answer.
pub const MOST_TTL: u64 = 1 << 31;

/// The most characters of a topic (RFC 8030, section 5.4).
pub const MOST_TOPIC_CHARS: usize = 32;

/// How soon a message is to reach a browser on a device that saves its
/// battery (RFC 8030, section 5.3): a push service holds back one of lower
/// urgency than the device asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Urgency {
    /// Only on power and Wi-Fi: an advertisement.
    VeryLow,
    /// On power or Wi-Fi: news of a topic.
    Low,
    /// On neither: a chat or a calendar message. A message that names no
    /// urgency is this one.
    #[default]
    Normal,
    /// Even on a low battery: a call, or an alert that cannot wait.
    High,
}

impl Urgency {
    /// Every urgency, least urgent first.
    pub const ALL: [Self; 4] = [Self::VeryLow, Self::Low, Self::Normal, Self::High];

    /// The urgency as the `Urgency` header writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::VeryLow => "very-low",
            Self::Low => "low",
            Self::Normal => "normal",
            Self::High => "high",
        }
    }
}

lunarlight_named::named!(Urgency);

/// The name of a message a newer message under the same name replaces,
/// while the first still waits at the push service for its browser (RFC
/// 8030, section 5.4): 1 to [`MOST_TOPIC_CHARS`] characters of base64url's
/// alphabet, letters, digits, `-` and `_`.
///
/// The push service reads it and does not pass it on, and it travels
/// neither sealed nor signed, so it names a kind of message and not what
/// the message says.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Topic(String);

impl Topic {
    /// The topic `text`.
    ///
    /// # Errors
    ///
    /// [`Kind::Topic`] where it is empty, longer than [`MOST_TOPIC_CHARS`],
    /// or holds a character that is not a letter, a digit, `-` or `_`,
    /// which a push service refuses with a 400.
    pub fn new(text: &str) -> Result<Self, Error> {
        let alphabet = text
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_');
        if (1..=MOST_TOPIC_CHARS).contains(&text.len()) && alphabet {
            Ok(Self(text.to_owned()))
        } else {
            Err(Error::new(Kind::Topic))
        }
    }

    /// The topic as it was given.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// One message to push: a payload, or none, and how the push service is
/// asked to hold it.
///
/// A message with no payload wakes the browser's service worker alone,
/// which then fetches what it is to show from the application: nothing the
/// message says passes through the push service, and nothing is sealed.
///
/// The payload may say anything, so its `Debug` shows its length and not
/// its bytes.
#[derive(Clone, PartialEq, Eq)]
pub struct Message<'a> {
    payload: Option<&'a [u8]>,
    ttl: Duration,
    urgency: Urgency,
    topic: Option<Topic>,
    padding: usize,
}

impl<'a> Message<'a> {
    /// A message of `payload`, which the push service keeps for `ttl` while
    /// the browser is away, of normal urgency, under no topic and not
    /// padded.
    ///
    /// The time is counted in whole seconds; a message kept for no time
    /// reaches a browser that is there when it is sent, and no other.
    #[must_use]
    pub const fn new(payload: &'a [u8], ttl: Duration) -> Self {
        Self {
            payload: Some(payload),
            ttl,
            urgency: Urgency::Normal,
            topic: None,
            padding: 0,
        }
    }

    /// A message with no payload, which wakes the service worker alone, kept
    /// for `ttl`.
    #[must_use]
    pub const fn wake(ttl: Duration) -> Self {
        Self {
            payload: None,
            ttl,
            urgency: Urgency::Normal,
            topic: None,
            padding: 0,
        }
    }

    /// The message, of `urgency`.
    #[must_use]
    pub const fn with_urgency(mut self, urgency: Urgency) -> Self {
        self.urgency = urgency;
        self
    }

    /// The message, under `topic`, so that it replaces one under the same
    /// topic that still waits.
    #[must_use]
    pub fn with_topic(mut self, topic: Topic) -> Self {
        self.topic = Some(topic);
        self
    }

    /// The message, its payload followed by `bytes` zero bytes inside the
    /// seal, so that its length says less of what it holds. A message with
    /// no payload is not padded.
    #[must_use]
    pub const fn padded(mut self, bytes: usize) -> Self {
        self.padding = bytes;
        self
    }

    /// The payload, where there is one.
    #[must_use]
    pub const fn payload(&self) -> Option<&'a [u8]> {
        self.payload
    }

    /// How long the push service is asked to keep it.
    #[must_use]
    pub const fn ttl(&self) -> Duration {
        self.ttl
    }

    /// Its urgency.
    #[must_use]
    pub const fn urgency(&self) -> Urgency {
        self.urgency
    }

    /// Its topic, where it has one.
    #[must_use]
    pub const fn topic(&self) -> Option<&Topic> {
        self.topic.as_ref()
    }

    /// How many zero bytes pad its payload.
    #[must_use]
    pub const fn padding(&self) -> usize {
        self.padding
    }

    /// The seconds the push service is asked to keep it, as the `TTL`
    /// header writes them.
    ///
    /// # Errors
    ///
    /// [`Kind::Ttl`] where they are more than [`MOST_TTL`].
    pub(crate) fn seconds(&self) -> Result<u64, Error> {
        Some(self.ttl.as_secs())
            .filter(|seconds| *seconds <= MOST_TTL)
            .ok_or_else(|| Error::new(Kind::Ttl))
    }
}

/// Shows how it is to be held, and the payload by its length alone.
impl fmt::Debug for Message<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Message")
            .field("payload", &self.payload.map(<[u8]>::len))
            .field("ttl", &self.ttl)
            .field("urgency", &self.urgency)
            .field("topic", &self.topic)
            .field("padding", &self.padding)
            .finish()
    }
}

#[cfg(test)]
mod tests;
