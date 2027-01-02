//! The jobs an application's answers and its jobs wake, each with the instants
//! it is to run at, as the process knows them: what the one task of each job
//! waits by beside its own trigger.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use lunarlight_clock::{Clock, Timer, Timestamp};
use lunarlight_log::Level;
use lunarlight_moth::{App, Hold, Wake};
use lunarlight_port::{Boxed, Raced, first};
use tokio::sync::watch;

use crate::jobs::{Alone, Turns, read, until};
use crate::notes::Notes;

/// Each job there is, by its name, and the instants it is woken for, each a
/// whole millisecond.
type Known = BTreeMap<String, BTreeSet<Timestamp>>;

/// The most instants a process that keeps its wakes in its memory keeps of one
/// job, as the ledger holds no more of one either.
pub(crate) const MOST_WAKES: usize = 1_024;

/// What keeps that a job is woken at an instant, as [`Turns::keep`] does, its
/// type forgotten.
type Keep = dyn Fn(&str, Timestamp) -> Boxed<'static, Result<(), String>> + Send + Sync;

/// Where the jobs the answers and the jobs of an application wake are left. Its
/// clones are the same place.
///
/// Every instant a job is woken for is kept, in whole milliseconds, rounded up:
/// one left later is no reason to forget one left before, and two of one
/// instant are one. The soonest is waited for first.
#[derive(Clone)]
pub struct Wakes {
    known: Arc<watch::Sender<Known>>,
    keep: Arc<Keep>,
    /// Whether what is kept outlasts the process.
    lasts: bool,
}

/// How many jobs there are to wake, and whether the wakes outlast the process.
impl fmt::Debug for Wakes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Wakes")
            .field("jobs", &self.known.borrow().len())
            .field("lasts", &self.lasts)
            .finish_non_exhaustive()
    }
}

impl Wakes {
    /// That of an application of no job.
    #[must_use]
    pub fn none() -> Self {
        Self::of(std::iter::empty(), &Arc::new(Alone))
    }

    /// That of an application of the jobs `names`, kept as `turns` keeps them.
    pub(crate) fn of<T: Turns>(names: impl Iterator<Item = String>, turns: &Arc<T>) -> Self {
        let known = names.map(|name| (name, BTreeSet::new())).collect();
        let lasts = turns.lasts();
        let turns = Arc::clone(turns);
        Self {
            known: Arc::new(watch::Sender::new(known)),
            keep: Arc::new(
                move |name: &str, at: Timestamp| -> Boxed<'static, Result<(), String>> {
                    let (turns, name) = (Arc::clone(&turns), name.to_owned());
                    Box::pin(async move { turns.keep(&name, at).await })
                },
            ),
            lasts,
        }
    }

    /// Leaves `wake`, at `now`, for its job to be run at its instant, or at
    /// once where that has passed. It is done once the wake is kept.
    ///
    /// A wake of a job the application has not, one for an instant past the
    /// last there is, one of a job that has as many as are kept of one, and one
    /// that could not be kept are not run, and are written to `notes`.
    pub async fn leave(&self, wake: &Wake, now: SystemTime, notes: &Notes) {
        let name = wake.job();
        if !self.knows(name) {
            let line = format!("the job `{name}` was to be woken, and the application has none");
            notes.write(Level::Warning, &line);
            return;
        }
        let Some(at) = instant(wake.fires_at(now)) else {
            let line =
                format!("the job `{name}` was to be woken at an instant past the last there is");
            notes.write(Level::Warning, &line);
            return;
        };
        if !self.lasts && self.is_full(name, at) {
            let line =
                format!("the job `{name}` is not woken at {at}: it has {MOST_WAKES} wakes already");
            notes.write(Level::Error, &line);
            return;
        }
        match (self.keep)(name, at).await {
            Ok(()) => self.add([(name.to_owned(), at)]),
            Err(line) => notes.write(Level::Error, &line),
        }
    }

    /// Has the job a piece of work that `app`'s handlers left wakes left here,
    /// by `clock`, before that piece counts as done, and what is not run written
    /// to `notes`.
    pub(crate) fn of_left_work<C, K, T>(&self, app: &App<C, K>, clock: T, notes: &Notes)
    where
        C: Send + Sync + 'static,
        K: Hold,
        T: Clock + Clone + Send + 'static,
    {
        let (wakes, notes) = (self.clone(), notes.clone());
        app.waking_left(move |wake| {
            let (wakes, notes, clock) = (wakes.clone(), notes.clone(), clock.clone());
            Box::pin(async move { wakes.leave(&wake, read(&clock), &notes).await })
        });
    }

    /// Whether the application has the job `name`.
    fn knows(&self, name: &str) -> bool {
        self.known.borrow().contains_key(name)
    }

    /// Whether the job `name` has as many instants as are kept of one, `at` none
    /// of them.
    fn is_full(&self, name: &str, at: Timestamp) -> bool {
        let known = self.known.borrow();
        let full = |instants: &BTreeSet<Timestamp>| {
            instants.len() >= MOST_WAKES && !instants.contains(&at)
        };
        known.get(name).is_some_and(full)
    }

    /// The name of each job of the application.
    pub(crate) fn names(&self) -> Vec<String> {
        self.known.borrow().keys().cloned().collect()
    }

    /// Adds `kept`, each a job and an instant it is woken for. One of a job the
    /// application has not is left where it is kept, for the version of the
    /// application that has it.
    pub(crate) fn add(&self, kept: impl IntoIterator<Item = (String, Timestamp)>) {
        self.known.send_if_modified(|known| {
            let mut added = false;
            for (name, at) in kept {
                if let Some(instants) = known.get_mut(&name) {
                    added |= instants.insert(at);
                }
            }
            added
        });
    }

    /// Done once the job `name` is to be looked at: at the millisecond `look`,
    /// where there is one, or at the first instant it is woken for where that
    /// comes sooner, by `clock`, waiting on `timer`. An instant it is woken for
    /// meanwhile is waited for in its place where it comes sooner.
    pub(crate) async fn come<C: Clock, T: Timer>(
        &self,
        name: &str,
        look: Option<i64>,
        clock: &C,
        timer: &T,
    ) {
        let mut known = self.known.subscribe();
        loop {
            let woken = soonest(&known.borrow_and_update(), name);
            let due = look.into_iter().chain(woken).min();
            let sooner = async {
                let is = |known: &Known| {
                    soonest(known, name).is_some_and(|at| due.is_none_or(|due| at < due))
                };
                // The sender is this place's own, so it is there.
                known.wait_for(is).await.ok();
            };
            let waited = async {
                match due {
                    Some(due) => until(due, clock, timer).await,
                    None => std::future::pending().await,
                }
            };
            if let Raced::One(()) = first(waited, sooner).await {
                return;
            }
        }
    }

    /// Takes the instants the job `name` is woken for that have come by `now`,
    /// and answers the last, where there is one.
    pub(crate) fn taken(&self, name: &str, now: Timestamp) -> Option<Timestamp> {
        let mut last = None;
        self.known.send_if_modified(|known| {
            if let Some(instants) = known.get_mut(name) {
                while let Some(at) = instants.first().copied().filter(|at| *at <= now) {
                    instants.remove(&at);
                    last = Some(at);
                }
            }
            // Nobody waits for fewer.
            false
        });
        last
    }

    /// Names in `notes` each job that is still woken as the process ends, and
    /// the first instant it is woken for, where the wakes end with it.
    pub(crate) fn lost(&self, notes: &Notes) {
        if self.lasts {
            return;
        }
        for (name, instants) in self.known.borrow().iter() {
            if let Some(at) = instants.first() {
                let line = format!(
                    "the job `{name}` was to be woken at {at}, and is not: the process ends, and its wakes with it"
                );
                notes.write(Level::Warning, &line);
            }
        }
    }
}

/// The millisecond since the epoch of the first instant `known` has the job
/// `name` woken for.
fn soonest(known: &Known, name: &str) -> Option<i64> {
    let first = known.get(name)?.first()?;
    Some(first.as_millisecond())
}

/// `at` as a whole millisecond, rounded up, so that no run is before it; that
/// of the epoch where it is before it, and none where it is past the last
/// instant there is.
pub(crate) fn instant(at: SystemTime) -> Option<Timestamp> {
    let since = at.duration_since(UNIX_EPOCH).unwrap_or_default();
    let whole = i64::try_from(since.as_nanos().div_ceil(1_000_000)).ok()?;
    Timestamp::from_millisecond(whole).ok()
}

#[cfg(test)]
mod tests;
