//! What a scripted connection is told it will be asked, and what it did.
//!
//! A connection is a conversation in order, unlike requests, which may be
//! sent in any order. So each scripted connection keeps its steps in turn,
//! and what the code under test does is matched against the next one alone.

use std::collections::VecDeque;
use std::future::pending;
use std::sync::Arc;
use std::time::Duration;

use lunarlight_http::{HttpError, UnansweredKind};
use lunarlight_secret::SecretText;

use crate::StoppedTimer;
use crate::held::Held;

/// When what the other side sends arrives: at once, once the clock has run
/// so long since it began, or never.
#[derive(Debug, Clone)]
pub(crate) enum Arrival {
    Now,
    At(Duration, StoppedTimer),
    Never,
}

impl Arrival {
    /// Waits until it has arrived.
    pub(crate) async fn come(self) {
        match self {
            Self::Now => {}
            Self::At(at, timer) => timer.until(at).await,
            Self::Never => pending().await,
        }
    }
}

/// What every connection of one fake did, in order, and what strayed from
/// the script, shared by the fake and each connection it handed out.
#[derive(Debug, Default)]
pub(crate) struct Log {
    pub(crate) transcript: Vec<String>,
    pub(crate) strayed: Vec<String>,
}

/// The log, shared.
pub(crate) type Shared = Arc<Held<Log>>;

/// One connection's steps still to come, and whether it was read to where
/// nothing more arrives.
#[derive(Debug)]
pub(crate) struct Steps<S> {
    pub(crate) left: VecDeque<S>,
    pub(crate) ended: bool,
}

impl<S> Default for Steps<S> {
    fn default() -> Self {
        Self {
            left: VecDeque::new(),
            ended: false,
        }
    }
}

/// The error a scripted connection at `place` answers with.
pub(crate) fn failed(unanswered: UnansweredKind, place: &SecretText, why: &str) -> HttpError {
    HttpError::new(unanswered, place, why)
}

/// A step of a script, as what strayed names it.
pub(crate) trait Shown {
    /// The step in a few words, its secrets as they were written in the
    /// script, which a test writes as plain text.
    fn shown(&self) -> String;
}

/// What strayed: `asked`, where the script's next of `steps` is something
/// else or nothing, kept in `log`, and the error the code under test at
/// `place` is answered with.
pub(crate) fn strayed<S: Shown>(
    steps: &Held<Steps<S>>,
    log: &Shared,
    place: &SecretText,
    asked: &str,
) -> HttpError {
    let next = steps.lock().left.front().map(Shown::shown);
    let next = next.unwrap_or_else(|| "nothing more".to_owned());
    log.lock()
        .strayed
        .push(format!("{asked}, where the script has {next}"));
    failed(
        UnansweredKind::Broken,
        place,
        "the test scripted something else",
    )
}
