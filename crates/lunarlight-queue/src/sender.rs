//! A queue of one type of message, and the port a host sends with.

use std::fmt;
use std::marker::PhantomData;
use std::time::Duration;

use lunarlight_cloudevents::Event;
use lunarlight_http::trace_context::{SpanContext, TraceState};
use lunarlight_secret::withheld::Quoted;
use lunarlight_store::{FailedKind, StoreError};

use crate::Tries;
use crate::event::Envelope;
use crate::message::{Message, written};
use crate::messages;
use crate::name::{MessageId, QueueName};
use crate::tries::{STANDARD_TRIES, kept};

/// A queue of messages of the type `M`: its name, the [`Envelope`] that says
/// what its messages are as events, and the [`Tries`] each is held to.
///
/// It holds no connection: it is what both ends agree on, so the code that
/// sends and the consumer that handles name the queue once, in one place.
pub struct Queue<M> {
    name: QueueName,
    envelope: Envelope,
    tries: Tries,
    message: PhantomData<fn() -> M>,
}

impl<M> fmt::Debug for Queue<M> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Queue")
            .field("name", &self.name)
            .field("envelope", &self.envelope)
            .field("tries", &self.tries)
            .finish()
    }
}

impl<M> Clone for Queue<M> {
    fn clone(&self) -> Self {
        Self {
            name: self.name.clone(),
            envelope: self.envelope.clone(),
            tries: self.tries,
            message: PhantomData,
        }
    }
}

impl<M: Message> Queue<M> {
    /// The queue `name`, whose messages are the events `envelope` says, held
    /// to [`STANDARD_TRIES`].
    #[must_use]
    pub const fn new(name: QueueName, envelope: Envelope) -> Self {
        Self {
            name,
            envelope,
            tries: STANDARD_TRIES,
            message: PhantomData,
        }
    }

    /// The same queue, its messages held to `tries`.
    #[must_use]
    pub const fn tries(mut self, tries: Tries) -> Self {
        self.tries = tries;
        self
    }

    /// Its name.
    #[must_use]
    pub const fn name(&self) -> &QueueName {
        &self.name
    }

    /// What its messages say of themselves as events.
    #[must_use]
    pub const fn envelope(&self) -> &Envelope {
        &self.envelope
    }

    /// The tries each of its messages is held to.
    #[must_use]
    pub const fn held_to(&self) -> Tries {
        self.tries
    }

    /// `message` as it is sent, under `id`, to be delivered at once: an
    /// event of its queue's source and type, whose data is the message.
    ///
    /// # Errors
    ///
    /// [`SenderErrorKind::Refused`] where the message is one no consumer
    /// would read: longer than
    /// [`MOST_MESSAGE_BYTES`](crate::MOST_MESSAGE_BYTES), nested deeper than
    /// 128 arrays and objects, or with a member named twice.
    pub fn outgoing(&self, id: MessageId, message: &M) -> Result<Outgoing, SenderError> {
        self.envelope.outgoing(id, message)
    }

    /// Sends `message` under `id` through `sender`, to be delivered at
    /// once.
    ///
    /// The message is written before the future is made, so the future
    /// holds its event and not the message: a handler that sends a message
    /// of a type that is not `Sync` still answers a future that is `Send`.
    ///
    /// # Errors
    ///
    /// As [`outgoing`](Self::outgoing) and [`Sender::send`] say.
    pub fn send<'a, S: Sender + ?Sized>(
        &'a self,
        sender: &'a S,
        id: MessageId,
        message: &M,
    ) -> impl Future<Output = Result<(), SenderError>> + Send + use<'a, M, S> {
        let outgoing = self.outgoing(id, message);
        async move { sender.send(&self.name, vec![outgoing?]).await }
    }
}

impl Envelope {
    /// `message` under `id` as the event this says, to be delivered at once:
    /// what [`Queue::outgoing`] answers, for an event that is sent to more
    /// places than one queue.
    ///
    /// # Errors
    ///
    /// As [`Queue::outgoing`] says.
    pub fn outgoing<M: Message>(
        &self,
        id: MessageId,
        message: &M,
    ) -> Result<Outgoing, SenderError> {
        let event = self.event(&id, &written(message));
        Ok(Outgoing::of(id, event.map_err(SenderError::refused)?))
    }
}

/// The most bytes of a `tracestate` a message carries: the length W3C
/// Trace Context asks every service to pass on.
const MOST_STATE_BYTES: usize = 512;

/// A message on its way to a queue: its id, the event it is, and how long
/// it is held back before it is first delivered.
#[derive(Clone, PartialEq, Eq)]
pub struct Outgoing {
    id: MessageId,
    event: Event,
    delay: Duration,
}

/// The event shows its id, its type and its message's length alone: the
/// message is the application's, and may hold a person's address or a
/// credential.
impl fmt::Debug for Outgoing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Outgoing")
            .field("id", &self.id)
            .field("event", &self.event)
            .field("delay", &self.delay)
            .finish()
    }
}

impl Outgoing {
    /// The message `id`, the event `event`, to be delivered at once.
    pub(crate) const fn of(id: MessageId, event: Event) -> Self {
        Self {
            id,
            event,
            delay: Duration::ZERO,
        }
    }

    /// The same message, carrying `context` by W3C Trace Context: the span
    /// it is sent from, so that what its handler does is a part of the
    /// trace of the request that asked for it. With none, it is as it was.
    ///
    /// A `tracestate` longer than 512 bytes is left out whole, so that what
    /// a client sent never makes a message too large for its queue.
    #[must_use]
    pub fn traced(mut self, context: Option<&SpanContext>) -> Self {
        if let Some(context) = context {
            let long = context.state().to_string().len() > MOST_STATE_BYTES;
            let kept = if long {
                context.clone().with_state(TraceState::new())
            } else {
                context.clone()
            };
            self.event = self.event.with_trace(&kept);
        }
        self
    }

    /// The same message, held back for `delay` before it is first
    /// delivered.
    ///
    /// A host holds a message back no longer than its queue does: SQS for
    /// fifteen minutes, Workers Queues for twelve hours. One that cannot
    /// hold it back as long refuses the sending, rather than delivering it
    /// early.
    #[must_use]
    pub const fn after(mut self, delay: Duration) -> Self {
        self.delay = delay;
        self
    }

    /// Its id.
    #[must_use]
    pub const fn id(&self) -> &MessageId {
        &self.id
    }

    /// The event it is sent as, whose data is the message.
    #[must_use]
    pub const fn event(&self) -> &Event {
        &self.event
    }

    /// How long it is held back before it is first delivered.
    #[must_use]
    pub const fn delay(&self) -> Duration {
        self.delay
    }

    /// The event as one body, in the JSON format of CloudEvents 1.0, which
    /// is what every host's queue carries.
    ///
    /// Beside the message, it is 59 bytes and the id, the source and the
    /// type; and 72 more, and a `tracestate` of at most 512, where it is
    /// [`traced`](Self::traced).
    #[must_use]
    pub fn envelope(&self) -> String {
        self.event.to_json()
    }
}

/// Why a sending failed, as the store's errors are told apart: what may be
/// done next.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SenderErrorKind {
    /// The queue could not be reached, or did not answer. Some of the
    /// messages may have been sent all the same, and sending them again
    /// under their ids sends each once.
    Unavailable,
    /// The queue answered, and the answer was no: a message too large, a
    /// delay longer than it holds one, a queue that does not exist.
    /// Sending the same again is refused again.
    Refused,
}

impl SenderErrorKind {
    /// The kind's name, in `snake_case`: `unavailable` or `refused`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Unavailable => "unavailable",
            Self::Refused => "refused",
        }
    }
}

/// Why a [`Sender`] did not send its messages: its kind, and the queue's
/// own words, with every credential in them withheld.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct SenderError {
    kind: SenderErrorKind,
    said: Quoted,
}

impl SenderError {
    /// A queue that could not be reached, for `said`, its own words, of
    /// which [`MOST_REASON_CHARS`](crate::MOST_REASON_CHARS) are kept.
    #[must_use]
    pub fn unavailable(said: impl fmt::Display) -> Self {
        Self {
            kind: SenderErrorKind::Unavailable,
            said: kept(said),
        }
    }

    /// A queue that refused the messages, for `said`, its own words, of
    /// which [`MOST_REASON_CHARS`](crate::MOST_REASON_CHARS) are kept.
    #[must_use]
    pub fn refused(said: impl fmt::Display) -> Self {
        Self {
            kind: SenderErrorKind::Refused,
            said: kept(said),
        }
    }

    /// Why, as one of its kinds.
    #[must_use]
    pub const fn reason(&self) -> SenderErrorKind {
        self.kind
    }

    /// The kind's name, the one a caller matches: as
    /// [`SenderErrorKind::name`] says.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.kind.name()
    }

    /// The queue's own words, as they were kept.
    #[must_use]
    pub fn said(&self) -> &str {
        self.said.as_str()
    }
}

impl SenderError {
    fn message(&self) -> lunarlight_said::Message<'_> {
        messages::unsent(self.said())
    }
}

lunarlight_said::says!(SenderError);

impl std::error::Error for SenderError {}

/// A store that could not be reached is a queue that could not be; one
/// that refused, or was never asked, refused.
impl From<StoreError> for SenderError {
    fn from(error: StoreError) -> Self {
        match error.failed() {
            FailedKind::Unavailable => Self::unavailable(error),
            _ => Self::refused(error),
        }
    }
}

lunarlight_port::port! {
    /// Where an application sends its messages: the queue its host has.
    ///
    /// A host fills it in with what it has: Workers Queues, SQS, or the
    /// table of [`SqlQueue`](crate::SqlQueue). A host without a queue has
    /// no `Sender`, so an application that sends on it fails to build.
    ///
    /// A reference to a sender, a `Box` of one and an `Arc` of one are
    /// each a sender, and so is a `dyn DynSender`.
    pub trait Sender: Sync {
        /// Sends each of `messages` to `queue`, all of them or, where it
        /// fails, as many as the queue took.
        ///
        /// A message whose id was sent to the queue before is kept once
        /// where the queue can tell, as a table does; where it cannot, its
        /// consumer has it done once through [`Once`](crate::Once).
        ///
        /// # Errors
        ///
        /// [`SenderError`] where the queue could not be reached or refused
        /// them.
        fn send(
            &self,
            queue: &QueueName,
            messages: Vec<Outgoing>,
        ) -> impl Future<Output = Result<(), SenderError>> + Send => send_boxed;
    }

    /// [`Sender`] as a trait object: every `Sender` is one.
    ///
    /// `Sender` itself cannot be made into an object, because its method
    /// returns a future of a type of its own. This is the same port with
    /// the future boxed, for the caller that chooses a queue at run time.
    pub trait DynSender;
}

#[cfg(test)]
mod tests;
