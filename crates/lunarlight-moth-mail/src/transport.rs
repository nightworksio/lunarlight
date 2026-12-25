//! The port a written message leaves through, and what came of it.

use std::fmt;

use lunarlight_mail::{Message, Written};

use crate::error::MailError;

/// A message on its way out: as `lunarlight-mail` holds it, for a
/// transport that hands a provider its parts, and as it is written, with
/// its envelope, for one that sends its bytes.
///
/// Its `Debug` shows how long the written message is and nothing of it.
#[derive(Clone)]
pub struct Outgoing {
    message: Message,
    written: Written,
}

impl Outgoing {
    /// `message`, and `written`, what it is written as.
    pub(crate) fn new(message: Message, written: Written) -> Self {
        Self { message, written }
    }

    /// The message, its parts apart.
    #[must_use]
    pub const fn message(&self) -> &Message {
        &self.message
    }

    /// The message as it is sent, and the envelope it is sent in.
    #[must_use]
    pub const fn written(&self) -> &Written {
        &self.written
    }

    /// The message alone, for a transport that hands over its parts.
    #[must_use]
    pub fn into_message(self) -> Message {
        self.message
    }

    /// The written message alone, for a transport that sends its bytes.
    #[must_use]
    pub fn into_written(self) -> Written {
        self.written
    }
}

impl fmt::Debug for Outgoing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Outgoing")
            .field("bytes", &self.written.text().len())
            .finish_non_exhaustive()
    }
}

/// A mail that was taken: what took it, and its id for the mail where it
/// gave one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Carried {
    by: &'static str,
    id: Option<String>,
}

impl Carried {
    /// A mail taken by `by`: [`SMTP`](crate::SMTP), a provider's name in
    /// `snake_case`, or the name of a transport of the application's own.
    #[must_use]
    pub const fn new(by: &'static str) -> Self {
        Self { by, id: None }
    }

    /// The same, known to what took it as `id`.
    #[must_use]
    pub fn identified(self, id: &str) -> Self {
        Self {
            id: Some(id.to_owned()),
            ..self
        }
    }

    /// What took it.
    #[must_use]
    pub const fn by(&self) -> &'static str {
        self.by
    }

    /// The id of what took it for the mail, where it gave one: a
    /// provider's, which its events and its support name the mail by. An
    /// SMTP server gives none that is kept.
    #[must_use]
    pub fn id(&self) -> Option<&str> {
        self.id.as_deref()
    }
}

lunarlight_port::port! {
    /// What sends a written message: an SMTP server, a provider's HTTP
    /// API, or what an application writes over a service of its own.
    ///
    /// A reference to a transport, a `Box` of one and an `Arc` of one are
    /// each a transport, and so is a `dyn DynTransport`.
    ///
    /// The method returns `impl Future + Send` and is no `async fn`, so
    /// that a host may move the work to another thread.
    pub trait Transport: Sync {
        /// `outgoing`, sent to every recipient of its envelope.
        ///
        /// # Errors
        ///
        /// [`MailError`] where it was not sent, which says whether the
        /// same may pass later and whether it may have arrived all the
        /// same.
        fn carry(
            &self,
            outgoing: Outgoing,
        ) -> impl Future<Output = Result<Carried, MailError>> + Send => carry_boxed;
    }

    /// [`Transport`] as a trait object: every `Transport` is one.
    ///
    /// `Transport` returns a future of a type each implementation names,
    /// so it cannot be a `dyn Transport`. This is the same port with the
    /// future boxed, for an application that chooses what it sends
    /// through as it starts.
    pub trait DynTransport;
}

#[cfg(test)]
mod tests;
