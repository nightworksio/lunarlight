//! Questions given up: by a newer one of their kind, or as their page is
//! left.
//!
//! Both are one line of turns: each question takes the next, and a turn that
//! is over is given up, its future dropped, which gives up the request under
//! it.

use std::collections::BTreeMap;
use std::fmt;
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll, Waker};

/// The questions of one kind, of which only the last asked matters: a list
/// as its filter is typed, a note as another is opened.
///
/// An answer to a question before the last is never handed over, even one
/// that arrived first.
///
/// ```
/// use lunarlight_client::Newest;
/// use lunarlight_testkit::answered;
///
/// let searches = Newest::new();
/// let first = searches.ask(async { "the answer to `no`" });
/// let last = searches.ask(async { "the answer to `note`" });
/// assert_eq!(answered(first)?, None);
/// assert_eq!(answered(last)?, Some("the answer to `note`"));
/// # Ok::<(), lunarlight_testkit::StillWaiting>(())
/// ```
#[derive(Debug, Default)]
pub struct Newest(Arc<Line>);

impl Newest {
    /// A kind of question, none asked yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// What `question` answers, or nothing once a newer one is asked, or
    /// [`forget`](Self::forget) is called. It takes its place as this is
    /// called and not as it is first waited on.
    pub fn ask<F: Future>(&self, question: F) -> Until<F> {
        let turn = self.0.turn();
        self.0.end_before(turn);
        Until::new(&self.0, turn, question)
    }

    /// Gives up the question under way, as a filter that is cleared does.
    pub fn forget(&self) {
        let next = self.0.turn();
        self.0.end_before(next);
    }
}

/// Every question a page asked, given up as the page is left: as this is
/// dropped.
///
/// ```
/// use lunarlight_client::Visit;
/// use lunarlight_testkit::answered;
///
/// let page = Visit::new();
/// let note = page.hold(async { "a note" });
/// let list = page.hold(async { "a list" });
/// assert_eq!(answered(note)?, Some("a note"));
/// drop(page);
/// assert_eq!(answered(list)?, None);
/// # Ok::<(), lunarlight_testkit::StillWaiting>(())
/// ```
#[derive(Debug, Default)]
pub struct Visit(Arc<Line>);

impl Visit {
    /// A page that is open.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// What `question` answers, or nothing once the page is left.
    pub fn hold<F: Future>(&self, question: F) -> Until<F> {
        Until::new(&self.0, self.0.turn(), question)
    }
}

impl Drop for Visit {
    fn drop(&mut self) {
        self.0.end_before(u64::MAX);
    }
}

/// The turns questions take.
#[derive(Default)]
struct Line(Mutex<Turns>);

/// A line's turns.
#[derive(Default)]
struct Turns {
    /// The turn the next question takes.
    next: u64,
    /// The first turn that is not over.
    from: u64,
    /// What wakes each question that waits, by its turn.
    waiting: BTreeMap<u64, Waker>,
}

impl Line {
    /// Its turns. Nothing panics while they are held, so none are left half
    /// changed.
    fn turns(&self) -> MutexGuard<'_, Turns> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The next turn.
    fn turn(&self) -> u64 {
        let mut turns = self.turns();
        let turn = turns.next;
        turns.next = turn.saturating_add(1);
        turn
    }

    /// Ends every turn before `first`, and wakes each question of one, so
    /// that it is given up as it is polled next. They are woken with the
    /// turns let go, as a waker may poll at once.
    fn end_before(&self, first: u64) {
        let over = {
            let mut turns = self.turns();
            // Of two questions asked at once on two threads, the one before
            // may come here last, and takes back nothing.
            turns.from = turns.from.max(first);
            let open = turns.waiting.split_off(&first);
            std::mem::replace(&mut turns.waiting, open)
        };
        for waker in over.into_values() {
            waker.wake();
        }
    }

    /// Whether `turn` is over; and where it is not, has `waker` woken once it
    /// is.
    fn is_over(&self, turn: u64, waker: &Waker) -> bool {
        let mut turns = self.turns();
        if turn < turns.from {
            return true;
        }
        turns.waiting.insert(turn, waker.clone());
        false
    }

    /// Wakes the question of `turn` no more.
    fn leave(&self, turn: u64) {
        self.turns().waiting.remove(&turn);
    }
}

impl fmt::Debug for Line {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let waiting = self.turns().waiting.len();
        f.debug_struct("Line")
            .field("waiting", &waiting)
            .finish_non_exhaustive()
    }
}

/// A question that is given up once its turn is over: `Some` of its answer,
/// or nothing.
#[must_use = "a question is asked as it is waited on"]
pub struct Until<F> {
    line: Arc<Line>,
    turn: u64,
    /// The question, until it is answered or given up.
    question: Option<Pin<Box<F>>>,
}

impl<F> Until<F> {
    /// `question`, as long as `turn` of `line` lasts.
    fn new(line: &Arc<Line>, turn: u64, question: F) -> Self {
        Self {
            line: Arc::clone(line),
            turn,
            question: Some(Box::pin(question)),
        }
    }
}

impl<F: Future> Future for Until<F> {
    type Output = Option<F::Output>;

    fn poll(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Self::Output> {
        let this = &mut *self;
        let Some(question) = &mut this.question else {
            return Poll::Ready(None);
        };
        if this.line.is_over(this.turn, context.waker()) {
            // Dropped here and not with this future, which its caller may
            // keep: the request is given up now.
            this.question = None;
            return Poll::Ready(None);
        }
        let answer = question.as_mut().poll(context).map(Some);
        if answer.is_ready() {
            this.question = None;
            // Its turn may have ended as it was answered.
            let over = this.line.is_over(this.turn, context.waker());
            this.line.leave(this.turn);
            if over {
                return Poll::Ready(None);
            }
        }
        answer
    }
}

impl<F> Drop for Until<F> {
    fn drop(&mut self) {
        self.line.leave(self.turn);
    }
}

impl<F> fmt::Debug for Until<F> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Until")
            .field("open", &self.question.is_some())
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests;
