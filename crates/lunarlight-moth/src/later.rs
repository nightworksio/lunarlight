//! Work a handler leaves to be done once its answer is written: held to a
//! bound on how much may wait, each piece to a deadline, and named where it
//! is left undone.
//!
//! A handler that answers a delivery at once and does its work after holds
//! a place for it first, so a request that would leave more than the bound
//! allows is answered `503` with a `Retry-After`, and its sender tries again,
//! rather than being taken and then dropped. Each piece rides the
//! application's work after its answers, which every host already asks for
//! where it can work once an answer is written, and which a host that
//! stops asks for what is left undone.

use std::collections::{BTreeMap, VecDeque};
use std::fmt;
use std::future::{Future, poll_fn};
use std::num::NonZeroUsize;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Poll, Waker};
use std::time::Duration;

use http::header::RETRY_AFTER;
use http::{HeaderValue, StatusCode};
use lunarlight_clock::{DynTimer, Timer};
use lunarlight_lock::Line;
use lunarlight_port::{Boxed, Raced, all, first};

use crate::extract::Extract;
use crate::feature::FeatureRefusal;
use crate::incoming::Incoming;
use crate::log::Logger;
use crate::panics::caught;
use crate::refusal::Refusal;
use crate::wake::{Done, Wake, unwoken};
use crate::wiring::{Need, Wiring};
use lunarlight_log::Level;

/// How much work an application's handlers may leave to be done once their
/// answers are written, and for how long each piece may run: what
/// [`App::later`](crate::App::later) is handed.
///
/// ```
/// use std::num::NonZeroUsize;
/// use std::time::Duration;
///
/// use lunarlight_moth::Later;
///
/// let later = Later::new(NonZeroUsize::new(8).unwrap_or(NonZeroUsize::MIN))
///     .deadline(Duration::from_secs(10))
///     .retry_after(Duration::from_secs(5));
/// assert_eq!(later.places().get(), 8);
/// assert_eq!(later.within(), Duration::from_secs(10));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Later {
    places: NonZeroUsize,
    at_once: Option<NonZeroUsize>,
    deadline: Duration,
    retry_after: Duration,
}

impl Later {
    /// How long a piece of work may run unless [`deadline`](Self::deadline)
    /// says otherwise: below the thirty seconds a Worker is let run once its
    /// answer is sent, so that the deadline, and not the platform, ends it.
    pub const DEADLINE: Duration = Duration::from_secs(25);

    /// How long a request refused for want of a place is asked to wait
    /// unless [`retry_after`](Self::retry_after) says otherwise.
    pub const RETRY_AFTER: Duration = Duration::from_secs(30);

    /// At most `places` pieces of work left and not yet done, each waiting
    /// to start or running, with a deadline of [`DEADLINE`](Self::DEADLINE)
    /// and a wait of [`RETRY_AFTER`](Self::RETRY_AFTER) named to a request
    /// that finds none.
    #[must_use]
    pub const fn new(places: NonZeroUsize) -> Self {
        Self {
            places,
            at_once: None,
            deadline: Self::DEADLINE,
            retry_after: Self::RETRY_AFTER,
        }
    }

    /// The same, at most `pieces` of them running at once, the others waiting
    /// for a turn in the order they were left: as many as there are places
    /// unless this says otherwise.
    ///
    /// A piece that waits holds its place, and its deadline is counted from
    /// its turn. So one may wait as long as the pieces ahead of it run, which
    /// is for a host that outlives its answers, as a native process or Lambda
    /// does. One whose platform ends the work a while after the answer, as
    /// Workers does, ends one that waits too, with nothing told.
    #[must_use]
    pub const fn at_once(mut self, pieces: NonZeroUsize) -> Self {
        self.at_once = Some(pieces);
        self
    }

    /// The same, each piece of work cut once it has run for `deadline`, and
    /// named [`Undone::Late`].
    ///
    /// It is counted from when the piece starts, which is as soon as its host
    /// wrote the answer and a turn is free, as [`at_once`](Self::at_once)
    /// says, so it bounds how long the work holds its turn. A host whose platform ends its work after a while of its
    /// own, as a Worker's is ended thirty seconds after its answer, is to be
    /// given a deadline below that.
    #[must_use]
    pub const fn deadline(mut self, deadline: Duration) -> Self {
        self.deadline = deadline;
        self
    }

    /// The same, a request that finds no place asked to wait `wait`, in its
    /// `Retry-After`.
    #[must_use]
    pub const fn retry_after(mut self, wait: Duration) -> Self {
        self.retry_after = wait;
        self
    }

    /// How many pieces of work may be left and not yet done.
    #[must_use]
    pub const fn places(&self) -> NonZeroUsize {
        self.places
    }

    /// How many pieces may run at once.
    #[must_use]
    pub const fn most_running(&self) -> NonZeroUsize {
        match self.at_once {
            Some(pieces) => pieces,
            None => self.places,
        }
    }

    /// How long a piece may run before it is cut.
    #[must_use]
    pub const fn within(&self) -> Duration {
        self.deadline
    }

    /// How long a request that finds no place is asked to wait.
    #[must_use]
    pub const fn wait(&self) -> Duration {
        self.retry_after
    }
}

/// Why a piece of work was left undone, as the call its handler left beside
/// it is told.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Undone {
    /// It ran for its deadline and was cut.
    Late,
    /// It panicked, where the process unwinds: a WebAssembly build and one
    /// with `panic = "abort"` end the instance, and tell nobody anything.
    Panicked,
    /// Its host stopped before it was done: it had not started, or it was
    /// running when its host could wait for it no longer.
    Stopped,
}

impl Undone {
    /// Its kind, in `snake_case`.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::Late => "late",
            Self::Panicked => "panicked",
            Self::Stopped => "stopped",
        }
    }
}

impl fmt::Display for Undone {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Late => "it ran for its deadline and was cut",
            Self::Panicked => "it panicked",
            Self::Stopped => "its host stopped before it was done",
        })
    }
}

/// What a [`Busy`] refusal says, and its problem: what happened, what it
/// means, and what to do.
pub(crate) const BUSY: [&str; 3] = [
    "The application has as much work waiting as it takes.",
    "Nothing the request asks for was done.",
    "Send it again once the wait its Retry-After names has passed.",
];

/// No place is left for the work a request would leave: it is answered
/// `503`, with a `Retry-After` of [`Later::wait`] in whole seconds, as a
/// [`Refusal`] of the kind `busy`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Busy {
    wait: Duration,
}

impl Busy {
    /// Its kind in `snake_case`, the word its refusal is answered by.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "busy"
    }

    /// How long the request's sender is asked to wait.
    #[must_use]
    pub const fn wait(&self) -> Duration {
        self.wait
    }

    /// The whole seconds its `Retry-After` names, rounded up, and at least
    /// one, so that a client that waits as long has waited at all.
    #[must_use]
    pub fn retry_after(&self) -> u64 {
        let part = u64::from(self.wait.subsec_nanos() > 0);
        self.wait.as_secs().saturating_add(part).max(1)
    }
}

impl fmt::Display for Busy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("no place is left for the work the request would leave")
    }
}

impl std::error::Error for Busy {}

impl From<Busy> for Refusal {
    fn from(busy: Busy) -> Self {
        let seconds = HeaderValue::from(busy.retry_after());
        let [what, means, todo] = BUSY;
        let refused = FeatureRefusal::new(busy, busy.kind(), StatusCode::SERVICE_UNAVAILABLE)
            .header(RETRY_AFTER, seconds)
            .explained(what, means, todo);
        Self::from(refused)
    }
}

/// What takes the job a piece of work wakes, as its host keeps one.
type Keep = Arc<dyn Fn(Wake) -> Boxed<'static, ()> + Send + Sync>;

/// What a handler's left work is told where it is left undone, boxed as
/// the store keeps it.
type Hook = Box<dyn FnOnce(Undone) -> Boxed<'static, ()> + Send>;

/// A piece of work waiting for its host to start it.
struct Piece {
    id: u64,
    work: Boxed<'static, Option<Wake>>,
    timer: Arc<dyn DynTimer + Send>,
}

/// What is kept of a piece not yet done.
struct Undoing {
    /// The name its handler gave it.
    name: String,
    /// What it is told where it is left undone, until that is taken.
    hook: Option<Hook>,
    /// Whether it holds its place.
    holds: bool,
}

/// What the store holds, behind its lock.
#[derive(Default)]
struct Kept {
    /// The places taken: by a [`Place`] not yet filled or let go of, and by
    /// each piece not yet done.
    held: usize,
    /// The pieces no host has started, in the order they were left.
    waiting: VecDeque<Piece>,
    /// Each piece not yet done, waiting or running, by its id.
    undone: BTreeMap<u64, Undoing>,
    /// The id of the next piece.
    next: u64,
    /// What waits for a piece to be left.
    wakers: Vec<Waker>,
    /// What takes the jobs the pieces wake, where the host runs one.
    keep: Option<Keep>,
    /// Whether the host stopped: nothing more is taken.
    stopped: bool,
}

impl Kept {
    /// The place of the piece `id` let go of, where it holds one.
    fn let_go(&mut self, id: u64) {
        if let Some(piece) = self.undone.get_mut(&id)
            && std::mem::take(&mut piece.holds)
        {
            self.held = self.held.saturating_sub(1);
        }
    }
}

/// The work an application's handlers left, as its [`Later`] bounds it.
pub(crate) struct Leftovers {
    later: Later,
    /// The turns of the pieces that run.
    turns: Line,
    kept: Mutex<Kept>,
}

impl Leftovers {
    /// A store of no work, bounded by `later`.
    pub(crate) fn new(later: Later) -> Self {
        Self {
            later,
            turns: Line::new(later.most_running()),
            kept: Mutex::default(),
        }
    }

    /// What it holds. A lock a panic let go of holds what it held then,
    /// which is whole: each change is made at once under it.
    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Has `keep` take each job a piece wakes.
    pub(crate) fn waking(&self, keep: Keep) {
        self.kept().keep = Some(keep);
    }

    /// A place taken, where one is left and the host has not stopped.
    fn take(&self) -> Result<(), Busy> {
        let mut kept = self.kept();
        if kept.stopped || kept.held >= self.later.places.get() {
            return Err(Busy {
                wait: self.later.retry_after,
            });
        }
        kept.held = kept.held.saturating_add(1);
        Ok(())
    }

    /// A place let go of.
    fn free(&self) {
        let mut kept = self.kept();
        kept.held = kept.held.saturating_sub(1);
    }

    /// `work`, named `name`, waiting in the place taken for it, `hook` told
    /// where it is left undone; and whatever waits for work, woken.
    fn fill(
        &self,
        name: String,
        work: Boxed<'static, Option<Wake>>,
        hook: Hook,
        timer: Arc<dyn DynTimer + Send>,
    ) {
        let wakers = {
            let mut kept = self.kept();
            let id = kept.next;
            kept.next = kept.next.wrapping_add(1);
            let hook = Some(hook);
            let holds = true;
            kept.undone.insert(id, Undoing { name, hook, holds });
            kept.waiting.push_back(Piece { id, work, timer });
            std::mem::take(&mut kept.wakers)
        };
        wakers.into_iter().for_each(Waker::wake);
    }

    /// The piece `id` done, cut or panicked: its place let go of, and what it
    /// was to be told where it is left undone, where nothing took that yet.
    fn done(&self, id: u64) -> Option<Hook> {
        let mut kept = self.kept();
        kept.let_go(id);
        kept.undone.remove(&id).and_then(|piece| piece.hook)
    }

    /// The name of the piece `id`, where it is still to be done: none once a
    /// stop told it that it is not.
    fn awaited(&self, id: u64) -> Option<String> {
        let kept = self.kept();
        let piece = kept.undone.get(&id)?;
        piece.hook.as_ref().map(|_| piece.name.clone())
    }

    /// Each piece left and not yet started, started now, as many beside each
    /// other as [`Later::most_running`] says and each cut at its deadline;
    /// `None` where there is none. What one that panics said is written
    /// through `logger`.
    pub(crate) fn started(self: &Arc<Self>, logger: &Logger) -> Option<Boxed<'static, ()>> {
        let pieces: Vec<Piece> = self.kept().waiting.drain(..).collect();
        if pieces.is_empty() {
            return None;
        }
        let runs = pieces
            .into_iter()
            .map(|piece| -> Boxed<'static, ()> {
                let id = piece.id;
                let started = Started {
                    left: Arc::clone(self),
                    id,
                };
                Box::pin(run(started, piece, logger.clone()))
            })
            .collect();
        Some(Box::pin(all(runs)))
    }

    /// Done once a piece waits to be started: at once where one does.
    pub(crate) fn left(self: &Arc<Self>) -> Boxed<'static, ()> {
        let left = Arc::clone(self);
        Box::pin(poll_fn(move |context| {
            let mut kept = left.kept();
            if !kept.waiting.is_empty() {
                return Poll::Ready(());
            }
            if !kept
                .wakers
                .iter()
                .any(|held| held.will_wake(context.waker()))
            {
                kept.wakers.push(context.waker().clone());
            }
            Poll::Pending
        }))
    }

    /// Whether a place is held that no piece fills yet.
    fn unfilled(&self) -> bool {
        let kept = self.kept();
        kept.held > kept.undone.values().filter(|piece| piece.holds).count()
    }

    /// What each piece left since the host stopped is to be told, none of which
    /// starts.
    fn late(&self) -> Vec<Hook> {
        let (hooks, waited) = {
            let mut kept = self.kept();
            let waited: Vec<Piece> = kept.waiting.drain(..).collect();
            let mut hooks = Vec::new();
            for piece in &waited {
                kept.let_go(piece.id);
                let gone = kept.undone.remove(&piece.id);
                hooks.extend(gone.and_then(|piece| piece.hook));
            }
            (hooks, waited)
        };
        drop(waited);
        hooks
    }

    /// Each piece not yet done named, by the name its handler gave it, in
    /// the order they were left, and told [`Undone::Stopped`]: those that
    /// waited are let go of, as no host starts them now, and those that run
    /// are told now, as their host waits for them no longer.
    ///
    /// No place is taken from then on, in a request or outside one. A piece
    /// left meanwhile in a place taken before is told as well, where it is left
    /// before the telling ends.
    pub(crate) fn undone(self: &Arc<Self>) -> Unfinished {
        let (names, hooks, waited) = {
            let mut kept = self.kept();
            kept.stopped = true;
            let waited: Vec<Piece> = kept.waiting.drain(..).collect();
            let mut names = Vec::new();
            let mut hooks = Vec::new();
            for piece in &waited {
                kept.let_go(piece.id);
            }
            for piece in kept.undone.values_mut() {
                if let Some(hook) = piece.hook.take() {
                    names.push(piece.name.clone());
                    hooks.push(hook);
                }
            }
            // One that runs still holds its place, and lets go of it itself.
            kept.undone.retain(|_, piece| piece.holds);
            (names, hooks, waited)
        };
        // What waited is dropped once the lock is let go of, as dropping it
        // may run code that reaches the store again.
        drop(waited);
        let left = Arc::clone(self);
        // A place that is held and not filled may be yet.
        let telling = (!hooks.is_empty() || self.unfilled()).then(|| -> Boxed<'static, ()> {
            Box::pin(async move {
                let mut hooks = hooks;
                while !hooks.is_empty() {
                    let told = hooks.into_iter().map(|hook| hook(Undone::Stopped));
                    all(told.collect()).await;
                    hooks = left.late();
                }
            })
        });
        Unfinished { names, telling }
    }
}

/// A piece its host started, whose place is let go of whichever way it ends:
/// done, cut, panicked, or dropped with its host's task. What it is told where
/// it is left undone is kept for the stop where it was dropped.
struct Started {
    left: Arc<Leftovers>,
    id: u64,
}

impl Drop for Started {
    fn drop(&mut self) {
        self.left.kept().let_go(self.id);
    }
}

/// Runs the piece `started` stands for once it has its turn, unless a stop told
/// it by then that it is not done, and tells it where it was cut or panicked.
///
/// The job the work wakes is kept before the piece counts as done, so that no
/// end of the process loses it unsaid: none where the work was cut, panicked or
/// was told by a stop that it is not done.
///
/// A panic of it, and one of what it is told, ends here: the pieces beside it
/// go on. What was said is written through `logger`.
async fn run(started: Started, piece: Piece, logger: Logger) {
    let Piece { id, work, timer } = piece;
    let left = &started.left;
    let turn = left.turns.enter().await;
    let Some(name) = left.awaited(id) else {
        return;
    };
    let deadline = left.later.deadline;
    // The work is dropped inside what is caught, as dropping it runs code of
    // the application's too.
    let raced = caught(async move { first(work, timer.sleep(deadline)).await }).await;
    if let Ok(Raced::One(Some(wake))) = &raced
        && left.awaited(id).is_some()
    {
        let keep = left.kept().keep.clone();
        match keep {
            Some(keep) => keep(wake.clone()).await,
            None => unwoken(&logger, wake),
        }
    }
    let hook = left.done(id);
    drop(turn);
    let why = match raced {
        Ok(Raced::One(_)) => return,
        Ok(Raced::Other(())) => Undone::Late,
        Err(panic) => {
            let text = format!("the work `{name}` a handler left: {}", panic.line());
            logger.write(Level::Error, &text);
            Undone::Panicked
        }
    };
    let Some(hook) = hook else {
        return;
    };
    if let Err(panic) = caught(async move { hook(why).await }).await {
        let text = format!(
            "what the work `{name}` a handler left does where it is not done: {}",
            panic.line()
        );
        logger.write(Level::Error, &text);
    }
}

/// What a host's stop leaves undone of the work its application's handlers
/// left: the name of each piece, and the work that tells each it is
/// [`Undone::Stopped`], which the host runs before it is gone.
///
/// The names are there at once, so a host that cannot wait for the telling
/// to end still writes them.
#[must_use = "what is undone is named, and told"]
pub struct Unfinished {
    names: Vec<String>,
    telling: Option<Boxed<'static, ()>>,
}

impl Unfinished {
    /// What a stop leaves undone where nothing was left.
    pub(crate) fn none() -> Self {
        Self {
            names: Vec::new(),
            telling: None,
        }
    }

    /// The name of each piece, in the order it was left.
    #[must_use]
    pub fn names(&self) -> &[String] {
        &self.names
    }

    /// The work that tells each piece it is undone, `None` where nothing
    /// is.
    #[must_use]
    pub fn telling(self) -> Option<Boxed<'static, ()>> {
        self.telling
    }
}

impl fmt::Debug for Unfinished {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Unfinished")
            .field("names", &self.names)
            .finish_non_exhaustive()
    }
}

/// Where a handler leaves work to be done once its answer is written: what
/// a handler takes as an argument, of an application handed a [`Later`].
///
/// It holds a place with [`place`](Self::place) before it acts, and fills
/// it with the work once it has acted:
///
/// ```
/// use std::num::NonZeroUsize;
///
/// use lunarlight_moth::{App, Leave, Later, Refusal};
///
/// async fn deliveries(leave: Leave) -> Result<&'static str, Refusal> {
///     let place = leave.place()?;
///     place.leave(
///         "announce delivery 7",
///         async { /* the announcement */ },
///         |undone| async move { eprintln!("delivery 7 is to be sent again: {undone}") },
///     );
///     Ok("taken")
/// }
///
/// let app = App::new(())
///     .later(Later::new(NonZeroUsize::MIN))
///     .post("/deliveries", deliveries)?;
/// # Ok::<(), lunarlight_moth::RouteError>(())
/// ```
///
/// # Outside a request
///
/// A job and a chat session answer no request, so neither takes one as an
/// argument. [`Leave::new`] makes one before there is an application, which
/// is handed it with [`App::leaving`](crate::App::leaving): the work left
/// through it, and through what its handlers take, is held to the one
/// [`Later`]. What holds it, the application's context say, is the caller's.
///
/// ```
/// use std::num::NonZeroUsize;
/// use std::sync::Arc;
///
/// use lunarlight_clock::Timer;
/// use lunarlight_moth::{App, Busy, Fired, Later, Leave};
/// use lunarlight_schedule::Interval;
///
/// /// What the application's handlers and jobs use.
/// struct Shop {
///     leave: Leave,
/// }
///
/// async fn remind(shop: Arc<Shop>, _: Fired) -> Result<(), Busy> {
///     let place = shop.leave.place()?;
///     place.leave("remind", async { /* the mails */ }, |_| async {});
///     Ok(())
/// }
///
/// fn shop(timer: impl Timer + Send + 'static) -> Result<App<Shop>, Box<dyn std::error::Error>> {
///     let leave = Leave::new(Later::new(NonZeroUsize::MIN), timer);
///     let app = App::new(Shop { leave: leave.clone() }).leaving(&leave);
///     Ok(app.schedule("remind", Interval::minutes(60)?, remind)?)
/// }
/// ```
///
/// Its host starts the work where it starts the work after an answer: a
/// native process as soon as it is left, and one that is run for each event
/// after that event.
///
/// It is put beside each request a host hands over with
/// [`App::answer_from`](crate::App::answer_from), which hands it the
/// request's own timer for the deadline. A request handed over otherwise,
/// by [`App::answer`](crate::App::answer) in a test, has none, and a handler
/// that takes it is refused as [`Refusal::Unwired`]. An application one of
/// whose routes takes it, and that was handed no [`Later`], does not start.
#[derive(Clone)]
pub struct Leave {
    left: Arc<Leftovers>,
    timer: Arc<dyn DynTimer + Send>,
}

impl Leave {
    /// Where work is left with no request at hand, held to `later` and cut at
    /// its deadline by `timer`, the host's. Nothing starts the work but the
    /// host of an application handed this, with
    /// [`App::leaving`](crate::App::leaving).
    #[must_use]
    pub fn new(later: Later, timer: impl Timer + Send + 'static) -> Self {
        Self::within(Arc::new(Leftovers::new(later)), Arc::new(timer))
    }

    /// What holds the work left through it.
    pub(crate) fn leftovers(&self) -> Arc<Leftovers> {
        Arc::clone(&self.left)
    }

    /// Where work is left in `left`, cut at its deadline by `timer`.
    pub(crate) fn within(left: Arc<Leftovers>, timer: Arc<dyn DynTimer + Send>) -> Self {
        Self { left, timer }
    }

    /// A place for one piece of work, held until it is filled or dropped.
    ///
    /// # Errors
    ///
    /// [`Busy`] where as many pieces are left and not yet done as the
    /// application's [`Later`] allows, or held for, and once the host stopped,
    /// whether a request asks or not, as it would not be done: it answers the request
    /// `503`, with a `Retry-After`, through `?` into a [`Refusal`].
    pub fn place(&self) -> Result<Place, Busy> {
        self.left.take()?;
        Ok(Place {
            left: Arc::clone(&self.left),
            timer: Arc::clone(&self.timer),
            filled: false,
        })
    }
}

impl fmt::Debug for Leave {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Leave")
            .field("later", &self.left.later)
            .finish_non_exhaustive()
    }
}

impl<C> Extract<C> for Leave {
    type Refused = Refusal;

    fn wiring() -> Wiring {
        Wiring::of(need())
    }

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, Refusal> {
        incoming.given::<Self>(need)
    }
}

/// What a [`Leave`] takes: the application's [`Later`].
pub(crate) fn need() -> Need {
    Need::given::<Leave>("a place for work after the answer", "App::later")
}

/// A place held for one piece of work, let go of where it is dropped
/// unfilled, as by a handler that refuses the request after all.
#[must_use = "a place is let go of once it is dropped"]
pub struct Place {
    left: Arc<Leftovers>,
    timer: Arc<dyn DynTimer + Send>,
    filled: bool,
}

impl Place {
    /// The place filled with `work`, named `name` where its host names what
    /// it left undone, to be started once the answer is written and cut
    /// once it has run for the deadline. `undone` is called where it is left
    /// undone, with why: what gives it back, such as a delivery let go of so
    /// that its sender's next one is taken.
    ///
    /// The work may answer a [`Wake`], as a job does and as [`Done`] says: a job
    /// to be run later, at an instant learned only as the work is done. Its host
    /// keeps it before the piece counts as done, as it keeps one of an answer
    /// before that is sent. Work that was cut, panicked or was stopped leaves
    /// none.
    ///
    /// ```
    /// use std::time::SystemTime;
    ///
    /// use lunarlight_moth::{Leave, Refusal, Wake};
    ///
    /// /// Takes a post, and learns when it is to appear once it has answered.
    /// async fn post(leave: Leave) -> Result<&'static str, Refusal> {
    ///     let work = async {
    ///         let held: Option<SystemTime> = None;
    ///         held.map(|at| Wake::at("post", at))
    ///     };
    ///     leave.place()?.leave("read the post", work, |_| async {});
    ///     Ok("taken")
    /// }
    /// # drop(post);
    /// ```
    ///
    /// `name` is written into the host's log where the work is left undone,
    /// so it names the work and holds no secret.
    pub fn leave<W, R, U, G>(mut self, name: impl Into<String>, work: W, undone: U)
    where
        W: Future<Output = R> + Send + 'static,
        R: Done,
        U: FnOnce(Undone) -> G + Send + 'static,
        G: Future<Output = ()> + Send + 'static,
    {
        self.filled = true;
        let hook: Hook = Box::new(move |why| Box::pin(undone(why)));
        let timer = Arc::clone(&self.timer);
        let work = Box::pin(async move { work.await.wake() });
        self.left.fill(name.into(), work, hook, timer);
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        if !self.filled {
            self.left.free();
        }
    }
}

impl fmt::Debug for Place {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Place")
            .field("filled", &self.filled)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests;
