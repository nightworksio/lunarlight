//! What came of one try: what a subscriber answered, and what is made of
//! it.

use lunarlight_http::{HttpError, Response};
use lunarlight_pace::{Retry, WorkError};
use lunarlight_withheld::Quoted;

/// The most bytes of an answer's body that are read. A longer one is not
/// kept, and its status is judged all the same.
pub(crate) const MOST_READ: usize = 16 * 1024;

/// The most characters of an answer's body a record keeps.
const MOST_KEPT: usize = 512;

/// What came of one try.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Answered {
    /// The status it was answered with, where it was.
    pub(crate) status: Option<u16>,
    /// How the body of the answer begins, where it had one that was read.
    pub(crate) answer: Option<Quoted>,
    /// Why it was not taken, where it was not.
    pub(crate) failed: Option<Failed>,
}

/// Why a subscriber did not take a delivery.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Failed {
    /// Whether it is tried again, and after what wait.
    pub(crate) failure: WorkError,
    /// Whether the subscriber itself is down, or asks for a pause, so that
    /// nothing else would be taken either.
    pub(crate) down: bool,
    /// Whether it asked to be sent nothing more.
    pub(crate) gone: bool,
}

impl Failed {
    /// One delivery that no try would have taken.
    const fn refused(failure: WorkError) -> Self {
        Self {
            failure,
            down: false,
            gone: false,
        }
    }
}

impl Answered {
    /// A delivery that was not sent, and would not be on another try, for
    /// `why`.
    pub(crate) fn unsent(why: &str) -> Self {
        Self {
            status: None,
            answer: None,
            failed: Some(Failed::refused(WorkError::never(why))),
        }
    }

    /// What is made of `answer`.
    ///
    /// A status of 2xx is taken. Any other is a failure that is tried
    /// again, as Standard Webhooks asks: a subscriber answers `404` while it
    /// deploys as well. `410` alone says never, and a redirect is not
    /// followed. A wait its `Retry-After` names is kept, whatever the
    /// status.
    ///
    /// The words of a failure name neither the address, which may hold a
    /// token, nor anything the subscriber said.
    pub(crate) fn of(answer: Result<Response, HttpError>) -> Self {
        let failed = match &answer {
            Ok(response) => refusal(response.status, &answer),
            Err(error) => {
                let kind = error.unanswered();
                let said = format!("it was not answered: {}", kind.name());
                Some(if kind.refused_before_sending() {
                    Failed::refused(WorkError::never(said))
                } else {
                    Failed {
                        failure: WorkError::again(said),
                        down: true,
                        gone: false,
                    }
                })
            }
        };
        let response = answer.ok();
        Self {
            status: response.as_ref().map(|response| response.status),
            answer: response.and_then(|response| begun(&response.body?)),
            failed,
        }
    }
}

/// Why `answer`, which has the status `status`, is no yes, where it is not.
fn refusal(status: u16, answer: &Result<Response, HttpError>) -> Option<Failed> {
    if matches!(status, 200..=299) {
        return None;
    }
    let said = format!("it was answered {status}");
    let gone = status == 410;
    let failure = if gone {
        WorkError::never(said)
    } else {
        // Whether a request is sent again is judged otherwise than whether
        // a webhook is, so the wait alone is taken of it: the one the answer
        // names, on whatever status, or the one a rate limit's fields do.
        let named = answer
            .as_ref()
            .ok()
            .and_then(Response::retry_after)
            .or_else(|| WorkError::answered("", answer, &Retry::STANDARD, &[]).named());
        match named {
            Some(wait) => WorkError::after(said, wait),
            None => WorkError::again(said),
        }
    };
    Some(Failed {
        failure,
        down: status >= 500 || matches!(status, 408 | 429),
        gone,
    })
}

/// How `body` begins, with every credential in it withheld and no NUL,
/// which Postgres keeps in no text.
fn begun(body: &[u8]) -> Option<Quoted> {
    let text = String::from_utf8_lossy(body).replace('\0', "\u{fffd}");
    Quoted::of(&text, MOST_KEPT)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use lunarlight_http::{Headers, UnansweredKind};
    use lunarlight_secret::SecretText;

    use super::*;

    fn answer(status: u16, headers: &[(&str, &str)], body: &str) -> Answered {
        let headers = Headers::received(headers.iter().copied());
        Answered::of(Ok(Response::new(status, headers, body)))
    }

    /// The kind of the failure of an answer of `status`, whether the
    /// subscriber is down, and whether it is gone.
    fn failed(status: u16) -> (&'static str, bool, bool) {
        let failed = answer(status, &[], "").failed.unwrap();
        assert_eq!(failed.failure.reason(), format!("it was answered {status}"));
        (failed.failure.kind(), failed.down, failed.gone)
    }

    #[test]
    fn an_answer_of_2xx_is_taken() {
        for status in [200, 202, 204, 299] {
            let taken = answer(status, &[], "thanks");
            assert_eq!((taken.status, &taken.failed), (Some(status), &None));
            assert_eq!(taken.answer.unwrap().as_str(), "thanks");
        }
    }

    #[test]
    fn any_other_answer_is_tried_again_but_the_one_that_says_never() {
        for status in [199, 300, 302, 400, 404, 409, 411, 499] {
            assert_eq!(failed(status), ("again", false, false), "{status}");
        }
        for status in [408, 429, 500, 501, 503] {
            assert_eq!(failed(status), ("again", true, false), "{status}");
        }
        assert_eq!(failed(410), ("never", false, true));
    }

    #[test]
    fn a_wait_the_answer_names_is_kept() {
        for status in [404, 408, 409, 429, 501, 503] {
            let busy = answer(status, &[("Retry-After", "120")], "");
            let failure = busy.failed.unwrap().failure;
            assert_eq!(failure.named(), Some(Duration::from_mins(2)), "{status}");
            assert_eq!(failure.reason(), format!("it was answered {status}"));
        }
        let limited = answer(429, &[("RateLimit-Reset", "60")], "");
        let failure = limited.failed.unwrap().failure;
        assert_eq!(failure.named(), Some(Duration::from_mins(1)));
    }

    #[test]
    fn a_request_nobody_answered_names_no_address() {
        let failed = |kind| {
            let url = SecretText::from("https://hooks.out-there/T0/hunter2");
            let error = HttpError::new(kind, &url, "hunter2 said no");
            let unanswered = Answered::of(Err(error));
            assert_eq!((unanswered.status, unanswered.answer), (None, None));
            let failed = unanswered.failed.unwrap();
            let said = format!("it was not answered: {}", kind.name());
            assert_eq!(failed.failure.reason(), said);
            (failed.failure.kind(), failed.down, failed.gone)
        };
        for kind in [
            UnansweredKind::Unconnected,
            UnansweredKind::Broken,
            UnansweredKind::TimedOut,
        ] {
            assert_eq!(failed(kind), ("again", true, false));
        }
        for kind in [UnansweredKind::Unsendable, UnansweredKind::Refused] {
            assert_eq!(failed(kind), ("never", false, false));
        }
    }

    #[test]
    fn an_answer_is_kept_in_part_and_its_credentials_are_not() {
        let kept = |body: &str| answer(200, &[], body).answer;
        assert_eq!(kept(""), None);
        let long = kept(&"é".repeat(600)).unwrap();
        assert_eq!(long.as_str().chars().count(), 512);
        let told = kept("password=hunter2").unwrap();
        assert!(!told.as_str().contains("hunter2"), "{told:?}");
        assert_eq!(kept("a\0b").unwrap().as_str(), "a\u{fffd}b");
        let headers = Headers::new();
        let cut = Response::new(200, headers, vec![b'a'; 20]).within(10);
        let cut = Answered::of(Ok(cut));
        assert_eq!(
            (cut.status, cut.answer, cut.failed),
            (Some(200), None, None)
        );
    }

    #[test]
    fn what_could_not_be_sent_is_given_up() {
        let unsent = Answered::unsent("no key");
        let failed = unsent.failed.unwrap();
        assert_eq!(
            (failed.failure.kind(), failed.down, failed.gone),
            ("never", false, false)
        );
        assert_eq!(failed.failure.reason(), "no key");
    }
}
