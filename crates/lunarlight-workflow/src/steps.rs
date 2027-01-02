//! The steps of a run of an instance, as its workflow takes them.

use std::collections::HashMap;
use std::fmt;
use std::future::Future;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime};

use lunarlight_backoff::Backoff;
use lunarlight_pace::WorkError;
use lunarlight_port::Boxed;
use lunarlight_rand::{Random, draw};
use lunarlight_store::Record;

use crate::Tries;
use crate::journal::{DynJournal, Work};
use crate::name::{InstanceId, WorkflowName, step};
use crate::stop::{StopError, StopKind};
use crate::tries::Outcome;
use crate::under_way::UnderWay;
use crate::workflow::Running;

/// The steps of one run of an instance: what a workflow does its work
/// through, so that the work survives a restart.
///
/// Each [`run`](Self::run) is a step whose value is recorded before the
/// next step is asked for, and each [`sleep`](Self::sleep) a wait that
/// is recorded as well. A run after a restart calls the workflow again
/// from its start: each step that was recorded answers its value at once
/// and does no work, and the first that was not does its work. So what a
/// workflow does outside its steps is done again on every run, and is to
/// answer the same each time: it reads its input and what its steps
/// answered, and asks for its steps in the same order, and nothing else.
///
/// A step is known by its name and by its turn among the steps of that
/// name, so a step asked for in a loop is a step of its own each time.
/// Two steps of one name are asked for one after the other, and never at
/// once: which of them would be the first could not be told on the next
/// run.
///
/// Steps of several names may be asked for at once, and the work of one is cut
/// off by no other:
///
/// - One that sleeps, over a store, holds its stop back until every other branch
///   of the body sleeps too or came to its end. The instance goes on at the
///   earliest instant any of them waits for. A host that waits itself, as
///   Cloudflare's Workflows do, stops no branch, and each goes on as its own wait
///   is over.
/// - One that fails for good holds its failure back until the work under way
///   beside it is done and recorded. It waits for no sleep, and nothing is begun
///   meanwhile. Then the body is handed it, and may take a step for it, a refund
///   say.
///
/// A step that answers a [`StopError`] with which the instance is not over, as
/// [`StopKind::ends`](crate::StopKind::ends) says, has stopped the run, and a
/// body hands it on, as `?` does. Every step asked for after answers the same
/// stop and does nothing.
///
/// The run comes to that stop whatever the body answers, a value or a failure:
/// a charge that waits has not failed, and a refund that is to be tried again
/// keeps its instance open. A branch the body let go of before it was handed a
/// stop holds nothing: the body gave it up.
///
/// A step's work asks for no step itself: one asked for there fails, and says
/// so, unless it was handed to a task of its own, where both wait for ever. And
/// one branch waits for another through steps alone. One that waits for word of
/// another by a channel may be handed the stop before the word comes, and goes
/// on in the next run.
///
/// Its clones are the same steps.
#[derive(Clone)]
pub struct Steps {
    inner: Arc<Inner>,
}

/// What every clone of one run's steps shares.
struct Inner {
    workflow: WorkflowName,
    instance: InstanceId,
    journal: Arc<dyn DynJournal + Send>,
    random: Box<dyn Random + Send>,
    /// How long it waits before it comes back to what it cannot read.
    waits: Backoff,
    /// The records under way.
    under_way: UnderWay,
    /// What the steps came to that stopped, or failed.
    stops: Mutex<Stops>,
    /// How many steps of each name were asked for so far.
    turns: Mutex<HashMap<String, u32>>,
}

/// The stops of one run.
#[derive(Default)]
struct Stops {
    /// The earliest instant a step sleeps until.
    until: Option<SystemTime>,
    /// The step that first handed the body a stop the instance goes on after,
    /// and the stop.
    handed: Option<(String, StopError)>,
    /// What each step answered that failed, or was refused.
    failed: Vec<StopError>,
}

/// The instance by its workflow and its id; its journal and its source of
/// draws show nothing.
impl fmt::Debug for Steps {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Steps")
            .field("workflow", &self.inner.workflow)
            .field("instance", &self.inner.instance)
            .finish_non_exhaustive()
    }
}

/// One try of a step, as its work is handed it: the number of the try,
/// and a key no other try of any step of any instance has, which work that
/// must not be done twice is keyed by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attempt {
    number: u32,
    key: String,
}

impl Attempt {
    /// The number of the try, the first being 1.
    #[must_use]
    pub const fn number(&self) -> u32 {
        self.number
    }

    /// The try's key: the workflow's name, the instance's id, the start
    /// of the instance its journal gives, the step's name and turn, and
    /// the try's number, each after a `/`.
    ///
    /// A try that stopped before it was recorded is made again, on its
    /// key, by the run that goes on from it: so a request a step sends
    /// carries the key as its `Idempotency-Key`, and a row it writes is
    /// written under it, and the work is done once whatever the runs. An
    /// instance forgotten and started again under its id is a start of its
    /// own, so none of its keys is one an earlier start's work was done
    /// under.
    #[must_use]
    pub fn key(&self) -> &str {
        &self.key
    }
}

impl Steps {
    /// The steps of the instance `instance` of `workflow`, recorded in
    /// `journal`, each wait spread by a draw from `random`, coming back to what
    /// cannot be read after `waits`.
    pub(crate) fn new(
        workflow: &WorkflowName,
        instance: &InstanceId,
        journal: impl DynJournal + Send + 'static,
        random: impl Random + Send + 'static,
        waits: Backoff,
    ) -> Self {
        Self {
            inner: Arc::new(Inner {
                workflow: workflow.clone(),
                instance: instance.clone(),
                journal: Arc::new(journal),
                random: Box::new(random),
                waits,
                under_way: UnderWay::default(),
                stops: Mutex::default(),
                turns: Mutex::new(HashMap::new()),
            }),
        }
    }

    /// The workflow the instance is of.
    #[must_use]
    pub fn workflow(&self) -> &WorkflowName {
        &self.inner.workflow
    }

    /// The instance's id.
    #[must_use]
    pub fn instance(&self) -> &InstanceId {
        &self.inner.instance
    }

    /// The key of the step `name`, which the body asks for.
    ///
    /// One asked for by a step's work is refused at once, and names both: that
    /// work would wait for the step, and the step for all work.
    async fn asked(&self, name: &str) -> Result<String, StopError> {
        if let Some(asking) = self.inner.under_way.asking() {
            let stop = StopError::failed(format!(
                "the step `{name}` was asked for by the work of the step `{asking}`, and a step's work asks for none"
            ));
            self.stops().failed.push(stop.clone());
            return Err(stop);
        }
        let key = self.next(name);
        self.left(name, "", key).await
    }

    /// The key of the next step named `name`: its name and its turn among
    /// the steps of that name, the first being 1.
    fn next(&self, name: &str) -> Result<String, StopError> {
        step(name).map_err(StopError::misnamed)?;
        let mut turns = self
            .inner
            .turns
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let turn = turns.entry(name.to_owned()).or_insert(0);
        *turn = turn.saturating_add(1);
        Ok(format!("{name}-{turn}"))
    }

    /// Waits for a version that `lacks` in words, of what is kept at `at`, as
    /// [`Journal::unread`](crate::Journal::unread) says, and answers the stop
    /// the run ends with.
    ///
    /// No step that was recorded does its work again: what was recorded stays,
    /// and a try's key is the same on every pass.
    pub(crate) async fn unread(&self, at: &str, lacks: &str) -> StopError {
        let (workflow, instance) = (self.workflow(), self.instance());
        let said =
            format!("the instance `{instance}` of `{workflow}` waits for a version that {lacks}");
        let journal = &self.inner.journal;
        journal.unread_boxed(at, &said, self.inner.waits).await
    }

    /// The stops of the run so far.
    fn stops(&self) -> MutexGuard<'_, Stops> {
        let stops = self.inner.stops.lock();
        stops.unwrap_or_else(PoisonError::into_inner)
    }

    /// What `work` records for the step `name`, `waits` saying that it is a
    /// wait, or the stop the body was handed before, with nothing begun.
    async fn recorded(
        &self,
        name: &str,
        waits: bool,
        work: Boxed<'static, Result<Vec<u8>, StopError>>,
    ) -> Result<Vec<u8>, StopError> {
        self.inner.under_way.settled().await;
        let handed = self.stops().handed.clone();
        if let Some((_, stop)) = handed {
            return Err(stop);
        }
        self.inner.under_way.begin(name, waits, work).came().await
    }

    /// The sleep of `wait` the step `name` asks for, recorded at `key`.
    async fn slept(&self, name: &str, key: &str, wait: Duration) -> Result<(), StopError> {
        let (journal, key) = (Arc::clone(&self.inner.journal), key.to_owned());
        let sleeping = async move {
            let slept = journal.sleep_boxed(&key, wait).await;
            slept.map(|()| Vec::new())
        };
        self.recorded(name, true, Box::pin(sleeping))
            .await
            .map(drop)
    }

    /// What the step `name`, whose key is `base`, `came` to, as the body is
    /// handed it.
    ///
    /// A record this version cannot read is a wait for one that does. A step
    /// that sleeps waits here until the body is still, and then answers the
    /// earliest instant any of its steps sleeps until. One that failed, or whose
    /// record is out of reach, waits for the work beside it, and for no sleep. A
    /// run that lost the instance can record nothing, and waits for nothing.
    async fn left<T>(
        &self,
        name: &str,
        base: &str,
        came: Result<T, StopError>,
    ) -> Result<T, StopError> {
        let mut stop = match came {
            Ok(value) => return Ok(value),
            Err(stop) => stop,
        };
        if stop.reason() == StopKind::Unreadable {
            let (steps, at) = (self.clone(), base.to_owned());
            let lacks = format!("reads its step `{name}`");
            let waiting = async move { Err(steps.unread(&at, &lacks).await) };
            let begun = self.inner.under_way.begin(name, true, Box::pin(waiting));
            stop = begun.came().await.err().unwrap_or(stop);
        }
        if let Some(until) = stop.until() {
            let earliest = self.stops().until.map_or(until, |other| other.min(until));
            self.stops().until = Some(earliest);
            self.inner.under_way.still().await;
            stop = StopError::asleep(self.stops().until.unwrap_or(until));
        } else if stop.reason() != StopKind::Lost {
            self.inner.under_way.worked().await;
        }
        let mut stops = self.stops();
        if stop.reason().ends() {
            stops.failed.push(stop.clone());
            return Err(stop);
        }
        let (_, handed) = stops.handed.get_or_insert_with(|| (name.to_owned(), stop));
        Err(handed.clone())
    }

    /// What the run of the body `running` comes to: the stop a step handed it,
    /// where one did, and else what it came to itself.
    ///
    /// So no instance ends in a run whose body was told that a step waits, by a
    /// value or a failure. A step's failure is recorded, and is answered the same
    /// in the run that ends it. A body that answered of its own accord is told
    /// of.
    pub(crate) async fn ended(&self, running: Running) -> Result<(), StopError> {
        let came = self.inner.under_way.driven(running).await;
        let (handed, theirs) = {
            let stops = self.stops();
            let theirs = came.as_ref().is_err_and(|stop| stops.failed.contains(stop));
            (stops.handed.clone(), theirs)
        };
        let Some((name, stop)) = handed else {
            return came;
        };
        if !theirs && came.as_ref() != Err(&stop) {
            let (workflow, instance) = (self.workflow(), self.instance());
            let said = format!(
                "the body of `{workflow}` ended its instance `{instance}` in a run in which its step `{name}` waits, so the instance goes on once that wait is over"
            );
            // The stop stands whether or not it could be told.
            drop(self.inner.journal.note_boxed("stopped", &said).await);
        }
        Err(stop)
    }

    /// The step `name`: the value `work` answered, recorded, or the one it
    /// answered on an earlier run.
    ///
    /// The work is tried as `tries` says, and each try is recorded as a
    /// step of its own: a try that failed in a way that may pass is
    /// followed by a sleep of its wait, which is recorded too, and then by
    /// the next try. A run after a restart replays the tries recorded, and
    /// a wait that is not over sleeps the rest of it.
    ///
    /// # Errors
    ///
    /// [`StopError`] where the run cannot go on past the step: its work failed
    /// for good, or its value cannot be written, as
    /// [`StopKind::Failed`](crate::StopKind::Failed) says; its value cannot be
    /// read back as `T`, asleep until a later pass; its name is no step's; or
    /// as the journal stops, the instance asleep, lost or its record out of
    /// reach.
    pub async fn run<T, F, Fut>(&self, name: &str, tries: Tries, work: F) -> Result<T, StopError>
    where
        T: Record + Send + 'static,
        F: Fn(Attempt) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<T, WorkError>> + Send + 'static,
    {
        let base = self.asked(name).await?;
        let came = self.tried(name, &base, tries, work).await;
        self.left(name, &base, came).await
    }

    /// The step `name`, whose key is `base`, as [`run`](Self::run) says, where
    /// its record is read.
    async fn tried<T, F, Fut>(
        &self,
        name: &str,
        base: &str,
        tries: Tries,
        work: F,
    ) -> Result<T, StopError>
    where
        T: Record + Send + 'static,
        F: Fn(Attempt) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<T, WorkError>> + Send + 'static,
    {
        let work = Arc::new(work);
        let mut number = 1;
        loop {
            let key = format!("{base}/{number}");
            let (workflow, instance) = (&self.inner.workflow, &self.inner.instance);
            let start = self.inner.journal.start_erased();
            let attempt = Attempt {
                number,
                key: format!("{workflow}/{instance}/{start}/{key}"),
            };
            let (work, inner) = (Arc::clone(&work), Arc::clone(&self.inner));
            let begun = Work::new(move || -> Boxed<'static, Vec<u8>> {
                Box::pin(async move {
                    let outcome = match (*work)(attempt).await {
                        Ok(value) => value.to_bytes().map_or_else(
                            |unfit| Outcome::Spent(format!("its value cannot be written: {unfit}")),
                            Outcome::Done,
                        ),
                        Err(failure) => {
                            Outcome::decided(&tries, number, &failure, draw(&*inner.random))
                        }
                    };
                    outcome.written()
                })
            });
            let (journal, at) = (Arc::clone(&self.inner.journal), key.clone());
            let recording = async move { journal.record_boxed(&at, begun).await };
            let recorded = self.recorded(name, false, Box::pin(recording)).await?;
            match Outcome::read(&recorded) {
                Some(Outcome::Done(value)) => {
                    return T::from_bytes(&value).map_err(|unfit| {
                        StopError::unreadable(format!("the value of the step `{name}`: {unfit}"))
                    });
                }
                Some(Outcome::Again(wait)) => {
                    let slept = format!("{key}/wait");
                    self.slept(name, &slept, wait).await?;
                }
                Some(Outcome::Spent(reason)) => {
                    return Err(StopError::failed(format!(
                        "the step `{name}` failed: {reason}"
                    )));
                }
                None => {
                    let said =
                        format!("the record of the step `{name}` is not one this version writes");
                    return Err(StopError::unreadable(said));
                }
            }
            // No try comes after the one numbered `u32::MAX`: `Tries::most` is a
            // `u32` too, so `Tries::decide` gives that one up where it failed.
            number = number.saturating_add(1);
        }
    }

    /// The sleep `name`: answers once `wait` has passed since the run that
    /// first asked for it asked.
    ///
    /// # Errors
    ///
    /// [`StopError`] where its name is no step's, and as the journal stops: the
    /// instance asleep where its runner does not wait so long itself, which
    /// a later run goes on from once the wait is over.
    pub async fn sleep(&self, name: &str, wait: Duration) -> Result<(), StopError> {
        let key = self.asked(name).await?;
        let came = self.slept(name, &key, wait).await;
        self.left(name, &key, came).await
    }
}

#[cfg(test)]
mod tests;
