//! A delivery as a host hands it over, the handler that does a message's
//! work, and the consumer that brings the two together.

use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};

use lunarlight_port::Boxed;
use lunarlight_rand::{Random, draw};

use crate::Failure;
use crate::message::{Message, Unreadable, opened, read};
use crate::name::MessageId;
use crate::sender::Queue;
use crate::tries::{Aside, AsideKind, Tries, Verdict};

/// A message as a host delivers it: its id, its message as JSON, and the
/// number of this try, the first being 1.
///
/// The host counts the tries: Workers Queues' `attempts`, SQS's
/// `ApproximateReceiveCount`, a table's own count. A try that stopped
/// half way is counted, so a message that stops whatever handles it is
/// set aside once it has been tried as often as it may.
#[derive(Clone, PartialEq, Eq)]
pub struct Delivery {
    id: MessageId,
    json: String,
    attempt: u32,
}

/// The message is shown by its length alone: it is the application's, and
/// may hold a person's address or a credential.
impl fmt::Debug for Delivery {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Delivery")
            .field("id", &self.id)
            .field("json", &format_args!("{} bytes", self.json.len()))
            .field("attempt", &self.attempt)
            .finish()
    }
}

impl Delivery {
    /// The message `id`, whose JSON is `json`, on its try numbered
    /// `attempt`. A host that counts from 0, or not at all, gives 1 for the
    /// first: a try numbered 0 is taken as the first.
    #[must_use]
    pub fn new(id: MessageId, json: impl Into<String>, attempt: u32) -> Self {
        Self {
            id,
            json: json.into(),
            attempt: attempt.max(1),
        }
    }

    /// The message a host's queue carried in one body, as
    /// [`Outgoing::envelope`](crate::Outgoing::envelope) wrote it, on its
    /// try numbered `attempt`.
    ///
    /// # Errors
    ///
    /// [`Unreadable`] where `text` is not such a body: no JSON, no id or an
    /// id that is not one, or no message. Its message is not read here,
    /// which is its consumer's to do.
    pub fn from_envelope(text: &str, attempt: u32) -> Result<Self, Unreadable> {
        let (id, json) = opened(text)?;
        Ok(Self::new(id, json, attempt))
    }

    /// Its id.
    #[must_use]
    pub const fn id(&self) -> &MessageId {
        &self.id
    }

    /// The message, as JSON.
    #[must_use]
    pub fn json(&self) -> &str {
        &self.json
    }

    /// The number of this try, the first being 1.
    #[must_use]
    pub const fn attempt(&self) -> u32 {
        self.attempt
    }
}

/// A message as its handler is handed it: read back as its queue's type,
/// with its id and the number of its try.
pub struct Received<M> {
    id: MessageId,
    attempt: u32,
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
    /// written under it, or an `Idempotency-Key` a request carries.
    #[must_use]
    pub const fn id(&self) -> &MessageId {
        &self.id
    }

    /// The number of this try, the first being 1.
    #[must_use]
    pub const fn attempt(&self) -> u32 {
        self.attempt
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
    /// [`Failure`] where the work was not done: whether trying again may
    /// do it, and why.
    fn handle(&self, received: Received<M>) -> Handling<'_>;
}

impl<M, F, Fut> Handler<M> for F
where
    F: Fn(Received<M>) -> Fut + Sync,
    Fut: Future<Output = Result<(), Failure>> + Send + 'static,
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
pub struct Handling<'a>(Boxed<'a, Result<(), Failure>>);

impl<'a> Handling<'a> {
    /// The work `future` does.
    #[must_use]
    pub fn new(future: impl Future<Output = Result<(), Failure>> + Send + 'a) -> Self {
        Self(Box::pin(future))
    }
}

impl Future for Handling<'_> {
    type Output = Result<(), Failure>;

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
    /// [`Tries`].
    ///
    /// A delivery whose try is past the last is set aside unread, as
    /// [`AsideKind::Lapsed`] says: the try before it was the last, and
    /// stopped without an answer. One whose message cannot be read is set
    /// aside at once, as [`AsideKind::Unreadable`] says, and reaches no
    /// handler.
    pub async fn deliver(&self, delivery: Delivery) -> Verdict {
        let tries = self.queue.held_to();
        let Delivery { id, json, attempt } = delivery;
        if let Some(lapsed) = lapsed(&tries, attempt) {
            return lapsed;
        }
        let message = match read::<M>(&json) {
            Ok(message) => message,
            Err(unreadable) => {
                return Verdict::Aside(Aside::new(AsideKind::Unreadable, unreadable));
            }
        };
        let received = Received {
            id,
            attempt,
            message,
        };
        match self.handler.handle(received).await {
            Ok(()) => Verdict::Done,
            Err(failure) => tries.decide(attempt, &failure, draw(&self.random)),
        }
    }
}

/// The verdict on a try numbered `attempt` that is past the last of
/// `tries`, where it is.
pub(crate) fn lapsed(tries: &Tries, attempt: u32) -> Option<Verdict> {
    let most = tries.most();
    (attempt > most).then(|| {
        let said = format!("its last try, {most} of {most}, stopped without an answer");
        Verdict::Aside(Aside::new(AsideKind::Lapsed, said))
    })
}

#[cfg(test)]
mod tests;
