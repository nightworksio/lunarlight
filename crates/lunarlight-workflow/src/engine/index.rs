//! The instances that are due, found by the index of their instants, as
//! `lunarlight_store::due` keeps one.
//!
//! An entry leads to its instance where the instance's record is open, of the
//! start the entry names, and due at the instant the entry names. One that
//! does not was left behind, by a runner that stopped before it let go of it
//! or a store that did not answer, and the pass that reads it lets go of it.

use lunarlight_clock::Clock;
use lunarlight_rand::Random;
use lunarlight_store::due::{self, Reading, Stretch};
use lunarlight_store::{Current, Kv, Stamped, StoreError, Write};

use super::{Came, Engine, Kept, ROOT, Ran, UNREAD, key};
use crate::name::{InstanceId, WorkflowName};
use crate::stop::StopError;
use crate::workflow::Workflows;

/// The part of the key the entries of a workflow's open instances are under.
const DUE: &str = "due";

/// The part of the key a workflow's place among its open instances is under,
/// from which the next pass looks them over.
const LOOKED: &str = "looked";

/// How many of a workflow's open instances a pass looks over, and how many of
/// its notes of steps to let go of: few, as each costs a read or two at every
/// pass, and an instance without an entry is found all the same, in as many
/// passes as they are times this many.
pub(super) const LOOKS: usize = 10;

/// What each entry holds: no entry is read for it.
const ENTRY: &[u8] = b"1";

/// The prefix the entries of the open instances of `workflow` are kept under.
fn index(workflow: &str) -> Vec<String> {
    [ROOT, workflow, DUE].map(str::to_owned).to_vec()
}

/// The entry of the instance `id` of `workflow` that `kept` is the open record
/// of. Its start is the last part, so that it is never the entry of a start
/// after it under the same id.
pub(super) fn entry(workflow: &str, id: &str, kept: &Kept) -> Vec<String> {
    let mut key = index(workflow);
    key.extend([due::digits(kept.wake), id.to_owned(), kept.start.clone()]);
    key
}

impl<K, C, R> Engine<K, C, R>
where
    K: Kv + Current + Send + 'static,
    C: Clock + Send + 'static,
    R: Random + Send + 'static,
{
    /// Moves the entry of an instance from `old` to `new`, once its record
    /// was written.
    pub(super) async fn reindexed(&self, old: Option<&[String]>, new: Option<&[String]>) {
        due::moved(&*self.kv, old, new, ENTRY).await;
    }

    /// The write of `entry`, where there is none.
    pub(super) fn entering(entry: Vec<String>) -> Write {
        Write::Set {
            key: entry,
            value: ENTRY.to_vec(),
            expected: None,
        }
    }

    /// How many entries of `workflow` are due at `now`.
    pub(super) async fn due(&self, workflow: &str, now: i64) -> Result<usize, StoreError> {
        let mut reading = Reading::new(&*self.kv, index(workflow), now, usize::MAX);
        let mut due: usize = 0;
        while reading.read().await?.is_some() {
            due = due.saturating_add(1);
        }
        Ok(due)
    }

    /// Runs each instance of `workflow` that is due, the first due first, as
    /// [`run_due_saying`](Engine::run_due_saying) says, counts what each came
    /// to in `ran`, and answers the first stop there was: no more of them than
    /// [`most_runs`](Engine::most_runs) says.
    ///
    /// The next few open instances are looked over first, so that one that
    /// has no entry and is due runs in this pass, and before them the next few
    /// notes of steps a runner left behind.
    pub(super) async fn pass(
        &self,
        workflows: &Workflows,
        workflow: &WorkflowName,
        say: &(dyn Fn(&str) + Sync),
        ran: &mut Ran,
    ) -> Option<StopError> {
        let left = self.left_over(workflow.as_str()).await;
        let looked = self.looked_over(workflow.as_str()).await;
        let mut first = left.map_err(StopError::unreached).and(looked).err();
        let under = index(workflow.as_str());
        let mut reading = Reading::new(&*self.kv, under.clone(), self.now(), usize::MAX);
        let mut runs: u32 = 0;
        while self.most_runs.is_none_or(|most| runs < most) {
            let entry = match reading.read().await {
                Ok(Some(entry)) => entry,
                Ok(None) => return first,
                Err(error) => return first.or(Some(StopError::unreached(error))),
            };
            let came = self
                .entered(workflows, workflow, [&under, &entry], say, &mut runs)
                .await;
            match came {
                Ok(came) => *ran = ran.counted(came),
                Err(stop) => first = first.or(Some(stop)),
            }
        }
        first
    }

    /// Runs the instance of `workflow` that the entry at `at`, under `under`,
    /// leads to, and lets go of an entry that leads to none. `runs` counts one
    /// more where its body is run.
    async fn entered(
        &self,
        workflows: &Workflows,
        workflow: &WorkflowName,
        [under, at]: [&[String]; 2],
        say: &(dyn Fn(&str) + Sync),
        runs: &mut u32,
    ) -> Result<Came, StopError> {
        let id = match at.strip_prefix(under) {
            Some([_, id, _]) => InstanceId::new(id).ok(),
            _ => None,
        };
        if let Some(id) = id {
            let record = key(workflow.as_str(), "instances", id.as_str());
            let found = self.kv.get(&record).await.map_err(StopError::unreached)?;
            // A record this version does not read is run all the same, and
            // its run refuses it, so that the pass says so.
            let leads = |found: &Stamped| {
                let kept = Kept::read(&found.value);
                kept.is_none_or(|kept| entry(workflow.as_str(), id.as_str(), &kept) == at)
            };
            if let Some(found) = found.filter(leads) {
                return self
                    .passed(workflows, workflow, &id, found, say, runs)
                    .await;
            }
        }
        due::let_go(&*self.kv, at).await;
        Ok(Came::Idle)
    }

    /// Looks over the next few open instances of `workflow`, from where the
    /// last look stopped, and writes the entry of one that has none, as its
    /// runner stopped once it had written its record.
    async fn looked_over(&self, workflow: &str) -> Result<(), StopError> {
        let [under, place] =
            ["instances", LOOKED].map(|part| [ROOT, workflow, part].map(str::to_owned));
        let stretch = Stretch::next(&*self.kv, &under, &place, LOOKS).await;
        let mut unread = None;
        for record in stretch.map_err(StopError::unreached)?.keys {
            let Some([id]) = record.strip_prefix(&under[..]) else {
                continue;
            };
            let Some(found) = self.kv.get(&record).await.map_err(StopError::unreached)? else {
                continue;
            };
            let Some(kept) = Kept::read(&found.value) else {
                unread = Some(StopError::unreadable(UNREAD));
                continue;
            };
            let entry = entry(workflow, id, &kept);
            let kept = self.kv.get(&entry).await.map_err(StopError::unreached)?;
            if kept.is_none() {
                self.reindexed(None, Some(&entry)).await;
            }
        }
        unread.map_or(Ok(()), Err)
    }
}
