//! Why a piece of work was not done, and whether trying again may do it:
//! what a queue's handler and a workflow's step each answer, so that
//! whatever tries work again reads one failure alike.

use std::fmt;
use std::time::Duration;

use lunarlight_http::{HttpError, Response};
use lunarlight_said::Message;
use lunarlight_withheld::Quoted;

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
pub struct WorkError {
    reason: Quoted,
    again: Again,
}

impl WorkError {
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
}

/// Why a piece of work is tried no more, as [`Tries::decide`](crate::Tries::decide) says.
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
    /// Work given up as `kind` says, in the words `said`.
    pub(crate) fn new(kind: GivenUpKind, said: Message<'_>) -> Self {
        let said = said.into_owned();
        Self { kind, said }
    }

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

impl WorkError {
    fn message(&self) -> Message<'_> {
        messages::work_failed(self.reason())
    }
}

lunarlight_said::says!(WorkError);

impl std::error::Error for WorkError {}

#[cfg(test)]
mod tests {
    use lunarlight_http::{Headers, UnansweredKind};
    use lunarlight_secret::SecretText;

    use super::*;

    const SECOND: Duration = Duration::from_secs(1);

    #[test]
    fn each_failure_has_its_kind_and_says_whether_it_passes() {
        let (down, busy, gone) = (
            WorkError::again("down"),
            WorkError::after("busy", SECOND),
            WorkError::never("gone"),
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
        let failure = WorkError::again(said);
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
        let failure = |answer| WorkError::answered("the request failed", &answer, &retry, &[]);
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

    #[test]
    fn each_kind_of_giving_up_has_its_name() {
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
        let failure = WorkError::answered("slow", &timed_out, &retry, &[]);
        assert!(failure.passes());
        assert_eq!(failure.named(), None);
    }
}
