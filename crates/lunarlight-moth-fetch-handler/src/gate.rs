//! One start for every event an isolate or a process takes.

use std::cell::RefCell;
use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll, Waker};

/// Where an isolate's application stands.
enum Stage<T> {
    /// Nothing started it, or the last start failed.
    Unstarted,
    /// A start is under way, and these wait for it.
    Starting(Vec<Waker>),
    /// It started.
    Started(T),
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
/// together.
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
    /// A start given up on before it ends, as when its event is cancelled,
    /// counts as one that failed.
    pub async fn started<F>(&self, start: impl FnOnce() -> F) -> Option<T>
    where
        F: Future<Output = Option<T>>,
    {
        let waits = {
            let mut stage = self.stage.borrow_mut();
            if let Stage::Started(started) = &*stage {
                return Some(started.clone());
            }
            let waits = matches!(*stage, Stage::Starting(_));
            if !waits {
                *stage = Stage::Starting(Vec::new());
            }
            waits
        };
        if waits {
            Waited { gate: self }.await;
            return match &*self.stage.borrow() {
                Stage::Started(started) => Some(started.clone()),
                Stage::Unstarted | Stage::Starting(_) => None,
            };
        }
        let mut starting = Starting {
            gate: self,
            settled: false,
        };
        let started = start().await;
        starting.settled = true;
        self.settle(started.clone());
        started
    }

    /// The start ended with `started`: each event that waited for it is
    /// woken.
    fn settle(&self, started: Option<T>) {
        let now = started.map_or(Stage::Unstarted, Stage::Started);
        let before = std::mem::replace(&mut *self.stage.borrow_mut(), now);
        if let Stage::Starting(waiting) = before {
            waiting.into_iter().for_each(Waker::wake);
        }
    }
}

impl<T: Clone> Default for Gate<T> {
    fn default() -> Self {
        Self::new()
    }
}

/// A start under way, which counts as failed where it is dropped before it
/// ends: the events that wait on it would otherwise wait for ever.
struct Starting<'a, T: Clone> {
    gate: &'a Gate<T>,
    settled: bool,
}

impl<T: Clone> Drop for Starting<'_, T> {
    fn drop(&mut self) {
        if !self.settled {
            self.gate.settle(None);
        }
    }
}

/// The end of a start another event made.
struct Waited<'a, T> {
    gate: &'a Gate<T>,
}

impl<T> Future for Waited<'_, T> {
    type Output = ();

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        match &mut *self.gate.stage.borrow_mut() {
            Stage::Starting(waiting) => {
                if !waiting.iter().any(|waker| waker.will_wake(cx.waker())) {
                    waiting.push(cx.waker().clone());
                }
                Poll::Pending
            }
            Stage::Unstarted | Stage::Started(_) => Poll::Ready(()),
        }
    }
}

#[cfg(test)]
mod tests;
