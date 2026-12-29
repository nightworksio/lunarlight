//! The port that says whether a holder lives.

use std::fmt;

use lunarlight_said::Message;
use lunarlight_secret::withheld::Quoted;

use crate::messages;

/// What a host says of a holder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Life {
    /// It holds its presence still.
    Lives,
    /// It held one, and holds it no more: it let go, or its process ended.
    Gone,
    /// This host cannot say: the holder is on another, or left nothing to
    /// ask after. It is judged by its silence.
    Unknown,
}

/// A holder's presence, for as long as this is held. Dropping it is all it
/// takes to be gone, so a holder that panics or is given up on is, and so is
/// one whose process ends without a word.
pub struct Present {
    name: Option<String>,
    // What the host lets go of as it is dropped. Nothing reads it.
    _held: Box<dyn Send + Sync>,
}

impl Present {
    /// The presence `name`, which lasts until `held` is dropped.
    #[must_use]
    pub fn new(name: String, held: impl Send + Sync + 'static) -> Self {
        Self {
            name: Some(name),
            _held: Box::new(held),
        }
    }

    /// The presence of a holder nobody can ask after.
    #[must_use]
    pub fn unseen() -> Self {
        Self {
            name: None,
            _held: Box::new(()),
        }
    }

    /// What [`Presence::ask`] is asked, where there is anything to ask.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }
}

impl fmt::Debug for Present {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Present")
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

lunarlight_port::port! {
    /// Whether a holder on this host lives.
    ///
    /// It is a port because only a host knows. An implementation ties a
    /// presence to something the system itself lets go of as a process ends,
    /// such as a lock on an open file, and never to a process's id, which
    /// the system gives to another process later.
    ///
    /// It says [`Life::Gone`] only where it is sure: a holder that is said to
    /// be gone loses its claim at once. Whatever it cannot tell is
    /// [`Life::Unknown`], a name of another host's or one it did not write
    /// among them.
    pub trait Presence: Sync {
        /// Makes a holder's presence, under a name no other had.
        ///
        /// # Errors
        ///
        /// Where the host could not make one.
        fn enter(&self) -> impl Future<Output = Result<Present, PresenceError>> + Send => enter_boxed;

        /// What the host says of the holder whose presence is `name`, which
        /// was read from a file and may be anything.
        fn ask(&self, name: &str) -> impl Future<Output = Life> + Send => ask_boxed;

        /// Clears away what is left of the presence `name`, of a holder that
        /// is gone. What cannot be cleared is left.
        fn forget(&self, name: &str) -> impl Future<Output = ()> + Send => forget_boxed;
    }

    /// [`Presence`] as a trait object: every `Presence` is one, and a
    /// `dyn DynPresence` is a [`Presence`] again.
    pub trait DynPresence;
}

/// A host that cannot be asked whether a process lives, as a Worker or a
/// component: every holder is judged by its silence.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Unasked;

impl Presence for Unasked {
    fn enter(&self) -> impl Future<Output = Result<Present, PresenceError>> + Send {
        std::future::ready(Ok(Present::unseen()))
    }

    fn ask(&self, _: &str) -> impl Future<Output = Life> + Send {
        std::future::ready(Life::Unknown)
    }

    fn forget(&self, _: &str) -> impl Future<Output = ()> + Send {
        std::future::ready(())
    }
}

/// Why a host could not make a presence.
///
/// It holds the host's own words as a [`Quoted`], with every credential in
/// them withheld.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresenceError(Quoted);

impl PresenceError {
    /// A host that refused for `reason`.
    #[must_use]
    pub fn new(reason: impl fmt::Display) -> Self {
        Self(Quoted::new(reason))
    }

    /// Its kind, `no_presence`, in `snake_case`.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "no_presence"
    }
}

impl PresenceError {
    pub(crate) fn message(&self) -> Message<'_> {
        messages::presence(self.0.as_str())
    }
}

lunarlight_said::says!(PresenceError);

impl std::error::Error for PresenceError {}

#[cfg(test)]
mod tests {
    use lunarlight_said::Says as _;

    use super::*;

    #[test]
    fn a_presence_is_shown_by_its_name_alone() {
        let present = Present::new("web-1/3f".to_owned(), "held");
        assert_eq!(present.name(), Some("web-1/3f"));
        assert_eq!(
            format!("{present:?}"),
            r#"Present { name: Some("web-1/3f"), .. }"#
        );
        assert_eq!(Present::unseen().name(), None);
    }

    #[test]
    fn a_refusal_says_why_and_withholds_a_credential() {
        let error = PresenceError::new("permission denied");
        assert_eq!(error.kind(), "no_presence");
        assert_eq!(
            error.to_string(),
            "the host made no presence: permission denied"
        );
        // The host's words may name a path of the machine's.
        assert_eq!(
            error.said().json(),
            r#"{"id":"claim.presence","arguments":{"reason":null}}"#
        );
    }
}
