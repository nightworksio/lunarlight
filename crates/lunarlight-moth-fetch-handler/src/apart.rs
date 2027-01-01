//! The work of one request among the others of its isolate, run by its own
//! request alone, and let go of where that request is gone.
//!
//! An isolate of Cloudflare Workers takes many requests at once on one
//! thread, and the executor of `wasm-bindgen` polls every future of it from
//! one queue, in the turn of whoever woke one. Between two requests that goes
//! wrong in three ways, whatever the one waits for the other with, a lock, a
//! gate or a pipe:
//!
//! - The runtime counts what a request itself has under way, a timer, a
//!   `fetch`, and not that another is to wake it. One that waits for another
//!   alone is cancelled as hung.
//! - What another wakes is polled in that other's turn, where it may not touch
//!   its own request, body or sockets, and what it begins belongs to the other.
//! - A request the runtime cuts is never polled again, and its future is never
//!   dropped: a turn at a lock it held is held for good.
//!
//! So each piece of work is polled by its own request and by no other, has a
//! beat of its own under way, and is dropped by another's beat once its own has
//! stopped, which gives back all it held. It holds for everything that waits by
//! a waker, and nothing that waits knows of it.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context, Poll, Wake, Waker};

/// A future on the one thread of an isolate.
pub(crate) type Local = Pin<Box<dyn Future<Output = ()>>>;

/// What has a request that waits for it go on, from whichever request it is
/// called.
pub(crate) type Crosses = Arc<dyn Fn() + Send + Sync>;

/// What the runtime does for the request a piece of work is of.
pub(crate) trait Turns {
    /// The request's next beat: a timer of its own.
    fn beat(&self) -> Local;

    /// What another request calls to have this one go on, and the wait for
    /// that, which ends in this one's own turn.
    fn crossing(&self) -> (Crosses, Local);
}

/// How many rounds of beats a piece of work may miss before its request is
/// taken to be gone.
///
/// A round is over once one of the others beat again, so a thread that was
/// busy, and beat late for everybody, misses none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Misses(u64);

impl Misses {
    /// Of an event, whose timers the runtime holds back for nothing.
    pub(crate) const EVENT: Self = Self(8);

    /// Of a Durable Object, whose timers wait while it reads its storage or
    /// runs `blockConcurrencyWhile`, for thirty seconds at most: twice that, in
    /// quarters of a second.
    pub(crate) const OBJECT: Self = Self(240);
}

/// A piece of work under way, and when its request last beat.
struct Work {
    /// The work, until it is done or let go of.
    future: RefCell<Option<Local>>,
    /// The round of its last beat.
    round: Cell<u64>,
    misses: Misses,
}

/// Every piece of work under way in an isolate.
pub(crate) struct Live {
    round: Cell<u64>,
    drawn: Cell<u64>,
    works: RefCell<BTreeMap<u64, Rc<Work>>>,
    /// How many beats the work polled last may miss, which what it begins takes
    /// over.
    misses: Cell<Misses>,
}

impl Live {
    /// None under way.
    pub(crate) const fn new() -> Self {
        Self {
            round: Cell::new(0),
            drawn: Cell::new(0),
            works: RefCell::new(BTreeMap::new()),
            misses: Cell::new(Misses::EVENT),
        }
    }

    /// How many beats a piece of work begun here may miss: as many as the one
    /// that begins it.
    pub(crate) fn misses(&self) -> Misses {
        self.misses.get()
    }

    /// How many are under way.
    #[cfg(test)]
    fn under_way(&self) -> usize {
        self.works.borrow().len()
    }

    /// Takes `future` in, and answers what it is known by.
    fn take_in(&self, future: Local, misses: Misses) -> (u64, Rc<Work>) {
        let id = self.drawn.get();
        self.drawn.set(id.wrapping_add(1));
        let work = Rc::new(Work {
            future: RefCell::new(Some(future)),
            round: Cell::new(self.round.get()),
            misses,
        });
        self.works.borrow_mut().insert(id, Rc::clone(&work));
        (id, work)
    }

    /// Lets go of the work known by `id`, and drops it.
    fn let_go(&self, id: u64) {
        let gone = self.works.borrow_mut().remove(&id);
        drop(gone.map(|work| work.future.take()));
    }

    /// `work` beat: every other that missed too many rounds is dropped, and
    /// gives back what it held.
    fn beat(&self, work: &Work) {
        if work.round.get() == self.round.get() {
            self.round.set(self.round.get().saturating_add(1));
        }
        let round = self.round.get();
        work.round.set(round);
        let missed = |work: &Work| round.saturating_sub(work.round.get()) > work.misses.0;
        let gone: Vec<u64> = {
            let works = self.works.borrow();
            let gone = works.iter().filter(|(_, work)| missed(work));
            gone.map(|(id, _)| *id).collect()
        };
        // Dropped one by one with nothing borrowed: what one gives back may wake
        // others, which are polled in turns of their own.
        for id in gone {
            self.let_go(id);
        }
    }
}

/// What the work is polled with: it notes that it was woken, and has its own
/// request go on.
struct Woken {
    woken: AtomicBool,
    crosses: Mutex<Crosses>,
}

impl Woken {
    /// What has the request go on.
    fn crosses(&self) -> Crosses {
        let crosses = self.crosses.lock().unwrap_or_else(PoisonError::into_inner);
        Arc::clone(&crosses)
    }

    /// Has `crosses` do so from here on.
    fn cross_by(&self, crosses: Crosses) {
        *self.crosses.lock().unwrap_or_else(PoisonError::into_inner) = crosses;
    }
}

impl Wake for Woken {
    fn wake(self: Arc<Self>) {
        self.wake_by_ref();
    }

    fn wake_by_ref(self: &Arc<Self>) {
        if !self.woken.swap(true, Ordering::AcqRel) {
            (self.crosses())();
        }
    }
}

/// A piece of work run by its own request, answering as it does.
pub(crate) struct Apart<H, T> {
    turns: H,
    live: Rc<Live>,
    id: u64,
    work: Rc<Work>,
    answer: Rc<Cell<Option<T>>>,
    woken: Arc<Woken>,
    beat: Local,
    crossing: Local,
}

impl<H, T> fmt::Debug for Apart<H, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Apart").finish_non_exhaustive()
    }
}

// Nothing of it is pinned in place: each future it holds is boxed.
impl<H, T> Unpin for Apart<H, T> {}

impl<H: Turns, T: 'static> Apart<H, T> {
    /// `future`, among those of `live`, which may miss `misses` beats. It is
    /// made in the turn of the request it is of.
    pub(crate) fn new(
        turns: H,
        live: Rc<Live>,
        misses: Misses,
        future: impl Future<Output = T> + 'static,
    ) -> Self {
        let answer = Rc::new(Cell::new(None));
        let told = Rc::clone(&answer);
        let future = Box::pin(async move { told.set(Some(future.await)) });
        let (id, work) = live.take_in(future, misses);
        let (crosses, crossing) = turns.crossing();
        let beat = turns.beat();
        Self {
            turns,
            live,
            id,
            work,
            answer,
            // It is polled first as though it was woken.
            woken: Arc::new(Woken {
                woken: AtomicBool::new(true),
                crosses: Mutex::new(crosses),
            }),
            beat,
            crossing,
        }
    }

    /// Polls the work, where it is not let go of: whether it is done.
    fn polled(&self) -> bool {
        let Some(mut future) = self.work.future.take() else {
            return false;
        };
        let waker = Waker::from(Arc::clone(&self.woken));
        let before = self.live.misses.replace(self.work.misses);
        let done = future.as_mut().poll(&mut Context::from_waker(&waker));
        self.live.misses.set(before);
        if done.is_pending() {
            *self.work.future.borrow_mut() = Some(future);
        }
        done.is_ready()
    }
}

impl<H: Turns, T: 'static> Future for Apart<H, T> {
    type Output = T;

    fn poll(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<T> {
        let this = self.get_mut();
        while this.beat.as_mut().poll(context).is_ready() {
            this.live.beat(&this.work);
            this.beat = this.turns.beat();
        }
        // The next crossing is there before the work is polled, so that a wake
        // while it is polled is one.
        while this.crossing.as_mut().poll(context).is_ready() {
            let (crosses, crossing) = this.turns.crossing();
            this.woken.cross_by(crosses);
            this.crossing = crossing;
        }
        if this.woken.woken.swap(false, Ordering::AcqRel)
            && this.polled()
            && let Some(answer) = this.answer.take()
        {
            return Poll::Ready(answer);
        }
        Poll::Pending
    }
}

impl<H, T> Drop for Apart<H, T> {
    fn drop(&mut self) {
        self.live.let_go(self.id);
    }
}

#[cfg(test)]
mod tests;
