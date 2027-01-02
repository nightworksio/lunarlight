//! How an instance is let go of: its record once its run came to an end, a
//! record beside a mark of its end, and its steps.

use lunarlight_clock::Clock;
use lunarlight_rand::Random;
use lunarlight_store::{
    Current, FailedKind, Kv, PageSize, StoreError, Together, Versionstamp, Write,
};

use super::index::entry;
use super::{Engine, Kept, Mark, key};
use crate::name::{InstanceId, WorkflowName};
use crate::stop::StopError;

/// How many of an instance's steps are read at a time as they are let go of.
const PAGE: usize = 100;

impl<K, C, R> Engine<K, C, R>
where
    K: Kv + Current + Send + 'static,
    C: Clock + Send + 'static,
    R: Random + Send + 'static,
{
    /// Closes the instance `id` of `workflow`, whose record `kept` was read at
    /// `versionstamp`: writes the first of `values` the store takes, each what
    /// its run came to and the shorter the later, at `to`, lets its record go,
    /// and its entry after, and answers whether it did. `false` where another
    /// runner wrote the record since.
    ///
    /// A store that names no largest value refuses one that is too large, and
    /// an end that is not written has the instance run again at each pass.
    ///
    /// The two are one write where the store makes them together. Where it
    /// does not, what the run came to is written first: a runner that stops
    /// between the two leaves the instance open beside it, and the run after
    /// finds it written and lets the record go.
    pub(super) async fn closed(
        &self,
        workflow: &str,
        id: &str,
        kept: &Kept,
        versionstamp: Versionstamp,
        to: &[String],
        values: &[Vec<u8>],
    ) -> Result<bool, StopError> {
        let at = key(workflow, "instances", id);
        let mut refused = None;
        for value in values {
            let writes = vec![
                Write::Set {
                    key: to.to_vec(),
                    value: value.clone(),
                    expected: None,
                },
                Write::Delete {
                    key: at.clone(),
                    expected: versionstamp.clone(),
                },
            ];
            let made = Together::made(&*self.kv, writes).await;
            let closed = if let Some(closed) = made.map_err(StopError::unreached)? {
                closed
            } else {
                let written = match self.kv.set_if(to, value.clone(), None).await {
                    Err(error) if error.failed() == FailedKind::Refused => {
                        refused = Some(error);
                        continue;
                    }
                    written => written.map_err(StopError::unreached)?,
                };
                self.moved(&at, versionstamp, &kept.start, to, written)
                    .await?
            };
            if closed {
                self.reindexed(Some(&entry(workflow, id, kept)), None).await;
            }
            return Ok(closed);
        }
        Err(refused.map_or_else(StopError::lost, StopError::unreached))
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
    ) -> Result<bool, StopError> {
        let moved = self
            .kv
            .delete_if(at, versionstamp)
            .await
            .map_err(StopError::unreached)?;
        if !moved && let Some(written) = written {
            let there = self.kv.get(at).await.map_err(StopError::unreached)?;
            let ours = there
                .and_then(|there| Kept::read(&there.value))
                .is_some_and(|there| there.start == start);
            if ours {
                drop(self.kv.delete_if(to, written).await);
            }
        }
        Ok(moved)
    }

    /// Lets go of the open record `kept` of the instance `id` of `workflow`,
    /// read at `versionstamp`, beside `mark`, of its entry, and of its start's
    /// steps, but where a failed record of the same start keeps them until it
    /// is forgotten.
    pub(super) async fn settled(
        &self,
        workflow: &WorkflowName,
        id: &InstanceId,
        versionstamp: Versionstamp,
        kept: &Kept,
        mark: &Mark,
    ) -> Result<(), StoreError> {
        let (name, id) = (workflow.as_str(), id.as_str());
        let keeps = matches!(mark, Mark::Failed(Some(failed)) if *failed == kept.start);
        if !keeps {
            self.leaving(name, id, &kept.start).await?;
        }
        let deleted = self
            .kv
            .delete_if(&key(name, "instances", id), versionstamp)
            .await?;
        if !deleted {
            return Ok(());
        }
        self.reindexed(Some(&entry(name, id, kept)), None).await;
        if keeps {
            return Ok(());
        }
        self.swept(name, id, &kept.start).await
    }

    /// Deletes each value under `prefix`, at the versionstamp it is read
    /// at, a page of their keys at a time, so that no more than one value is
    /// held at once.
    pub(super) async fn removed(&self, prefix: &[String]) -> Result<(), StoreError> {
        let size = PageSize::new(PAGE).map_err(StoreError::refused)?;
        let mut after = None;
        loop {
            let page = self.kv.page(prefix, after, size).await?;
            for key in page.keys {
                if let Some(found) = self.kv.get(&key).await? {
                    self.kv.delete_if(&key, found.versionstamp).await?;
                }
            }
            after = page.next;
            if after.is_none() {
                return Ok(());
            }
        }
    }
}
