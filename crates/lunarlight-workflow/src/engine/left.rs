//! The steps of an instance that is let go of, and a note of them.
//!
//! An instance's steps are let go of once nothing reads them: after its record
//! at its end, and after its mark or its failure as it is forgotten. A runner
//! that stops in between would leave steps nothing leads to. So a note of them
//! is made before, and let go of after, and a pass looks the notes over and
//! finishes what one tells of, unless a record still keeps those steps.

use lunarlight_clock::Clock;
use lunarlight_rand::Random;
use lunarlight_store::due::{self, Stretch};
use lunarlight_store::{Current, Kv, PageSize, StoreError};

use super::index::LOOKS;
use super::{Engine, Kept, ROOT, key, steps};

/// The part of the key the notes of steps to let go of are under.
const LEFT: &str = "left";

/// The part of the key a workflow's place among its notes is under, from which
/// the next pass looks them over.
const LOOKED: &str = "left_looked";

/// The key of the note of the steps of the start `start` of the instance `id`
/// of `workflow`.
fn note(workflow: &str, id: &str, start: &str) -> Vec<String> {
    [ROOT, workflow, LEFT, id, start]
        .map(str::to_owned)
        .to_vec()
}

impl<K, C, R> Engine<K, C, R>
where
    K: Kv + Current + Send + 'static,
    C: Clock + Send + 'static,
    R: Random + Send + 'static,
{
    /// Notes that the steps of the start `start` of the instance `id` of
    /// `workflow` are to go, where it has any: before what leads to them is let
    /// go of.
    pub(super) async fn leaving(
        &self,
        workflow: &str,
        id: &str,
        start: &str,
    ) -> Result<(), StoreError> {
        let size = PageSize::new(1).map_err(StoreError::refused)?;
        let steps = steps(workflow, id, start);
        let first = self.kv.page(&steps, None, size).await?;
        if first.keys.is_empty() && first.next.is_none() {
            return Ok(());
        }
        let note = note(workflow, id, start);
        self.kv.set_if(&note, b"1".to_vec(), None).await.map(drop)
    }

    /// Lets go of the steps of the start `start` of the instance `id` of
    /// `workflow`, which nothing leads to any more, and then of their note.
    pub(super) async fn swept(
        &self,
        workflow: &str,
        id: &str,
        start: &str,
    ) -> Result<(), StoreError> {
        self.removed(&steps(workflow, id, start)).await?;
        due::let_go(&*self.kv, &note(workflow, id, start)).await;
        Ok(())
    }

    /// Looks over the next few notes of `workflow`, from where the last look
    /// stopped, and lets go of the steps one tells of where no record keeps
    /// them, as their runner stopped before it did.
    pub(super) async fn left_over(&self, workflow: &str) -> Result<(), StoreError> {
        let [under, place] = [LEFT, LOOKED].map(|part| [ROOT, workflow, part].map(str::to_owned));
        for note in Stretch::next(&*self.kv, &under, &place, LOOKS).await?.keys {
            if let Some([id, start]) = note.strip_prefix(&under[..])
                && !self.keeps(workflow, id, start).await?
            {
                self.swept(workflow, id, start).await?;
            }
        }
        Ok(())
    }

    /// Whether the record of the instance `id` of `workflow`, open or failed,
    /// is of the start `start`, whose steps it keeps; or is not one this
    /// version reads, which may be.
    async fn keeps(&self, workflow: &str, id: &str, start: &str) -> Result<bool, StoreError> {
        for what in ["instances", "failed"] {
            let found = self.kv.get(&key(workflow, what, id)).await?;
            let is_of_it = |kept: Option<Kept>| kept.is_none_or(|kept| kept.start == start);
            if found.is_some_and(|found| is_of_it(Kept::read(&found.value))) {
                return Ok(true);
            }
        }
        Ok(false)
    }
}
