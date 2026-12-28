//! `Lunarlight\Cassette\…`: recorded HTTP exchanges, read, scrubbed, played
//! back to a test and recorded through the application's own client, over
//! the bridge's `cassette`.
//!
//! A request is an `Http\Request` and an answer an `Http\Response`, so what
//! an application sends through its client is what a `Replay` answers and a
//! `Recorder` records, and a request that goes unanswered is an
//! `Http\HttpError`. Each secret of a request, and each a `Scrub` is told
//! of, is lent to the bridge beside what names it, and none is written into
//! its JSON.
//!
//! The bridge asks a recorder's client through its question loop, and the
//! callable PHP handed over answers.

mod errors;
mod recorded;
mod recorder;
mod replay;
mod scrub;
mod sent;

use ext_php_rs::builders::ModuleBuilder;

pub(crate) use errors::{ReadError, Refused, Strayed, Unused};
pub(crate) use recorded::{Answered, Asked, Body, Cassette, Exchange};
pub(crate) use recorder::Recorder;
pub(crate) use replay::{Matching, Replay};
pub(crate) use scrub::Scrub;

/// The classes of the component.
pub(crate) fn register(module: ModuleBuilder) -> ModuleBuilder {
    module
        .class::<ReadError>()
        .class::<Refused>()
        .class::<Strayed>()
        .class::<Unused>()
        .class::<Body>()
        .class::<Asked>()
        .class::<Answered>()
        .class::<Exchange>()
        .class::<Cassette>()
        .class::<Scrub>()
        .class::<Matching>()
        .class::<Replay>()
        .class::<Recorder>()
}
