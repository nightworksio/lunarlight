//! The platforms `lunarlight-gateway` holds sessions with, scripted: a
//! socket Discord greets and takes a session up on, and the request Slack
//! opens a connection with, which the gateway's tests and those of each
//! host that serves one run over; and a bot and an app that keep what
//! their session hands them, each platform's [`Handler`] faked.
//!
//! [`Handler`]: lunarlight_gateway::discord::Handler

pub mod discord;
pub mod slack;

use std::future::{Ready, ready};
use std::sync::Arc;

use lunarlight_gateway::Flow;

use crate::held::Held;

/// Whether a fake handler stops its session on an event.
type Stop<E> = dyn Fn(&E) -> bool + Send + Sync;

/// The events a fake handler of either platform keeps, in order, and the
/// first it stops its session on. Its clones keep into one list.
struct Keeping<E> {
    stop: Arc<Stop<E>>,
    seen: Arc<Held<Vec<E>>>,
}

impl<E: Clone> Keeping<E> {
    /// Nothing kept yet, stopping on the first event `stop` answers yes of.
    fn new(stop: impl Fn(&E) -> bool + Send + Sync + 'static) -> Self {
        Self {
            stop: Arc::new(stop),
            seen: Arc::default(),
        }
    }

    /// Keeps `event`, and says whether the session is served on after it.
    fn keep(&self, event: E) -> Flow {
        let stops = (self.stop)(&event);
        self.seen.lock().push(event);
        if stops { Flow::Stop } else { Flow::On }
    }

    /// Keeps `event`, and is ready at once with whether the session is
    /// served on after it, as a handler answers.
    fn handed(&self, event: E) -> Ready<Flow> {
        ready(self.keep(event))
    }

    /// Each event kept, in the order it was.
    fn seen(&self) -> Vec<E> {
        self.seen.lock().clone()
    }

    /// How many events were kept, which is all a fake's `Debug` shows: an
    /// event may carry what a person wrote.
    fn count(&self) -> usize {
        self.seen.lock().len()
    }
}

impl<E> Clone for Keeping<E> {
    fn clone(&self) -> Self {
        Self {
            stop: Arc::clone(&self.stop),
            seen: Arc::clone(&self.seen),
        }
    }
}
