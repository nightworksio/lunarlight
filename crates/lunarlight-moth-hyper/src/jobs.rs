//! An application's jobs, each fired by a timer at the instants its schedule
//! or its interval names, at the moment the application names each time it is
//! looked at, and at each instant an answer or a job wakes it for, where the
//! host says this process runs it.

use std::future::Future;
use std::pin::pin;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use lunarlight_clock::{Clock, SystemClock, Timer, Timestamp};
use lunarlight_log::Level;
use lunarlight_moth::{App, Hold, LOOK_EVERY, next_look};
use lunarlight_port::{Raced, first};
use lunarlight_schedule::When;
use tokio::sync::watch;
use tokio::task::JoinSet;

use crate::notes::Notes;
use crate::task::{isolated, stopped};
use crate::timer::TokioTimer;
use crate::wakes::{Wakes, instant};

/// The longest a wait for a job's instant lasts before the clock is read
/// again: a minute.
///
/// The timer runs on the monotonic clock and a schedule on the wall clock,
/// and the two part where the wall clock is corrected or the machine sleeps.
/// A job waited for in one wait of a day would run as late as the wall clock
/// was set back, or as long after its instant as the machine slept; read
/// again each minute, it runs within a minute of when it should.
const LONGEST_WAIT: Duration = Duration::from_secs(60);

/// Whether this process runs a job whose instant came, of those that serve
/// the same application, and where the wakes of its jobs are kept.
pub trait Turns: Send + Sync + 'static {
    /// What this process does with `name`, which runs at the instants of
    /// `when`, now that its instant `at` came, the clock reading `now`.
    fn turn(
        &self,
        name: &str,
        when: &When,
        at: Timestamp,
        now: Timestamp,
    ) -> impl Future<Output = Turn> + Send;

    /// What this process does with `name`, a job of a moment, now that the
    /// moment the application names came, the clock reading `now`. A
    /// process that ran it for the moment looks at it again a minute later
    /// at the soonest.
    fn moment(
        &self,
        name: &str,
        moment: Timestamp,
        now: Timestamp,
    ) -> impl Future<Output = Turn> + Send;

    /// What this process does with `name`, now that the instant `at` it was
    /// woken for came, the clock reading `now`. It is asked where the trigger
    /// of the job's own has no run for this process, as a run of that one does
    /// what every wake by then asked for.
    fn woken(&self, name: &str, at: Timestamp, now: Timestamp)
    -> impl Future<Output = Turn> + Send;

    /// Keeps that `name` is woken at `at`, where a process may find it that did
    /// not see it left.
    ///
    /// # Errors
    ///
    /// The line to note where it could not be kept: the job is not woken.
    fn keep(&self, name: &str, at: Timestamp) -> impl Future<Output = Result<(), String>> + Send;

    /// The wakes that are kept, due by `by`, and that no run took, whichever
    /// process they were left in.
    ///
    /// # Errors
    ///
    /// The line to note where they could not be read.
    fn kept(&self, by: Timestamp) -> impl Future<Output = Result<Kept, String>> + Send;

    /// Lets go of the wakes that are kept of no job of `jobs`, the
    /// application's, and came long enough before `now`, and answers how many.
    ///
    /// # Errors
    ///
    /// The line to note where they could not be let go of.
    fn forget(
        &self,
        jobs: &[String],
        now: Timestamp,
    ) -> impl Future<Output = Result<u64, String>> + Send;

    /// Whether the wakes are kept where they outlast the process.
    fn lasts(&self) -> bool;
}

/// The wakes a process finds where they are kept.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Kept {
    /// Each job and an instant it is woken for.
    pub wakes: Vec<(String, Timestamp)>,
    /// How many more there are that could not be read, and were passed over.
    pub unreadable: usize,
}

/// What a process does with a job whose instant came.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Turn {
    /// It runs it, handed this instant.
    Run(Timestamp),
    /// It runs nothing: the run is not due, or another process runs it.
    Pass,
    /// It runs nothing, as which process runs it could not be told, and
    /// notes this line.
    Broke(String),
}

/// A process that runs each job itself: one that shares no database with
/// another. Two such processes each run a job, each handed the same
/// instant. It keeps the wakes of its jobs in its memory, so the job an answer
/// wakes is run by the process that answered, and not at all where that ends
/// before the instant.
#[derive(Debug, Clone, Copy, Default)]
pub struct Alone;

impl Turns for Alone {
    fn turn(
        &self,
        _: &str,
        _: &When,
        at: Timestamp,
        _: Timestamp,
    ) -> impl Future<Output = Turn> + Send {
        std::future::ready(Turn::Run(at))
    }

    fn moment(
        &self,
        _: &str,
        moment: Timestamp,
        _: Timestamp,
    ) -> impl Future<Output = Turn> + Send {
        std::future::ready(Turn::Run(moment))
    }

    fn woken(&self, _: &str, at: Timestamp, _: Timestamp) -> impl Future<Output = Turn> + Send {
        std::future::ready(Turn::Run(at))
    }

    fn keep(&self, _: &str, _: Timestamp) -> impl Future<Output = Result<(), String>> + Send {
        std::future::ready(Ok(()))
    }

    fn kept(&self, _: Timestamp) -> impl Future<Output = Result<Kept, String>> + Send {
        std::future::ready(Ok(Kept::default()))
    }

    fn forget(
        &self,
        _: &[String],
        _: Timestamp,
    ) -> impl Future<Output = Result<u64, String>> + Send {
        std::future::ready(Ok(0))
    }

    fn lasts(&self) -> bool {
        false
    }
}

/// The jobs of an application under way in a process.
#[derive(Debug)]
pub struct Jobs {
    /// What fires them, until the process stops.
    pub tasks: JoinSet<()>,
    /// Where the jobs its answers wake are left, for
    /// [`Background`](crate::serve::Background).
    pub wakes: Wakes,
}

/// What fires a job beside its wakes.
#[derive(Debug, Clone)]
pub(crate) enum Trigger {
    /// Its schedule or its interval.
    When(When),
    /// The moment the application names.
    Moment,
    /// Its platform, which asks for the run itself.
    Platform,
}

/// The jobs of `app` fired as [`spawned_by`] says, in a process that runs each
/// itself.
#[must_use]
pub fn spawned<C: Send + Sync + 'static, H: Hold>(
    app: &Arc<App<C, H>>,
    told: &watch::Receiver<bool>,
    notes: &Notes,
) -> Jobs {
    spawned_by(app, &Arc::new(Alone), told, notes)
}

/// A task for each of `app`'s jobs, which fires it as `run` says, by the
/// machine's clock and tokio's timer, where `turns` says this process runs it,
/// until `told` says the process stops; and, where the wakes outlast a process,
/// one that looks for those another left.
#[must_use]
pub fn spawned_by<C: Send + Sync + 'static, H: Hold, T: Turns>(
    app: &Arc<App<C, H>>,
    turns: &Arc<T>,
    told: &watch::Receiver<bool>,
    notes: &Notes,
) -> Jobs {
    let scheduled = app.jobs().map(|(name, when)| {
        let when = Trigger::When(when.clone());
        (name.to_owned(), when)
    });
    let moments = app.moments().map(|name| (name.to_owned(), Trigger::Moment));
    tasks_of(app, scheduled.chain(moments).collect(), turns, told, notes)
}

/// A task for each of `app`'s jobs, which fires it at the instants its answers
/// and its jobs wake it for and at no other: for a host whose platform fires
/// each at its own instants, and asks for that run itself.
#[must_use]
pub fn woken<C: Send + Sync + 'static, H: Hold>(
    app: &Arc<App<C, H>>,
    told: &watch::Receiver<bool>,
    notes: &Notes,
) -> Jobs {
    let names = app.jobs().map(|(name, _)| name).chain(app.moments());
    let jobs = names
        .map(|name| (name.to_owned(), Trigger::Platform))
        .collect();
    tasks_of(app, jobs, &Arc::new(Alone), told, notes)
}

/// A task for each of `jobs`, those of `app` and what fires each, as
/// [`spawned_by`] says.
fn tasks_of<C: Send + Sync + 'static, H: Hold, T: Turns>(
    app: &Arc<App<C, H>>,
    jobs: Vec<(String, Trigger)>,
    turns: &Arc<T>,
    told: &watch::Receiver<bool>,
    notes: &Notes,
) -> Jobs {
    let wakes = Wakes::of(jobs.iter().map(|(name, _)| name.clone()), turns);
    let mut tasks = JoinSet::new();
    if turns.lasts() && !jobs.is_empty() {
        let (turns, wakes) = (Arc::clone(turns), wakes.clone());
        let (stop, notes) = (stopped(told.clone()), notes.clone());
        tasks.spawn(async move {
            gathered(&*turns, &wakes, &SystemClock, &TokioTimer, stop, &notes).await;
        });
    }
    for (name, trigger) in jobs {
        let (app, turns, wakes) = (Arc::clone(app), Arc::clone(turns), wakes.clone());
        let (stop, notes) = (stopped(told.clone()), notes.clone());
        tasks.spawn(async move {
            let job = Job {
                name: &name,
                trigger: &trigger,
                turns: &*turns,
                wakes: &wakes,
            };
            run(&app, job, &SystemClock, &TokioTimer, stop, &notes).await;
        });
    }
    Jobs { tasks, wakes }
}

/// Reads the wakes `turns` keeps that are due by the next time it looks into
/// `wakes`, once it starts and every [`LOOK_EVERY`], by `clock` and waiting on
/// `timer`, until `stop` is done: one that another process left and did not
/// live to run is run within a minute of its instant, and one that came due
/// with no process there is run as this one starts.
///
/// Where they could not be read, that is noted, and they are read again a
/// minute later. Those that were passed over as unreadable are noted once for
/// each count of them. Each look lets go of those of a job the application has
/// not that came long ago, and notes how many.
pub(crate) async fn gathered<K: Clock, T: Timer, U: Turns>(
    turns: &U,
    wakes: &Wakes,
    clock: &K,
    timer: &T,
    stop: impl Future<Output = ()>,
    notes: &Notes,
) {
    let mut stop = pin!(stop);
    let mut passed = 0;
    loop {
        let by = clock.now().checked_add(LOOK_EVERY);
        match turns.kept(by.unwrap_or(Timestamp::MAX)).await {
            Ok(kept) => {
                wakes.add(kept.wakes);
                let unreadable = kept.unreadable;
                if unreadable != std::mem::replace(&mut passed, unreadable) && unreadable > 0 {
                    let line =
                        format!("wakes passed over, as they could not be read: {unreadable}");
                    notes.write(Level::Warning, &line);
                }
            }
            Err(line) => notes.write(Level::Error, &line),
        }
        match turns.forget(&wakes.names(), clock.now()).await {
            Ok(0) => {}
            Ok(gone) => {
                let line = format!("wakes let go of, as the application has no such job: {gone}");
                notes.write(Level::Warning, &line);
            }
            Err(line) => notes.write(Level::Error, &line),
        }
        if let Raced::One(()) = first(stop.as_mut(), timer.sleep(LOOK_EVERY)).await {
            return;
        }
    }
}

/// A job of the application's: its name, what fires it, whether this process
/// runs it at an instant, and the instants it is woken for.
pub(crate) struct Job<'a, U> {
    pub(crate) name: &'a str,
    pub(crate) trigger: &'a Trigger,
    pub(crate) turns: &'a U,
    pub(crate) wakes: &'a Wakes,
}

/// Fires `app`'s job each time its trigger or a wake of it is due by `clock`,
/// waiting on `timer`, where its `Turns` says this process runs it, until
/// `stop` is done.
///
/// A schedule is due at each instant of it after now, and a moment as a look
/// finds it has come, as [`Own`] says of each. A wake is due at its instant,
/// however far off, the clock read again once a minute, and at once where that
/// has passed.
///
/// A run is not cut by `stop`: it ends, and no other begins. Two runs of one
/// job never overlap, whatever fired them. A run does what every wake that has
/// come as it begins asked for, so a job woken many times, or woken as its
/// trigger is due, runs once: for the instant of its trigger where that is
/// due, and else for the last it was woken for. A wake left while it ran is
/// another run.
///
/// The application logs that a run ran or failed; a run that panics is noted
/// here, as the application never learns of it, and the next runs at its
/// instant. A wake whose run failed is done with: the job runs again as its
/// trigger or another wake says. Where which process runs it could not be
/// told, that is noted, the instant is not run, and the next is asked about as
/// it comes; a wake that is kept is found again within a minute.
pub(crate) async fn run<C, H, K, T, U>(
    app: &Arc<App<C, H>>,
    job: Job<'_, U>,
    clock: &K,
    timer: &T,
    stop: impl Future<Output = ()>,
    notes: &Notes,
) where
    C: Send + Sync + 'static,
    H: Hold,
    K: Clock,
    T: Timer,
    U: Turns,
{
    let Job {
        name,
        trigger,
        turns,
        wakes,
    } = job;
    let mut stop = pin!(stop);
    let mut own = Own::of(trigger, clock.now());
    loop {
        let look = own.next(app, name, read(clock), notes).await;
        let come = wakes.come(name, look, clock, timer);
        if let Raced::One(()) = first(stop.as_mut(), come).await {
            return;
        }
        let now = clock.now();
        let due = run_for(own.turn(app, name, turns, now).await, notes);
        // Taken whatever the trigger came to, as its run does what they ask.
        let woken = wakes.taken(name, now);
        let due = match (due, woken) {
            (None, Some(at)) => run_for(turns.woken(name, at, now).await, notes),
            (due, _) => due,
        };
        if let Some(due) = due {
            fired(app, name, due, wakes, clock, notes).await;
        }
        own.ended(clock.now());
    }
}

/// Where the trigger of a job's own is at.
enum Own<'a> {
    /// Its schedule, read up to `after`, and the instant waited for: none once
    /// it is taken, and where the schedule has none left, which was `said`.
    When {
        when: &'a When,
        after: Timestamp,
        at: Option<Timestamp>,
        said: bool,
    },
    /// The moment the application names, last run for this one.
    Moment(Option<SystemTime>),
    /// Its platform's.
    Platform,
}

impl<'a> Own<'a> {
    /// `trigger`, as the process starts at `now`.
    const fn of(trigger: &'a Trigger, now: Timestamp) -> Self {
        match trigger {
            Trigger::When(when) => Self::When {
                when,
                after: now,
                at: None,
                said: false,
            },
            Trigger::Moment => Self::Moment(None),
            Trigger::Platform => Self::Platform,
        }
    }

    /// The millisecond since the epoch at which it is next to be asked, at
    /// `now`: none where it never is.
    ///
    /// A schedule is asked at its first instant after the last it ran for, and
    /// a moment as [`next_look`] says: once the process starts, once a run
    /// ended, and at least once a minute, and at the moment named where that
    /// comes first. So a moment named sooner meanwhile is run within a minute
    /// of it, and at it where the job is woken for it; and one a run left where it was runs again a minute later, not
    /// over and over.
    async fn next<C: Send + Sync + 'static, H: Hold>(
        &mut self,
        app: &App<C, H>,
        name: &str,
        now: SystemTime,
        notes: &Notes,
    ) -> Option<i64> {
        match self {
            Self::When {
                when,
                after,
                at,
                said,
            } => {
                // An instant the machine's clock cannot hold is no instant to
                // run at, as one past the schedule's last is not.
                *at = when
                    .next_after(*after)
                    .filter(|at| SystemTime::try_from(*at).is_ok());
                if at.is_none() && !std::mem::replace(said, true) {
                    notes.write(
                        Level::Warning,
                        &format!("the job `{name}` has no instant left to run at"),
                    );
                }
                at.map(Timestamp::as_millisecond)
            }
            Self::Moment(ran) => {
                let look = next_look(app.moment(name).await, *ran, now);
                Some(instant(look).map_or(i64::MAX, Timestamp::as_millisecond))
            }
            Self::Platform => None,
        }
    }

    /// What the process does with the job for it at `now`, as `turns` says:
    /// nothing where it is not due.
    async fn turn<C: Send + Sync + 'static, H: Hold, U: Turns>(
        &mut self,
        app: &App<C, H>,
        name: &str,
        turns: &U,
        now: Timestamp,
    ) -> Turn {
        match self {
            Self::When {
                when, after, at, ..
            } => {
                let come = |at: &mut Timestamp| at.as_millisecond() <= now.as_millisecond();
                let Some(at) = at.take_if(come) else {
                    return Turn::Pass;
                };
                *after = at;
                turns.turn(name, when, at, now).await
            }
            Self::Moment(ran) => {
                let named = app.moment(name).await;
                // It comes at a whole millisecond, as a wake does, so a job woken
                // for its moment is due both ways at once, and runs once.
                let come = |at: &SystemTime| instant(*at).is_some_and(|at| at <= now);
                let moment = named.filter(come);
                let Some(moment) = moment.and_then(|at| Timestamp::try_from(at).ok()) else {
                    return Turn::Pass;
                };
                *ran = named;
                turns.moment(name, moment, now).await
            }
            Self::Platform => Turn::Pass,
        }
    }

    /// That the job ended at `now`, or did not run.
    ///
    /// Where a schedule's instant was taken, the next is after now as well, so
    /// that a run that takes longer than the time between two instants passes
    /// over those it missed, and does not run over and over to catch up. It is
    /// after that instant too, whatever the clock says: a clock that reads a
    /// little short of it, or was set back while the job ran, would run it
    /// twice for one instant. An instant a wake's run lasted past is not taken,
    /// and runs then.
    fn ended(&mut self, now: Timestamp) {
        if let Self::When {
            after, at: None, ..
        } = self
        {
            *after = now.max(*after);
        }
    }
}

/// The instant `turn` has this process run a job for, where it does: a turn
/// nobody could tell is noted.
fn run_for(turn: Turn, notes: &Notes) -> Option<SystemTime> {
    match turn {
        Turn::Run(due) => SystemTime::try_from(due).ok(),
        Turn::Pass => None,
        Turn::Broke(line) => {
            notes.write(Level::Error, &line);
            None
        }
    }
}

/// Fires `app`'s job `name` for `due`, leaves the job it wakes in `wakes`, and
/// notes a run that panics.
///
/// The job is fired inside a task of its own, since the application's
/// function is called as it is fired: one that panics before it hands over
/// its future ends that run alone.
async fn fired<C: Send + Sync + 'static, H: Hold, K: Clock>(
    app: &Arc<App<C, H>>,
    name: &str,
    due: SystemTime,
    wakes: &Wakes,
    clock: &K,
    notes: &Notes,
) {
    let (fired, named) = (Arc::clone(app), name.to_owned());
    match isolated(async move { fired.fire(&named, due).await }).await {
        Some(Ok(Some(wake))) => wakes.leave(&wake, read(clock), notes).await,
        // It wakes none, or failed, which the application logged.
        Some(_) => {}
        None => notes.write(
            Level::Error,
            &format!("the job `{name}` stopped with a panic"),
        ),
    }
}

/// What `clock` reads, as the application is handed an instant; the epoch
/// where the machine's clock cannot hold it.
pub(crate) fn read<K: Clock>(clock: &K) -> SystemTime {
    SystemTime::try_from(clock.now()).unwrap_or(UNIX_EPOCH)
}

/// Done once `clock` reads the millisecond `due` or later, the clock read
/// again at least once a minute.
pub(crate) async fn until<C: Clock, T: Timer>(due: i64, clock: &C, timer: &T) {
    loop {
        let left = due.saturating_sub(clock.now().as_millisecond());
        let Ok(left) = u64::try_from(left) else {
            return;
        };
        if left == 0 {
            return;
        }
        timer
            .sleep(Duration::from_millis(left).min(LONGEST_WAIT))
            .await;
    }
}

#[cfg(test)]
mod tests;
