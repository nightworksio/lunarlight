//! The instances of workflows an application has not: a pass runs those of
//! the workflows it is given, so what is due under another name is counted
//! apart, and told.
//!
//! The name of each workflow an instance was ever started of is kept under
//! `_workflows`, so that a pass reads those names, and not every key there is,
//! to find one it was not given.

use std::collections::BTreeMap;

use lunarlight_clock::Clock;
use lunarlight_rand::Random;
use lunarlight_store::{Kv, StoreError};

use super::ledger::millis_text;
use super::{Engine, Kept, ROOT};
use crate::workflow::Workflows;

/// The second part of the key of every workflow's name, which no workflow's
/// name can be.
const NAMES: &str = "_workflows";

/// How long a name is left alone once its instances were counted, in
/// milliseconds: an hour, so that they are told of while someone may still put
/// the workflow back, and not at every pass.
const LEFT_ALONE: i64 = 3_600_000;

/// The key of the name `workflow`.
fn at(workflow: &str) -> Vec<String> {
    [ROOT, NAMES, workflow].map(str::to_owned).to_vec()
}

/// The instant from which the instances of a name may be counted again, in
/// milliseconds, as `value` keeps it: at once where it keeps none.
fn from(value: &[u8]) -> i64 {
    let text = std::str::from_utf8(value).ok();
    text.and_then(|text| text.parse().ok()).unwrap_or(0)
}

/// What an operator is told of `due`, how many instances are due of each
/// workflow this version has not.
fn told(due: &BTreeMap<String, usize>) -> String {
    let number = due
        .values()
        .fold(0_usize, |sum, one| sum.saturating_add(*one));
    let named: Vec<String> = due
        .iter()
        .map(|(name, one)| format!("`{name}` {one}"))
        .collect();
    format!(
        "{number} due of workflows this version has not, and which wait for a version that has them: {}",
        named.join(", ")
    )
}

impl<K, C, R> Engine<K, C, R>
where
    K: Kv + Send + 'static,
    C: Clock + Send + 'static,
    R: Random + Send + 'static,
{
    /// Keeps the name `workflow`, before its first instance is written.
    pub(super) async fn named(&self, workflow: &str) -> Result<(), StoreError> {
        let kept = self.kv.set_if(&at(workflow), millis_text(0), None).await;
        kept.map(drop)
    }

    /// Tells `say` how many instances are due of the workflows none of
    /// `workflows` is, in one sentence with their names, and nothing where
    /// there are none. A name is counted once an hour, by one runner of
    /// however many pass.
    pub(super) async fn unknown(
        &self,
        workflows: &Workflows,
        say: &(dyn Fn(&str) + Sync),
    ) -> Result<(), StoreError> {
        let mut due = BTreeMap::new();
        let counted = self.counted(workflows, &mut due).await;
        // Those counted before the store went away are told of all the same,
        // as they are left alone from here on.
        if !due.is_empty() {
            say(&told(&due));
        }
        counted
    }

    /// Counts into `due` the instances that are due of each name none of
    /// `workflows` has.
    async fn counted(
        &self,
        workflows: &Workflows,
        due: &mut BTreeMap<String, usize>,
    ) -> Result<(), StoreError> {
        let now = self.now();
        let names = [ROOT, NAMES].map(str::to_owned);
        for pair in self.kv.list(&names).await? {
            let name = pair.key.last().map(String::as_str).unwrap_or_default();
            let known = workflows.names().any(|known| known.as_str() == name);
            if known || from(&pair.value) > now {
                continue;
            }
            let kept = self.kv.get(&pair.key).await?;
            let open = [ROOT, name, "instances"].map(str::to_owned);
            let open = self.kv.list(&open).await?;
            let number = open
                .iter()
                .filter(|one| Kept::read(&one.value).is_none_or(|kept| kept.due(now)))
                .count();
            // Of the runners that counted at once, the one that writes tells.
            let next = millis_text(now.saturating_add(LEFT_ALONE));
            let expected = kept.map(|kept| kept.versionstamp);
            let told = self.kv.set_if(&pair.key, next, expected).await?;
            if number > 0 && told.is_some() {
                due.insert(name.to_owned(), number);
            }
        }
        Ok(())
    }
}
