//! Workflows over a store: each instance, its steps and the lease that
//! has one runner run it at a time, kept in a `Kv`.
//!
//! What is kept, under `lunarlight-workflow` and the workflow's name:
//!
//! - `instances` and the id: the instance that has not come to its end,
//!   the instant it is due at, and its input. A runner lists these, and no
//!   more, to find the instances that are due.
//! - `failed` and the id: the instance that failed, why, and its input,
//!   kept apart so that a runner's pass does not list it again and again,
//!   and so that it is not started again under its id until it is
//!   forgotten.
//! - `steps`, the id, the start and a step's key: what each try and each
//!   sleep of the instance recorded, once. A start is a draw each `create`
//!   makes and its record keeps, so that the steps of one start are never
//!   another's: an instance forgotten and started again under its id has
//!   steps of its own, and a runner that lets go of one start's steps
//!   lets go of none of the next one's.
//! - `done` and the id: that the instance came to its end, its start, and the
//!   first steps recorded that its last run did not ask for, so that it is not
//!   started again under its id. It is never listed.
//!
//! An instance's record is at `instances` or `failed`, never both but for
//! the moment a failure moves it, and a mark at `failed` or `done` is
//! read after a start writes its record, so that a start racing an
//! instance's end does not start it again.
//!
//! And under `lunarlight-workflow` and `_leases`, which no workflow's name can
//! be, the lease of each instance, as `lunarlight-store`'s `Leases` keeps
//! one, by the workflow's name and the id.
//!
//! And under `lunarlight-workflow` and `_workflows`, the name of each workflow an
//! instance was started of, so that a pass finds those it was not given.

use std::collections::HashSet;
use std::fmt;
use std::num::NonZeroUsize;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use lunarlight_clock::Clock;
use lunarlight_pace::Gate;
use lunarlight_rand::{Random, RandomError};
use lunarlight_secret::withheld::Quoted;
use lunarlight_store::{Kv, Leases, NoLifetime, StoreError, Taken, Versionstamp};

use crate::instances::{InstanceError, Instances, Started, Status};
use crate::name::{InstanceId, WorkflowName};
use crate::stop::{Stop, StopKind};
use crate::workflow::Workflows;

mod ledger;
mod unasked;
mod unknown;

use self::ledger::Ledger;
use self::unasked::{mark, marked, told, unasked};

/// How long a runner's lease on an instance holds, unless the engine is
/// made with another: five minutes, well beyond most steps, since the
/// lease is renewed before each step's work and before its record, and
/// not during the work, so that a runner that stops leaves its instance
/// to another within a lifetime.
pub const LIFETIME: Duration = Duration::from_mins(5);

/// How many runners in a row may stop while they run an instance before
/// the next fails it, unless the engine says otherwise: an instance whose
/// step stops every runner that takes it does not stop them all for ever.
pub const MOST_LAPSES: u32 = 3;

/// The first part of every key the engine keeps.
const ROOT: &str = "lunarlight-workflow";

/// The second part of the key of every lease, which no workflow's name can
/// be, so that a workflow's keys and the leases never meet.
const LEASES: &str = "_leases";

/// The first line of every instance's record, which tells a record from
/// anything else kept at its key, and its version from a later one.
const MARK: &str = "lunarlight-workflow 2";

/// What a record the engine does not read is answered with: one an
/// earlier version wrote, which is refused rather than misread.
const UNREAD: &str = "the instance's record is not one this version writes";

/// The key of `what` of the instance `id` of `workflow`: `instances`,
/// `failed` or `done`.
fn key(workflow: &str, what: &str, id: &str) -> Vec<String> {
    [ROOT, workflow, what, id].map(str::to_owned).to_vec()
}

/// The prefix the steps of the start `start` of the instance `id` of
/// `workflow` are kept under.
fn steps(workflow: &str, id: &str, start: &str) -> Vec<String> {
    [ROOT, workflow, "steps", id, start]
        .map(str::to_owned)
        .to_vec()
}

/// The instant `at` as milliseconds since the Unix epoch, 0 before it.
fn millis(at: SystemTime) -> i64 {
    at.duration_since(UNIX_EPOCH).map_or(0, |since| {
        i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
    })
}

/// The instant `millis` milliseconds after the Unix epoch: the epoch
/// itself where it is before it, or past what the host's instants count.
fn instant(millis: i64) -> SystemTime {
    let since = Duration::from_millis(u64::try_from(millis).unwrap_or(0));
    UNIX_EPOCH.checked_add(since).unwrap_or(UNIX_EPOCH)
}

/// An instance as its record keeps it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Kept {
    /// Why it failed, where it did; it is run no more, and kept at
    /// `failed`.
    failed: Option<String>,
    /// The instant it is due at, in milliseconds since the Unix epoch.
    wake: i64,
    /// The start that wrote it, which its steps are kept under.
    start: String,
    /// Its input, as its type wrote it.
    input: Vec<u8>,
}

impl Kept {
    /// The record: the mark, `open` or `failed`, the instant it is due
    /// at, its start and why it failed, each on a line of its own, its
    /// reason's line ends written as spaces; and then its input, last, so
    /// that an input that holds a line feed is read back whole.
    fn written(&self) -> Vec<u8> {
        let (state, reason) = match &self.failed {
            Some(reason) => ("failed", reason.replace(['\n', '\r'], " ")),
            None => ("open", String::new()),
        };
        let (wake, start) = (self.wake, &self.start);
        let head = format!("{MARK}\n{state}\n{wake}\n{start}\n{reason}\n");
        [head.into_bytes(), self.input.clone()].concat()
    }

    /// What `record` keeps, or `None` where it is no instance's.
    fn read(record: &[u8]) -> Option<Self> {
        let mut lines = record.splitn(6, |&byte| byte == b'\n');
        let mut line = || lines.next().and_then(|line| std::str::from_utf8(line).ok());
        let (mark, state, wake) = (line()?, line()?, line()?);
        let (start, reason) = (line()?, line()?);
        let input = lines.next()?.to_vec();
        let failed = match state {
            "open" => None,
            "failed" => Some(reason.to_owned()),
            _ => return None,
        };
        if mark != MARK {
            return None;
        }
        Some(Self {
            failed,
            wake: wake.parse().ok()?,
            start: start.to_owned(),
            input,
        })
    }

    /// Whether it is to run at `now`: open, and due.
    fn due(&self, now: i64) -> bool {
        self.failed.is_none() && self.wake <= now
    }
}

/// What marks an instance as come to its end before.
enum Mark {
    /// Nothing: it is open, or was never started.
    Unmarked,
    /// It came to its end.
    Done,
    /// It failed, and its record names its start, where it is one this
    /// version writes.
    Failed(Option<String>),
}

/// What a run of one instance came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Came {
    /// It came to its end, and is let go of.
    Done,
    /// It sleeps, and is due again at an instant still to come.
    Asleep,
    /// This version cannot read its input or a step's value, or has no
    /// workflow of its name, and it is due again later, for a version that
    /// does, as [`Workflows::unread`] says.
    Unread,
    /// It failed, and keeps why.
    Failed,
    /// Another runner holds it, or took it over while it ran.
    Elsewhere,
    /// There was nothing to run: no such instance, one not yet due, or
    /// one that came to its end, or failed, before.
    Idle,
}

impl Came {
    /// Its name, in `snake_case`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Done => "done",
            Self::Asleep => "asleep",
            Self::Unread => "unread",
            Self::Failed => "failed",
            Self::Elsewhere => "elsewhere",
            Self::Idle => "idle",
        }
    }
}

/// What a pass over the instances that were due came to: how many came to
/// each end.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Ran {
    /// Those that came to their end.
    pub done: u32,
    /// Those that sleep until an instant still to come.
    pub asleep: u32,
    /// Those that wait for a version that reads them.
    pub unread: u32,
    /// Those that failed.
    pub failed: u32,
    /// Those another runner held, or took over.
    pub elsewhere: u32,
}

impl Ran {
    /// The same, with one more that came to `came`.
    fn counted(mut self, came: Came) -> Self {
        let count = match came {
            Came::Done => &mut self.done,
            Came::Asleep => &mut self.asleep,
            Came::Unread => &mut self.unread,
            Came::Failed => &mut self.failed,
            Came::Elsewhere => &mut self.elsewhere,
            Came::Idle => return self,
        };
        *count = count.saturating_add(1);
        self
    }
}

/// The engine of workflows over a store, for a host without workflows of
/// its own: it starts each instance in a `Kv`, records its steps there,
/// and runs the instances that are due, each held by a lease so that one
/// runner runs it at a time.
///
/// A host runs [`run_due`](Self::run_due) from a timer or a trigger of
/// its own, as `AppWorkflows::run_workflows` has a scheduled job do; an
/// instance that sleeps goes on at the first run at or after its instant.
/// Several copies of an application may run it at once, each under a
/// holder's name of its own: the lease has each instance run by one.
///
/// # A step, a restart and a lost lease
///
/// A run takes the instance's lease, replays the steps recorded, and
/// renews the lease before each step's work and again before its record,
/// each renewal a compare and swap of the lease as the run last left it,
/// one at a time for steps that run at once. A step's record is written
/// once, and only after such a renewal: a step that took longer than the
/// lifetime is recorded all the same where nobody took the lease over,
/// and a runner whose lease was taken over records nothing, stops, and
/// leaves the instance to the runner that took it, which does the step's
/// work again. So a step's work is done at least once and may be done
/// twice, and work that must not be is keyed by the try's
/// [`Attempt::key`](crate::Attempt::key). The lifetime is chosen well
/// beyond most steps, so that this is the rare case of a runner that
/// stopped, or a step that outlasted its lease while another runner was
/// looking.
///
/// A runner that stops while it holds the lease leaves it to lapse, and
/// the next takes it over; one that lapsed [`MOST_LAPSES`] times in a row
/// fails the instance, as `lunarlight-store`'s lease says such work is
/// set aside. Each run takes the lease under a name of its own, the
/// engine's holder and a draw, so that two runs of one engine never both
/// hold it, and a runner that stopped and started again under its holder
/// waits for the lease of its last run to lapse, and has the lapse
/// counted.
pub struct Engine<K, C, R> {
    kv: Arc<K>,
    clock: Arc<C>,
    random: Arc<R>,
    leases: Arc<Leases<Arc<K>, Arc<C>>>,
    holder: Arc<str>,
    most_lapses: u32,
}

/// Its clones are the same engine.
impl<K, C, R> Clone for Engine<K, C, R> {
    fn clone(&self) -> Self {
        Self {
            kv: Arc::clone(&self.kv),
            clock: Arc::clone(&self.clock),
            random: Arc::clone(&self.random),
            leases: Arc::clone(&self.leases),
            holder: Arc::clone(&self.holder),
            most_lapses: self.most_lapses,
        }
    }
}

/// Neither the store, the clock nor the source of draws is shown.
impl<K, C, R> fmt::Debug for Engine<K, C, R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Engine")
            .field("holder", &self.holder)
            .field("leases", &self.leases)
            .field("most_lapses", &self.most_lapses)
            .finish_non_exhaustive()
    }
}

impl<K, C, R> Engine<K, C, R>
where
    K: Kv + Send + 'static,
    C: Clock + Send + 'static,
    R: Random + Send + 'static,
{
    /// The engine that keeps its instances in `kv`, reads the time from
    /// `clock`, names each run and spreads each wait by a draw from
    /// `random`, and runs as `holder`, a name no other runner has, under
    /// leases of `lifetime`, [`LIFETIME`] where nothing else is chosen.
    /// Each run holds its lease as `holder`, `/` and a draw of its own.
    ///
    /// # Errors
    ///
    /// [`NoLifetime`] where `lifetime` is zero, or longer than a clock can
    /// count.
    pub fn new(
        kv: K,
        clock: C,
        random: R,
        holder: impl Into<String>,
        lifetime: Duration,
    ) -> Result<Self, NoLifetime> {
        let (kv, clock) = (Arc::new(kv), Arc::new(clock));
        let prefix = vec![ROOT.to_owned(), LEASES.to_owned()];
        let leases = Leases::new(Arc::clone(&kv), Arc::clone(&clock), prefix, lifetime)?;
        Ok(Self {
            kv,
            clock,
            random: Arc::new(random),
            leases: Arc::new(leases),
            holder: Arc::from(holder.into()),
            most_lapses: MOST_LAPSES,
        })
    }

    /// The same, failing an instance whose runners stopped `most` times in
    /// a row while they ran it.
    #[must_use]
    pub fn most_lapses(mut self, most: u32) -> Self {
        self.most_lapses = most;
        self
    }

    /// The instant the clock reads, in milliseconds since the Unix epoch.
    fn now(&self) -> i64 {
        self.clock.now().as_millisecond()
    }

    /// The name one run holds its lease under: the engine's holder and a
    /// draw of its own. A lease taken again by the name that holds it is
    /// renewed with no lapse counted, so a name shared by two runs, of one
    /// engine at once or of a runner that stopped and started again, would
    /// have both run the instance, and never count the lapse of the one
    /// that stopped.
    fn runner(&self) -> Result<String, Stop> {
        let drawn = self
            .drawn()
            .map_err(|refused| Stop::unreached(format!("a run could not be named: {refused}")))?;
        Ok(format!("{}/{drawn}", self.holder))
    }

    /// A draw of eight bytes, as sixteen hexadecimal digits: what names a
    /// run, and a start.
    fn drawn(&self) -> Result<String, RandomError> {
        let mut drawn = [0; 8];
        self.random.fill(&mut drawn)?;
        Ok(format!("{:016x}", u64::from_be_bytes(drawn)))
    }

    /// Runs each instance of `workflows` that is due, as
    /// [`run`](Self::run) does, one after the other, and answers what
    /// they came to.
    ///
    /// # Errors
    ///
    /// As [`run_due_saying`](Self::run_due_saying).
    pub async fn run_due(&self, workflows: &Workflows) -> Result<Ran, Stop> {
        self.run_due_saying(workflows, &|_| {}).await
    }

    /// Runs each instance of `workflows` that is due, as
    /// [`run_due`](Self::run_due) does, and hands `say` a sentence for each
    /// that an operator is to know of: one that waits for a version that reads
    /// it, at each pass that could not; and one that came to its end with
    /// records of steps its run did not ask for, which
    /// [`unasked`](Self::unasked) answers after.
    ///
    /// And once an hour a sentence says how many are due of workflows that are
    /// none of `workflows`, of which, and which `workflows` are: only an
    /// application or a version that has the workflow runs those. A sentence
    /// names the instance, its workflow and its steps, and never a value.
    ///
    /// # Errors
    ///
    /// [`Stop`] where the store did not answer: the instances could not be
    /// listed, or one could not be run, which a later pass runs again; or
    /// where an instance's record is not one this version writes, which
    /// every pass says until it is gone. The others are run all the same,
    /// and the first such stop is answered.
    pub async fn run_due_saying(
        &self,
        workflows: &Workflows,
        say: &(dyn Fn(&str) + Sync),
    ) -> Result<Ran, Stop> {
        let mut ran = Ran::default();
        let mut first = None;
        for workflow in workflows.names() {
            let prefix = [ROOT, workflow.as_str(), "instances"].map(str::to_owned);
            let listed = match self.kv.list(&prefix).await {
                Ok(listed) => listed,
                Err(error) => {
                    first = first.or(Some(Stop::unreached(error)));
                    continue;
                }
            };
            let now = self.now();
            for pair in listed {
                // A record this version does not read is run all the
                // same, and its run refuses it, so that the pass says so.
                let due = Kept::read(&pair.value).is_none_or(|kept| kept.due(now));
                let id = pair.key.last().and_then(|id| InstanceId::new(id).ok());
                let Some(id) = id.filter(|_| due) else {
                    continue;
                };
                match self.passed(workflows, workflow, &id, say).await {
                    Ok(came) => ran = ran.counted(came),
                    Err(stop) => first = first.or(Some(stop)),
                }
            }
        }
        if let Err(error) = self.unknown(workflows, say).await {
            first = first.or(Some(Stop::unreached(error)));
        }
        first.map_or(Ok(ran), Err)
    }

    /// Runs the instance `id` of `workflow`, where it is due and no other
    /// runner holds it: its steps replayed from their records, the first
    /// that has none done, and on until it comes to its end, fails, or
    /// sleeps, which [`Came`] says.
    ///
    /// # Errors
    ///
    /// [`Stop`] of [`StopKind::Unreached`] where the store did not answer,
    /// the instance's lease is no lease, or `random` drew nothing to name
    /// the run by; a later run goes on from the last step recorded. Of
    /// [`StopKind::Unreadable`] where the instance's record is not one
    /// this version writes, which is left as it is.
    pub async fn run(
        &self,
        workflows: &Workflows,
        workflow: &WorkflowName,
        id: &InstanceId,
    ) -> Result<Came, Stop> {
        self.passed(workflows, workflow, id, &|_| {}).await
    }

    /// Runs the instance `id` of `workflow` as [`run`](Self::run) says, and
    /// hands `say` what an operator is to know of it.
    async fn passed(
        &self,
        workflows: &Workflows,
        workflow: &WorkflowName,
        id: &InstanceId,
        say: &(dyn Fn(&str) + Sync),
    ) -> Result<Came, Stop> {
        let at = key(workflow.as_str(), "instances", id.as_str());
        let Some(found) = self.kv.get(&at).await.map_err(Stop::unreached)? else {
            return Ok(Came::Idle);
        };
        let kept = Kept::read(&found.value).ok_or_else(|| Stop::unreadable(UNREAD))?;
        if !kept.due(self.now()) {
            return Ok(Came::Idle);
        }
        let work = format!("{workflow}/{id}");
        let lease = self.leases.lease(&work);
        let holder = self.runner()?;
        let held = match lease.take(&holder).await.map_err(Stop::unreached)? {
            Taken::Held(held) => held,
            Taken::Busy { .. } | Taken::Lost => return Ok(Came::Elsewhere),
            Taken::Foreign => {
                return Err(Stop::unreached(
                    "the instance's lease is kept where something other than a lease is",
                ));
            }
        };
        // Another runner may have run the instance to its end, and let go of
        // its steps and its lease, between the read and the take: a run of
        // what was read then would do every step again. So the record is
        // read once more under the lease, and must be the same.
        let again = self.kv.get(&at).await.map_err(Stop::unreached);
        if !matches!(&again, Ok(Some(now)) if now.versionstamp == found.versionstamp) {
            drop(lease.release(held).await);
            return again.map(|_| Came::Elsewhere);
        }
        // A record beside a mark of the instance's end is let go of rather
        // than run again: one a start wrote as the instance came to its
        // end, having read no mark before, or the record of a runner that
        // stopped once it wrote the mark, whose steps go with it.
        let ended = self.marked(workflow.as_str(), id.as_str()).await;
        if !matches!(ended, Ok(Mark::Unmarked)) {
            let settled = match ended {
                Ok(mark) => {
                    self.settled(workflow, id, found.versionstamp, &kept.start, &mark)
                        .await
                }
                Err(error) => Err(error),
            };
            drop(lease.release(held).await);
            return settled.map(|()| Came::Idle).map_err(Stop::unreached);
        }
        let lapses = held.lapses();
        let (came, held) = if lapses >= self.most_lapses {
            let stopped = Stop::failed(format!(
                "its runners stopped {lapses} times in a row while they ran it"
            ));
            (
                self.ended(workflow, id, found.versionstamp, kept, &stopped)
                    .await,
                held,
            )
        } else {
            let ledger = Arc::new(Ledger {
                kv: Arc::clone(&self.kv),
                clock: Arc::clone(&self.clock),
                leases: Arc::clone(&self.leases),
                work: work.clone(),
                steps: steps(workflow.as_str(), id.as_str(), &kept.start),
                start: kept.start.clone(),
                held: Mutex::new(Some(held)),
                turn: Gate::new(NonZeroUsize::MIN),
                noted: Mutex::new(None),
                asked: Mutex::default(),
            });
            let journal = Arc::clone(&ledger);
            let random = Arc::clone(&self.random);
            let ran = workflows
                .run(workflow, id, &kept.input, journal, random)
                .await;
            // What the run came to is written only where the lease is
            // still this run's: one taken over is the other runner's to end.
            let held = match ledger.renewed().await {
                Ok(held) => held,
                Err(stop) if stop.reason() == StopKind::Lost => return Ok(Came::Elsewhere),
                Err(stop) => return Err(stop),
            };
            let came = match ran {
                Ok(()) => {
                    let asked = ledger.asked();
                    self.finished(workflow, id, &kept.start, found.versionstamp, &asked, say)
                        .await
                }
                Err(stopped) => {
                    self.ended(workflow, id, found.versionstamp, kept, &stopped)
                        .await
                }
            };
            let came = match (came, ledger.noted()) {
                (Ok(Came::Asleep), Some(said)) => {
                    say(&said);
                    Ok(Came::Unread)
                }
                (came, _) => came,
            };
            (came, held)
        };
        // A lease that is not let go of lapses at its time all the same, so
        // a release that fails fails nothing the run did.
        drop(lease.release(held).await);
        came
    }

    /// Lets the start `start` of the instance `id` of `workflow` go once
    /// it came to its end: marks it done, with its start, so that it is not
    /// started again under its id, deletes its record, read at
    /// `versionstamp`, and then its steps, which nothing reads once the
    /// record is gone.
    ///
    /// The steps recorded that are none of `asked`, those its run asked for, are
    /// named in the mark, and to `say`.
    async fn finished(
        &self,
        workflow: &WorkflowName,
        id: &InstanceId,
        start: &str,
        versionstamp: Versionstamp,
        asked: &HashSet<String>,
        say: &(dyn Fn(&str) + Sync),
    ) -> Result<Came, Stop> {
        let (name, instance) = (workflow.as_str(), id);
        let id = instance.as_str();
        let recorded = self.kv.keys(&steps(name, id, start)).await;
        let unasked = unasked(&recorded.map_err(Stop::unreached)?, asked);
        let done = key(name, "done", id);
        let marked = self
            .kv
            .set_if(&done, mark(start, &unasked), None)
            .await
            .map_err(Stop::unreached)?;
        let at = key(name, "instances", id);
        if !self.moved(&at, versionstamp, start, &done, marked).await? {
            return Ok(Came::Elsewhere);
        }
        if !unasked.is_empty() {
            say(&told(workflow, instance, &unasked));
        }
        self.removed(&steps(name, id, start))
            .await
            .map_err(Stop::unreached)?;
        Ok(Came::Done)
    }

    /// Writes what came of a run of the instance `id` of `workflow` that
    /// stopped as `stopped` says, its record read at `versionstamp` as
    /// `kept`: due again at its instant where it sleeps, and moved to
    /// `failed` with its words where the stop ends it.
    async fn ended(
        &self,
        workflow: &WorkflowName,
        id: &InstanceId,
        versionstamp: Versionstamp,
        kept: Kept,
        stopped: &Stop,
    ) -> Result<Came, Stop> {
        let at = key(workflow.as_str(), "instances", id.as_str());
        match stopped.reason() {
            StopKind::Asleep => {
                let wake = stopped.until().map_or(kept.wake, millis);
                let kept = Kept { wake, ..kept };
                let written = self
                    .kv
                    .set_if(&at, kept.written(), Some(versionstamp))
                    .await
                    .map_err(Stop::unreached)?;
                Ok(written.map_or(Came::Elsewhere, |_| Came::Asleep))
            }
            StopKind::Lost => Ok(Came::Elsewhere),
            reason if !reason.ends() => Err(stopped.clone()),
            _ => {
                // The failed record is written first: a runner that stops
                // between the two leaves the instance open, and the run
                // after it fails it again, finding the record written.
                let failed = Some(stopped.to_string());
                let kept = Kept { failed, ..kept };
                let to = key(workflow.as_str(), "failed", id.as_str());
                let written = self
                    .kv
                    .set_if(&to, kept.written(), None)
                    .await
                    .map_err(Stop::unreached)?;
                let moved = self
                    .moved(&at, versionstamp, &kept.start, &to, written)
                    .await?;
                Ok(if moved { Came::Failed } else { Came::Elsewhere })
            }
        }
    }

    /// Deletes the open record at `at`, read at `versionstamp` and of the
    /// start `start`, once what the run came to was written at `to`, at
    /// `written` where this run wrote it, and answers whether it was.
    ///
    /// A record of the same start that moved on since is another run's:
    /// what this run wrote at `to` is taken back, so that no run after
    /// reads that run's instance as come to its end. A record that is
    /// gone, or is of another start, was settled by a runner that took the
    /// instance over and found what this run wrote, and what was written
    /// stays, as it is all that is left to say the instance came to its
    /// end: a start under its id that wrote its record meanwhile finds it,
    /// and lets that record go. A runner that stops between the two writes
    /// leaves both, which the run after it finds and settles, as what was
    /// written is what this run, holding the lease, came to.
    async fn moved(
        &self,
        at: &[String],
        versionstamp: Versionstamp,
        start: &str,
        to: &[String],
        written: Option<Versionstamp>,
    ) -> Result<bool, Stop> {
        let moved = self
            .kv
            .delete_if(at, versionstamp)
            .await
            .map_err(Stop::unreached)?;
        if !moved && let Some(written) = written {
            let there = self.kv.get(at).await.map_err(Stop::unreached)?;
            let ours = there
                .and_then(|there| Kept::read(&there.value))
                .is_some_and(|there| there.start == start);
            if ours {
                drop(self.kv.delete_if(to, written).await);
            }
        }
        Ok(moved)
    }

    /// What marks the instance `id` of `workflow` as come to its end, or
    /// failed, before: a record of it at `instances` now is one a start
    /// wrote after, or one a runner that stopped half way through its end
    /// left, neither of which is run.
    async fn marked(&self, workflow: &str, id: &str) -> Result<Mark, StoreError> {
        if self.kv.get(&key(workflow, "done", id)).await?.is_some() {
            return Ok(Mark::Done);
        }
        let failed = self.kv.get(&key(workflow, "failed", id)).await?;
        Ok(match failed {
            Some(found) => Mark::Failed(Kept::read(&found.value).map(|kept| kept.start)),
            None => Mark::Unmarked,
        })
    }

    /// Lets go of the open record of the instance `id` of `workflow`, read
    /// at `versionstamp` and of the start `start`, beside `mark`, and of
    /// that start's steps, but where a failed record of the same start
    /// keeps them until it is forgotten.
    async fn settled(
        &self,
        workflow: &WorkflowName,
        id: &InstanceId,
        versionstamp: Versionstamp,
        start: &str,
        mark: &Mark,
    ) -> Result<(), StoreError> {
        let (name, id) = (workflow.as_str(), id.as_str());
        let deleted = self
            .kv
            .delete_if(&key(name, "instances", id), versionstamp)
            .await?;
        let kept = matches!(mark, Mark::Failed(Some(failed)) if failed == start);
        if deleted && !kept {
            self.removed(&steps(name, id, start)).await?;
        }
        Ok(())
    }

    /// The steps recorded for the instance `id` of `workflow` that its last run
    /// did not ask for, each by its name and its turn, the first sixteen: those
    /// another version of the application did, and this one has not or names
    /// otherwise. None where there were none, or the instance has not come to
    /// its end.
    ///
    /// # Errors
    ///
    /// [`InstanceError`] where the store did not answer.
    pub async fn unasked(
        &self,
        workflow: &WorkflowName,
        id: &InstanceId,
    ) -> Result<Vec<String>, InstanceError> {
        let done = key(workflow.as_str(), "done", id.as_str());
        let found = self.kv.get(&done).await.map_err(InstanceError::unreached)?;
        let named = found.and_then(|found| marked(&found.value));
        Ok(named.map(|(_, steps)| steps).unwrap_or_default())
    }

    /// Deletes each value under `prefix`, at the versionstamp it is read
    /// at.
    async fn removed(&self, prefix: &[String]) -> Result<(), StoreError> {
        for pair in self.kv.list(prefix).await? {
            if let Some(found) = self.kv.get(&pair.key).await? {
                self.kv.delete_if(&pair.key, found.versionstamp).await?;
            }
        }
        Ok(())
    }

    /// Lets go of everything kept of the instance `id` of `workflow`, where
    /// it came to its end or failed: its failed record or its mark, and
    /// the steps of the start each names, so that it may be started again
    /// under its id. One that has not, or is under way again, is left as
    /// it is, and `false` answered.
    ///
    /// The record or the mark is deleted first, at the versionstamp it was
    /// first read at, and only where that read found it, and then the
    /// steps of the start it named and no other: a forgetting that comes
    /// second deletes nothing, and a start that comes in between, once the
    /// mark is gone, is a start of its own, with steps of its own.
    ///
    /// # Errors
    ///
    /// [`InstanceError`] where the store did not answer.
    pub async fn forget(
        &self,
        workflow: &WorkflowName,
        id: &InstanceId,
    ) -> Result<bool, InstanceError> {
        let (name, id) = (workflow.as_str(), id.as_str());
        let unreached = InstanceError::unreached;
        let failed = key(name, "failed", id);
        let found = self.kv.get(&failed).await.map_err(unreached)?;
        let found = found.and_then(|found| {
            let kept = Kept::read(&found.value).filter(|kept| kept.failed.is_some())?;
            Some((found.versionstamp, kept.start))
        });
        let done = key(name, "done", id);
        let marked = self.kv.get(&done).await.map_err(unreached)?;
        let marked = marked.and_then(|marked| {
            let (start, _) = self::marked(&marked.value)?;
            Some((marked.versionstamp, start))
        });
        if found.is_none() && marked.is_none() {
            return Ok(false);
        }
        let open = key(name, "instances", id);
        if self.kv.get(&open).await.map_err(unreached)?.is_some() {
            return Ok(false);
        }
        let mut forgot = false;
        for (at, found) in [(failed, found), (done, marked)] {
            let Some((versionstamp, start)) = found else {
                continue;
            };
            if self
                .kv
                .delete_if(&at, versionstamp)
                .await
                .map_err(unreached)?
            {
                forgot = true;
                self.removed(&steps(name, id, &start))
                    .await
                    .map_err(unreached)?;
            }
        }
        Ok(forgot)
    }
}

impl<K, C, R> Instances for Engine<K, C, R>
where
    K: Kv + Send + 'static,
    C: Clock + Send + 'static,
    R: Random + Send + 'static,
{
    async fn create(
        &self,
        workflow: &WorkflowName,
        id: &InstanceId,
        input: Vec<u8>,
    ) -> Result<Started, InstanceError> {
        let (name, id) = (workflow.as_str(), id.as_str());
        let unreached = InstanceError::unreached;
        let start = self.drawn().map_err(|refused| {
            InstanceError::unreached(format!(
                "the instance's start could not be named: {refused}"
            ))
        })?;
        let kept = Kept {
            failed: None,
            wake: self.now(),
            start,
            input,
        };
        self.named(name).await.map_err(unreached)?;
        let at = key(name, "instances", id);
        let written = self
            .kv
            .set_if(&at, kept.written(), None)
            .await
            .map_err(unreached)?;
        let Some(written) = written else {
            return Ok(Started::Already);
        };
        // The record is written before the mark of an end is read: an
        // instance that came to its end and let its record go between a
        // read of no mark and the write would otherwise be started again
        // from its first step. A mark found now is that instance's, and
        // the record just written is let go of.
        let ended = self.marked(name, id).await;
        if !matches!(ended, Ok(Mark::Unmarked)) {
            // A record left where the delete fails is let go of by the run
            // that finds the mark.
            drop(self.kv.delete_if(&at, written).await);
            return ended.map(|_| Started::Already).map_err(unreached);
        }
        Ok(Started::Created)
    }

    async fn status(
        &self,
        workflow: &WorkflowName,
        id: &InstanceId,
    ) -> Result<Option<Status>, InstanceError> {
        let (name, id) = (workflow.as_str(), id.as_str());
        let unreached = |error: StoreError| InstanceError::unreached(error);
        let mut record = None;
        for what in ["instances", "failed"] {
            record = self.kv.get(&key(name, what, id)).await.map_err(unreached)?;
            if record.is_some() {
                break;
            }
        }
        let Some(found) = record else {
            let done = self
                .kv
                .get(&key(name, "done", id))
                .await
                .map_err(unreached)?;
            return Ok(done.map(|_| Status::Done));
        };
        let kept = Kept::read(&found.value).ok_or_else(|| InstanceError::unreached(UNREAD))?;
        Ok(Some(match kept.failed {
            Some(reason) => Status::Failed(Quoted::new(reason)),
            None if kept.wake > self.now() => Status::Waiting,
            None => Status::Running,
        }))
    }
}

#[cfg(test)]
mod tests;
