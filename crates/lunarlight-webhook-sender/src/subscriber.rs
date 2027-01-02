//! Who is sent an application's webhooks, and the port the application
//! answers that through.

use std::fmt;

use lunarlight_pace::WorkError;
use lunarlight_queue::{Aside, MessageId, QueueName, QueueNameError};
use lunarlight_secret::{Secret, SecretText};

/// How the name of each subscriber's queue begins. No other queue of the
/// database's table has a name that begins so.
pub(crate) const LANE: &str = "webhooks-to-";

/// The most bytes of a subscriber's id: what is left of a queue's name by
/// how the name of each subscriber's queue begins, `webhooks-to-`.
pub const MOST_SUBSCRIBER_BYTES: usize = lunarlight_queue::MOST_NAME_BYTES - LANE.len();

/// The id an application knows a subscriber by: lower-case ASCII letters,
/// digits and hyphens, a hyphen never first, and no more than
/// [`MOST_SUBSCRIBER_BYTES`], which a UUID is.
///
/// One endpoint that is sent webhooks is one subscriber, so that each is
/// tried again, rested and switched off alone.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SubscriberId {
    text: String,
    lane: QueueName,
}

impl SubscriberId {
    /// `text`, checked.
    ///
    /// # Errors
    ///
    /// [`QueueNameError`] where it is no name a queue may have, or longer than
    /// [`MOST_SUBSCRIBER_BYTES`], as each subscriber's deliveries wait in a
    /// queue named for it.
    pub fn new(text: &str) -> Result<Self, QueueNameError> {
        QueueName::new(text)?;
        Ok(Self {
            text: text.to_owned(),
            lane: QueueName::new(&format!("{LANE}{text}"))?,
        })
    }

    /// The subscriber whose deliveries wait in the queue `lane`, where it is
    /// one's.
    pub(crate) fn of(lane: &QueueName) -> Option<Self> {
        Self::new(lane.as_str().strip_prefix(LANE)?).ok()
    }

    /// The queue its deliveries wait in.
    pub(crate) const fn lane(&self) -> &QueueName {
        &self.lane
    }

    /// The id, as written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.text
    }
}

impl fmt::Display for SubscriberId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

/// Where a subscriber takes its webhooks, and the key they are signed with,
/// or the two of them while one replaces the other.
///
/// The address is a secret as the key is: many a service's has a token in
/// its path. Nothing prints either.
#[derive(Clone)]
pub struct Subscriber {
    address: SecretText,
    key: Secret<String>,
    retiring: Option<Secret<String>>,
}

/// Neither the address nor a key is shown.
impl fmt::Debug for Subscriber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Subscriber").finish_non_exhaustive()
    }
}

impl Subscriber {
    /// The subscriber at `address`, an `https` URL, whose deliveries are
    /// signed with `key`, written as Standard Webhooks writes one: `whsec_`
    /// and base64, as [`signing_key`](crate::signing_key) draws it.
    #[must_use]
    pub fn new(address: impl Into<SecretText>, key: Secret<String>) -> Self {
        Self {
            address: address.into(),
            key,
            retiring: None,
        }
    }

    /// The same, each delivery signed with `key` as well: the key that is
    /// being replaced. A receiver that holds either of the two takes the
    /// delivery, so the two sides change over in their own time, and the
    /// application leaves the old one out once they have.
    #[must_use]
    pub fn retiring(mut self, key: Secret<String>) -> Self {
        self.retiring = Some(key);
        self
    }

    /// Where it takes its webhooks.
    pub(crate) const fn address(&self) -> &SecretText {
        &self.address
    }

    /// Each key a delivery is signed with, the one that stays first.
    pub(crate) fn keys(&self) -> impl Iterator<Item = &Secret<String>> {
        std::iter::once(&self.key).chain(&self.retiring)
    }
}

/// Why a subscriber was switched off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum OffKind {
    /// It answered `410 Gone`, with which Standard Webhooks has a receiver
    /// say that it wants no more.
    Gone,
    /// It failed as often in a row, and for as long, as the
    /// [`Rule`](crate::Rule) lets it.
    Failing,
}

impl OffKind {
    /// Every kind, in the order of their names.
    pub const ALL: [Self; 2] = [Self::Failing, Self::Gone];

    /// The kind's name, in `snake_case`: `gone` or `failing`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Gone => "gone",
            Self::Failing => "failing",
        }
    }
}

lunarlight_named::named!(OffKind);

/// What an application is told of its webhooks, which it acts on as it
/// sees fit: a mail to whoever owns the subscriber, or a word on their page.
///
/// It is told at least once: a run that stopped between telling it and
/// writing it down tells it again.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Notice {
    /// A delivery is tried no more, and is kept to be sent again by hand.
    GivenUp {
        /// Whom it was for.
        subscriber: SubscriberId,
        /// The delivery.
        delivery: MessageId,
        /// Why.
        aside: Aside,
    },
    /// A subscriber is sent nothing more until it is switched on again.
    SwitchedOff {
        /// The subscriber.
        subscriber: SubscriberId,
        /// Why.
        why: OffKind,
    },
}

lunarlight_port::port! {
    /// An application's subscribers, which it keeps as it keeps the rest of
    /// its data: the keys are its own to seal, and no table of this crate
    /// holds one.
    ///
    /// A reference to one, a `Box` of one and an `Arc` of one are each one,
    /// and so is a `dyn DynSubscribers`.
    pub trait Subscribers: Sync {
        /// The subscriber `id`, or none where the application has it no
        /// more, and then what waits for it is let go of.
        ///
        /// # Errors
        ///
        /// [`WorkError`] where it cannot be told. Nothing is tried meanwhile.
        fn find(
            &self,
            id: &SubscriberId,
        ) -> impl Future<Output = Result<Option<Subscriber>, WorkError>> + Send => find_boxed;

        /// Takes `notice`.
        ///
        /// # Errors
        ///
        /// [`WorkError`] where the application could not take it. The delivery
        /// it came of is sent again, under its id, and it is told again.
        fn told(
            &self,
            notice: &Notice,
        ) -> impl Future<Output = Result<(), WorkError>> + Send => told_boxed;
    }

    /// [`Subscribers`] as a trait object: every `Subscribers` is one.
    ///
    /// `Subscribers` returns a future of a type each implementation names,
    /// so it cannot be a `dyn Subscribers`. This is the same port with the
    /// future boxed, for an application that chooses at run time.
    pub trait DynSubscribers;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_subscriber_is_known_by_a_name_a_queue_may_have() {
        let id = SubscriberId::new("s-7").unwrap();
        assert_eq!((id.as_str(), id.to_string().as_str()), ("s-7", "s-7"));
        assert_eq!(id.lane().as_str(), "webhooks-to-s-7");
        assert_eq!(SubscriberId::of(id.lane()), Some(id));
        assert_eq!(MOST_SUBSCRIBER_BYTES, 51);
        assert!(SubscriberId::new(&"a".repeat(51)).is_ok());
        let long = SubscriberId::new(&"a".repeat(52)).unwrap_err();
        assert_eq!(long.kind(), "too_long");
        // The place is of the id as it was written.
        assert_eq!(SubscriberId::new("s_7").unwrap_err().at(), 1);
        assert_eq!(SubscriberId::new("-7").unwrap_err().at(), 0);
    }

    #[test]
    fn a_queue_of_another_name_is_no_subscriber_s() {
        for name in ["mail", "webhooks-to-"] {
            assert_eq!(SubscriberId::of(&QueueName::new(name).unwrap()), None);
        }
    }

    #[test]
    fn neither_an_address_nor_a_key_is_shown() {
        let one = Subscriber::new("https://hooks.example/T0/token", Secret::new("whsec_AAAA"))
            .retiring(Secret::new("whsec_BBBB"));
        assert_eq!(format!("{one:?}"), "Subscriber { .. }");
        let keys: Vec<&str> = one.keys().map(|key| key.expose().as_str()).collect();
        assert_eq!(keys, ["whsec_AAAA", "whsec_BBBB"]);
    }

    #[test]
    fn why_one_is_off_is_found_again_by_its_name() {
        for kind in OffKind::ALL {
            assert_eq!(OffKind::named(kind.name()), Some(kind));
        }
        assert_eq!(OffKind::ALL.map(OffKind::name), ["failing", "gone"]);
    }
}
