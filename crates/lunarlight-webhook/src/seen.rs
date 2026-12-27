//! The port a delivery is remembered through.

use jiff::Timestamp;
pub use lunarlight_port::Boxed;
use lunarlight_said::Message;
use lunarlight_secret::withheld::Quoted;

use crate::messages;

/// Why a store could not say whether a delivery was seen.
///
/// It holds the store's own words as a [`Quoted`], with every credential in
/// them withheld, so neither it nor a refusal that carries it can print one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeenError(Quoted);

impl SeenError {
    /// A store that failed for `reason`. A store's own error can quote what
    /// it connects with, such as a database address with its password, so
    /// what reads as a credential is withheld here, before anything keeps it.
    #[must_use]
    pub fn new(reason: impl Into<String>) -> Self {
        Self(Quoted::new(reason.into()))
    }

    /// The kind of the error, in `snake_case`: the name it has in every
    /// language, whatever its message is worded as. It has one, the
    /// same as the [`Refused`](crate::Refused) that carries it.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "unkept"
    }
}

impl SeenError {
    fn message(&self) -> Message<'_> {
        messages::seen_failed(self.0.as_str())
    }
}

lunarlight_said::says!(SeenError);

impl std::error::Error for SeenError {}

lunarlight_port::port! {
    /// Where the deliveries that were accepted are remembered.
    ///
    /// It is a port because only the application knows what its processes share:
    /// a replay is sent to whichever of them did not see the first.
    ///
    /// A reference to a store, a `Box` of one and an `Arc` of one are each a
    /// store.
    pub trait Seen: Sync {
        /// Remembers `id` up to and including `until`, and answers whether it was
        /// new.
        ///
        /// Looking and remembering are one step, such as an insert that a unique
        /// key refuses. With two steps, two copies that arrive together are both
        /// new.
        fn insert(&self, id: &str, until: Timestamp) -> impl Future<Output = Result<bool, SeenError>> + Send => insert_boxed;

        /// Forgets `id`, so that the next delivery that carries it is new:
        /// one whose handling failed, which its sender sends again.
        ///
        /// An id that is not remembered, or no longer, is forgotten already,
        /// and that is no error.
        fn release(&self, id: &str) -> impl Future<Output = Result<(), SeenError>> + Send => release_boxed;
    }

    /// [`Seen`] as a trait object: every `Seen` is one, and a `dyn DynSeen` is a
    /// [`Seen`] again, so code written against `impl Seen` takes either.
    pub trait DynSeen;
}
