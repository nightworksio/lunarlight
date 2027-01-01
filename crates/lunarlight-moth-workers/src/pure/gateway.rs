//! A bot's or an app's session held by a Durable Object, apart from the
//! runtime: whether the object's serving still runs, and for Discord the
//! place it is taken up from as the object keeps it, and the serving itself.
//! Slack's serving is [`slack`]'s.
//!
//! Whether an object with only an outbound socket stays in memory between
//! its events is the platform's to decide, and it says little of it. So
//! the object's alarm comes round each period whichever it does: it finds
//! the serving under way where the object stayed, and begins one from the
//! place it kept where it was let go of, or where the serving stopped.

use std::fmt;
use std::future::Future;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};
use std::time::Duration;

use lunarlight_clock::{Clock, Timer, Timestamp, later};
use lunarlight_gateway::discord::{self, Dispatch, Resumable};
use lunarlight_gateway::{Error, Flow, Lost};
use lunarlight_rand::Random;
use lunarlight_secret::Secret;
use lunarlight_socket::WebSockets;
use lunarlight_withheld::Quoted;

pub mod slack;

/// How long past the end of the last wait its driver asked for a serving
/// may go before an alarm takes it as gone. A driver that runs asks its
/// timer for a wait each time it waits for a frame, to a deadline of a
/// heartbeat at the latest, and a serving of Slack's says so each half
/// minute of such a wait; one that has not since is stuck in work the
/// platform cut off, or in the application's, and reads nothing.
pub(crate) const STALE: Duration = Duration::from_secs(60);

/// The key the object keeps the place of its session under.
pub(crate) const KEY: &str = "lunarlight-gateway/discord";

/// The line a kept place begins with, which names its version.
const HEAD: &str = "lunarlight-gateway 1\n";

/// Why the place of a bot's session was not read from the object's
/// storage or kept in it: the storage's failure, and not the alarm's, as
/// the runtime said it, every credential in its words withheld.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Unkept {
    /// The place kept could not be read.
    Unread(Quoted),
    /// The place was not kept, or the one kept not forgotten.
    Unwritten(Quoted),
}

impl fmt::Display for Unkept {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unread(said) => write!(
                f,
                "the place of a bot's session could not be read from the object's storage: {said}"
            ),
            Self::Unwritten(said) => write!(
                f,
                "the place of a bot's session was not kept in the object's storage: {said}"
            ),
        }
    }
}

impl std::error::Error for Unkept {}

/// The servings of one object: a session of each platform at most, each
/// with its own, as both may be the work of the one alarm the object has.
#[derive(Debug, Default)]
pub(crate) struct Lives {
    /// That of a Discord bot's session.
    pub(crate) discord: Arc<Live>,
    /// That of a Slack app's session.
    pub(crate) slack: Arc<Live>,
}

/// One object's serving of its session, as the isolate that holds the
/// object knows it. An object that was let go of comes back with none.
#[derive(Debug, Default)]
pub(crate) struct Live {
    /// The serving last begun, counted from one; none before the first.
    generation: AtomicU64,
    /// Whether the serving last begun still runs.
    running: AtomicBool,
    /// The millisecond the driver's last wait ends at.
    until: AtomicI64,
}

impl Live {
    /// Whether a serving is to be begun at `now`: none runs, or the one
    /// that runs has asked for no wait that ends within `stale` of it.
    pub(crate) fn lapsed(&self, now: Timestamp, stale: Duration) -> bool {
        if !self.running.load(Ordering::SeqCst) {
            return true;
        }
        let until = self.until.load(Ordering::SeqCst);
        let stale = i64::try_from(stale.as_millis()).unwrap_or(i64::MAX);
        now.as_millisecond() > until.saturating_add(stale)
    }

    /// Begins a serving at `now`, and answers its generation. One begun
    /// before it is no longer current, and stops at its next event.
    pub(crate) fn begin(&self, now: Timestamp) -> u64 {
        self.until.store(now.as_millisecond(), Ordering::SeqCst);
        self.running.store(true, Ordering::SeqCst);
        // A count of servings never reaches the last `u64`.
        self.generation
            .fetch_add(1, Ordering::SeqCst)
            .saturating_add(1)
    }

    /// Whether the serving of `generation` is the one last begun.
    pub(crate) fn current(&self, generation: u64) -> bool {
        self.generation.load(Ordering::SeqCst) == generation
    }

    /// The serving of `generation` ended: where it is current, none runs.
    pub(crate) fn ended(&self, generation: u64) {
        if self.current(generation) {
            self.running.store(false, Ordering::SeqCst);
        }
    }

    /// The driver of the serving of `generation` asked, at `now`, for a wait
    /// of `wait`. One no longer current says nothing for the one that is.
    fn waits(&self, generation: u64, now: Timestamp, wait: Duration) {
        if self.current(generation) {
            let until = later(now, wait).as_millisecond();
            self.until.store(until, Ordering::SeqCst);
        }
    }
}

/// A timer that tells `live` of each wait the serving of `generation` asks it
/// for, so that an alarm tells a serving that runs from one that was cut off.
#[derive(Debug, Clone)]
pub(crate) struct Stamped<C, T> {
    clock: C,
    timer: T,
    live: Arc<Live>,
    generation: u64,
}

impl<C, T> Stamped<C, T> {
    /// `timer`, telling `live` of each wait of the serving of `generation` at
    /// the instant `clock` says.
    pub(crate) const fn new(clock: C, timer: T, live: Arc<Live>, generation: u64) -> Self {
        Self {
            clock,
            timer,
            live,
            generation,
        }
    }
}

impl<C: Clock, T: Timer> Timer for Stamped<C, T> {
    fn sleep(&self, duration: Duration) -> impl Future<Output = ()> + Send {
        self.live.waits(self.generation, self.clock.now(), duration);
        self.timer.sleep(duration)
    }
}

/// Where the object keeps the place its session is taken up from.
pub(crate) trait Keep: Sync {
    /// Keeps `place`, or forgets the one kept where it is none. One that
    /// was not kept is said where the host says what it does: the session
    /// is taken up from the place kept before, or begun afresh.
    fn keep(&self, place: Option<Secret<String>>) -> impl Future<Output = ()> + Send;
}

/// `resumable` as the object keeps it: its version, its sequence number,
/// the address it resumes at, or nothing, and the session's id, each on a
/// line of its own. None of them holds a line's end: the address is a
/// `wss` URL, and the id is last, so that it is read whole.
pub(crate) fn written(resumable: &Resumable) -> Secret<String> {
    let sequence = resumable.sequence();
    let url = resumable.url().unwrap_or_default();
    let id = resumable.session_id().expose();
    Secret::new(format!("{HEAD}{sequence}\n{url}\n{id}"))
}

/// The place `kept` says, where it is one this version wrote. One it
/// cannot read is none, and the session begins afresh, as it would where
/// Discord refused to take it up.
pub(crate) fn read(kept: &str) -> Option<Resumable> {
    let rest = kept.strip_prefix(HEAD)?;
    let (sequence, rest) = rest.split_once('\n')?;
    let (url, id) = rest.split_once('\n')?;
    let sequence = sequence.parse().ok()?;
    let url = Some(url).filter(|url| !url.is_empty());
    Resumable::new(Secret::new(id.to_owned()), sequence, url).ok()
}

/// The bot's handler, held to the serving of `generation`: one no longer
/// current stops at its next event, and keeps no place.
struct Watched<'a, H, K> {
    handler: &'a H,
    keep: &'a K,
    live: &'a Live,
    generation: u64,
}

impl<H: discord::Handler, K: Keep> discord::Handler for Watched<'_, H, K> {
    async fn dispatched(&self, dispatch: Dispatch) -> Flow {
        if !self.live.current(self.generation) {
            return Flow::Stop;
        }
        self.handler.dispatched(dispatch).await
    }

    async fn lost(&self, cause: &Lost, wait: Duration) -> Flow {
        if !self.live.current(self.generation) {
            return Flow::Stop;
        }
        self.handler.lost(cause, wait).await
    }

    async fn unreadable(&self, error: &Error) -> Flow {
        if !self.live.current(self.generation) {
            return Flow::Stop;
        }
        self.handler.unreadable(error).await
    }

    async fn resumable(&self, resumable: &Resumable) {
        if self.live.current(self.generation) {
            self.keep.keep(Some(written(resumable))).await;
            self.handler.resumable(resumable).await;
        }
    }
}

/// Serves `driven` to `handler` as the serving of `generation`, keeping
/// each place a handled dispatch moves the session on to, until the
/// handler stops it or a later serving takes its place.
///
/// Then the session is suspended, and the place it is taken up from kept,
/// where this serving is still current. A session that stopped keeps none,
/// so that the next alarm begins one afresh.
///
/// # Errors
///
/// Where the session stopped, as `discord::Driven::next` says.
pub(crate) async fn served<R, W, C, T, H, K>(
    mut driven: discord::Driven<R, W, C, T>,
    handler: &H,
    keep: &K,
    live: &Live,
    generation: u64,
) -> Result<(), Error>
where
    R: Random,
    W: WebSockets,
    C: Clock,
    T: Timer,
    H: discord::Handler,
    K: Keep,
{
    let watched = Watched {
        handler,
        keep,
        live,
        generation,
    };
    let served = driven.serve(&watched).await;
    let current = live.current(generation);
    let answer = match served {
        Ok(()) => {
            let resumable = driven.suspend().await;
            if current {
                keep.keep(resumable.as_ref().map(written)).await;
            }
            Ok(())
        }
        Err(stopped) => {
            if current {
                keep.keep(None).await;
            }
            Err(stopped)
        }
    };
    live.ended(generation);
    answer
}

#[cfg(test)]
mod tests;
