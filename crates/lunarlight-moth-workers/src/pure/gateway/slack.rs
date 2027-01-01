//! A Slack app's session held by a Durable Object, apart from the runtime:
//! the envelopes handed over once each, the app's work that goes on beside
//! the session, and the serving itself.
//!
//! Slack keeps nothing of a connection once it is gone, so there is no place
//! to take a session up from. What it does keep is each event nobody
//! acknowledged, which it delivers again over the next connection. So the
//! object keeps what it was handed: an event is marked in its database
//! before the app has it, and one marked already is acknowledged and handed
//! over no more, whether its acknowledgement was lost or the object was let
//! go of in between.

use std::future::{Future, poll_fn};
use std::pin::pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll};
use std::time::Duration;

use lunarlight_clock::{Clock, Timer, Timestamp};
use lunarlight_gateway::slack::{Acknowledged, Driven, Envelope, Handler, Link};
use lunarlight_gateway::{Error, Flow, Lost};
use lunarlight_http::Http;
use lunarlight_json::{Document, Limits, Options, Value, parse};
use lunarlight_port::{Boxed, Raced, first};
use lunarlight_rand::Random;
use lunarlight_socket::WebSockets;
use lunarlight_store::{Sql, Statement, StoreError};

use super::Live;

/// How long an envelope whose acknowledgement may carry an answer waits for
/// the app's. Slack takes an envelope not acknowledged within three seconds
/// as undelivered, and the acknowledgement has a way to go.
pub(crate) const ANSWER_WITHIN: Duration = Duration::from_secs(2);

/// How many envelopes the app works on beside the session at most. The next
/// is handed over once one of them is done, and Slack waits with it.
pub(crate) const MOST_AT_ONCE: usize = 32;

/// How often a serving tells that it runs, where the session itself waits
/// for a frame with no deadline: well within the grace an alarm gives it.
const BEAT: Duration = Duration::from_secs(30);

/// How long an envelope is known as handed over, in milliseconds: an hour
/// past the day Slack delivers an event again for, each hour, where the app
/// turned its delayed events on
/// (<https://docs.slack.dev/apis/events-api/#retries>).
const KNOWN: i64 = 25 * 60 * 60 * 1_000;

/// The most bytes an envelope is known by.
const MOST_NAME: usize = 128;

/// The table of the envelopes handed over, and when each was.
const TABLE: &str = "CREATE TABLE IF NOT EXISTS lunarlight_gateway_slack (name TEXT PRIMARY KEY, at INTEGER NOT NULL)";

/// What finds the ones known for long enough.
const INDEX: &str =
    "CREATE INDEX IF NOT EXISTS lunarlight_gateway_slack_at ON lunarlight_gateway_slack (at)";

/// Lets go of those.
const FORGET: &str = "DELETE FROM lunarlight_gateway_slack WHERE at < ?1";

/// Marks one, where it is not marked.
const MARK: &str =
    "INSERT INTO lunarlight_gateway_slack (name, at) VALUES (?1, ?2) ON CONFLICT (name) DO NOTHING";

/// Marks the envelope `name` in `sql` as handed over at `now`, and answers
/// whether it was not yet.
///
/// # Errors
///
/// Where the database did not say: the envelope may be marked or not.
pub(crate) async fn marked<S: Sql>(
    sql: &S,
    name: &str,
    now: Timestamp,
) -> Result<bool, StoreError> {
    let now = now.as_millisecond();
    let answers = sql
        .transaction(vec![
            Statement::change(TABLE, Vec::new()),
            Statement::change(INDEX, Vec::new()),
            Statement::change(FORGET, vec![now.saturating_sub(KNOWN).into()]),
            Statement::change(MARK, vec![name.into(), now.into()]),
        ])
        .await?;
    Ok(answers.last().is_some_and(|mark| mark.changed == 1))
}

/// Where the object keeps which envelopes were handed over.
pub(crate) trait Marks: Sync {
    /// Whether the envelope `name` is handed over for the first time, which
    /// it is marked as. One that could not be marked is handed over, and
    /// said where the host says what it does.
    fn first(&self, name: &str) -> impl Future<Output = bool> + Send;
}

/// What `envelope` is known by, so that it is known as Slack delivers it
/// again: an event by the id Slack gives it, which each delivery of it
/// names, and any other by the envelope's own. None where that is longer
/// than [`MOST_NAME`] or not plain ASCII, which no id of Slack's is.
fn name(envelope: &Envelope) -> Option<String> {
    let event = (envelope.kind() == "events_api")
        .then(|| event_id(envelope.payload()))
        .flatten();
    let name = event.map_or_else(
        || format!("envelope/{}", envelope.id()),
        |event| format!("event/{event}"),
    );
    let plain = name.bytes().all(|byte| byte.is_ascii_graphic());
    (plain && name.len() <= MOST_NAME).then_some(name)
}

/// The `event_id` of the event `payload` is, where it has one.
fn event_id(payload: &str) -> Option<String> {
    let limits = Limits::default().bytes(payload.len());
    let document: Document<'_> = parse(payload, &Options::new().limits(limits)).ok()?;
    let root = document.root();
    let Value::Object(members) = root.value() else {
        return None;
    };
    members.get("event_id")?.as_str().map(ToOwned::to_owned)
}

/// The app's work that goes on beside the session, each piece of it on an
/// envelope that was acknowledged.
#[derive(Default)]
struct Works<'a> {
    held: Mutex<Vec<Boxed<'a, Acknowledged>>>,
    /// Whether a piece of it asked for the session to stop.
    stops: AtomicBool,
}

impl<'a> Works<'a> {
    fn held(&self) -> MutexGuard<'_, Vec<Boxed<'a, Acknowledged>>> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Goes on with `work` beside the session.
    fn add(&self, work: Boxed<'a, Acknowledged>) {
        self.held().push(work);
    }

    /// Waits until there is room for one more.
    async fn room(&self) {
        poll_fn(|_| {
            if self.held().len() < MOST_AT_ONCE {
                Poll::Ready(())
            } else {
                Poll::Pending
            }
        })
        .await;
    }

    /// Goes on with each piece, and answers once none is left. Whoever waits
    /// for room is asked again where one was done.
    fn poll(&self, context: &mut Context<'_>) -> Poll<()> {
        let mut held = self.held();
        let before = held.len();
        held.retain_mut(|work| match work.as_mut().poll(context) {
            Poll::Ready(done) => {
                if done.flow() == Flow::Stop {
                    self.stops.store(true, Ordering::SeqCst);
                }
                false
            }
            Poll::Pending => true,
        });
        if held.len() < before {
            context.waker().wake_by_ref();
        }
        if held.is_empty() {
            Poll::Ready(())
        } else {
            Poll::Pending
        }
    }
}

/// One serving of an app's session: the app, held to being the serving last
/// begun, and the work it goes on with.
pub(crate) struct Serving<'a, H, M, T> {
    handler: &'a H,
    marks: &'a M,
    timer: &'a T,
    live: &'a Live,
    generation: u64,
    works: Works<'a>,
}

impl<'a, H, M, T: Timer> Serving<'a, H, M, T> {
    /// The serving of `generation` to `handler`, each envelope marked in
    /// `marks`, and every wait told to `live` by `timer`, a
    /// [`Stamped`](super::Stamped) one.
    pub(crate) fn new(
        handler: &'a H,
        marks: &'a M,
        timer: &'a T,
        live: &'a Live,
        generation: u64,
    ) -> Self {
        Self {
            handler,
            marks,
            timer,
            live,
            generation,
            works: Works::default(),
        }
    }

    /// Whether the session is served on: this serving is the one last begun,
    /// and no work beside it asked for a stop.
    fn flow(&self) -> Flow {
        if self.live.current(self.generation) && !self.works.stops.load(Ordering::SeqCst) {
            Flow::On
        } else {
            Flow::Stop
        }
    }

    /// Tells again and again that the serving runs, and never ends.
    async fn beats(&self) {
        loop {
            self.timer.sleep(BEAT).await;
        }
    }

    /// The app's work that outlives the session, done: what was acknowledged
    /// is not delivered again.
    pub(crate) async fn finished(&self) {
        poll_fn(|context| self.works.poll(context)).await;
    }
}

impl<H: Handler, M: Marks, T: Timer> Handler for Serving<'_, H, M, T> {
    /// An envelope is acknowledged at once where its acknowledgement carries
    /// no answer, and the app works on it beside the session. One that may
    /// carry one waits for the app's as long as Slack leaves it, and its work
    /// goes on beside the session after that.
    ///
    /// A serving no longer current still hands over what it was delivered,
    /// as its acknowledgement is the last Slack hears of it, and then stops.
    async fn envelope(&self, envelope: Envelope) -> Acknowledged {
        self.works.room().await;
        if let Some(name) = name(&envelope)
            && !self.marks.first(&name).await
        {
            return Acknowledged::new().then(self.flow());
        }
        let answers = envelope.accepts_response_payload();
        let handler = self.handler;
        let mut work: Boxed<'_, Acknowledged> = Box::pin(handler.envelope(envelope));
        if answers
            && let Raced::One(answered) = first(&mut work, self.timer.sleep(ANSWER_WITHIN)).await
        {
            return match self.flow() {
                Flow::On => answered,
                Flow::Stop => answered.then(Flow::Stop),
            };
        }
        self.works.add(work);
        Acknowledged::new().then(self.flow())
    }

    async fn hello(&self, connections: Option<u64>) -> Flow {
        match self.flow() {
            Flow::On => self.handler.hello(connections).await,
            Flow::Stop => Flow::Stop,
        }
    }

    async fn lost(&self, link: Option<Link>, cause: &Lost, wait: Duration) -> Flow {
        match self.flow() {
            Flow::On => self.handler.lost(link, cause, wait).await,
            Flow::Stop => Flow::Stop,
        }
    }

    async fn unreadable(&self, error: &Error) -> Flow {
        match self.flow() {
            Flow::On => self.handler.unreadable(error).await,
            Flow::Stop => Flow::Stop,
        }
    }

    async fn unacknowledged(&self, error: &Error) -> Flow {
        match self.flow() {
            Flow::On => self.handler.unacknowledged(error).await,
            Flow::Stop => Flow::Stop,
        }
    }
}

/// Serves `driven` as `serving`, the app's work going on beside it, until the
/// app stops it, a later serving takes its place or the session stops, and
/// closes its sockets.
///
/// What the app still works on then is the caller's to wait for, with
/// [`Serving::finished`].
///
/// # Errors
///
/// Where the session stopped, as `slack::Driven::next` says.
pub(crate) async fn served<R, W, N, C, T, H, M, U>(
    mut driven: Driven<R, W, N, C, T>,
    serving: &Serving<'_, H, M, U>,
) -> Result<(), Error>
where
    R: Random,
    W: WebSockets,
    N: Http,
    C: Clock,
    T: Timer,
    H: Handler,
    M: Marks,
    U: Timer,
{
    let answer = {
        let mut session = pin!(driven.serve(serving));
        let mut beats = pin!(serving.beats());
        poll_fn(|context| {
            let served = session.as_mut().poll(context);
            if served.is_pending() {
                let _ = beats.as_mut().poll(context);
                let _ = serving.works.poll(context);
            }
            served
        })
        .await
    };
    driven.stop().await;
    serving.live.ended(serving.generation);
    answer
}

#[cfg(test)]
mod tests;
