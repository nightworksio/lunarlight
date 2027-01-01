//! One start for every event an isolate or a process takes.

use std::cell::{Cell, RefCell};
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context, Poll, Waker};

/// Where an isolate's application stands.
enum Stage<T> {
    /// Nothing started it, or the last start failed or was given up on.
    Unstarted,
    /// A start is under way.
    Starting(Rc<Start>),
    /// It started.
    Started(T),
}

/// How a start ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Ended {
    /// It is under way.
    #[default]
    Not,
    /// The application did not start.
    Failed,
    /// It started, or the event that made the start gave it up.
    Otherwise,
}

/// One start, and the events that wait for its end.
#[derive(Default)]
struct Start {
    ended: Cell<Ended>,
    waiting: RefCell<Vec<Waker>>,
}

impl Start {
    /// It ended as `how`: each event that waits for it is woken.
    fn end(&self, how: Ended) {
        self.ended.set(how);
        self.waiting.take().into_iter().for_each(Waker::wake);
    }
}

/// The application an isolate serves, started once for all its events.
///
/// An isolate of a Worker, and a process of Deno, Node or Bun, takes one
/// event after another, and several at once while one waits, all on its one
/// thread that runs JavaScript. The first to find nothing
/// started starts it, and those that arrive while it does wait for that
/// start rather than make one of their own: a start runs migrations, and
/// two at once would only take turns at their lease. A start that fails
/// leaves nothing started, so the next event tries again, and the events
/// that waited on it are told it failed rather than trying at once again
/// together. A start given up on before it ended, as where the runtime cut the
/// event that made it, says nothing of the application: the first of those
/// that waited makes another, and the others wait for that one.
pub struct Gate<T> {
    stage: RefCell<Stage<T>>,
}

impl<T: Clone> Gate<T> {
    /// Nothing started yet.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            stage: RefCell::new(Stage::Unstarted),
        }
    }

    /// The started application, started with `start` where nothing is
    /// started or starting; `None` where the start this made or waited on
    /// failed.
    ///
    /// One that waited on a start that was given up on makes it itself.
    pub async fn started<F>(&self, start: impl FnOnce() -> F) -> Option<T>
    where
        F: Future<Output = Option<T>>,
    {
        loop {
            let other = match &*self.stage.borrow() {
                Stage::Started(started) => return Some(started.clone()),
                Stage::Starting(other) => Rc::clone(other),
                Stage::Unstarted => break,
            };
            Waited { start: &other }.await;
            if other.ended.get() == Ended::Failed {
                return None;
            }
        }
        let own = Rc::new(Start::default());
        *self.stage.borrow_mut() = Stage::Starting(Rc::clone(&own));
        let mut starting = Starting {
            gate: self,
            own: &own,
            settled: false,
        };
        let started = start().await;
        starting.settled = true;
        let (stage, how) = match &started {
            Some(started) => (Stage::Started(started.clone()), Ended::Otherwise),
            None => (Stage::Unstarted, Ended::Failed),
        };
        *self.stage.borrow_mut() = stage;
        own.end(how);
        started
    }
}

impl<T: Clone> Default for Gate<T> {
    fn default() -> Self {
        Self::new()
    }
}

/// A start under way, which is given up on where it is dropped before it ends:
/// the events that wait on it would otherwise wait for ever.
struct Starting<'a, T: Clone> {
    gate: &'a Gate<T>,
    own: &'a Start,
    settled: bool,
}

impl<T: Clone> Drop for Starting<'_, T> {
    fn drop(&mut self) {
        if !self.settled {
            *self.gate.stage.borrow_mut() = Stage::Unstarted;
            self.own.end(Ended::Otherwise);
        }
    }
}

/// The end of a start another event made.
struct Waited<'a> {
    start: &'a Start,
}

impl Future for Waited<'_> {
    type Output = ();

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        if self.start.ended.get() != Ended::Not {
            return Poll::Ready(());
        }
        let mut waiting = self.start.waiting.borrow_mut();
        if !waiting.iter().any(|waker| waker.will_wake(cx.waker())) {
            waiting.push(cx.waker().clone());
        }
        Poll::Pending
    }
}

#[cfg(test)]
mod tests;
