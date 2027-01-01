//! The dispatch a bot's servings have in hand, and how long the bot has for it.
//!
//! A serving reads nothing while its bot works on a dispatch, so one that
//! takes long lapses, and the next is delivered the dispatch again: it is
//! resumed from the place before it. What the object knows of the dispatch is
//! therefore known to every serving of it. The bot's time for it counts from
//! the first, whichever serving's bot is done with it is done with it for all,
//! and the bot is handed it twice at most.

use std::fmt;
use std::future::{Future, poll_fn};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Poll, Waker};
use std::time::Duration;

use lunarlight_clock::{Timestamp, later};
use lunarlight_gateway::Flow;
use lunarlight_gateway::discord::Dispatch;
use lunarlight_secret::Secret;
use lunarlight_withheld::Quoted;

use super::Live;

/// How many servings hand the bot one dispatch: the one it was delivered to
/// first, and one more, where the platform cut the first off in the midst of
/// it. Those after wait for the two.
const MOST_HANDED: usize = 2;

/// The name of the dispatch that begins a session.
const READY: &str = "READY";

/// The most characters of a dispatch's name that are told.
const MOST_NAME: usize = 64;

/// What the clock, the timer and the setting say of a piece of the bot's work.
pub(crate) struct Limit<C, T> {
    pub(super) clock: C,
    pub(super) timer: T,
    pub(super) within: Duration,
}

impl<C, T> Limit<C, T> {
    /// A piece of work has `within`, by `clock` and `timer`. The timer tells no
    /// one of its waits: a serving that waits for its bot reads nothing.
    pub(crate) const fn new(clock: C, timer: T, within: Duration) -> Self {
        Self {
            clock,
            timer,
            within,
        }
    }
}

/// What the bot did not finish in time, which the host says where it says what
/// it does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Dropped {
    /// Its work on a dispatch, by the dispatch's name and its sequence number,
    /// in the time it had.
    Dispatch(Quoted, Option<u64>, Duration),
    /// What it does as its session tells it of a loss, a frame not read or the
    /// place it is taken up from.
    Told,
}

impl Dropped {
    /// The work on `dispatch`, not done `within`.
    pub(super) fn of(dispatch: &Dispatch, within: Duration) -> Self {
        let name = Quoted::excerpt(dispatch.name(), MOST_NAME);
        Self::Dispatch(name, dispatch.sequence(), within)
    }
}

impl fmt::Display for Dropped {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            // The name is the sender's word, so what ends a line is escaped.
            Self::Dispatch(name, sequence, within) => {
                write!(f, "the bot's work on the dispatch {:?}", name.as_str())?;
                if let Some(sequence) = sequence {
                    write!(f, " of the sequence number {sequence}")?;
                }
                write!(
                    f,
                    " was dropped, as it was not done within {within:?}, and it counts as handled"
                )
            }
            Self::Told => f.write_str(
                "what the bot does as its session tells it of a loss, a frame or its place was dropped, as it did not end",
            ),
        }
    }
}

/// One dispatch, as the servings of an object have it in hand.
#[derive(Debug)]
pub(super) struct Handing {
    /// The session it is of, where the serving knew it.
    session: Option<Secret<String>>,
    sequence: Option<u64>,
    name: String,
    /// When the bot's time for it is over.
    until: Timestamp,
    state: Mutex<State>,
}

#[derive(Debug)]
struct State {
    /// How many servings were delivered it.
    times: usize,
    /// What the bot answered, or that the session goes on, once it is done
    /// with or dropped.
    over: Option<Flow>,
    /// The servings that wait for that.
    waiting: Vec<Waker>,
}

impl Handing {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether it is `dispatch` of `session`, delivered again.
    ///
    /// A `READY` begins a session, so it is of none yet and never delivered
    /// again. One that comes while the bot still works on the last, as where
    /// that kept its serving from ever keeping a place, shares its time.
    fn is(&self, session: Option<&Secret<String>>, dispatch: &Dispatch) -> bool {
        self.sequence.is_some()
            && self.sequence == dispatch.sequence()
            && self.name == dispatch.name()
            && self.session.as_ref() == session
            && (session.is_some() || self.ended().is_none())
    }

    /// Whether the serving delivered it last hands it to the bot.
    pub(super) fn handed(&self) -> bool {
        self.state().times <= MOST_HANDED
    }

    /// How much of its time is left at `now`.
    pub(super) fn left(&self, now: Timestamp) -> Duration {
        let (until, now) = (self.until.as_millisecond(), now.as_millisecond());
        Duration::from_millis(u64::try_from(until.saturating_sub(now)).unwrap_or(0))
    }

    /// What it came to, where it is over.
    pub(super) fn ended(&self) -> Option<Flow> {
        self.state().over
    }

    /// It is over, as `flow` says, and every serving that waits for it goes
    /// on. Answers whether it was not yet.
    pub(super) fn ends(&self, flow: Flow) -> bool {
        let waiting = {
            let mut state = self.state();
            if state.over.is_some() {
                return false;
            }
            state.over = Some(flow);
            std::mem::take(&mut state.waiting)
        };
        waiting.into_iter().for_each(Waker::wake);
        true
    }

    /// Waits until it is over, by whichever serving.
    pub(super) fn over(&self) -> impl Future<Output = Flow> + Send {
        poll_fn(|context| {
            let mut state = self.state();
            if let Some(flow) = state.over {
                return Poll::Ready(flow);
            }
            let waker = context.waker();
            if !state.waiting.iter().any(|held| held.will_wake(waker)) {
                state.waiting.push(waker.clone());
            }
            Poll::Pending
        })
    }
}

impl Live {
    /// `dispatch` of `session`, delivered to a serving at `now`: the one in
    /// hand, where it is that one again, and otherwise one the bot has
    /// `within` for.
    pub(super) fn hands(
        &self,
        session: Option<Secret<String>>,
        dispatch: &Dispatch,
        now: Timestamp,
        within: Duration,
    ) -> Arc<Handing> {
        let session = session.filter(|_| dispatch.name() != READY);
        let mut last = self.handing.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(handing) = last
            .as_ref()
            .filter(|last| last.is(session.as_ref(), dispatch))
        {
            let mut state = handing.state();
            state.times = state.times.saturating_add(1);
            drop(state);
            return Arc::clone(handing);
        }
        let handing = Arc::new(Handing {
            session,
            sequence: dispatch.sequence(),
            name: dispatch.name().to_owned(),
            until: later(now, within),
            state: Mutex::new(State {
                times: 1,
                over: None,
                waiting: Vec::new(),
            }),
        });
        *last = Some(Arc::clone(&handing));
        handing
    }
}
