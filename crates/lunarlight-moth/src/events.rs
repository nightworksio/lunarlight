//! A response streamed as server-sent events: the stream a route of
//! `App::events` answers with, the events the application hands it, and the
//! bytes its host writes, paced by the host's timer.
//!
//! Every event is written by `lunarlight-sse`'s [`Frame`], so that nothing
//! the application hands over can start a field of its own, and a quiet
//! stream is kept open by a comment line each [`HEARTBEAT`], which every
//! reader passes over and which keeps a proxy between them from cutting a
//! connection it takes for dead. Nothing here holds more than it was told
//! it may: a stream keeps at most [`MOST_WAITING`] events its client has not
//! read, and an event is at most [`MOST_EVENT`] bytes.

use std::collections::VecDeque;
use std::fmt;
use std::future::{Future, poll_fn};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll, Waker};
use std::time::Duration;

use http::header::{CACHE_CONTROL, CONTENT_TYPE};
use http::{HeaderName, HeaderValue, StatusCode};
use lunarlight_clock::Timer;
use lunarlight_port::Boxed;
use lunarlight_sse::{Frame, Reconnect};

use crate::answer::{Answer, Answered, empty};
use crate::extract::Extract;
use crate::held::{self, Connection, Holds};
use crate::incoming::Incoming;
use crate::refusal::Refusal;
use crate::wiring::{Need, Wiring};

/// How long a stream stays quiet before its host writes a comment line, so
/// that neither its client nor a proxy between them takes it for dead: well
/// inside the minute after which a common proxy cuts a quiet connection.
pub const HEARTBEAT: Duration = Duration::from_secs(15);

/// The most bytes one event is written in, its fields and the blank line
/// that ends it: as long as the body of a request the application reads by
/// default, so that no event holds more than a request may.
pub const MOST_EVENT: usize = 1 << 20;

/// The most events a stream keeps that its client has not read: past them,
/// a publisher waits, or is told the stream is full, rather than hold more
/// for a client that reads too slowly.
pub const MOST_WAITING: usize = 64;

/// The shortest wait between heartbeats a stream takes: a shorter one would
/// keep its host writing comments and nothing else.
const LEAST_HEARTBEAT: Duration = Duration::from_secs(1);

/// The header a reconnecting client names the last event it read in.
const LAST_EVENT_ID: HeaderName = HeaderName::from_static("last-event-id");

/// What a handler of a route [`App::events`](crate::App::events) declared
/// takes: the event the client last read, where it reconnects, and the
/// means to answer with a stream of events.
///
/// An application one of whose other routes takes one does not start, so
/// that none a host cannot hold a stream for answers with one.
pub struct EventStream {
    last_event_id: Option<String>,
}

/// Whether the client named an event, and nothing of which.
impl fmt::Debug for EventStream {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EventStream")
            .field("resuming", &self.last_event_id.is_some())
            .finish()
    }
}

/// The client's `Last-Event-ID`, read as `lunarlight-sse` reads one: one
/// header, which a stream could have set an id to and a header can carry.
/// An empty one names no event.
impl<C> Extract<C> for EventStream {
    type Refused = Refusal;

    fn wiring() -> Wiring {
        Wiring::of(Self::need())
    }

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, Refusal> {
        if incoming.extensions().get::<Holds>() != Some(&Holds::Events) {
            return Err(Refusal::Unwired { need: Self::need() });
        }
        let unreadable = || Refusal::Unreadable {
            name: Reconnect::HEADER.to_owned(),
        };
        let mut sent = incoming.headers().get_all(LAST_EVENT_ID).iter();
        let last_event_id = match (sent.next(), sent.next()) {
            (None, _) => None,
            (Some(value), None) => {
                let value = value.to_str().map_err(|_| unreadable())?;
                let resumed = Reconnect::resuming(value).map_err(|_| unreadable())?;
                resumed.last_event_id().map(str::to_owned)
            }
            (Some(_), Some(_)) => return Err(unreadable()),
        };
        Ok(Self { last_event_id })
    }
}

impl EventStream {
    /// What gives a request a stream to answer with.
    fn need() -> Need {
        Need::given::<Self>("a stream of events", "`App::events`")
    }

    /// The id of the event the client last read, which it names as it
    /// reconnects, so that the stream goes on after it: `None` on a first
    /// connection.
    #[must_use]
    pub fn last_event_id(&self) -> Option<&str> {
        self.last_event_id.as_deref()
    }

    /// The stream, and the [`Publisher`] its events are handed to: one the
    /// application keeps where its events come from, such as a room each
    /// of its clients is told of. It keeps `capacity` events its client has
    /// not read at most, held between one and [`MOST_WAITING`], and ends
    /// once every publisher of it is dropped and its events are written.
    #[must_use]
    pub fn channel(self, capacity: usize) -> (Publisher, Events) {
        let shared = Arc::new(Shared {
            state: Mutex::new(State {
                waiting: VecDeque::new(),
                capacity: capacity.clamp(1, MOST_WAITING),
                publishers: 1,
                left: false,
                reader: None,
                writers: Vec::new(),
            }),
        });
        let publisher = Publisher {
            shared: Arc::clone(&shared),
        };
        let events = Events {
            shared,
            producer: None,
            retry: None,
            heartbeat: HEARTBEAT,
        };
        (publisher, events)
    }

    /// The stream whose events `produce` hands its publisher, as it runs
    /// beside the stream for as long as the stream is open: what a handler
    /// that works out its events itself answers with. It keeps `capacity`
    /// events at most, as [`channel`](Self::channel) says, and ends once
    /// `produce` is done and its events are written, or its client goes,
    /// which drops it.
    #[must_use]
    pub fn produced<F, Fut>(self, capacity: usize, produce: F) -> Events
    where
        F: FnOnce(Publisher) -> Fut,
        Fut: Future<Output = ()> + Send + 'static,
    {
        let (publisher, mut events) = self.channel(capacity);
        events.producer = Some(Box::pin(produce(publisher)));
        events
    }
}

/// What a stream and its publishers share: the events its client has not
/// read, and who waits for whom.
struct Shared {
    state: Mutex<State>,
}

impl Shared {
    /// Its state, which a panic elsewhere leaves as it was.
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The events waiting, and the tasks waiting on them.
struct State {
    /// Each event written, in the order it was published.
    waiting: VecDeque<String>,
    /// The most events it keeps.
    capacity: usize,
    /// How many publishers it has; none, and it ends.
    publishers: usize,
    /// Whether its client went, so that nothing more is published.
    left: bool,
    /// The host's task, waiting for an event.
    reader: Option<Waker>,
    /// The publishers' tasks, waiting for room.
    writers: Vec<Waker>,
}

/// What hands a stream its events: a clone of it is another publisher of
/// the same stream, which ends once each is dropped.
pub struct Publisher {
    shared: Arc<Shared>,
}

/// Whether its stream's client went, and nothing of what it publishes.
impl fmt::Debug for Publisher {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Publisher")
            .field("gone", &self.is_gone())
            .finish()
    }
}

impl Clone for Publisher {
    fn clone(&self) -> Self {
        Self::of(&self.shared)
    }
}

impl Drop for Publisher {
    fn drop(&mut self) {
        let mut state = self.shared.state();
        state.publishers = state.publishers.saturating_sub(1);
        let reader = if state.publishers == 0 {
            state.reader.take()
        } else {
            None
        };
        drop(state);
        if let Some(reader) = reader {
            reader.wake();
        }
    }
}

impl Publisher {
    /// Another publisher of the stream `shared` is of, which it counts, so
    /// that the stream ends only once this one is dropped too.
    fn of(shared: &Arc<Shared>) -> Self {
        let mut state = shared.state();
        state.publishers = state.publishers.saturating_add(1);
        drop(state);
        Self {
            shared: Arc::clone(shared),
        }
    }

    /// Publishes `event`, once its stream has room for it: a client that
    /// reads slowly holds back the publisher that waits for it, and nothing
    /// more is kept for it.
    ///
    /// # Errors
    ///
    /// [`Unsent::Gone`] where the stream's client went, and
    /// [`Unsent::TooLong`] where the event is written in more than
    /// [`MOST_EVENT`] bytes.
    pub fn send(&self, event: &Frame) -> impl Future<Output = Result<(), Unsent>> + Send + '_ {
        let mut written = Some(event.write());
        poll_fn(move |context| {
            let Some(event) = written.take() else {
                return Poll::Ready(Ok(()));
            };
            match self.publish(event, Some(context.waker())) {
                Err((event, Unsent::Full)) => {
                    written = Some(event);
                    Poll::Pending
                }
                Err((_, unsent)) => Poll::Ready(Err(unsent)),
                Ok(()) => Poll::Ready(Ok(())),
            }
        })
    }

    /// Publishes `event` where its stream has room for it now: what a
    /// publisher of many streams does, which no slow client holds back.
    ///
    /// # Errors
    ///
    /// [`Unsent::Full`] where the stream keeps as many events as it may,
    /// besides each error of [`send`](Self::send).
    pub fn try_send(&self, event: &Frame) -> Result<(), Unsent> {
        self.publish(event.write(), None)
            .map_err(|(_, unsent)| unsent)
    }

    /// Whether its stream's client went, so that nothing it publishes is
    /// read.
    #[must_use]
    pub fn is_gone(&self) -> bool {
        self.shared.state().left
    }

    /// Publishes the event `written`, or hands it back with why it was not:
    /// where the stream is full, `waker` is woken once it has room.
    fn publish(&self, written: String, waker: Option<&Waker>) -> Result<(), (String, Unsent)> {
        if written.len() > MOST_EVENT {
            return Err((written, Unsent::TooLong { most: MOST_EVENT }));
        }
        let mut state = self.shared.state();
        if state.left {
            return Err((written, Unsent::Gone));
        }
        if state.waiting.len() >= state.capacity {
            if let Some(waker) = waker
                && !state.writers.iter().any(|one| one.will_wake(waker))
            {
                state.writers.push(waker.clone());
            }
            return Err((written, Unsent::Full));
        }
        state.waiting.push_back(written);
        let reader = state.reader.take();
        drop(state);
        if let Some(reader) = reader {
            reader.wake();
        }
        Ok(())
    }
}

/// Why an event was not published.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Unsent {
    /// The stream keeps as many events its client has not read as it may.
    Full,
    /// The stream's client went: nothing more is read.
    Gone,
    /// The event is written in more bytes than a stream takes.
    TooLong {
        /// The most it takes.
        most: usize,
    },
}

impl Unsent {
    /// Its kind, in `snake_case`.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Full => "full",
            Self::Gone => "gone",
            Self::TooLong { .. } => "too_long",
        }
    }
}

impl fmt::Display for Unsent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Full => f.write_str("the stream keeps as many unread events as it may"),
            Self::Gone => f.write_str("the stream's client went"),
            Self::TooLong { most } => {
                write!(
                    f,
                    "the event is longer than the {most} bytes a stream takes"
                )
            }
        }
    }
}

impl std::error::Error for Unsent {}

/// A stream of server-sent events, which a route of
/// [`App::events`](crate::App::events) answers with: `200`, as
/// `text/event-stream`, kept by no cache, and held open while its host
/// writes each event its publishers hand it.
pub struct Events {
    shared: Arc<Shared>,
    /// What works out its events, run beside it.
    producer: Option<Boxed<'static, ()>>,
    /// The `retry` it opens with, written.
    retry: Option<String>,
    heartbeat: Duration,
}

/// How quiet it may be, and how many events wait: nothing of what they say.
impl fmt::Debug for Events {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Events")
            .field("waiting", &self.shared.state().waiting.len())
            .field("heartbeat", &self.heartbeat)
            .field("produced", &self.producer.is_some())
            .finish_non_exhaustive()
    }
}

impl Drop for Events {
    fn drop(&mut self) {
        let mut state = self.shared.state();
        state.left = true;
        state.waiting.clear();
        let writers = std::mem::take(&mut state.writers);
        drop(state);
        for writer in writers {
            writer.wake();
        }
    }
}

impl Events {
    /// The same stream, which asks its client to wait `wait` before it
    /// reconnects, as the first thing it writes.
    ///
    /// # Errors
    ///
    /// `lunarlight-sse`'s, where the wait is longer than a reader takes.
    pub fn retry(mut self, wait: Duration) -> Result<Self, lunarlight_sse::Error> {
        self.retry = Some(Frame::new().retry(wait)?.write());
        Ok(self)
    }

    /// The same stream, writing a comment line once it has been quiet for
    /// `every`, a second at least, in place of each [`HEARTBEAT`].
    #[must_use]
    pub fn heartbeat(mut self, every: Duration) -> Self {
        self.heartbeat = every.max(LEAST_HEARTBEAT);
        self
    }

    /// How long it stays quiet before a comment line is written.
    #[must_use]
    pub const fn every(&self) -> Duration {
        self.heartbeat
    }

    /// Another publisher of it, beside those its handler keeps: what a host
    /// keeps that holds the stream for others to write to, as a Durable
    /// Object holds a room's streams for what is said in the room. The
    /// stream is held open while this one is kept too, and ends once each
    /// publisher is dropped.
    #[must_use]
    pub fn publisher(&self) -> Publisher {
        Publisher::of(&self.shared)
    }

    /// The bytes its host writes, each piece once its client may be sent
    /// it, paced by `timer`, the host's: what a host that holds the stream
    /// writes to its client until it ends, or its client goes and it is
    /// dropped.
    #[must_use]
    pub fn writing<T>(self, timer: T) -> Writing
    where
        T: Timer + Clone + Send + Sync + 'static,
    {
        Writing {
            events: self,
            sleep: Box::new(move |wait| {
                let timer = timer.clone();
                Box::pin(async move { timer.sleep(wait).await })
            }),
            beat: None,
        }
    }

    /// The next event published, nothing where every publisher went and
    /// none waits, or none yet.
    fn poll_published(&self, context: &Context<'_>) -> Poll<Option<String>> {
        let mut state = self.shared.state();
        if let Some(event) = state.waiting.pop_front() {
            let writers = std::mem::take(&mut state.writers);
            drop(state);
            for writer in writers {
                writer.wake();
            }
            return Poll::Ready(Some(event));
        }
        if state.publishers == 0 {
            return Poll::Ready(None);
        }
        state.reader = Some(context.waker().clone());
        Poll::Pending
    }
}

/// `200`, as `text/event-stream`, which no cache keeps and a proxy hands on
/// as it is written, holding the stream for its host to write.
impl Answer for Events {
    fn answer(self) -> Answered {
        let mut response = empty(StatusCode::OK);
        let headers = response.headers_mut();
        headers.insert(CONTENT_TYPE, HeaderValue::from_static("text/event-stream"));
        headers.insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
        // A proxy that holds an answer back until it is whole by default
        // reads this as a word to hand each piece on as it comes.
        headers.insert(
            HeaderName::from_static("x-accel-buffering"),
            HeaderValue::from_static("no"),
        );
        held::hold(&mut response, Connection::Events(self));
        response.answer()
    }
}

/// The bytes a stream's host writes: its `retry`, where it asked for one,
/// each event as it is published, and a comment line where it was quiet
/// for its heartbeat.
pub struct Writing {
    events: Events,
    /// A wait of the host's timer.
    sleep: Box<dyn Fn(Duration) -> Boxed<'static, ()> + Send + Sync>,
    /// The wait for the next heartbeat, from the last thing written.
    beat: Option<Boxed<'static, ()>>,
}

impl fmt::Debug for Writing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Writing")
            .field("events", &self.events)
            .finish_non_exhaustive()
    }
}

impl Writing {
    /// The next bytes to write, once there are any, and nothing once the
    /// stream ended: what a host's body is polled for.
    pub fn poll_piece(&mut self, context: &mut Context<'_>) -> Poll<Option<Vec<u8>>> {
        if let Some(retry) = self.events.retry.take() {
            return Poll::Ready(Some(retry.into_bytes()));
        }
        if let Some(producer) = &mut self.events.producer
            && producer.as_mut().poll(context).is_ready()
        {
            // Its publisher is dropped with it, so the stream ends once
            // what it published is written.
            self.events.producer = None;
        }
        match self.events.poll_published(context) {
            Poll::Ready(Some(event)) => {
                self.beat = None;
                return Poll::Ready(Some(event.into_bytes()));
            }
            Poll::Ready(None) => return Poll::Ready(None),
            Poll::Pending => {}
        }
        let sleep = &self.sleep;
        let every = self.events.heartbeat;
        let beat = self.beat.get_or_insert_with(|| sleep(every));
        if beat.as_mut().poll(context).is_ready() {
            self.beat = None;
            return Poll::Ready(Some(Frame::comment_only("").write().into_bytes()));
        }
        Poll::Pending
    }

    /// The next bytes to write, as [`poll_piece`](Self::poll_piece) says.
    /// Given up on before it answers, it loses nothing: the next call
    /// answers what it would have.
    pub fn piece(&mut self) -> impl Future<Output = Option<Vec<u8>>> + Send + '_ {
        poll_fn(move |context| self.poll_piece(context))
    }
}

#[cfg(test)]
mod tests;
