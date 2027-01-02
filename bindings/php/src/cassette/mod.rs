//! `Lunarlight\Cassette\…`: recorded HTTP exchanges, read, scrubbed, played
//! back to a test and recorded through the application's own client, over
//! the crate's `Cassette`, `Replay` and `Recorder`.
//!
//! A request is an `Http\Request` and an answer an `Http\Response`, so what
//! an application sends through its client is what a `Replay` answers and a
//! `Recorder` records, and a request that goes unanswered is an
//! `Http\HttpError`. A request reaches the crate as `http`'s own, each
//! secret of it held as a secret, and so does each secret a `Scrub` is told
//! of.
//!
//! The crate's recorder sends through the callable PHP handed over, which it
//! calls as it calls its own client.

mod errors;
mod recorded;
mod recorder;
mod replay;
mod scrub;

use ext_php_rs::builders::ModuleBuilder;

use crate::identity::Classes;

pub(crate) use errors::{ReadError, Refused, Strayed, Unused};
pub(crate) use recorded::{Answered, Asked, Body, Cassette, Exchange};
pub(crate) use recorder::Recorder;
pub(crate) use replay::{Matching, Replay};
pub(crate) use scrub::Scrub;

/// The classes of the component.
pub(crate) fn register(module: ModuleBuilder) -> ModuleBuilder {
    module
        .identity_class::<ReadError>()
        .identity_class::<Refused>()
        .identity_class::<Strayed>()
        .identity_class::<Unused>()
        .identity_class::<Body>()
        .identity_class::<Asked>()
        .identity_class::<Answered>()
        .identity_class::<Exchange>()
        .identity_class::<Cassette>()
        .identity_class::<Scrub>()
        .identity_class::<Matching>()
        .identity_class::<Replay>()
        .identity_class::<Recorder>()
}
