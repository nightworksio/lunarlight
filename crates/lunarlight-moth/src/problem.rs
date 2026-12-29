//! A refusal, a route that cannot be added, a start that failed, a job
//! that was not added or did not run, an event a stream did not take, a
//! file or a redirect that is not made, a request a host cannot hand over, a
//! test's request that was not answered or whose answer is another, and work
//! that failed, explained.

use std::time::Duration;

use lunarlight_problem::{Code, Explain, Problem};
use lunarlight_said::Sentence;

use crate::cors::CorsError;
#[cfg(feature = "sse")]
use crate::events::Unsent;
use crate::explained;
use crate::feature::{FeatureRefusal, MemberRefused};
use crate::file::FileError;
use crate::handover::Unreceived;
#[cfg(feature = "idempotency")]
use crate::idempotency::IdempotencyRefused;
#[cfg(feature = "schedule")]
use crate::jobs::JobError;
use crate::later::{BUSY, Busy};
use crate::messages;
use crate::nonce::NonceUndrawn;
use crate::panics::Panicked;
use crate::proxies::ProxiesError;
use crate::redirect::RedirectError;
use crate::refusal::Refusal;
use crate::router::RouteError;
use crate::start::StartError;
use crate::stream::BodyFault;
use crate::test_host::{Unasked, Unmet};
#[cfg(feature = "audit")]
use lunarlight_audit::AuditError;

/// Each refusal says what of the request was not as the application reads
/// it, and how to send it so that it is; the refusal's own sentence is the
/// detail, which names a parameter and never a value the request wrote.
impl Explain for Refusal {
    fn explain(&self, code: Code) -> Problem {
        let [what, means, todo] = match self {
            Self::NotFound => undone(
                explained::explained_not_found_what(),
                explained::explained_not_found_todo(),
            ),
            Self::MethodNotAllowed { .. } => undone(
                explained::explained_method_not_allowed_what(),
                explained::explained_method_not_allowed_todo(),
            ),
            Self::Parameter { .. } => undone(
                explained::explained_parameter_what(),
                explained::explained_parameter_todo(),
            ),
            Self::Query => undone(
                explained::explained_query_what(),
                explained::explained_query_todo(),
            ),
            Self::Missing { .. } => undone(
                explained::explained_missing_what(),
                explained::explained_missing_todo(),
            ),
            Self::Repeated { .. } => undone(
                explained::explained_repeated_what(),
                explained::explained_repeated_todo(),
            ),
            Self::Unreadable { .. } => undone(
                explained::explained_unreadable_what(),
                explained::explained_unreadable_todo(),
            ),
            Self::Text => undone(
                explained::explained_text_what(),
                explained::explained_text_todo(),
            ),
            Self::Media { .. } => undone(
                explained::explained_media_what(),
                explained::explained_media_todo(),
            ),
            Self::Json { .. } => undone(
                explained::explained_json_what(),
                explained::explained_json_todo(),
            ),
            Self::Unfit { .. } => undone(
                explained::explained_unfit_what(),
                explained::explained_unfit_todo(),
            ),
            Self::TooLarge { .. } | Self::Late | Self::Broken => self.unread(),
            Self::Unwritten => [
                explained::explained_unwritten_what(),
                messages::faulted(),
                explained::explained_unwritten_todo(),
            ],
            // What it says to correct is read by whoever sent the
            // delivery, so it names nothing that was wrong with it.
            #[cfg(feature = "webhook")]
            Self::Unverified { .. } => undone(
                explained::explained_unverified_what(),
                explained::explained_unverified_todo(),
            ),
            Self::Unwired { .. } => [
                explained::explained_unwired_what(),
                messages::faulted(),
                explained::explained_unwired_todo(),
            ],
            Self::Unupgraded | Self::Handshake => self.held(),
            Self::Misdirected | Self::CrossOrigin | Self::Preflight { .. } => self.guarded(),
            #[cfg(feature = "limit")]
            Self::RateLimited { .. } | Self::LimitUnkept { .. } => self.guarded(),
            Self::Feature { refused } => return refused.explain(code),
        };
        let problem = Problem::saying(code, &what, &means, &todo).with_detail(&self.detailed());
        match self.retry_after() {
            Some(seconds) => problem.with_retry_after(Duration::from_secs(seconds)),
            None => problem,
        }
    }
}

/// What a refusal that did nothing says: `what` happened, that nothing was
/// done, and what `todo`.
fn undone(what: Sentence<'static>, todo: Sentence<'static>) -> [Sentence<'static>; 3] {
    [what, messages::undone(), todo]
}

/// `problem`, its document holding each of `members` beside its own. A
/// member the problem does not take, as one longer than it holds, is left
/// out: the refusal is answered all the same.
fn membered(mut problem: Problem, members: &[(&'static str, String)]) -> Problem {
    for (name, value) in members {
        // A member it does not take leaves it as it was.
        let _ = problem.try_member(name, value);
    }
    problem
}

impl Refusal {
    /// What a refusal of a body that was not read whole says happened, what
    /// it means and what to do.
    fn unread(&self) -> [Sentence<'static>; 3] {
        match self {
            Self::Late => undone(
                explained::explained_late_what(),
                explained::explained_late_todo(),
            ),
            Self::Broken => undone(
                explained::explained_broken_what(),
                explained::explained_broken_todo(),
            ),
            _ => undone(
                explained::explained_too_large_what(),
                explained::explained_too_large_todo(),
            ),
        }
    }

    /// What a refusal of a connection says happened, what it means and what
    /// to do.
    fn held(&self) -> [Sentence<'static>; 3] {
        match self {
            Self::Unupgraded => undone(
                explained::explained_unupgraded_what(),
                explained::explained_unupgraded_todo(),
            ),
            _ => undone(
                explained::explained_handshake_what(),
                explained::explained_handshake_todo(),
            ),
        }
    }

    /// What a guard's refusal says happened, what it means and what to do.
    fn guarded(&self) -> [Sentence<'static>; 3] {
        match self {
            Self::Misdirected => undone(
                explained::explained_misdirected_what(),
                explained::explained_misdirected_todo(),
            ),
            Self::CrossOrigin => undone(
                explained::explained_cross_origin_what(),
                explained::explained_cross_origin_todo(),
            ),
            Self::Preflight { .. } => undone(
                explained::explained_preflight_what(),
                explained::explained_preflight_todo(),
            ),
            #[cfg(feature = "limit")]
            Self::RateLimited { .. } => undone(
                explained::explained_rate_limited_what(),
                explained::explained_rate_limited_todo(),
            ),
            #[cfg(feature = "limit")]
            Self::LimitUnkept { .. } => undone(
                explained::explained_limit_unkept_what(),
                explained::explained_limit_unkept_todo(),
            ),
            _ => undone(
                messages::feature_other_what(),
                messages::feature_other_todo(),
            ),
        }
    }
}

/// A policy of CORS that cannot be made is the application's own fault,
/// found as it is built and before it answers anything.
impl Explain for CorsError {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self {
            Self::Credentials => {
                "List the origins whose pages may send their credentials, rather than letting every origin in."
            }
            Self::Origin => {
                "Name each origin as a browser writes one: http or https, a host, and a port where it is not the scheme's own."
            }
        };
        Problem::new(
            code,
            "The application's CORS cannot be set as it is written.",
            "The application is not built, and answers nothing until it is.",
            todo,
        )
        .with_detail(&self.to_string())
    }
}

/// No place left for a request's work says so as its refusal does, and how
/// long to wait is the detail.
impl Explain for Busy {
    fn explain(&self, code: Code) -> Problem {
        let [what, means, todo] = BUSY;
        Problem::new(code, what, means, todo).with_detail(&self.to_string())
    }
}

/// A member a refusal does not take is the feature crate's own fault, found
/// as its refusal is written.
impl Explain for MemberRefused {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self {
            Self::Name => "Name the member by a letter, and then letters, digits and `_`.",
            Self::Reserved => "Name the member by a word a problem document does not write itself.",
            Self::Repeated => "Give the refusal each member once.",
        };
        Problem::new(
            code,
            "A refusal cannot carry the member it was given.",
            "The refusal is as it was, without the member.",
            todo,
        )
        .with_detail(&self.to_string())
    }
}

/// A feature crate's refusal says what its crate says of it, and its
/// sentence, with the component's reason beside it, is the detail.
impl Explain for FeatureRefusal {
    fn explain(&self, code: Code) -> Problem {
        let problem = if let Some([what, means, todo]) = self.sentences() {
            Problem::saying(code, what, means, todo)
        } else {
            let [what, means, todo] = self.explanation();
            Problem::new(code, what, means, todo)
        };
        membered(problem.with_detail(&self.detailed()), self.members())
    }
}

/// A file that is not made explains itself as the refusal a handler
/// answers with it as: the application's fault, in its crate's words.
impl Explain for FileError {
    fn explain(&self, code: Code) -> Problem {
        Refusal::from(*self).explain(code)
    }
}

/// A redirect that is not made explains itself as the refusal a handler
/// answers with it as; its sentence holds nothing of the place.
impl Explain for RedirectError {
    fn explain(&self, code: Code) -> Problem {
        Refusal::from(*self).explain(code)
    }
}

/// A nonce that was not drawn explains itself as the refusal a handler
/// answers with it as.
impl Explain for NonceUndrawn {
    fn explain(&self, code: Code) -> Problem {
        Refusal::from(*self).explain(code)
    }
}

/// A handler that panicked explains itself as the refusal its request is
/// answered with, which says nothing of the panic.
impl Explain for Panicked {
    fn explain(&self, code: Code) -> Problem {
        Refusal::from(*self).explain(code)
    }
}

/// A body that did not go by whole explains itself as the refusal a handler
/// that reads one answers with.
impl Explain for BodyFault {
    fn explain(&self, code: Code) -> Problem {
        Refusal::from(*self).explain(code)
    }
}

/// A request its key was refused for explains itself as the refusal it is.
#[cfg(feature = "idempotency")]
impl Explain for IdempotencyRefused {
    fn explain(&self, code: Code) -> Problem {
        Refusal::from(*self).explain(code)
    }
}

/// A test's request that was not answered is the test's to write again,
/// or the application's to answer at once.
impl Explain for Unasked {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self {
            Self::Waits => {
                "Hand the application ports that answer at once, as a test's fakes do, or run it on a host that waits."
            }
            _ => "Write the part of the request the detail names as a request carries it.",
        };
        Problem::new(
            code,
            "A test's request was not answered.",
            "The application answered nothing, so the test has no answer to check.",
            todo,
        )
        .with_detail(&self.to_string())
    }
}

/// An answer that is not what a test expected names what was expected as
/// its detail, and leaves the answer out: a body is whatever the
/// application wrote, and a problem's detail is one sentence.
impl Explain for Unmet {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "An answer is not what a test expected of it.",
            "The application answered, and its answer is another than the test's check names.",
            "Read the answer the error shows beside what was expected, and change the application or the check.",
        )
        .with_detail(self.expected())
    }
}

/// A request its host cannot hand over is its sender's to write again; what
/// was wrong is the detail, which quotes none of it.
impl Explain for Unreceived {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "The request cannot be handed to the application.",
            "The application did not see it, and nothing was done.",
            "Send the request with a method, an address and headers as HTTP writes them.",
        )
        .with_detail(&self.to_string())
    }
}

/// Proxies that cannot be trusted as they are named are the application's
/// setup to mend, found before a host serves it.
impl Explain for ProxiesError {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "The proxies in front of the application cannot be trusted as they are named.",
            "The application is not served, as every client would be taken for another.",
            "Name each proxy that stands in front by its address or its network, and no more than those.",
        )
        .with_detail(&self.to_string())
    }
}

/// A route that cannot be added is the application's own fault, found as
/// it is built and before it answers anything.
impl Explain for RouteError {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self {
            Self::Template { .. } => {
                "Write the route's template as a path template: the detail says what is wrong with it."
            }
            Self::Repeated { .. } => {
                "Route the method to one of the two templates alone, or tell them apart by their text."
            }
            Self::FallbackRepeated => "Answer every path no route matches with one handler.",
            Self::FallbackGrouped => {
                "Add the fallback to the application, beside its groups and not inside one."
            }
            Self::Streamed { .. } => {
                "Add the route beside the group whose answers are given again, and not inside it."
            }
        };
        Problem::new(
            code,
            "A route of the application cannot be added.",
            "The application is not built, and answers nothing until it is.",
            todo,
        )
        .with_detail(&self.to_string())
    }
}

/// A start that failed is the application's or its host's: the step's own
/// error is in the detail, withheld as every problem's detail is, since it
/// may quote what the step connected to.
impl Explain for StartError {
    fn explain(&self, code: Code) -> Problem {
        let (todo, detail) = match self {
            Self::Unwired { .. } => (
                "Give each route the detail names what its handler takes, as the application is built.",
                self.to_string(),
            ),
            Self::Unrun { .. } => (
                "Serve it on a host that runs what the detail names, or build it without that for this one.",
                self.to_string(),
            ),
            Self::Unnamed { .. } => (
                "Name the refusal in the contract, once the application says whom it admits first.",
                self.to_string(),
            ),
            Self::Unlistened { .. } => (
                "Say where the application listens, so that the origin of each connection is checked, or say that any origin may open them.",
                self.to_string(),
            ),
            Self::Failed { fault, .. } => (
                "Mend what the step that failed needs, as the detail says, and start it again.",
                format!("{self}: {fault}"),
            ),
        };
        Problem::new(
            code,
            "The application did not start.",
            "It serves no request until a start of it succeeds.",
            todo,
        )
        .with_detail(&detail)
    }
}

/// An entry that does not fit is the caller's to write within the log's
/// bounds; one the host's clock or random bytes, or its store, kept from
/// the log is theirs; and a log that holds what it does not write, its
/// store's or another writer's. The detail names a field and a bound, and
/// never what an entry held.
#[cfg(feature = "audit")]
impl Explain for AuditError {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self {
            Self::Empty { .. } | Self::TooLong { .. } | Self::Control { .. } => (
                "An audit entry does not fit the log.",
                "Nothing was written to the log.",
                "Write the entry within the log's bounds, as the detail says.",
            ),
            Self::Clock | Self::Undrawn { .. } => (
                "An audit entry could not be given its key.",
                "Nothing was written to the log.",
                "Mend the host's clock or its source of random bytes, as the detail says.",
            ),
            Self::Store { .. } => (
                "The audit log's store failed.",
                "An entry being written may be kept or not; reading the log tells.",
                "Mend the store, as the detail says, and try again.",
            ),
            Self::Taken => (
                "An audit entry's key holds an entry already.",
                "The entry kept there is kept as it is, and this one was not written.",
                "Write the entry again, under a key of its own.",
            ),
            Self::Unreadable { .. } => (
                "The audit log holds what it does not write.",
                "The log was not read.",
                "Find what wrote under the log's prefix, as the detail says, and move it.",
            ),
        };
        Problem::new(code, what, means, todo).with_detail(&self.to_string())
    }
}

/// A job that was not added is the application's fault, found as it is
/// built; one that is unknown, its host's; one that failed, its own, whose
/// error is in the detail, withheld as every problem's detail is.
#[cfg(feature = "schedule")]
impl Explain for JobError {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo, detail) = match self {
            Self::Repeated { .. } => (
                "A job of the application cannot be added.",
                "The application is not built, and runs nothing until it is.",
                "Give each of the application's jobs a name of its own.",
                self.to_string(),
            ),
            Self::Unknown { .. } => (
                "A job the host fired is not the application's.",
                "Nothing was run.",
                "Fire the jobs by the names the application's jobs give.",
                self.to_string(),
            ),
            Self::Failed { fault, .. } => (
                "A job of the application failed.",
                "Its work for the instant it was due at may be done in part.",
                "Mend what the job needs, as the detail says.",
                format!("{self}: {fault}"),
            ),
        };
        Problem::new(code, what, means, todo).with_detail(&detail)
    }
}

/// An event a stream did not take: one too long is the publisher's to
/// write shorter, and one sent to a stream that is full or whose client
/// went, its to send later or not at all.
#[cfg(feature = "sse")]
impl Explain for Unsent {
    fn explain(&self, code: Code) -> Problem {
        let (means, todo) = match self {
            Self::Full => (
                "Nothing was published; the stream's client has yet to read the events before it.",
                "Wait for room with `Publisher::send`, or send the event again later.",
            ),
            Self::Gone => (
                "Nothing was published, and nothing more will be: the stream ended.",
                "Stop publishing to the stream; its client reads what it missed once it connects again, after its Last-Event-ID.",
            ),
            Self::TooLong { .. } => (
                "Nothing was published.",
                "Write the event in fewer bytes, or send it in pieces.",
            ),
        };
        Problem::new(
            code,
            "An event was not published to its stream.",
            means,
            todo,
        )
        .with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests;
