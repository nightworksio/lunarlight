//! The records of a run's steps that are under way, so that a run lets go of no
//! work in its middle.
//!
//! A body may ask for steps at once, and then lets go of them all as the first
//! of them hands it an error. A try cut off so has done its work, or a part of
//! it, and has no record: the next run would do it again, or nobody would know
//! of it. So a step holds its error back, and drives what is under way itself,
//! whoever asked for it.

use std::future::poll_fn;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError, TryLockError, Weak};
use std::task::{Context, Poll, Wake, Waker};
use std::thread::{self, ThreadId};

use lunarlight_port::Boxed;

use crate::stop::StopError;

/// What a journal answers of a try or a sleep: its record, or why the run stops.
type Recorded = Result<Vec<u8>, StopError>;

/// Those who wait for one record. Its work wakes them all, as any of them may
/// have been let go of.
#[derive(Default)]
struct Waiting(Mutex<Vec<Waker>>);

impl Waiting {
    /// One more waits, once however often it says so.
    fn join(&self, waker: &Waker) {
        let mut waiting = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if !waiting.iter().any(|one| one.will_wake(waker)) {
            waiting.push(waker.clone());
        }
    }

    fn wake_all(&self) {
        let waiting = std::mem::take(&mut *self.0.lock().unwrap_or_else(PoisonError::into_inner));
        waiting.into_iter().for_each(Waker::wake);
    }
}

impl Wake for Waiting {
    fn wake(self: Arc<Self>) {
        self.wake_all();
    }
}

/// How far a record is.
enum Far {
    Going(Boxed<'static, Recorded>),
    Came(Recorded),
}

/// A record under way: whoever polls it takes it further, and each is answered
/// what it came to.
pub(crate) struct Begun {
    /// The name of the step it is of.
    step: String,
    /// Whether it is of a wait, and not of work.
    waits: bool,
    far: Mutex<Far>,
    /// The thread that takes it further at the moment.
    by: Mutex<Option<ThreadId>>,
    waiting: Arc<Waiting>,
}

impl Begun {
    /// What it came to, once it has.
    pub(crate) async fn came(&self) -> Recorded {
        poll_fn(|context| self.poll(context)).await
    }

    fn taken_by(&self, thread: Option<ThreadId>) {
        *self.by.lock().unwrap_or_else(PoisonError::into_inner) = thread;
    }

    /// Whether this is asked by its own work.
    fn is_asking(&self) -> bool {
        let by = *self.by.lock().unwrap_or_else(PoisonError::into_inner);
        by == Some(thread::current().id())
    }

    fn poll(&self, context: &Context<'_>) -> Poll<Recorded> {
        // Before the work is looked at, so that no wake falls in between.
        self.waiting.join(context.waker());
        let mut far = match self.far.try_lock() {
            Ok(far) => far,
            Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
            // Another takes it further at this moment, and its wake is ours too.
            Err(TryLockError::WouldBlock) => return Poll::Pending,
        };
        let came = match &mut *far {
            Far::Came(came) => return Poll::Ready(came.clone()),
            Far::Going(work) => {
                let waker = Waker::from(Arc::clone(&self.waiting));
                self.taken_by(Some(thread::current().id()));
                let polled = work.as_mut().poll(&mut Context::from_waker(&waker));
                self.taken_by(None);
                match polled {
                    Poll::Ready(came) => came,
                    Poll::Pending => return Poll::Pending,
                }
            }
        };
        *far = Far::Came(came.clone());
        drop(far);
        self.waiting.wake_all();
        Poll::Ready(came)
    }
}

/// The records of one run that are under way. It keeps none alive: one whose
/// step was let go of is over.
#[derive(Default)]
pub(crate) struct UnderWay {
    records: Mutex<Vec<Weak<Begun>>>,
    /// Whether a step waits for the body to be given one more turn.
    turn: AtomicBool,
    /// How many failures wait for the work beside them.
    failures: AtomicUsize,
    /// Those who wait until there is none.
    settled: Waiting,
}

/// A failure that waits for the work beside it, until it is dropped.
struct Failing<'a>(&'a UnderWay);

impl Drop for Failing<'_> {
    fn drop(&mut self) {
        self.0.failures.fetch_sub(1, Ordering::SeqCst);
        self.0.turn.store(true, Ordering::SeqCst);
        self.0.settled.wake_all();
    }
}

impl UnderWay {
    /// What `work` records for the step `step`, under way from its first poll,
    /// `waits` saying that it is of a wait.
    pub(crate) fn begin(
        &self,
        step: &str,
        waits: bool,
        work: Boxed<'static, Recorded>,
    ) -> Arc<Begun> {
        let begun = Arc::new(Begun {
            step: step.to_owned(),
            waits,
            far: Mutex::new(Far::Going(work)),
            by: Mutex::new(None),
            waiting: Arc::default(),
        });
        let mut records = self.records.lock().unwrap_or_else(PoisonError::into_inner);
        records.retain(|one| one.strong_count() > 0);
        records.push(Arc::downgrade(&begun));
        begun
    }

    /// Those whose step has not been let go of.
    fn records(&self) -> Vec<Arc<Begun>> {
        let records = self.records.lock().unwrap_or_else(PoisonError::into_inner);
        records.iter().filter_map(Weak::upgrade).collect()
    }

    /// The step whose own work asks this, where one does.
    pub(crate) fn asking(&self) -> Option<String> {
        let records = self.records();
        let asking = records.iter().find(|one| one.is_asking())?;
        Some(asking.step.clone())
    }

    /// Whether no failure waits for the work beside it. Whoever asks is woken
    /// once none does.
    fn is_settled(&self, context: &Context<'_>) -> bool {
        self.settled.join(context.waker());
        self.failures.load(Ordering::SeqCst) == 0
    }

    /// Answers once no failure waits for the work beside it: nothing is begun
    /// meanwhile.
    pub(crate) async fn settled(&self) {
        poll_fn(|context| {
            if self.is_settled(context) {
                Poll::Ready(())
            } else {
                Poll::Pending
            }
        })
        .await;
    }

    /// Answers once the work under way is recorded, and leaves the waits: what
    /// a failure waits for before the body is handed it.
    pub(crate) async fn worked(&self) {
        self.failures.fetch_add(1, Ordering::SeqCst);
        let _failing = Failing(self);
        poll_fn(|context| {
            let records = self.records().into_iter().filter(|one| !one.waits);
            let going = records.filter(|one| one.poll(context).is_pending()).count();
            if going == 0 {
                Poll::Ready(())
            } else {
                Poll::Pending
            }
        })
        .await;
    }

    /// Answers once the body is still: nothing is under way, no failure is to be
    /// handed to it, and nothing is begun in the turn each of its branches is
    /// given after. It is what a step that sleeps waits for before the body is
    /// handed its stop, after which no step begins.
    ///
    /// All that is under way is polled each time, as one may hold what another
    /// waits for, and none is kept from being let go of.
    pub(crate) async fn still(&self) {
        let mut rested = false;
        poll_fn(|context| {
            let records = self.records().into_iter();
            let going = records.filter(|one| one.poll(context).is_pending()).count();
            if !self.is_settled(context) || going > 0 {
                rested = false;
                return Poll::Pending;
            }
            if rested {
                return Poll::Ready(());
            }
            rested = true;
            self.turn.store(true, Ordering::SeqCst);
            context.waker().wake_by_ref();
            Poll::Pending
        })
        .await;
    }

    /// Whether a step asked since this was last asked for the body to be given
    /// one more turn.
    fn turn(&self) -> bool {
        self.turn.swap(false, Ordering::SeqCst)
    }

    /// What `body` comes to. A turn a step asks for is given at once, so that a
    /// run whose every record answers at once does too.
    pub(crate) async fn driven<F: Future + Unpin>(&self, mut body: F) -> F::Output {
        poll_fn(|context| {
            loop {
                if let Poll::Ready(came) = Pin::new(&mut body).poll(context) {
                    return Poll::Ready(came);
                }
                if !self.turn() {
                    return Poll::Pending;
                }
            }
        })
        .await
    }
}

#[cfg(test)]
mod tests;
