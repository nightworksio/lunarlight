//! The journal of a run over the store: each step's record, written while
//! the run's lease holds.

use std::collections::HashSet;
use std::future::{Future, ready};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use lunarlight_clock::Clock;
use lunarlight_pace::Gate;
use lunarlight_store::{Held, Kv, Leases};

use super::instant;
use super::unasked::step_of;
use crate::journal::{Journal, Work};
use crate::stop::Stop;

/// `millis` as the text a record keeps it in.
pub(super) fn millis_text(millis: i64) -> Vec<u8> {
    millis.to_string().into_bytes()
}

/// The journal of one run of an instance over the store: each step's
/// record at a key of its own, written once and while the run's lease
/// holds.
pub(super) struct Ledger<K, C> {
    pub(super) kv: Arc<K>,
    pub(super) clock: Arc<C>,
    pub(super) leases: Arc<Leases<Arc<K>, Arc<C>>>,
    /// The name of the instance's lease.
    pub(super) work: String,
    /// The prefix its steps are kept under.
    pub(super) steps: Vec<String>,
    /// The start of the instance it runs.
    pub(super) start: String,
    /// The lease as it was last taken or renewed, `None` once it was lost.
    pub(super) held: Mutex<Option<Held>>,
    /// One renewal at a time. Steps run at once each renew the lease, and
    /// a renewal of the lease as it was before another renewed it would
    /// find it moved, and take the run's own lease for lost.
    pub(super) turn: Gate,
    /// What the run told last of a wait for another version.
    pub(super) noted: Mutex<Option<String>>,
    /// Each step the run asked for, by its name and its turn.
    pub(super) asked: Mutex<HashSet<String>>,
}

impl<K: Kv + Send + 'static, C: Clock + Send + 'static> Ledger<K, C> {
    /// Each step the run asked for so far.
    pub(super) fn asked(&self) -> HashSet<String> {
        self.asked
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// The key of the step `step`, which the run asks for.
    fn key(&self, step: &str) -> Vec<String> {
        self.asked
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(step_of(step).to_owned());
        let mut key = self.steps.clone();
        key.push(step.to_owned());
        key
    }

    /// The lease as the run last left it, `None` once it was lost.
    fn held(&self) -> Option<Held> {
        self.held
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Keeps `held` as the lease, or `None` where it was lost.
    fn keep(&self, held: Option<Held>) {
        *self.held.lock().unwrap_or_else(PoisonError::into_inner) = held;
    }

    /// What the run told last of a wait for another version, where it told
    /// anything.
    pub(super) fn noted(&self) -> Option<String> {
        self.noted
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
    }

    /// The lease, renewed for a lifetime from now where it is still as
    /// the run left it: by the store, and not the clock, so that a lease
    /// past its time that nobody took over is still the run's. A lease
    /// taken over, or lost before, is lost, and kept so.
    pub(super) async fn renewed(&self) -> Result<Held, Stop> {
        let _turn = self.turn.enter().await;
        let held = self.held().ok_or_else(Stop::lost)?;
        let lease = self.leases.lease(&self.work);
        let renewed = lease.renew(&held).await.map_err(Stop::unreached)?;
        self.keep(renewed.clone());
        renewed.ok_or_else(Stop::lost)
    }

    /// Writes `record` at `key`, once, and only once the lease was renewed
    /// as the run left it, and answers the record kept there: `record`, or
    /// the one another runner wrote first, which the run goes on with, as
    /// a run after it would read it.
    async fn written(&self, key: &[String], record: Vec<u8>) -> Result<Vec<u8>, Stop> {
        self.renewed().await?;
        let written = self
            .kv
            .set_if(key, record.clone(), None)
            .await
            .map_err(Stop::unreached)?;
        if written.is_some() {
            return Ok(record);
        }
        let kept = self.kv.get(key).await.map_err(Stop::unreached)?;
        // A record is deleted only once its instance came to its end, by a
        // runner that held the lease: then the instance is that one's.
        kept.map(|kept| kept.value).ok_or_else(Stop::lost)
    }
}

impl<K: Kv + Send + 'static, C: Clock + Send + 'static> Journal for Ledger<K, C> {
    fn start(&self) -> &str {
        &self.start
    }

    async fn record(&self, step: &str, work: Work) -> Result<Vec<u8>, Stop> {
        let key = self.key(step);
        if let Some(found) = self.kv.get(&key).await.map_err(Stop::unreached)? {
            return Ok(found.value);
        }
        self.renewed().await?;
        let record = work.done().await;
        self.written(&key, record).await
    }

    async fn sleep(&self, step: &str, wait: Duration) -> Result<(), Stop> {
        let key = self.key(step);
        let now = self.clock.now().as_millisecond();
        let record = if let Some(found) = self.kv.get(&key).await.map_err(Stop::unreached)? {
            found.value
        } else {
            let wait = i64::try_from(wait.as_millis()).unwrap_or(i64::MAX);
            self.written(&key, millis_text(now.saturating_add(wait)))
                .await?
        };
        let until = std::str::from_utf8(&record)
            .ok()
            .and_then(|text| text.parse::<i64>().ok())
            .ok_or_else(|| Stop::unreadable("a sleep's record is not one this version writes"))?;
        if now >= until {
            Ok(())
        } else {
            Err(Stop::asleep(instant(until)))
        }
    }

    /// Kept until the run is over: the last one told is the wait it stopped at,
    /// as each before it is over.
    fn note(&self, _: &str, said: &str) -> impl Future<Output = Result<(), Stop>> + Send {
        let said = Some(said.to_owned());
        *self.noted.lock().unwrap_or_else(PoisonError::into_inner) = said;
        ready(Ok(()))
    }
}
