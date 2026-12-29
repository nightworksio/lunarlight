//! Why there is no answer: the command's codes, each with an exit code of
//! its own, and the problem an engine's error is told as.

use std::time::Duration;

use lunarlight_http::UnansweredKind;
use lunarlight_problem::{Code, Explain, Problem};
use serde_json::Value;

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
pub(super) fn usage(what: impl Into<String>) -> Problem {
    Problem::new(
        ASK_USAGE,
        what,
        "Nothing was asked of any service.",
        "Run `lunarlight-ask --help` for the questions and what each takes.",
    )
}

/// `what` is not there.
pub(super) fn missing(what: &str) -> Problem {
    Problem::new(
        ASK_MISSING,
        format!("There is no such {what}, or the credential may not see it."),
        "The service was asked and has nothing to answer with.",
        "Check how it is written. A private one needs a credential, by `--token-env` or `--token-stdin`.",
    )
}

/// The question took longer than it was given.
pub(super) fn late() -> Problem {
    Problem::new(
        ASK_LATE,
        "The answer did not come whole within the time the question has.",
        "What was read by then is left out, as it is not all there is.",
        "Give the question longer with `--timeout`, or ask for less.",
    )
}

/// The command's own part failed, as `why` says.
pub(super) fn failed(what: &str, why: &std::io::Error) -> Problem {
    Problem::new(
        ASK_FAILED,
        what,
        "There is no answer to read.",
        "Check what the detail names on this machine, then ask again.",
    )
    .with_detail(&why.to_string())
}

/// A request that was not sent, as it would have led where the policy lets
/// none go.
fn kept_in(why: Option<&str>) -> Problem {
    Problem::new(
        ASK_KEPT_IN,
        "The request would have led to a host it may not reach.",
        "It was not sent.",
        "Name the host with `--inside` where it is your own, and every other host the service leads to.",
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
