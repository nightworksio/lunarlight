//! The journal of a run over the store: each step's record, written while
//! the run's lease holds.

use std::collections::HashSet;
use std::future::{Future, ready};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use lunarlight_backoff::Backoff;
use lunarlight_clock::Clock;
use lunarlight_pace::Gate;
use lunarlight_store::{Current, FailedKind, Held, Kv, Leases, StoreError};
use lunarlight_withheld::Quoted;

use super::unasked::step_of;
use super::{Unread, instant};
use crate::journal::{Journal, Work};
use crate::stop::StopError;
use crate::tries::Outcome;

/// How many characters of a store's words for a record it refused are kept in
/// the one written in its place, which is to be short.
const MOST_SAID: usize = 256;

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
    /// What the run noted, told once it is over.
    pub(super) noted: Mutex<Vec<String>>,
    /// The passes in a row before this run that could not read the instance.
    pub(super) before: Option<Unread>,
    /// The same with this run, where it could not either.
    pub(super) unread: Mutex<Option<Unread>>,
    /// Each step the run asked for, by its name and its turn.
    pub(super) asked: Mutex<HashSet<String>>,
}

impl<K: Kv + Current + Send + 'static, C: Clock + Send + 'static> Ledger<K, C> {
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

    /// What the run noted.
    pub(super) fn noted(&self) -> Vec<String> {
        std::mem::take(&mut *self.noted.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// The passes that could not read the instance, this run the last of them:
    /// none where it read all it came to.
    pub(super) fn unread(&self) -> Option<Unread> {
        *self.unread.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The instant `wait` from now, in milliseconds since the Unix epoch.
    fn after(&self, wait: Duration) -> i64 {
        let wait = i64::try_from(wait.as_millis()).unwrap_or(i64::MAX);
        self.clock.now().as_millisecond().saturating_add(wait)
    }

    /// The lease, renewed for a lifetime from now where it is still as
    /// the run left it: by the store, and not the clock, so that a lease
    /// past its time that nobody took over is still the run's. A lease
    /// taken over, or lost before, is lost, and kept so.
    pub(super) async fn renewed(&self) -> Result<Held, StopError> {
        let _turn = self.turn.enter().await;
        let held = self.held().ok_or_else(StopError::lost)?;
        let lease = self.leases.lease(&self.work);
        let renewed = lease.renew(&held).await.map_err(StopError::unreached)?;
        self.keep(renewed.clone());
        renewed.ok_or_else(StopError::lost)
    }

    /// Writes `record` at `key`, once, and only once the lease was renewed
    /// as the run left it, and answers the record kept there: `record`, or
    /// the one another runner wrote first, which the run goes on with, as
    /// a run after it would read it. Or why the store refused `record`, which
    /// it then kept nothing of.
    async fn written(
        &self,
        key: &[String],
        record: Vec<u8>,
    ) -> Result<Result<Vec<u8>, StoreError>, StopError> {
        self.renewed().await?;
        let written = match self.kv.set_if(key, record.clone(), None).await {
            Err(error) if error.failed() == FailedKind::Refused => return Ok(Err(error)),
            written => written.map_err(StopError::unreached)?,
        };
        if written.is_some() {
            return Ok(Ok(record));
        }
        let kept = self.kv.get(key).await.map_err(StopError::unreached)?;
        // A record is deleted only once its instance came to its end, by a
        // runner that held the lease: then the instance is that one's.
        kept.map(|kept| Ok(kept.value)).ok_or_else(StopError::lost)
    }
}

impl<K: Kv + Current + Send + 'static, C: Clock + Send + 'static> Journal for Ledger<K, C> {
    fn start(&self) -> &str {
        &self.start
    }

    /// A record the store refuses, or that is more than it holds, would have
    /// the step's work done again at each pass. So the step is recorded as
    /// failed for good in its place, in a record of a few hundred bytes, and
    /// nothing does its work again.
    ///
    /// Where the store refuses that as well, nothing says that the work was
    /// done but this run, which answers the step as failed: a body that fails
    /// with it, or ends, has its instance closed, and the work is not done
    /// again. One that goes on and sleeps has it done again by its next run.
    async fn record(&self, step: &str, work: Work) -> Result<Vec<u8>, StopError> {
        let key = self.key(step);
        if let Some(found) = self.kv.get(&key).await.map_err(StopError::unreached)? {
            return Ok(found.value);
        }
        self.renewed().await?;
        let record = work.done().await;
        let (length, most) = (record.len(), self.kv.most_value());
        let why = if length > most {
            format!("more than the {most} its store holds")
        } else {
            match self.written(&key, record).await? {
                Ok(kept) => return Ok(kept),
                Err(refused) => {
                    let said = Quoted::excerpt(&refused.to_string(), MOST_SAID);
                    format!("which its store refused: {said}")
                }
            }
        };
        let spent = Outcome::Spent(format!("what it came to is {length} bytes, {why}"));
        let kept = self.written(&key, spent.written()).await?;
        kept.map_err(|refused| {
            StopError::failed(format!(
                "what the step `{step}` came to could not be recorded: {refused}"
            ))
        })
    }

    async fn sleep(&self, step: &str, wait: Duration) -> Result<(), StopError> {
        let key = self.key(step);
        let now = self.clock.now().as_millisecond();
        let record = if let Some(found) = self.kv.get(&key).await.map_err(StopError::unreached)? {
            found.value
        } else {
            let written = self.written(&key, millis_text(self.after(wait))).await?;
            written.map_err(StopError::unreached)?
        };
        let until = std::str::from_utf8(&record)
            .ok()
            .and_then(|text| text.parse::<i64>().ok())
            .ok_or_else(|| {
                StopError::unreadable("a sleep's record is not one this version writes")
            })?;
        if now >= until {
            Ok(())
        } else {
            Err(StopError::asleep(instant(until)))
        }
    }

    /// Kept until the run is over, and told where the instance goes on later.
    fn note(&self, _: &str, said: &str) -> impl Future<Output = Result<(), StopError>> + Send {
        let mut noted = self.noted.lock().unwrap_or_else(PoisonError::into_inner);
        noted.push(said.to_owned());
        ready(Ok(()))
    }

    /// The passes are kept in the instance's own record, so that a run that
    /// reads it lets them go, whichever version it is of. A run that is due
    /// before the next pass, for another step, counts and tells nothing.
    fn unread(
        &self,
        _: &str,
        said: &str,
        waits: Backoff,
    ) -> impl Future<Output = StopError> + Send {
        let now = self.clock.now().as_millisecond();
        let unread = match self.before {
            Some(last) if now < last.until => last,
            last => {
                let before = last.map_or(0, |last| last.passes);
                let passes = before.saturating_add(1);
                let mut noted = self.noted.lock().unwrap_or_else(PoisonError::into_inner);
                noted.push(format!("{said}, after pass {passes}"));
                let until = self.after(waits.wait(before, None));
                Unread { passes, until }
            }
        };
        *self.unread.lock().unwrap_or_else(PoisonError::into_inner) = Some(unread);
        ready(StopError::asleep(instant(unread.until)))
    }
}
