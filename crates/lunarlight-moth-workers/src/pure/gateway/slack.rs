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

use std::fmt;
use std::future::{Future, poll_fn};
use std::pin::pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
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
use lunarlight_withheld::Quoted;

use super::Live;

/// How long an envelope whose acknowledgement may carry an answer waits for
/// the app's. Slack takes an envelope not acknowledged within three seconds
/// as undelivered, and the acknowledgement has a way to go.
pub(crate) const ANSWER_WITHIN: Duration = Duration::from_secs(2);

/// How long the app has for a piece of its work, unless it is told
/// otherwise: as long as Cloudflare has the work of a queue, a cron trigger or
/// an alarm run
/// (<https://developers.cloudflare.com/workers/platform/limits/#duration>).
/// It is minutes more than an answer to a person should take.
pub(crate) const WORK_WITHIN: Duration = Duration::from_mins(15);

/// How many envelopes the app works on beside the session at most. The next
/// is handed over once one of them is done or dropped, and Slack waits with
/// it.
pub(crate) const MOST_AT_ONCE: usize = 32;

/// How long a serving that reads says that it runs for, and how often it says
/// so again as it waits: well within the grace an alarm gives it.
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

/// Where the object keeps which envelopes were handed over, and where it
/// says what became of them.
pub(crate) trait Marks: Sync {
    /// Whether the envelope `name` is handed over for the first time, which
    /// it is marked as. One that could not be marked is handed over, and
    /// said where the host says what it does.
    fn first(&self, name: &str) -> impl Future<Output = bool> + Send;

    /// What the app did not finish was dropped, which is said where the host
    /// says what it does.
    fn unfinished(&self, unfinished: &Unfinished);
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

/// The timer the driver of an app's session waits by, which says that the
/// serving of `generation` runs while the driver waits for a frame, and only
/// then.
///
/// A wait may last as long as a connection does, so it is not taken at its
/// word as a shorter one's is: each claims half a minute as it begins, and
/// [`Serving::beats`] claims the next as long as it lasts. A driver that
/// waits for the app, or for anything else, claims nothing, as it reads
/// nothing meanwhile.
pub(crate) struct Reads<C, T> {
    clock: C,
    timer: T,
    live: Arc<Live>,
    generation: u64,
    /// Whether the driver waits for a frame.
    waiting: AtomicBool,
}

impl<C: Clock, T> Reads<C, T> {
    /// `timer`, telling `live` of the serving of `generation` by `clock`.
    pub(crate) const fn new(clock: C, timer: T, live: Arc<Live>, generation: u64) -> Self {
        Self {
            clock,
            timer,
            live,
            generation,
            waiting: AtomicBool::new(false),
        }
    }

    /// Whether the serving is the one last begun.
    fn current(&self) -> bool {
        self.live.current(self.generation)
    }

    /// Says that the serving reads, until the next beat.
    fn claims(&self) {
        self.live.waits(self.generation, self.clock.now(), BEAT);
    }
}

impl<C: Clock, T: Timer> Timer for Reads<C, T> {
    fn sleep(&self, duration: Duration) -> impl Future<Output = ()> + Send {
        self.claims();
        self.waiting.store(true, Ordering::SeqCst);
        let waiting = Waiting(&self.waiting);
        let slept = self.timer.sleep(duration);
        async move {
            slept.await;
            drop(waiting);
        }
    }
}

/// The driver waits for a frame for as long as this is held, given up on or
/// not.
struct Waiting<'a>(&'a AtomicBool);

impl Drop for Waiting<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

/// What the app did not finish in time, which the host says where it says
/// what it does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Unfinished {
    /// Its work on an envelope, by the envelope's id, in the time it had.
    Envelope(Quoted, Duration),
    /// What it does as its session tells it of a connection or a failure.
    Told,
}

impl fmt::Display for Unfinished {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            // The id is the sender's word, so what ends a line is escaped.
            Self::Envelope(id, within) => write!(
                f,
                "the app's work on the envelope {:?} of Slack's was dropped, as it was not done within {within:?}",
                id.as_str()
            ),
            Self::Told => f.write_str(
                "what the app does as its Slack session tells it of a connection or a failure was dropped, as it did not end",
            ),
        }
    }
}

/// One serving of an app's session: the app, held to being the serving last
/// begun, and the work it goes on with.
pub(crate) struct Serving<'a, H, M, C, T> {
    handler: &'a H,
    marks: &'a M,
    reads: &'a Reads<C, T>,
    within: Duration,
    works: Works<'a>,
}

impl<'a, H, M: Marks, C: Clock, T: Timer> Serving<'a, H, M, C, T> {
    /// The serving `reads` tells of, to `handler`, each envelope marked in
    /// `marks`, and each piece of the app's work dropped where it is not done
    /// `within` of the app being handed it.
    pub(crate) fn new(
        handler: &'a H,
        marks: &'a M,
        reads: &'a Reads<C, T>,
        within: Duration,
    ) -> Self {
        Self {
            handler,
            marks,
            reads,
            within,
            works: Works::default(),
        }
    }

    /// Whether the session is served on: this serving is the one last begun,
    /// and no work beside it asked for a stop.
    fn flow(&self) -> Flow {
        if self.reads.current() && !self.works.stops.load(Ordering::SeqCst) {
            Flow::On
        } else {
            Flow::Stop
        }
    }

    /// Says again and again that the serving runs, where it reads, and never
    /// ends. It comes round where it does not read as well, as whoever waits
    /// for a later serving to take its place is asked again then.
    async fn beats(&self) {
        loop {
            if self.reads.waiting.load(Ordering::SeqCst) {
                self.reads.claims();
            }
            self.reads.timer.sleep(BEAT).await;
        }
    }

    /// Waits until there is room for one more piece of work, or a later
    /// serving took the place of this one, whose last envelope is then handed
    /// over beside them.
    async fn room(&self) {
        poll_fn(|_| {
            if self.works.held().len() < MOST_AT_ONCE || !self.reads.current() {
                Poll::Ready(())
            } else {
                Poll::Pending
            }
        })
        .await;
    }

    /// Waits until a later serving took the place of this one.
    async fn outdone(&self) {
        poll_fn(|_| {
            if self.reads.current() {
                Poll::Pending
            } else {
                Poll::Ready(())
            }
        })
        .await;
    }

    /// What the app answers to `told`, which the session waits for. It is
    /// dropped where it does not end in the time a piece of work has, or a
    /// later serving took the place of this one meanwhile.
    async fn heard(&self, told: impl Future<Output = Flow> + Send) -> Flow {
        let over = first(self.outdone(), self.reads.timer.sleep(self.within));
        match first(told, over).await {
            Raced::One(flow) => flow,
            Raced::Other(_) => {
                self.marks.unfinished(&Unfinished::Told);
                self.flow()
            }
        }
    }

    /// The app's work that outlives the session, done or dropped: what was
    /// acknowledged is not delivered again.
    pub(crate) async fn finished(&self) {
        poll_fn(|context| self.works.poll(context)).await;
    }
}

impl<H: Handler, M: Marks, C: Clock, T: Timer> Handler for Serving<'_, H, M, C, T> {
    /// An envelope is acknowledged at once where its acknowledgement carries
    /// no answer, and the app works on it beside the session. One that may
    /// carry one waits for the app's as long as Slack leaves it, and its work
    /// goes on beside the session after that. Work not done in the time it
    /// has is dropped and told, and its place is free.
    ///
    /// A serving no longer current still hands over what it was delivered,
    /// as its acknowledgement is the last Slack hears of it, and then stops.
    async fn envelope(&self, envelope: Envelope) -> Acknowledged {
        self.room().await;
        if let Some(name) = name(&envelope)
            && !self.marks.first(&name).await
        {
            return Acknowledged::new().then(self.flow());
        }
        let answers = envelope.accepts_response_payload();
        let (handler, marks, within) = (self.handler, self.marks, self.within);
        let timer = &self.reads.timer;
        let told = Unfinished::Envelope(Quoted::excerpt(envelope.id(), MOST_NAME), within);
        let asked = handler.envelope(envelope);
        let mut work: Boxed<'_, Acknowledged> = Box::pin(async move {
            match first(asked, timer.sleep(within)).await {
                Raced::One(answered) => answered,
                Raced::Other(()) => {
                    marks.unfinished(&told);
                    Acknowledged::new()
                }
            }
        });
        if answers && let Raced::One(answered) = first(&mut work, timer.sleep(ANSWER_WITHIN)).await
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
            Flow::On => self.heard(self.handler.hello(connections)).await,
            Flow::Stop => Flow::Stop,
        }
    }

    async fn lost(&self, link: Option<Link>, cause: &Lost, wait: Duration) -> Flow {
        match self.flow() {
            Flow::On => self.heard(self.handler.lost(link, cause, wait)).await,
            Flow::Stop => Flow::Stop,
        }
    }

    async fn unreadable(&self, error: &Error) -> Flow {
        match self.flow() {
            Flow::On => self.heard(self.handler.unreadable(error)).await,
            Flow::Stop => Flow::Stop,
        }
    }

    async fn unacknowledged(&self, error: &Error) -> Flow {
        match self.flow() {
            Flow::On => self.heard(self.handler.unacknowledged(error)).await,
            Flow::Stop => Flow::Stop,
        }
    }
}

/// Serves `driven` as `serving`, the app's work going on beside it, until the
/// app stops it, a later serving takes its place or the session stops, and
/// closes its sockets. `driven` waits by the [`Reads`] of `serving`, by which
/// an alarm knows that it reads.
///
/// What the app still works on then is the caller's to wait for, with
/// [`Serving::finished`].
///
/// # Errors
///
/// Where the session stopped, as `slack::Driven::next` says.
pub(crate) async fn served<R, W, N, C, T, H, M, D, U>(
    mut driven: Driven<R, W, N, C, T>,
    serving: &Serving<'_, H, M, D, U>,
) -> Result<(), Error>
where
    R: Random,
    W: WebSockets,
    N: Http,
    C: Clock,
    T: Timer,
    H: Handler,
    M: Marks,
    D: Clock,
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
    serving.reads.live.ended(serving.reads.generation);
    answer
}

#[cfg(test)]
mod tests;
