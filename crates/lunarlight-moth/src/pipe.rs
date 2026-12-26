//! What a stream and whoever writes it share: a bounded list of what its
//! client has not taken, and who waits for whom.
//!
//! A stream of events and a body written piece by piece are both one of
//! these. A writer waits, or is told the pipe is full, where as much waits as
//! it keeps, so a client that reads slowly holds back what writes to it and
//! nothing more is kept for it.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll, Waker};

/// Why what was put into a pipe was not taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stuck {
    /// It keeps as much as it may.
    Full,
    /// Its reader went: nothing more is read.
    Gone,
}

/// What the two ends share.
struct Shared<T>(Mutex<State<T>>);

impl<T> Shared<T> {
    /// Its state, which a panic elsewhere leaves as it was.
    fn state(&self) -> MutexGuard<'_, State<T>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// What waits, and the tasks waiting on it.
struct State<T> {
    /// What was put in, in its order.
    waiting: VecDeque<T>,
    /// The most it keeps.
    capacity: usize,
    /// How many writers it has; none, and it ends.
    writers: usize,
    /// Whether its reader went, so that nothing more is put in.
    left: bool,
    /// The reader's task, waiting for something to read.
    reading: Option<Waker>,
    /// The writers' tasks, waiting for room.
    writing: Vec<Waker>,
}

/// A pipe that keeps `capacity` at most, one at least.
pub(crate) fn pipe<T>(capacity: usize) -> (Writer<T>, Reader<T>) {
    let shared = Arc::new(Shared(Mutex::new(State {
        waiting: VecDeque::new(),
        capacity: capacity.max(1),
        writers: 1,
        left: false,
        reading: None,
        writing: Vec::new(),
    })));
    let writer = Writer(Arc::clone(&shared));
    (writer, Reader(shared))
}

/// The end that is written to: a clone of it is another writer of the same
/// pipe, which ends once each is dropped.
pub(crate) struct Writer<T>(Arc<Shared<T>>);

impl<T> Clone for Writer<T> {
    fn clone(&self) -> Self {
        Self::of(&self.0)
    }
}

impl<T> Drop for Writer<T> {
    fn drop(&mut self) {
        let mut state = self.0.state();
        state.writers = state.writers.saturating_sub(1);
        let reading = if state.writers == 0 {
            state.reading.take()
        } else {
            None
        };
        drop(state);
        if let Some(reading) = reading {
            reading.wake();
        }
    }
}

impl<T> Writer<T> {
    /// Another writer of the pipe `shared` is, which it counts, so that the
    /// pipe ends only once this one is dropped too.
    fn of(shared: &Arc<Shared<T>>) -> Self {
        let mut state = shared.state();
        state.writers = state.writers.saturating_add(1);
        drop(state);
        Self(Arc::clone(shared))
    }

    /// Whether its reader went, so that nothing put in is read.
    pub(crate) fn is_gone(&self) -> bool {
        self.0.state().left
    }

    /// Puts `item` in, or hands it back with why it was not taken: where the
    /// pipe is full, `waker` is woken once it has room.
    pub(crate) fn put(&self, item: T, waker: Option<&Waker>) -> Result<(), (T, Stuck)> {
        let mut state = self.0.state();
        if state.left {
            return Err((item, Stuck::Gone));
        }
        if state.waiting.len() >= state.capacity {
            if let Some(waker) = waker
                && !state.writing.iter().any(|one| one.will_wake(waker))
            {
                state.writing.push(waker.clone());
            }
            return Err((item, Stuck::Full));
        }
        state.waiting.push_back(item);
        let reading = state.reading.take();
        drop(state);
        if let Some(reading) = reading {
            reading.wake();
        }
        Ok(())
    }
}

/// The end that is read: dropped, its writers are told that nothing more is
/// read.
pub(crate) struct Reader<T>(Arc<Shared<T>>);

impl<T> Drop for Reader<T> {
    fn drop(&mut self) {
        let mut state = self.0.state();
        state.left = true;
        state.waiting.clear();
        let writing = std::mem::take(&mut state.writing);
        drop(state);
        for writer in writing {
            writer.wake();
        }
    }
}

impl<T> Reader<T> {
    /// How much waits to be read.
    pub(crate) fn waiting(&self) -> usize {
        self.0.state().waiting.len()
    }

    /// Another writer of it.
    #[cfg(feature = "sse")]
    pub(crate) fn writer(&self) -> Writer<T> {
        Writer::of(&self.0)
    }

    /// What was put in next, nothing where every writer went and none waits,
    /// or none yet.
    pub(crate) fn poll_next(&self, context: &Context<'_>) -> Poll<Option<T>> {
        let mut state = self.0.state();
        if let Some(item) = state.waiting.pop_front() {
            let writing = std::mem::take(&mut state.writing);
            drop(state);
            for writer in writing {
                writer.wake();
            }
            return Poll::Ready(Some(item));
        }
        if state.writers == 0 {
            return Poll::Ready(None);
        }
        state.reading = Some(context.waker().clone());
        Poll::Pending
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_testkit::Counted;

    use super::*;

    #[test]
    fn a_pipe_keeps_as_much_as_it_may_and_one_at_least() {
        for (capacity, kept) in [(0, 1), (1, 1), (2, 2)] {
            let (writer, reader) = pipe(capacity);
            for item in 0..kept {
                assert_eq!(writer.put(item, None), Ok(()), "{capacity}");
            }
            assert_eq!(writer.put(9, None), Err((9, Stuck::Full)));
            assert_eq!(reader.waiting(), kept);
        }
    }

    #[test]
    fn a_reader_that_waits_is_woken_by_what_is_put_in_and_by_the_last_writer_that_goes() {
        let (counted, waker) = Counted::waker();
        let context = Context::from_waker(&waker);
        let (writer, reader) = pipe(2);
        assert_eq!(reader.poll_next(&context), Poll::Pending);
        writer.put('a', None).unwrap();
        assert_eq!(counted.woken(), 1);
        assert_eq!(reader.poll_next(&context), Poll::Ready(Some('a')));
        assert_eq!(reader.poll_next(&context), Poll::Pending);
        let other = writer.clone();
        drop(writer);
        assert_eq!(counted.woken(), 1);
        assert_eq!(reader.poll_next(&context), Poll::Pending);
        drop(other);
        assert_eq!(counted.woken(), 2);
        assert_eq!(reader.poll_next(&context), Poll::Ready(None));
    }

    #[test]
    fn a_writer_that_waits_is_woken_once_by_room_and_by_the_reader_that_goes() {
        let (counted, waker) = Counted::waker();
        let context = Context::from_waker(&waker);
        let (writer, reader) = pipe(1);
        writer.put('a', None).unwrap();
        for _ in 0..2 {
            assert_eq!(writer.put('b', Some(&waker)), Err(('b', Stuck::Full)));
        }
        assert_eq!(reader.poll_next(&context), Poll::Ready(Some('a')));
        assert_eq!(counted.woken(), 1);
        writer.put('b', None).unwrap();
        assert_eq!(writer.put('c', Some(&waker)), Err(('c', Stuck::Full)));
        assert!(!writer.is_gone());
        drop(reader);
        assert_eq!(counted.woken(), 2);
        assert!(writer.is_gone());
        assert_eq!(writer.put('c', None), Err(('c', Stuck::Gone)));
    }
}
