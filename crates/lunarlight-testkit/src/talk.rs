//! What a scripted connection is told it will be asked, and what it did.
//!
//! A connection is a conversation in order, unlike requests, which may be
//! sent in any order. So each scripted connection keeps its steps in turn,
//! and what the code under test does is matched against the next one alone.

use std::collections::VecDeque;
use std::future::pending;
use std::sync::Arc;
use std::time::Duration;

use lunarlight_http::UnansweredKind;
use lunarlight_secret::SecretText;
use lunarlight_socket::SocketError;

use crate::StoppedTimer;
use crate::awaited::awaited;
use crate::held::Held;
use crate::script::ScriptError;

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
pub(crate) fn failed(unanswered: UnansweredKind, place: &SecretText, why: &str) -> SocketError {
    SocketError::new(unanswered, place, why)
}

/// A step of a script, as what strayed names it.
pub(crate) trait Shown {
    /// The step in a few words, its secrets as they were written in the
    /// script, which a test writes as plain text.
    fn shown(&self) -> String;

    /// Whether the conversation ends with it once it is read into: a silence,
    /// or the other side's close.
    fn ends(&self) -> bool;
}

impl<S: Shown> Steps<S> {
    /// The steps not taken, as they are shown. The end of the conversation,
    /// read into, is not a step left.
    pub(crate) fn unused(&self) -> Vec<String> {
        let ended = |step: &&S| self.ended && step.ends();
        let left = self.left.iter().take_while(|step| !ended(step));
        left.map(Shown::shown).collect()
    }
}

/// What strayed: `asked`, where the script's next of `steps` is something
/// else or nothing, kept in `log`, and the error the code under test at
/// `place` is answered with.
pub(crate) fn strayed<S: Shown>(
    steps: &Held<Steps<S>>,
    log: &Shared,
    place: &SecretText,
    asked: &str,
) -> SocketError {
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

/// What an opening is answered with.
enum Opening<C> {
    Handed(C),
    Failing(UnansweredKind),
    Silent,
}

/// An opening a test scripted.
struct Planned<C> {
    /// How it reads in what strayed.
    shown: String,
    /// What it is matched by.
    known: String,
    opening: Opening<C>,
}

/// An opening that the code under test asks for.
pub(crate) struct Attempt<A> {
    /// What was asked, as it was.
    pub(crate) asked: A,
    /// Where it leads, as an error names it.
    pub(crate) place: SecretText,
    /// How it reads in a transcript and in what strayed.
    pub(crate) shown: String,
    /// What it is matched by.
    pub(crate) known: String,
    /// Whether it is held to no address at all.
    pub(crate) unheld: bool,
    /// Why it takes a bound secret where it may not go, where it does.
    pub(crate) misdirected: Option<SocketError>,
}

/// What opens the connections `C` a test scripted, each of steps `S`, in the
/// order they were scripted for what each is matched by, and keeps every
/// attempt `A`.
pub(crate) struct Opener<S, C, A> {
    log: Shared,
    opens: Held<Vec<Planned<C>>>,
    talks: Held<Vec<Arc<Held<Steps<S>>>>>,
    asked: Held<Vec<A>>,
}

impl<S, C, A> Default for Opener<S, C, A> {
    fn default() -> Self {
        Self {
            log: Arc::default(),
            opens: Held::from(Vec::new()),
            talks: Held::from(Vec::new()),
            asked: Held::from(Vec::new()),
        }
    }
}

impl<S: Shown, C, A: Clone> Opener<S, C, A> {
    /// What every connection it hands out writes down what it did in.
    pub(crate) fn log(&self) -> Shared {
        Arc::clone(&self.log)
    }

    fn with(self, shown: String, known: String, opening: Opening<C>) -> Self {
        let planned = Planned {
            shown,
            known,
            opening,
        };
        self.opens.lock().push(planned);
        self
    }

    /// The opener, which also hands out `connection`, whose steps are `steps`.
    pub(crate) fn handing(
        self,
        (shown, known): (String, String),
        connection: C,
        steps: Arc<Held<Steps<S>>>,
    ) -> Self {
        self.talks.lock().push(steps);
        self.with(shown, known, Opening::Handed(connection))
    }

    /// The opener, which also fails an opening as `unanswered` says.
    pub(crate) fn failing(
        self,
        (shown, known): (String, String),
        unanswered: UnansweredKind,
    ) -> Self {
        self.with(shown, known, Opening::Failing(unanswered))
    }

    /// The opener, which never finishes an opening.
    pub(crate) fn silent(self, (shown, known): (String, String)) -> Self {
        self.with(shown, known, Opening::Silent)
    }

    /// Every attempt, in order.
    pub(crate) fn asked(&self) -> Vec<A> {
        self.asked.lock().clone()
    }

    /// Every opening, and what was done over each connection, in order.
    pub(crate) fn transcript(&self) -> Vec<String> {
        self.log.lock().transcript.clone()
    }

    /// Whether it was asked each opening that was scripted and no other, and
    /// each connection what was scripted and no more.
    pub(crate) fn finish(&self) -> Result<(), ScriptError> {
        let opens = self.opens.lock();
        let mut unused: Vec<String> = opens.iter().map(|one| one.shown.clone()).collect();
        drop(opens);
        for steps in self.talks.lock().iter() {
            unused.extend(steps.lock().unused());
        }
        ScriptError::of(self.log.lock().strayed.clone(), unused)
    }

    /// What `attempt` is answered with; `none` is why it is refused where the
    /// test scripted nothing for it.
    fn answered(&self, attempt: Attempt<A>, none: &str) -> Result<Opening<C>, SocketError> {
        let place = &attempt.place;
        self.asked.lock().push(attempt.asked);
        if let Some(refused) = attempt.misdirected {
            return Err(refused);
        }
        if attempt.unheld {
            let why = "there is no address it may connect to";
            return Err(failed(UnansweredKind::Refused, place, why));
        }
        self.log.lock().transcript.push(attempt.shown.clone());
        let mut opens = self.opens.lock();
        let Some(at) = opens.iter().position(|one| one.known == attempt.known) else {
            drop(opens);
            self.log.lock().strayed.push(attempt.shown);
            return Err(failed(UnansweredKind::Refused, place, none));
        };
        Ok(opens.remove(at).opening)
    }

    /// The connection scripted for `attempt`, once it is waited for.
    pub(crate) async fn open(&self, attempt: Attempt<A>, none: &str) -> Result<C, SocketError> {
        let place = attempt.place.clone();
        match awaited(|| self.answered(attempt, none)).await? {
            Opening::Handed(connection) => Ok(connection),
            Opening::Failing(unanswered) => Err(failed(unanswered, &place, "the test says so")),
            Opening::Silent => pending().await,
        }
    }
}
