//! Why there is no answer: the command's codes, each with an exit code of
//! its own, and the problem an engine's error is told as.

use std::time::Duration;

use lunarlight_http::UnansweredKind;
use lunarlight_problem::{Code, Explain, Problem};
use lunarlight_said::Sentence;
use serde_json::Value;

use crate::messages;

lunarlight_problem::codes! {
    index: "https://github.com/nightworksio/lunarlight/blob/main/crates/lunarlight-ask/README.md",
    ASK_FAILED = {
        status: 500,
        exit: 1,
        title: "The command could not do its own part",
        docs: "The answer could not be written, or no client could be set up.",
    },
    ASK_USAGE = {
        status: 400,
        exit: 2,
        title: "The question cannot be asked as it is written",
        docs: "Nothing was asked of any service. `lunarlight-ask --help` lists the questions.",
    },
    ASK_MISSING = {
        status: 404,
        exit: 3,
        title: "What was asked for is not there",
        docs: "It is not there, or the credential may not see it.",
    },
    ASK_REFUSED = {
        status: 401,
        exit: 4,
        title: "The service refuses the credential",
        docs: "It asks for one that was not given, or refuses the one that was.",
    },
    ASK_LIMITED = {
        status: 429,
        exit: 5,
        title: "The service's rate limit was reached",
        docs: "Wait for `retry_after` seconds where it is there, then ask again.",
    },
    ASK_KEPT_IN = {
        status: 403,
        exit: 6,
        title: "The request may not lead there",
        docs: "Name a host of your own with `--inside`.",
    },
    ASK_UNREACHED = {
        status: 503,
        exit: 7,
        title: "The service did not answer",
        docs: "It could not be reached, broke off, or says it cannot answer now.",
    },
    ASK_LATE = {
        status: 504,
        exit: 8,
        title: "The answer did not come in time",
        docs: "Give the question longer with `--timeout`, or ask for less.",
    },
    ASK_TOO_LONG = {
        status: 502,
        exit: 9,
        title: "The service answered more than is read",
        docs: "Raise `--most` where the question takes it.",
    },
    ASK_UNREADABLE = {
        status: 502,
        exit: 10,
        title: "The service's answer cannot be read",
        docs: "Check that the API is the service's, then try again later.",
    },
}

/// The question is not one the command can ask, for the reason `what`,
/// which quotes no argument: one may be a credential in the wrong place.
pub(super) fn usage(what: &Sentence<'_>) -> Problem {
    Problem::saying(
        ASK_USAGE,
        what,
        &messages::explained_usage_means(),
        &messages::explained_usage_todo(),
    )
}

/// What `what` names is not there.
pub(super) fn missing(what: &Sentence<'_>) -> Problem {
    Problem::saying(
        ASK_MISSING,
        what,
        &messages::explained_missing_means(),
        &messages::explained_missing_todo(),
    )
}

/// The question took longer than it was given.
pub(super) fn late() -> Problem {
    Problem::saying(
        ASK_LATE,
        &messages::explained_late_what(),
        &messages::explained_late_means(),
        &messages::explained_late_todo(),
    )
}

/// The command's own part failed, as `why` says: what the machine said is
/// in its own words, and kept as the detail.
pub(super) fn failed(what: &Sentence<'_>, why: &std::io::Error) -> Problem {
    Problem::saying(
        ASK_FAILED,
        what,
        &messages::explained_failed_means(),
        &messages::explained_failed_todo(),
    )
    .with_detail(&why.to_string())
}

/// A request that was not sent, as it would have led where the policy lets
/// none go: the detail is what the policy's own problem said.
fn kept_in(why: Option<&str>) -> Problem {
    Problem::saying(
        ASK_KEPT_IN,
        &messages::explained_kept_in_what(),
        &messages::explained_kept_in_means(),
        &messages::explained_kept_in_todo(),
    )
    .with_detail(why.unwrap_or_default())
}

/// The code of a request nothing answered.
pub(super) const fn unanswered(kind: UnansweredKind) -> Code {
    match kind {
        UnansweredKind::Unsendable => ASK_USAGE,
        UnansweredKind::Refused => ASK_KEPT_IN,
        UnansweredKind::TimedOut => ASK_LATE,
        _ => ASK_UNREACHED,
    }
}

/// The code of an answer that is none to what was asked, by its `status`.
pub(super) const fn answered(status: Option<u16>) -> Code {
    match status {
        Some(401 | 403) => ASK_REFUSED,
        Some(429) => ASK_LIMITED,
        Some(500..) => ASK_UNREACHED,
        _ => ASK_UNREADABLE,
    }
}

/// An error of an engine: it explains itself, and has one word for what
/// went wrong, the same in every language.
pub(super) trait Refusal: Explain {
    /// The word.
    fn word(&self) -> &'static str;
}

impl Refusal for lunarlight_egress::NotAHost {
    fn word(&self) -> &'static str {
        self.kind()
    }
}

impl Refusal for lunarlight_forge::Error {
    fn word(&self) -> &'static str {
        self.kind()
    }
}

impl Refusal for lunarlight_oci::Error {
    fn word(&self) -> &'static str {
        self.kind()
    }
}

impl Refusal for lunarlight_registry::Error {
    fn word(&self) -> &'static str {
        self.kind()
    }
}

impl Refusal for lunarlight_version::Error {
    fn word(&self) -> &'static str {
        self.kind()
    }
}

impl Refusal for lunarlight_version::BuildFormError {
    fn word(&self) -> &'static str {
        self.kind()
    }
}

/// An engine's `error` of what the caller wrote, before anything was asked.
pub(super) fn unasked(error: &impl Refusal) -> Problem {
    refused(error, ASK_USAGE, None)
}

/// An engine's `error` as the problem `code`, with the engine's word for it
/// and the `status` the service answered with.
pub(super) fn refused(error: &impl Refusal, code: Code, status: Option<u16>) -> Problem {
    let explained = error.explain(code);
    let problem = if code == ASK_KEPT_IN {
        kept_in(explained.detail())
    } else {
        explained
    };
    let problem = member(problem, "kind", &Value::from(error.word()));
    match status {
        Some(status) => member(problem, "answered", &Value::from(status)),
        None => problem,
    }
}

/// `problem`, saying when to ask again where the service said.
pub(super) fn waiting(problem: Problem, wait: Option<Duration>) -> Problem {
    match wait {
        Some(wait) => problem.with_retry_after(wait),
        None => problem,
    }
}

/// `problem` with what was said of it, which its document leaves out: it is
/// read here by whoever runs the command.
pub(super) fn saying(problem: Problem) -> Problem {
    match problem.detail().map(str::to_owned) {
        Some(said) => member(problem, "said", &Value::from(said)),
        None => problem,
    }
}

/// `problem` with the member `name`, or as it was where it takes none.
fn member(mut problem: Problem, name: &str, value: &Value) -> Problem {
    // A member it does not take leaves it as it was, and it is answered
    // with all the same.
    let _ = problem.try_member(name, &value.to_string());
    problem
}
