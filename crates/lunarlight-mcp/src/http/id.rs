//! What names a session over HTTP, and what names an event of a stream.

use std::fmt;

use lunarlight_encoding::encode_hex;
use lunarlight_rand::Random;
use lunarlight_secret::{Secret, SecretText};

use crate::error::{Error, Reason};
use crate::wire::{MOST_COUNTED, counted};

/// The most bytes a session id a client presents may be.
pub const MOST_SESSION_ID: usize = 128;

/// How many random bytes a session id is drawn from.
const DRAWN: usize = 32;

/// What names a session over HTTP. Whoever holds it speaks for the
/// session, so it is a secret: it prints as redacted, and two are
/// compared in the same time wherever they differ.
#[derive(Clone, PartialEq, Eq)]
pub struct SessionId(Secret<String>);

impl SessionId {
    /// A new id: 32 bytes of `random`, in hexadecimal.
    ///
    /// # Errors
    ///
    /// [`Reason::Unrandom`] where `random` gave no bytes, since an id
    /// that can be guessed names a session to anyone.
    pub fn draw<R: Random + ?Sized>(random: &R) -> Result<Self, Error> {
        let mut bytes = [0_u8; DRAWN];
        random
            .fill(&mut bytes)
            .map_err(|_| Error::new(Reason::Unrandom))?;
        Ok(Self(Secret::new(encode_hex(&bytes))))
    }

    /// The id `text` writes, as a client presents it: one to
    /// [`MOST_SESSION_ID`] visible ASCII characters, as the protocol has
    /// an id.
    ///
    /// # Errors
    ///
    /// [`Reason::SessionId`] where it is anything else.
    pub fn read(text: &str) -> Result<Self, Error> {
        let visible = text.bytes().all(|byte| (0x21..=0x7e).contains(&byte));
        if text.is_empty() || text.len() > MOST_SESSION_ID || !visible {
            return Err(Error::new(Reason::SessionId));
        }
        Ok(Self(Secret::new(text)))
    }

    /// The id itself, to key what the application keeps of the session,
    /// and for nothing that is printed.
    #[must_use]
    pub fn expose(&self) -> &str {
        self.0.expose()
    }

    /// The id as a header's value, which redacts it wherever the header
    /// is printed.
    pub(crate) fn header(&self) -> SecretText {
        SecretText::secret(self.0.clone())
    }
}

/// Redacted, as a secret is.
impl fmt::Debug for SessionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("SessionId").field(&self.0).finish()
    }
}

/// What names an event of a stream: the stream's number and the event's
/// place in it, written `stream-sequence`.
///
/// The protocol has an id name its stream, so a client that resumes is
/// sent the events of the stream it lost and of no other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct EventId {
    stream: u32,
    sequence: u64,
}

impl EventId {
    /// The id of the event at `sequence` of the stream `stream`.
    pub(crate) const fn new(stream: u32, sequence: u64) -> Self {
        Self { stream, sequence }
    }

    /// The id `text` writes, as a client hands back the last it saw.
    ///
    /// # Errors
    ///
    /// [`Reason::EventId`] where it is not two whole numbers with a `-`
    /// between them, each written the one way and no larger than a
    /// stream's.
    pub fn read(text: &str) -> Result<Self, Error> {
        let read = || {
            let (stream, sequence) = text.split_once('-')?;
            let stream = counted(stream, u64::from(u32::MAX))?;
            let sequence = counted(sequence, MOST_COUNTED)?;
            Some(Self::new(u32::try_from(stream).ok()?, sequence))
        };
        read().ok_or_else(|| Error::new(Reason::EventId))
    }

    /// The number of the stream the event is of.
    #[must_use]
    pub const fn stream(self) -> u32 {
        self.stream
    }

    /// The event's place in its stream, counted from one.
    #[must_use]
    pub const fn sequence(self) -> u64 {
        self.sequence
    }
}

impl fmt::Display for EventId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}-{}", self.stream, self.sequence)
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_testkit::FakeRandom;

    use super::*;

    #[test]
    fn a_session_id_is_drawn_as_hexadecimal_and_never_from_nothing() {
        let bytes: Vec<u8> = (0..32).collect();
        let id = SessionId::draw(&FakeRandom::of(bytes)).unwrap();
        assert_eq!(
            id.expose(),
            "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f"
        );
        let short = SessionId::draw(&FakeRandom::of(vec![1_u8; 31]));
        assert_eq!(short.unwrap_err().kind(), "unrandom");
    }

    #[test]
    fn a_session_id_is_visible_ascii_within_its_bound() {
        for good in ["a", "!", "~", &"a".repeat(128)] {
            assert_eq!(SessionId::read(good).unwrap().expose(), good);
        }
        for bad in [
            "",
            " ",
            "a b",
            "a\n",
            "\u{7f}",
            "\u{e9}",
            "a\0",
            &"a".repeat(129),
        ] {
            assert_eq!(
                SessionId::read(bad).unwrap_err().kind(),
                "bad_session",
                "{bad:?}"
            );
        }
    }

    #[test]
    fn a_session_id_is_compared_and_never_printed() {
        let id = SessionId::read("hunter2-hunter2").unwrap();
        assert_eq!(id, SessionId::read("hunter2-hunter2").unwrap());
        assert_ne!(id, SessionId::read("hunter2-hunter3").unwrap());
        assert_ne!(id, SessionId::read("hunter2").unwrap());
        assert_eq!(format!("{id:?}"), "SessionId([REDACTED])");
        let shown = format!("{:?}", id.header());
        assert!(!shown.contains("hunter2"), "{shown}");
        assert_eq!(&*id.header().expose(), "hunter2-hunter2");
        assert!(id.header().holds_secret());
    }

    #[test]
    fn an_event_id_is_its_stream_and_its_place() {
        let id = EventId::read("3-12").unwrap();
        assert_eq!((id.stream(), id.sequence()), (3, 12));
        assert_eq!(id.to_string(), "3-12");
        assert_eq!(EventId::new(0, 1).to_string(), "0-1");
        assert_eq!(
            EventId::read("4294967295-9007199254740991")
                .unwrap()
                .stream(),
            u32::MAX
        );
        for bad in [
            "",
            "3",
            "3-",
            "-3",
            "3-1-2",
            "03-1",
            "3-01",
            "3-+1",
            "a-1",
            "3 -1",
            "4294967296-1",
            "3-9007199254740992",
        ] {
            assert_eq!(
                EventId::read(bad).unwrap_err().kind(),
                "bad_event_id",
                "{bad:?}"
            );
        }
    }
}
