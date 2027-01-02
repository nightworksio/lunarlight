//! How what is taken to be sent is sent, and what came of it is counted: one
//! way for a tracer, a meter and a logger alike.

use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;
use lunarlight_http::{HttpError, Response, UnansweredKind};

use super::{Answer, Export, object, unanswered};
use crate::trace::ExportError;
use crate::{calling, failure};

/// What a tracer, a meter and a logger settle an answer through.
pub(in crate::trace) trait Settles {
    /// Counts what `answer` says came of `records`, and answers how many
    /// the collector took.
    ///
    /// # Errors
    ///
    /// The crate's refusal where they were not taken.
    fn settled(
        &self,
        records: usize,
        answer: &Result<Response, HttpError>,
    ) -> Result<usize, lunarlight_trace::ExportError>;
}

/// Settles the answers of `$class` through the engine it holds, as a
/// tracer, a meter and a logger each do.
macro_rules! settles_through_engine {
    ($class:ty) => {
        impl $crate::trace::export::Settles for $class {
            fn settled(
                &self,
                records: usize,
                answer: &Result<lunarlight_http::Response, lunarlight_http::HttpError>,
            ) -> Result<usize, lunarlight_trace::ExportError> {
                self.engine.settle(records, answer)
            }
        }
    };
}

pub(in crate::trace) use settles_through_engine;

/// Counts what `answer` says came of `export`, and answers how many records
/// the collector took.
///
/// # Errors
///
/// An `ExportError` where they were not taken, and a `ValueError` for a
/// status or a way of going unanswered there is not.
pub(in crate::trace) fn settle(
    held: &impl Settles,
    export: &Export,
    answer: &Answer,
) -> Result<usize, PhpException> {
    let answered = answer.0.read()?;
    held.settled(export.engine.records(), &answered)
        .map_err(ExportError::thrown)
}

/// What holds records until they are taken, a batch at a time.
pub(in crate::trace) trait Queued: Settles {
    /// How many records are held.
    fn waiting(&self) -> usize;

    /// The oldest records held, a batch of them.
    fn taken(&self) -> Option<Export>;
}

/// Sends what `held` holds through `send`, `batch` records at a time,
/// until what it held as it was called is sent, and answers how many
/// records the collector took.
///
/// # Errors
///
/// As [`sent`].
pub(in crate::trace) fn flush(
    held: &impl Queued,
    batch: usize,
    send: &Zval,
) -> Result<usize, PhpException> {
    let rounds = held.waiting().div_ceil(batch.max(1));
    sent(held, rounds, &mut || Ok(held.taken()), send)
}

/// Records taken to be sent, which are counted as failed as this drops,
/// unless the collector answered: what was taken is taken for good, and a
/// sender may throw, answer something else, or end the request or the fiber
/// it runs in.
struct Unsettled<'h> {
    held: &'h dyn Settles,
    records: usize,
}

impl Unsettled<'_> {
    /// The collector answered, so what came of them is counted by its
    /// answer, and none is left to count.
    fn answered(mut self) {
        self.records = 0;
    }
}

impl Drop for Unsettled<'_> {
    fn drop(&mut self) {
        let broken = Err(unanswered(UnansweredKind::Broken));
        let _counted = self.held.settled(self.records, &broken);
    }
}

/// Sends what `take` takes through `send`, at most `rounds` times, settling
/// each answer, and answers how many records the collector took. It is one
/// function for a tracer, a logger and a meter alike, taking each as a
/// trait object, so that each way a send ends is run once for all three.
///
/// # Errors
///
/// The first `ExportError`, a `TypeError` where `send` is no callable or
/// answers no `Answer`, and what `send` throws, as it is, once what it was
/// handed is counted as failed.
pub(in crate::trace) fn sent(
    held: &dyn Settles,
    rounds: usize,
    take: &mut dyn FnMut() -> Result<Option<Export>, PhpException>,
    send: &Zval,
) -> Result<usize, PhpException> {
    let send = calling::callable(send)
        .map_err(|_| failure::type_error("a callable that sends an Export was expected"))?;
    let mut taken_in_all = 0_usize;
    for _ in 0..rounds {
        let Some(taken) = take()? else {
            break;
        };
        let records = taken.engine.records();
        let unsettled = Unsettled { held, records };
        let answered = calling::call(&send, vec![&object(taken)]);
        let Some(answer) = answered
            .as_ref()
            .ok()
            .and_then(Zval::extract::<ClassRef<Answer>>)
        else {
            return Err(if answered.is_ok() {
                failure::type_error("the sender answered no Answer")
            } else {
                failure::thrown()
            });
        };
        let answer = answer.0.read()?;
        unsettled.answered();
        let settled = held
            .settled(records, &answer)
            .map_err(ExportError::thrown)?;
        taken_in_all = taken_in_all.saturating_add(settled);
    }
    Ok(taken_in_all)
}
