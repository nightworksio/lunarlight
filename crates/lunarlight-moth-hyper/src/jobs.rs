//! An application's scheduled jobs, each fired by a timer at the instants
//! its schedule or its interval names, or at the moment the application
//! names each time it is looked at.

use std::future::Future;
use std::pin::pin;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use lunarlight_clock::{Clock, SystemClock, Timer};
use lunarlight_moth::{App, Hold, Level, next_look};
use lunarlight_port::{Raced, first};
use lunarlight_schedule::When;
use tokio::sync::watch;
use tokio::task::JoinSet;

use crate::notes::Notes;
use crate::task::{isolated, stopped};
use crate::timer::TokioTimer;

/// The longest a wait for a job's instant lasts before the clock is read
/// again: a minute.
///
/// The timer runs on the monotonic clock and a schedule on the wall clock,
/// and the two part where the wall clock is corrected or the machine sleeps.
/// A job waited for in one wait of a day would run as late as the wall clock
/// was set back, or as long after its instant as the machine slept; read
/// again each minute, it runs within a minute of when it should.
const LONGEST_WAIT: Duration = Duration::from_secs(60);

/// A task for each of `app`'s scheduled jobs, which fires it as `run`
/// says, and for each of its jobs of a moment, as `looked` says, by the
/// machine's clock and tokio's timer, until `told` says the process stops.
#[must_use]
pub fn spawned<C: Send + Sync + 'static, H: Hold>(
    app: &Arc<App<C, H>>,
    told: &watch::Receiver<bool>,
    notes: &Notes,
) -> JoinSet<()> {
    let mut tasks = JoinSet::new();
    let scheduled: Vec<(String, When)> = app
        .jobs()
        .map(|(name, when)| (name.to_owned(), when.clone()))
        .collect();
    for (name, when) in scheduled {
        let (app, stop, notes) = (Arc::clone(app), stopped(told.clone()), notes.clone());
        tasks.spawn(async move {
            run(&app, &name, &when, &SystemClock, &TokioTimer, stop, &notes).await;
        });
    }
    let moments: Vec<String> = app.moments().map(str::to_owned).collect();
    for name in moments {
        let (app, stop, notes) = (Arc::clone(app), stopped(told.clone()), notes.clone());
        tasks.spawn(async move {
            looked(&app, &name, &SystemClock, &TokioTimer, stop, &notes).await;
        });
    }
    tasks
}

/// Fires `app`'s job `name` at each instant of `when` after
/// `clock`'s now, waiting on `timer`, until `stop` is done or it names
/// no more.
///
/// A run is not cut by `stop`: it ends, and no other begins. A run that
/// takes longer than the time between two instants passes over those it
/// missed, so that two runs of one job never overlap and a job that fell
/// behind does not run over and over to catch up. The application logs
/// that a run ran or failed; a run that panics is noted here, as the
/// application never learns of it, and the next runs at its instant.
///
/// Another process that serves the same application fires the job too, each
/// run handed the same instant: which of the two does the work is the job's to
/// claim, by its name and that instant.
pub(crate) async fn run<C, H, K, T>(
    app: &Arc<App<C, H>>,
    name: &str,
    when: &When,
    clock: &K,
    timer: &T,
    stop: impl Future<Output = ()>,
    notes: &Notes,
) where
    C: Send + Sync + 'static,
    H: Hold,
    K: Clock,
    T: Timer,
{
    let mut stop = pin!(stop);
    let mut after = clock.now();
    // An instant the machine's clock cannot hold is no instant to run at,
    // as one past the schedule's last is not.
    while let Some((at, due)) = when
        .next_after(after)
        .and_then(|at| Some((at, SystemTime::try_from(at).ok()?)))
    {
        let waited = first(stop.as_mut(), until(at.as_millisecond(), clock, timer)).await;
        if let Raced::One(()) = waited {
            return;
        }
        // The job is fired inside the task as well, since the application's
        // function is called as it is fired: one that panics before it
        // hands over its future ends that run alone.
        let (fired, named) = (Arc::clone(app), name.to_owned());
        if isolated(async move { fired.fire(&named, due).await })
            .await
            .is_none()
        {
            notes.write(
                Level::Error,
                &format!("the job `{name}` stopped with a panic"),
            );
        }
        // The next instant is after this one, whatever the clock says: a
        // clock that reads a little short of it, or was set back while the
        // job ran, would run it twice for one instant.
        after = at.max(clock.now());
    }
    notes.write(
        Level::Warning,
        &format!("the job `{name}` has no instant left to run at"),
    );
}

/// Fires `app`'s job of a moment `name` each time a look finds the moment the
/// application names has come, by `clock` and waiting on `timer`, until
/// `stop` is done.
///
/// It looks once it starts, once a run ended, and at least once a minute,
/// and waits until the moment named where that comes first, as
/// [`next_look`] says: so a moment named sooner meanwhile is run within a
/// minute of it, and a moment a run left where it was runs again a minute
/// later, not over and over. A run is not cut by `stop`, and two runs never
/// overlap. A run that panics is noted here, and the job is looked at again.
pub(crate) async fn looked<C, H, K, T>(
    app: &Arc<App<C, H>>,
    name: &str,
    clock: &K,
    timer: &T,
    stop: impl Future<Output = ()>,
    notes: &Notes,
) where
    C: Send + Sync + 'static,
    H: Hold,
    K: Clock,
    T: Timer,
{
    let mut stop = pin!(stop);
    let mut ran = None;
    loop {
        let look = next_look(app.moment(name).await, ran, read(clock));
        let waited = first(stop.as_mut(), until(millisecond(look), clock, timer)).await;
        if let Raced::One(()) = waited {
            return;
        }
        let looked_at = read(clock);
        let moment = app.moment(name).await;
        let Some(due) = moment.filter(|moment| *moment <= looked_at) else {
            continue;
        };
        let (fired, named) = (Arc::clone(app), name.to_owned());
        if isolated(async move { fired.fire(&named, due).await })
            .await
            .is_none()
        {
            notes.write(
                Level::Error,
                &format!("the job `{name}` stopped with a panic"),
            );
        }
        ran = Some(due);
    }
}

/// What `clock` reads, as the application is handed an instant; the epoch
/// where the machine's clock cannot hold it.
fn read<K: Clock>(clock: &K) -> SystemTime {
    SystemTime::try_from(clock.now()).unwrap_or(UNIX_EPOCH)
}

/// The millisecond since the epoch `at` is, that of the epoch where it is
/// before it, and the last there is where it is past that.
fn millisecond(at: SystemTime) -> i64 {
    let since = at.duration_since(UNIX_EPOCH).unwrap_or_default();
    i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
}

/// Done once `clock` reads the millisecond `due` or later, the clock read
/// again at least once a minute.
async fn until<C: Clock, T: Timer>(due: i64, clock: &C, timer: &T) {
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
