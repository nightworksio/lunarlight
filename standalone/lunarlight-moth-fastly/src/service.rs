//! An application as a Compute service serves it, with the queue the service
//! keeps itself.

use std::fmt;
use std::sync::Arc;
use std::task::Poll;

use lunarlight_moth::{App, Level, Line};
use lunarlight_moth_queue::AppQueues as _;
use lunarlight_port::poll_once;
use lunarlight_queue::{Backlog, DynBacklog, Polled, Queues};

/// An application as a Compute service serves it: the application, and the
/// queue the service keeps itself, where it keeps one.
///
/// The function `serve` is handed answers one, or the application alone
/// where it has no queue.
pub struct Service<C> {
    pub(crate) app: App<C>,
    pub(crate) queue: Option<Kept>,
}

/// The queue a service keeps itself.
pub(crate) type Kept = Arc<dyn DynBacklog + Send>;

/// Whether it keeps a queue.
impl<C> fmt::Debug for Service<C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Service")
            .field("queue", &self.queue.is_some())
            .finish_non_exhaustive()
    }
}

/// An application with no queue.
impl<C> From<App<C>> for Service<C> {
    fn from(app: App<C>) -> Self {
        Self { app, queue: None }
    }
}

impl<C: Send + Sync + 'static> Service<C> {
    /// `app`, with a batch of `queue` handed to its consumers after each
    /// request it answers.
    ///
    /// **A Compute service has no timer.** Nothing is done but beside a
    /// request, once its answer is sent: a message waits for the next request
    /// the service takes, and one held back until later for the first request
    /// after that. A service nobody asks anything does no work.
    ///
    /// The queue is a `lunarlight_queue`'s `KvQueue` over a KV store of
    /// Fastly's, made with `KvQueue::shared`: Fastly does not promise that of
    /// several writers one wins, so two requests may be handed one message at
    /// once. `KvQueue::new` does not take the store, whose reads may be old too.
    /// The application's context holds a clone it sends with.
    ///
    /// One in the program's memory ends with the request, so the application
    /// does not start over it.
    #[must_use]
    pub fn polling<B: Backlog + Send + 'static>(app: App<C>, queue: Arc<B>) -> Self {
        Self {
            app: app.over_lasting(&*queue),
            queue: Some(queue),
        }
    }
}

/// Hands a batch of each queue of `queues` that `queue` keeps to its
/// consumer, and answers the line the host writes of it, through the redactor
/// of `app`: none where nothing was due.
///
/// It is polled once, as the answer is. A consumer that waits for what never
/// comes is cut, and its message is due again once its claim is over.
pub(crate) fn polled<C>(app: &App<C>, queue: &Kept, queues: &Queues) -> Option<Line>
where
    C: Send + Sync + 'static,
{
    let mut polled = Polled::default();
    let (level, said) = match poll_once(polled.rounds(queue, queues, 1)) {
        Poll::Ready(Ok(())) if polled == Polled::default() => return None,
        Poll::Ready(Ok(())) => (Level::Info, polled.to_string()),
        Poll::Ready(Err(fault)) => (
            Level::Error,
            format!("the queues could not be polled: {fault}"),
        ),
        Poll::Pending => (
            Level::Error,
            "a consumer of the queues waited for what nothing here wakes".to_owned(),
        ),
    };
    Some(app.host_line(level, &format!("lunarlight-moth-fastly: {said}")))
}

#[cfg(test)]
mod tests;
