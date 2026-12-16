//! What holds a tracer's spans and a logger's records once they end, in a
//! queue of a bounded length, and sends them to the collector a batch at a
//! time.

use std::collections::VecDeque;
use std::future::Future;
use std::sync::{Mutex, MutexGuard, PoisonError};

use lunarlight_http::{Http, HttpError, Response};

use crate::export::{Counts, Endpoint, Export, ExportError, Signal, settled};
use crate::limits::Limits;
use crate::otlp::{Resource, Scope};

/// A record a queue holds: what it is a record of, when it ended, and how
/// a batch of them is written.
pub(crate) trait Queued: Sized + Send {
    /// What it is a record of.
    const SIGNAL: Signal;

    /// When it ended, in nanoseconds since the Unix epoch, which its wait
    /// is counted from.
    fn ended_at(&self) -> u64;

    /// `records`, written as one export of the service `resource` says, made
    /// by `scope`, in the encoding `endpoint` takes.
    fn written(
        endpoint: &Endpoint,
        resource: &Resource,
        scope: &Scope,
        records: &[Self],
    ) -> Vec<u8>;
}

/// The records that have ended and are not sent yet, oldest first, and
/// what came of every record so far.
pub(crate) struct Queue<R> {
    held: Mutex<Held<R>>,
    limits: Limits,
    endpoint: Endpoint,
    resource: Resource,
    scope: Scope,
}

/// What a queue holds behind its lock.
struct Held<R> {
    records: VecDeque<R>,
    counts: Counts,
}

impl<R: Queued> Queue<R> {
    /// An empty queue, keeping as much as `limits` say, its records sent to
    /// `endpoint` as the service `resource` says, made by `scope`.
    pub(crate) fn new(
        limits: Limits,
        endpoint: Endpoint,
        resource: Resource,
        scope: Scope,
    ) -> Self {
        Self {
            held: Mutex::new(Held {
                records: VecDeque::new(),
                counts: Counts::default(),
            }),
            limits,
            endpoint,
            resource,
            scope,
        }
    }

    /// Keeps `record` to be sent, where there is room for it, and counts it
    /// as dropped where there is none.
    pub(crate) fn kept(&self, record: R) {
        let mut held = self.held();
        if held.records.len() < self.limits.most_records() {
            held.records.push_back(record);
            held.counts.ended = held.counts.ended.saturating_add(1);
        } else {
            held.counts.dropped = held.counts.dropped.saturating_add(1);
        }
    }

    /// Counts a span that was not begun, as the host gave no random bytes
    /// to draw its id from.
    pub(crate) fn undrawn(&self) {
        let mut held = self.held();
        held.counts.undrawn = held.counts.undrawn.saturating_add(1);
    }

    /// What came of every record so far.
    pub(crate) fn counts(&self) -> Counts {
        self.held().counts
    }

    /// How many records have ended and are held, not sent yet.
    pub(crate) fn pending(&self) -> usize {
        self.held().records.len()
    }

    /// Whether what is held is due to be sent at `now`: a whole batch of
    /// it, or a record that has waited as long as the limits let it.
    pub(crate) fn due(&self, now: u64) -> bool {
        let wait = u64::try_from(self.limits.most_wait().as_nanos()).unwrap_or(u64::MAX);
        let held = self.held();
        held.records.len() >= self.limits.most_batch()
            || held
                .records
                .front()
                .is_some_and(|oldest| now.saturating_sub(oldest.ended_at()) >= wait)
    }

    /// The oldest records held, a batch of them at most, taken out and
    /// written as the request that sends them to the collector; none where
    /// none is held.
    pub(crate) fn take(&self) -> Option<Export> {
        let records: Vec<R> = {
            let mut held = self.held();
            let count = held.records.len().min(self.limits.most_batch());
            held.records.drain(..count).collect()
        };
        if records.is_empty() {
            return None;
        }
        let body = R::written(&self.endpoint, &self.resource, &self.scope, &records);
        Some(self.endpoint.export(R::SIGNAL, records.len(), body))
    }

    /// Counts what `answer` says came of the `records` records an export
    /// sent, and gives how many the collector took.
    pub(crate) fn settle(
        &self,
        records: usize,
        answer: &Result<Response, HttpError>,
    ) -> Result<usize, ExportError> {
        let settled = settled(R::SIGNAL, records, answer);
        self.held().counts.settle(records, &settled);
        settled
    }

    /// Sends what is held, a batch at a time, through `http`, until what
    /// was held as it was called is sent, and gives how many records the
    /// collector took.
    ///
    /// A send that is dropped before the collector answered, as a host
    /// that stops cuts one, counts its records as failed, as they are taken
    /// from the queue for good.
    pub(crate) fn flush<'f, H>(
        &'f self,
        http: &'f H,
    ) -> impl Future<Output = Result<usize, ExportError>> + Send + 'f
    where
        H: Http + ?Sized,
        R: 'f,
    {
        let mut rounds = self.pending().div_ceil(self.limits.most_batch());
        async move {
            let mut sent = 0_usize;
            while rounds > 0
                && let Some(export) = self.take()
            {
                rounds = rounds.saturating_sub(1);
                let records = export.records();
                let unsettled = Unsettled {
                    queue: self,
                    records,
                };
                let answer = http.send(export.into_request()).await;
                unsettled.settled();
                sent = sent.saturating_add(self.settle(records, &answer)?);
            }
            Ok(sent)
        }
    }

    /// What is held, and what came of what was.
    fn held(&self) -> MutexGuard<'_, Held<R>> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Records taken from a queue to be sent, which are counted as failed where
/// the send is dropped before the collector answered: a flush cut short, as
/// a host that stops cuts one, takes them from the queue for good.
struct Unsettled<'q, R: Queued> {
    queue: &'q Queue<R>,
    records: usize,
}

impl<R: Queued> Unsettled<'_, R> {
    /// The send answered, so what came of it is counted by its answer.
    fn settled(mut self) {
        self.records = 0;
    }
}

impl<R: Queued> Drop for Unsettled<'_, R> {
    fn drop(&mut self) {
        // A send that answered has none left to count.
        self.queue.held().counts.cut(self.records);
    }
}
