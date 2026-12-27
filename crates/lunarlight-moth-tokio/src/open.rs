//! What a connection holds open, which its life waits for: streams for as long
//! as they last, and bodies that go by in pieces for as long as they may take.

use std::sync::Arc;
use std::time::Duration;

use tokio::sync::watch;
use tokio::time::Instant;

/// How long past its time an answer in pieces is given to say itself that it is
/// late, as one does whose client still takes some of it.
const LATE: Duration = Duration::from_secs(1);

/// What a connection holds open.
#[derive(Clone)]
pub(crate) struct Holding(Arc<watch::Sender<Held>>);

/// How much is held open.
#[derive(Default)]
struct Held {
    /// How many streams.
    streams: u32,
    /// How many bodies.
    bodies: u32,
    /// When the last of the bodies has taken as long as it may; none where
    /// there is no body.
    until: Option<Instant>,
    /// When the answer that has the connection to itself is overdue; none where
    /// there is no such answer.
    overdue: Option<Instant>,
}

/// What a connection's end waits for.
enum Waits {
    /// Nothing: none is held open.
    Nothing,
    /// The streams, which last.
    Streams,
    /// The bodies, until then.
    Bodies(Instant),
}

impl Held {
    fn waits(&self) -> Waits {
        match self.until {
            _ if self.streams > 0 => Waits::Streams,
            Some(until) => Waits::Bodies(until),
            None => Waits::Nothing,
        }
    }
}

/// A stream or a body held open, until this is dropped.
pub(crate) struct Open {
    holding: Holding,
    kind: Kind,
}

/// What is held open.
#[derive(Clone, Copy)]
enum Kind {
    Stream,
    /// A body, which others may share the connection with.
    Body,
    /// An answer in pieces that has the connection to itself.
    Answer,
}

impl Holding {
    /// A connection that holds none.
    pub(crate) fn none() -> Self {
        Self(Arc::new(watch::Sender::new(Held::default())))
    }

    /// One stream more, held open for as long as the answer lasts.
    pub(crate) fn open(&self) -> Open {
        self.0
            .send_modify(|held| held.streams = held.streams.saturating_add(1));
        self.opened(Kind::Stream)
    }

    /// One body more, held open until it went by and for `within` at most: a
    /// client that takes none of it, or a handler that asks for none, would
    /// keep the connection for as long as it likes otherwise.
    pub(crate) fn open_within(&self, within: Duration) -> Open {
        // A time no instant holds never comes, as a stream's does not.
        let Some(until) = Instant::now().checked_add(within) else {
            return self.open();
        };
        self.0.send_modify(|held| {
            held.bodies = held.bodies.saturating_add(1);
            held.until = held.until.max(Some(until));
        });
        self.opened(Kind::Body)
    }

    /// The same, of an answer in pieces that has the connection to itself, as
    /// each has in HTTP/1.1: the connection is [`overdue`](Self::overdue) where
    /// it is still open once its time is over.
    pub(crate) fn answer_within(&self, within: Duration) -> Open {
        let mut open = self.open_within(within);
        let until = Instant::now().checked_add(within);
        if let Some(overdue) = until.and_then(|until| until.checked_add(LATE)) {
            self.0.send_modify(|held| held.overdue = Some(overdue));
            open.kind = Kind::Answer;
        }
        open
    }

    fn opened(&self, kind: Kind) -> Open {
        Open {
            holding: self.clone(),
            kind,
        }
    }

    /// Done once an answer that has the connection to itself is still open past
    /// its time: its client takes none of it, so nobody asks what writes it for
    /// more and nothing else ends it.
    pub(crate) async fn overdue(&self) {
        let mut held = self.0.subscribe();
        loop {
            let overdue = held.borrow_and_update().overdue;
            let changed = held.changed();
            if let Some(overdue) = overdue {
                if tokio::time::timeout_at(overdue, changed).await.is_err() {
                    return;
                }
            } else {
                changed.await.ok();
            }
        }
    }

    /// Done once `time` is over and the connection then holds nothing open:
    /// a stream is meant to last, and one cut for its age would be opened
    /// again at once. A body is waited for no longer than it may take.
    pub(crate) async fn outlived(&self, time: Duration) {
        tokio::time::sleep(time).await;
        let mut held = self.0.subscribe();
        loop {
            let waits = held.borrow_and_update().waits();
            let changed = held.changed();
            match waits {
                Waits::Nothing => return,
                Waits::Streams => {
                    changed.await.ok();
                }
                Waits::Bodies(until) => {
                    if tokio::time::timeout_at(until, changed).await.is_err() {
                        return;
                    }
                }
            }
        }
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        self.holding.0.send_modify(|held| {
            if matches!(self.kind, Kind::Stream) {
                held.streams = held.streams.saturating_sub(1);
                return;
            }
            held.bodies = held.bodies.saturating_sub(1);
            held.until = held.until.filter(|_| held.bodies > 0);
            if matches!(self.kind, Kind::Answer) {
                held.overdue = None;
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_port::poll_once;
    use tokio::time::timeout;

    use super::*;

    #[tokio::test(start_paused = true)]
    async fn a_time_is_over_once_nothing_is_held_open_any_more() {
        let second = Duration::from_secs(1);
        let holding = Holding::none();
        let began = Instant::now();
        holding.outlived(second).await;
        assert_eq!(began.elapsed(), second);
        let (one, other) = (holding.open(), holding.clone().open());
        let mut outlived = Box::pin(holding.outlived(second));
        assert!(timeout(second * 5, outlived.as_mut()).await.is_err());
        drop(one);
        assert!(poll_once(outlived.as_mut()).is_pending());
        drop(other);
        assert!(poll_once(outlived.as_mut()).is_ready());
    }

    #[tokio::test(start_paused = true)]
    async fn a_body_is_waited_for_as_long_as_the_last_of_them_may_take() {
        let second = Duration::from_secs(1);
        let holding = Holding::none();
        let began = Instant::now();
        // When it is over, a second from now at the least.
        let over = async || {
            let over = timeout(second * 30, holding.outlived(second)).await;
            over.map(|()| began.elapsed())
        };
        let long = holding.open_within(second * 4);
        let short = holding.open_within(second * 2);
        assert_eq!(over().await, Ok(second * 4));
        // One whose time is over is waited for no more.
        assert_eq!(over().await, Ok(second * 5));
        drop(long);
        assert_eq!(over().await, Ok(second * 6));
        drop(short);
        // Nor is one that went by before it was.
        drop(holding.open_within(second * 9));
        assert_eq!(over().await, Ok(second * 7));
        // And one that went by leaves the time of another as it is.
        let other = holding.open_within(second * 3);
        drop(holding.open_within(second));
        assert_eq!(over().await, Ok(second * 10));
        drop(other);
    }

    #[tokio::test(start_paused = true)]
    async fn a_body_that_went_by_and_what_opens_beside_one_are_seen_as_they_do() {
        let second = Duration::from_secs(1);
        let holding = Holding::none();
        let body = holding.open_within(second * 60);
        let mut outlived = Box::pin(holding.outlived(second));
        assert!(timeout(second * 5, outlived.as_mut()).await.is_err());
        // A stream lasts past the time of any body.
        let stream = holding.open();
        assert!(timeout(second * 60, outlived.as_mut()).await.is_err());
        drop(body);
        let body = holding.open_within(second * 60);
        drop(stream);
        assert!(timeout(second * 5, outlived.as_mut()).await.is_err());
        let longer = holding.open_within(second * 90);
        assert!(timeout(second * 60, outlived.as_mut()).await.is_err());
        drop((body, longer));
        assert!(poll_once(outlived.as_mut()).is_ready());
        let ever = holding.open_within(Duration::MAX);
        let mut outlived = Box::pin(holding.outlived(second));
        assert!(timeout(second * 600, outlived.as_mut()).await.is_err());
        drop(ever);
        assert!(poll_once(outlived).is_ready());
    }

    #[tokio::test(start_paused = true)]
    async fn an_answer_open_past_its_time_is_overdue_and_no_other_body_is() {
        let second = Duration::from_secs(1);
        let holding = Holding::none();
        let mut overdue = Box::pin(holding.overdue());
        assert!(timeout(second * 9, overdue.as_mut()).await.is_err());
        let _read = holding.open_within(second);
        assert!(timeout(second * 9, overdue.as_mut()).await.is_err());
        let taken = holding.answer_within(second * 4);
        assert!(timeout(second * 4, overdue.as_mut()).await.is_err());
        drop(taken);
        let began = Instant::now();
        assert!(timeout(second * 9, overdue.as_mut()).await.is_err());
        let ever = holding.answer_within(Duration::MAX);
        assert!(timeout(second * 9, overdue.as_mut()).await.is_err());
        drop(ever);
        let _left = holding.answer_within(second * 4);
        overdue.await;
        assert_eq!(began.elapsed(), second * 23);
        // It is a body as any other: the connection's life waits for it.
        let after = Holding::none();
        let answer = after.answer_within(second * 4);
        let began = Instant::now();
        after.outlived(second).await;
        assert_eq!(began.elapsed(), second * 4);
        drop(answer);
        after.outlived(second).await;
        assert_eq!(began.elapsed(), second * 5);
    }
}
