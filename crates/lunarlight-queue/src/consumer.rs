//! A delivery as a host hands it over, the handler that does a message's
//! work, and the consumer that brings the two together.

use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};

use lunarlight_cloudevents::Event;
use lunarlight_http::trace_context::SpanContext;
use lunarlight_port::Boxed;
use lunarlight_rand::{Random, draw};
use lunarlight_withheld::Quoted;

use crate::WorkError;
use crate::backlog::Claim;
use crate::event::{held, opened};
use crate::message::{Message, Unreadable};
use crate::name::MessageId;
use crate::sender::Queue;
use crate::tries::{Aside, AsideKind, Verdict};

/// A message as a host delivers it: its id, the body its queue carried,
/// and the number of this try, the first being 1.
///
/// The body is the event the message was sent as, which its consumer
/// reads. A host whose queue carries one body and nothing beside it is
/// told the id by [`Queues::open`](crate::Queues::open).
///
/// The host counts the tries: Workers Queues' `attempts`, SQS's
/// `ApproximateReceiveCount`, a table's own count. A try that stopped
/// half way is counted, so a message that stops whatever handles it is
/// set aside once it has been tried as often as it may.
#[derive(Clone, PartialEq, Eq)]
pub struct Delivery {
    id: MessageId,
    body: String,
    attempt: u32,
    /// The number of the claim it was handed over by, where the program keeps
    /// its queue itself, and 0 where it does not.
    claim: i64,
}

/// The body is shown by its length alone: it is the application's, and
/// may hold a person's address or a credential.
impl fmt::Debug for Delivery {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Delivery")
            .field("id", &self.id)
            .field("body", &format_args!("{} bytes", self.body.len()))
            .field("attempt", &self.attempt)
            .field("claim", &self.claim)
            .finish()
    }
}

impl Delivery {
    /// The message `id`, which its queue carried as `body`, on its try
    /// numbered `attempt`. A host that counts from 0, or not at all, gives 1
    /// for the first: a try numbered 0 is taken as the first.
    #[must_use]
    pub fn new(id: MessageId, body: impl Into<String>, attempt: u32) -> Self {
        Self {
            id,
            body: body.into(),
            attempt: attempt.max(1),
            claim: 0,
        }
    }

    /// The same, handed over by the claim numbered `claim`.
    pub(crate) const fn claimed(mut self, claim: i64) -> Self {
        self.claim = claim;
        self
    }

    /// The claim it was handed over by, which its verdict is written by where
    /// a [`Backlog`](crate::Backlog) handed it over.
    #[must_use]
    pub fn claim(&self) -> Claim {
        Claim::new(self.id.clone(), self.claim, self.attempt)
    }

    /// Its id.
    #[must_use]
    pub const fn id(&self) -> &MessageId {
        &self.id
    }

    /// The body its queue carried: an event as JSON, where its sender wrote
    /// one.
    #[must_use]
    pub fn body(&self) -> &str {
        &self.body
    }

    /// The number of this try, the first being 1.
    #[must_use]
    pub const fn attempt(&self) -> u32 {
        self.attempt
    }
}

/// A message as its handler is handed it: read back as its queue's type,
/// with its id, the number of its try and the event it came as.
pub struct Received<M> {
    id: MessageId,
    attempt: u32,
    event: Event,
    message: M,
}

/// The message is not shown: it is the application's.
impl<M> fmt::Debug for Received<M> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Received")
            .field("id", &self.id)
            .field("attempt", &self.attempt)
            .finish_non_exhaustive()
    }
}

impl<M> Received<M> {
    /// Its id, which work that must be done once is keyed by: a row
    /// written under it, or an `Idempotency-Key` a request carries. It is
    /// the same on every try.
    ///
    /// It is the event's own id where the event is of its queue's source,
    /// and otherwise one made of the source and the id, since the events of
    /// two systems may share an id.
    #[must_use]
    pub const fn id(&self) -> &MessageId {
        &self.id
    }

    /// The number of this try, the first being 1.
    #[must_use]
    pub const fn attempt(&self) -> u32 {
        self.attempt
    }

    /// The event it came as: its source and its type, and whatever
    /// attributes another system gave it.
    #[must_use]
    pub const fn event(&self) -> &Event {
        &self.event
    }

    /// The context of the span it was sent from, as the event carries it by
    /// W3C Trace Context: the parent of the span its work is done in, so
    /// that a trace follows a request into its job. None where it carries
    /// none that can be read.
    #[must_use]
    pub fn trace(&self) -> Option<SpanContext> {
        self.event.trace()
    }

    /// The message.
    #[must_use]
    pub const fn message(&self) -> &M {
        &self.message
    }

    /// The message, taken out.
    #[must_use]
    pub fn into_message(self) -> M {
        self.message
    }
}

/// What does the work of a queue's messages.
///
/// Any closure that takes a [`Received`] message and answers a future of
/// whether its work was done is one, as `|received| async move { … }` is;
/// a handler that needs the application's ports holds them, as such a
/// closure holds what it captures.
pub trait Handler<M>: Sync {
    /// Does the work of `received`, and answers whether it was done.
    ///
    /// A message is delivered at least once, so work that must not be done
    /// twice is keyed by [`Received::id`].
    ///
    /// # Errors
    ///
    /// [`WorkError`] where the work was not done: whether trying again may
    /// do it, and why.
    fn handle(&self, received: Received<M>) -> Handling<'_>;
}

impl<M, F, Fut> Handler<M> for F
where
    F: Fn(Received<M>) -> Fut + Sync,
    Fut: Future<Output = Result<(), WorkError>> + Send + 'static,
{
    fn handle(&self, received: Received<M>) -> Handling<'_> {
        Handling::new(self(received))
    }
}

/// The work a handler is doing on a message: a future that can be sent,
/// of whether the work was done, which a consumer waits for.
///
/// A handler is the application's own code, as often a closure as not,
/// and no port of the outside world with a `Dyn…` twin and forwards: a
/// closure is a handler, and a forward for `&` would be one twice. So its
/// future is a type of its own, which a handler that borrows from itself
/// makes as well as a closure does, and a consumer is held boxed whatever
/// its handler is.
pub struct Handling<'a>(Boxed<'a, Result<(), WorkError>>);

impl<'a> Handling<'a> {
    /// The work `future` does.
    #[must_use]
    pub fn new(future: impl Future<Output = Result<(), WorkError>> + Send + 'a) -> Self {
        Self(Box::pin(future))
    }
}

impl Future for Handling<'_> {
    type Output = Result<(), WorkError>;

    fn poll(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Self::Output> {
        self.0.as_mut().poll(context)
    }
}

/// A future shows nothing of what it does.
impl fmt::Debug for Handling<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Handling").finish_non_exhaustive()
    }
}

/// A queue and the handler of its messages: what takes a host's
/// [`Delivery`] and answers its [`Verdict`].
///
/// A wait it chooses is moved by a draw from its `random`, where the
/// queue's backoff is jittered; a source that has none, such as
/// `lunarlight-rand`'s `Undrawn`, leaves each wait as it is.
pub struct Consumer<M, H, R> {
    queue: Queue<M>,
    handler: H,
    random: R,
}

/// Neither the handler nor the source of draws is shown.
impl<M, H, R> fmt::Debug for Consumer<M, H, R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Consumer")
            .field("queue", &self.queue)
            .finish_non_exhaustive()
    }
}

impl<M: Message, H: Handler<M>, R: Random> Consumer<M, H, R> {
    /// The consumer of `queue`, whose messages `handler` does the work of,
    /// each wait it chooses moved by a draw from `random`.
    #[must_use]
    pub const fn new(queue: Queue<M>, handler: H, random: R) -> Self {
        Self {
            queue,
            handler,
            random,
        }
    }

    /// Its queue.
    #[must_use]
    pub const fn queue(&self) -> &Queue<M> {
        &self.queue
    }

    /// What comes of `delivery`: its message read and handed to the
    /// handler, and what the handler answered decided by the queue's
    /// [`Tries`](crate::Tries).
    ///
    /// A delivery whose try is past the last is set aside unread, as
    /// [`AsideKind::Lapsed`] says: the try before it was the last, and
    /// stopped without an answer. One whose body is no event, or whose
    /// message cannot be read, is set aside at once, as
    /// [`AsideKind::Unreadable`] says.
    ///
    /// One of a type its queue does not take is tried again as a failure that
    /// may pass is, since the next consumer may be of a later version that
    /// takes it, and is set aside after its last try, as
    /// [`AsideKind::Unknown`] says. The tries are the message's, whoever took
    /// it, so the later consumer has those that are left. None of these reaches
    /// a handler.
    pub async fn deliver(&self, delivery: Delivery) -> Verdict {
        let tries = self.queue.held_to();
        let Delivery {
            id, body, attempt, ..
        } = delivery;
        if let Some(lapsed) = Aside::lapsed(&tries, attempt) {
            return Verdict::Aside(lapsed);
        }
        let event = match opened(&body) {
            Ok(event) => event,
            Err(unreadable) => return unread(unreadable),
        };
        if !self.queue.envelope().takes(event.event_type()) {
            let named = Quoted::excerpt(event.event_type(), MOST_SHOWN);
            let said = format!("its queue takes no event of the type {named}");
            let failure = WorkError::again(&said);
            return match Verdict::decided(&tries, attempt, &failure, draw(&self.random)) {
                Verdict::Aside(_) => Verdict::Aside(Aside::new(AsideKind::Unknown, said)),
                again => again,
            };
        }
        let message = match held::<M>(&event) {
            Ok(message) => message,
            Err(unreadable) => return unread(unreadable),
        };
        let received = Received {
            id,
            attempt,
            event,
            message,
        };
        match self.handler.handle(received).await {
            Ok(()) => Verdict::Done,
            Err(failure) => Verdict::decided(&tries, attempt, &failure, draw(&self.random)),
        }
    }
}

/// The most characters of an event's type a reason shows: another system
/// wrote it, at any length.
const MOST_SHOWN: usize = 128;

/// The verdict on a delivery that is `unreadable`, which no try would read.
fn unread(unreadable: Unreadable) -> Verdict {
    Verdict::Aside(Aside::new(AsideKind::Unreadable, unreadable))
}

#[cfg(test)]
mod tests;
