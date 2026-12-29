//! Why a piece of work was not done, and whether trying again may do it:
//! what a queue's handler and a workflow's step each answer, so that
//! whatever tries work again reads one failure alike.

use std::fmt;
use std::time::Duration;

use lunarlight_backoff::Backoff;
use lunarlight_http::{HttpError, Response};
use lunarlight_said::Message;
use lunarlight_secret::withheld::Quoted;

use crate::hint::Hint;
use crate::messages;
use crate::retry::{Decision, Retry, Wait};

/// Whether a failure may pass, and after how long.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Again {
    /// After the wait of whatever tries the work again.
    Backoff,
    /// After the wait the failure names, unmoved.
    After(Duration),
    /// Never: trying again would fail again.
    Never,
}

/// Why a piece of work was not done, and whether trying again may do it:
/// what a queue's handler answers for a message, and a workflow's step
/// for a try.
///
/// Its reason is kept, and shown where the work is given up, so every
/// credential in it is withheld when it is made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    reason: Quoted,
    again: Again,
}

impl Failure {
    /// A failure that may pass, such as a service that did not answer:
    /// the work is tried again after the wait of whatever tries it.
    #[must_use]
    pub fn again(reason: impl fmt::Display) -> Self {
        Self {
            reason: Quoted::new(reason),
            again: Again::Backoff,
        }
    }

    /// A failure that names its wait, as a service's `Retry-After` does:
    /// the work is tried again after `after`, unmoved, where whatever tries
    /// it waits that long.
    #[must_use]
    pub fn after(reason: impl fmt::Display, after: Duration) -> Self {
        Self {
            reason: Quoted::new(reason),
            again: Again::After(after),
        }
    }

    /// A failure that will never pass, such as work about something that
    /// is gone, or a service that refused it: the work is given up at
    /// once, as trying again would only fail again.
    #[must_use]
    pub fn never(reason: impl fmt::Display) -> Self {
        Self {
            reason: Quoted::new(reason),
            again: Again::Never,
        }
    }

    /// A failure as [`Retrying`](crate::Retrying) would decide it, for work
    /// that was a request that `answer` came of: whether the request would
    /// be sent again, by `retry`'s rules and with a wait its body names
    /// read through `hints`.
    ///
    /// A failure of the server's own, a rate limit and a connection that
    /// broke off may pass: one that names its wait is tried again after
    /// it, and one that does not after the wait of whatever tries it. A
    /// request the service refused, or that timed out where `retry` does
    /// not send such a one again, will never pass.
    ///
    /// Only what the answer says of itself is asked of `retry`: whether
    /// the tries are spent, and how long a wait may be, are for whatever
    /// tries the work to say, so its attempts and its longest wait are not
    /// read.
    #[must_use]
    pub fn answered(
        reason: impl fmt::Display,
        answer: &Result<Response, HttpError>,
        retry: &Retry,
        hints: &[Hint],
    ) -> Self {
        // Two attempts, asked of the first, so that the answer alone says
        // whether a second is sent; and no longest wait, so that a wait the
        // answer names is handed on whatever it is.
        let asked = Retry {
            attempts: 2,
            longest: Duration::MAX,
            ..*retry
        };
        let again = match asked.decide(0, answer, hints) {
            Some(Wait::Named(after)) => Again::After(after),
            Some(Wait::Chosen { .. }) => Again::Backoff,
            None => Again::Never,
        };
        Self {
            reason: Quoted::new(reason),
            again,
        }
    }

    /// Its kind, in `snake_case`, named as the constructor that makes it:
    /// `again` where it passes after the wait of whatever tries the work,
    /// `after` where it names its own, and `never` where it will never
    /// pass.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self.again {
            Again::Backoff => "again",
            Again::After(_) => "after",
            Again::Never => "never",
        }
    }

    /// Why the work was not done, with every credential in it withheld.
    #[must_use]
    pub fn reason(&self) -> &str {
        self.reason.as_str()
    }

    /// Whether trying again may do it.
    #[must_use]
    pub fn passes(&self) -> bool {
        self.again != Again::Never
    }

    /// The wait it names, where it names one.
    #[must_use]
    pub const fn named(&self) -> Option<Duration> {
        match self.again {
            Again::After(after) => Some(after),
            Again::Backoff | Again::Never => None,
        }
    }

    /// How long the work waits before it is tried again, where its try
    /// numbered `attempt`, the first being 1, failed so, and it is tried
    /// `most` times in all: the wait the failure names, or `backoff`'s,
    /// moved by `draw` where it is jittered.
    ///
    /// What a queue's message and a workflow's step each ask, so that the
    /// two try work again by the one rule.
    ///
    /// # Errors
    ///
    /// [`GivenUp`] where the work is tried no more: the failure will never
    /// pass, whatever the try; this try was the last; or the failure names
    /// a wait longer than `longest`, which whatever tries the work does not
    /// wait, as a service's `Retry-After` of a year is no wait at all.
    pub fn decide(
        &self,
        attempt: u32,
        most: u32,
        backoff: &Backoff,
        longest: Duration,
        draw: Option<u16>,
    ) -> Result<Duration, GivenUp> {
        let reason = self.reason();
        let given_up = |kind, said: Message<'_>| {
            let said = said.into_owned();
            Err(GivenUp { kind, said })
        };
        if !self.passes() {
            return given_up(GivenUpKind::Refused, messages::work_failed(reason));
        }
        if attempt >= most {
            let said = messages::work_spent(attempt, most, reason);
            return given_up(GivenUpKind::Spent, said);
        }
        match self.named() {
            Some(after) if after > longest => {
                let (after, longest) = (after.as_secs(), longest.as_secs());
                let said = messages::work_too_long(after, longest, reason);
                given_up(GivenUpKind::TooLong, said)
            }
            Some(after) => Ok(after),
            // A try numbered from 1 is the failure numbered from 0 that the
            // backoff counts: the first waits its first wait.
            None => Ok(backoff.wait(attempt.saturating_sub(1), draw)),
        }
    }
}

/// Why a piece of work is tried no more, as [`Failure::decide`] says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum GivenUpKind {
    /// Its failure will never pass.
    Refused,
    /// Its last try failed.
    Spent,
    /// Its failure named a wait longer than whatever tries it waits.
    TooLong,
}

impl GivenUpKind {
    /// Its name, in `snake_case`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Refused => "refused",
            Self::Spent => "spent",
            Self::TooLong => "too_long",
        }
    }
}

/// A piece of work tried no more: why, as one of a few kinds, and in words.
///
/// It says its failure's reason, in which every credential is withheld, and,
/// where its tries were spent or its wait too long, which try it was or how
/// long it asked to wait.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GivenUp {
    kind: GivenUpKind,
    said: Message<'static>,
}

impl GivenUp {
    /// Why, as one of a few kinds.
    #[must_use]
    pub const fn kind(&self) -> GivenUpKind {
        self.kind
    }
}

impl GivenUp {
    fn message(&self) -> Message<'_> {
        self.said.clone()
    }
}

lunarlight_said::says!(GivenUp);

impl Failure {
    fn message(&self) -> Message<'_> {
        messages::work_failed(self.reason())
    }
}

lunarlight_said::says!(Failure);

impl std::error::Error for Failure {}

#[cfg(test)]
mod tests {
    use lunarlight_http::{Headers, UnansweredKind};
    use lunarlight_said::Says as _;
    use lunarlight_secret::SecretText;

    use super::*;

    const SECOND: Duration = Duration::from_secs(1);

    #[test]
    fn each_failure_has_its_kind_and_says_whether_it_passes() {
        let (down, busy, gone) = (
            Failure::again("down"),
            Failure::after("busy", SECOND),
            Failure::never("gone"),
        );
        assert_eq!(
            [down.kind(), busy.kind(), gone.kind()],
            ["again", "after", "never"]
        );
        assert_eq!(
            [down.passes(), busy.passes(), gone.passes()],
            [true, true, false]
        );
        assert_eq!(
            [down.named(), busy.named(), gone.named()],
            [None, Some(SECOND), None]
        );
        assert_eq!((gone.reason(), gone.to_string().as_str()), ("gone", "gone"));
    }

    #[test]
    fn a_reason_is_kept_with_its_credentials_withheld() {
        let said = "connect failed: postgres://app:hunter2@db/app password=hunter2";
        let failure = Failure::again(said);
        assert!(!failure.reason().contains("hunter2"));
        assert!(!failure.to_string().contains("hunter2"));
        assert!(!format!("{failure:?}").contains("hunter2"));
    }

    fn answer(status: u16, headers: &[(&str, &str)]) -> Response {
        let headers = Headers::received(headers.iter().copied());
        Response::new(status, headers, "")
    }

    fn unanswered(kind: UnansweredKind) -> Result<Response, HttpError> {
        let url = SecretText::from("https://api.example/mail");
        Err(HttpError::new(kind, &url, "no answer"))
    }

    #[test]
    fn work_that_was_a_request_is_decided_as_its_retry_decides_the_request() {
        let retry = Retry::STANDARD;
        let failure = |answer| Failure::answered("the request failed", &answer, &retry, &[]);
        let down = failure(Ok(answer(503, &[])));
        assert!(down.passes());
        assert_eq!(down.named(), None);
        assert_eq!(down.reason(), "the request failed");
        let limited = failure(Ok(answer(429, &[("Retry-After", "120")])));
        assert_eq!(limited.named(), Some(120 * SECOND));
        // A wait longer than the request would wait is for whatever tries
        // the work to judge.
        let later = failure(Ok(answer(503, &[("Retry-After", "7200")])));
        assert_eq!(later.named(), Some(Duration::from_hours(2)));
        assert!(!failure(Ok(answer(429, &[]))).passes());
        assert!(!failure(Ok(answer(400, &[]))).passes());
        assert!(!failure(Ok(answer(501, &[]))).passes());
        assert!(failure(unanswered(UnansweredKind::Unconnected)).passes());
        assert!(failure(unanswered(UnansweredKind::Broken)).passes());
        assert!(!failure(unanswered(UnansweredKind::TimedOut)).passes());
        assert!(!failure(unanswered(UnansweredKind::Refused)).passes());
    }

    const BACKOFF: Backoff = Backoff {
        first: Duration::from_secs(30),
        longest: Duration::from_mins(15),
        jitter: false,
    };

    fn decided(failure: &Failure, attempt: u32) -> Result<Duration, GivenUp> {
        failure.decide(attempt, 3, &BACKOFF, Duration::from_hours(12), None)
    }

    #[test]
    fn a_failure_that_may_pass_waits_its_backoff_or_the_wait_it_names() {
        let down = Failure::again("down");
        assert_eq!(decided(&down, 1), Ok(30 * SECOND));
        assert_eq!(decided(&down, 2), Ok(60 * SECOND));
        let jittered = Backoff {
            jitter: true,
            ..BACKOFF
        };
        let spread = down.decide(1, 3, &jittered, Duration::MAX, Some(0));
        assert_eq!(spread, Ok(15 * SECOND));
        let busy = Failure::after("busy", Duration::from_hours(12));
        assert_eq!(decided(&busy, 1), Ok(Duration::from_hours(12)));
    }

    #[test]
    fn work_is_given_up_where_it_never_passes_its_tries_are_spent_or_it_asks_too_long() {
        let gone = decided(&Failure::never("gone"), 1).unwrap_err();
        assert_eq!(gone.kind(), GivenUpKind::Refused);
        assert_eq!(gone.to_string(), "gone");
        assert_eq!(gone.said().id(), "pace.work.failed");
        let spent = decided(&Failure::again("down"), 3).unwrap_err();
        assert_eq!(spent.kind(), GivenUpKind::Spent);
        assert_eq!(spent.to_string(), "its last try, 3 of 3, failed: down");
        assert_eq!(
            spent.said().json(),
            r#"{"id":"pace.work.spent","arguments":{"attempt":3,"most":3,"reason":null}}"#
        );
        let year = Failure::after("busy", Duration::from_hours(24 * 365));
        let too_long = decided(&year, 1).unwrap_err();
        assert_eq!(too_long.kind(), GivenUpKind::TooLong);
        assert_eq!(
            too_long.to_string(),
            "it asked to wait 31536000s, longer than the 43200s it may wait: busy"
        );
        // The reason may quote what the work was of.
        assert_eq!(
            too_long.said().json(),
            r#"{"id":"pace.work.too_long","arguments":{"after":31536000,"longest":43200,"reason":null}}"#
        );
        let names = [
            GivenUpKind::Refused,
            GivenUpKind::Spent,
            GivenUpKind::TooLong,
        ]
        .map(GivenUpKind::name);
        assert_eq!(names, ["refused", "spent", "too_long"]);
    }

    #[test]
    fn a_request_whose_own_tries_are_none_is_still_judged_by_its_answer() {
        let retry = Retry {
            timed_out: true,
            ..Retry::NEVER
        };
        let timed_out = unanswered(UnansweredKind::TimedOut);
        let failure = Failure::answered("slow", &timed_out, &retry, &[]);
        assert!(failure.passes());
        assert_eq!(failure.named(), None);
    }
}
