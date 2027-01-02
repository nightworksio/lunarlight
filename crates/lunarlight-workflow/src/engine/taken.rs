//! The run of an instance a runner holds: its workflow over the ledger of its
//! steps, and what that came to, written and told.

use std::num::NonZeroUsize;
use std::sync::{Arc, Mutex};

use lunarlight_clock::Clock;
use lunarlight_pace::Gate;
use lunarlight_rand::Random;
use lunarlight_store::{Current, Held, Kv, Versionstamp};

use super::ledger::Ledger;
use super::{Came, Engine, Kept, steps};
use crate::name::{InstanceId, WorkflowName};
use crate::stop::{StopError, StopKind};
use crate::workflow::Workflows;

/// An instance that is due and that this runner holds.
pub(super) struct Due<'a> {
    pub(super) workflow: &'a WorkflowName,
    pub(super) id: &'a InstanceId,
    /// Its record, and the versionstamp it was read at.
    pub(super) kept: Kept,
    pub(super) versionstamp: Versionstamp,
}

impl<K, C, R> Engine<K, C, R>
where
    K: Kv + Current + Send + 'static,
    C: Clock + Send + 'static,
    R: Random + Send + 'static,
{
    /// Runs `due`, held as `held`, through its workflow of `workflows`, and
    /// hands `say` what an operator is to know of it: what it came to, and the
    /// lease as the run left it. `None` where another runner took it over.
    pub(super) async fn taken(
        &self,
        workflows: &Workflows,
        due: Due<'_>,
        held: Held,
        say: &(dyn Fn(&str) + Sync),
    ) -> Result<Option<(Result<Came, StopError>, Held)>, StopError> {
        let Due {
            workflow,
            id,
            kept,
            versionstamp,
        } = due;
        let ledger = Arc::new(Ledger {
            kv: Arc::clone(&self.kv),
            clock: Arc::clone(&self.clock),
            leases: Arc::clone(&self.leases),
            work: format!("{workflow}/{id}"),
            steps: steps(workflow.as_str(), id.as_str(), &kept.start),
            start: kept.start.clone(),
            held: Mutex::new(Some(held)),
            turn: Gate::new(NonZeroUsize::MIN),
            noted: Mutex::default(),
            before: kept.unread,
            unread: Mutex::default(),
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
            Err(stop) if stop.reason() == StopKind::Lost => return Ok(None),
            Err(stop) => return Err(stop),
        };
        // None once a run read all it came to, so that the passes are counted
        // from the first again.
        let unread = ledger.unread();
        let came = match ran {
            Ok(()) => {
                let asked = ledger.asked();
                self.finished(workflow, id, &kept, versionstamp, &asked, say)
                    .await
            }
            Err(stopped) => {
                let kept = Kept { unread, ..kept };
                self.ended(workflow, id, versionstamp, kept, &stopped).await
            }
        };
        if came != Ok(Came::Asleep) {
            return Ok(Some((came, held)));
        }
        for said in ledger.noted() {
            say(&said);
        }
        let came = unread.map_or(Came::Asleep, |_| Came::Unread);
        Ok(Some((Ok(came), held)))
    }
}
