//! A refusal, a route that cannot be added, a start that failed, a job
//! that was not added or did not run, an event a stream did not take, a
//! file or a redirect that is not made, a test's request that was not
//! answered or whose answer is another, and work that failed, explained.

use std::time::Duration;

use lunarlight_problem::{Code, Explain, Problem};

#[cfg(feature = "audit")]
use crate::audit::AuditError;
use crate::cors::CorsError;
#[cfg(feature = "sse")]
use crate::events::Unsent;
use crate::feature::FeatureRefusal;
use crate::file::FileError;
#[cfg(feature = "idempotency")]
use crate::idempotency::IdempotencyRefused;
#[cfg(feature = "schedule")]
use crate::jobs::JobError;
use crate::nonce::NonceUndrawn;
use crate::panics::Panicked;
use crate::proxies::ProxiesError;
use crate::redirect::RedirectError;
use crate::refusal::Refusal;
use crate::router::RouteError;
use crate::start::StartError;
use crate::stream::BodyFault;
use crate::test_host::{Unasked, Unmet};

/// What it means that a request was refused: nothing it asked for was
/// done.
const UNDONE: &str = "The request was not acted on.";

/// What it means that a request was refused for a fault of the
/// application's: nothing was done, and sending it again changes nothing.
const FAULTED: &str = "The request was not acted on: the fault is the application's.";

/// Each refusal says what of the request was not as the application reads
/// it, and how to send it so that it is; the refusal's own sentence is the
/// detail, which names a parameter and never a value the request wrote.
impl Explain for Refusal {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self {
            Self::NotFound => (
                "Nothing is found at the request's path.",
                UNDONE,
                "Check the path against the routes the application answers.",
            ),
            Self::MethodNotAllowed { .. } => (
                "The request's method is not answered at its path.",
                UNDONE,
                "Send it with one of the methods the answer's Allow names.",
            ),
            Self::Parameter { .. } => (
                "A value in the request's path does not decode to text.",
                UNDONE,
                "Write each value of the path in UTF-8, with each `%` the start of an escape.",
            ),
            Self::Query => (
                "The request's query cannot be read as a form.",
                UNDONE,
                "Write the query as a form writes one: each name and value in UTF-8, with each `%` the start of an escape, and no more fields than the application reads.",
            ),
            Self::Missing { .. } => (
                "The request's query lacks a value the application needs.",
                UNDONE,
                "Send the query with the value the detail names.",
            ),
            Self::Repeated { .. } => (
                "The request's query gives a value more than once where the application reads one.",
                UNDONE,
                "Send the name the detail names once.",
            ),
            Self::Unreadable { .. } => (
                "A value of the request is not one the application reads.",
                UNDONE,
                "Send the value the detail names in the form the application reads it in.",
            ),
            Self::Text => (
                "The request's body is not text.",
                UNDONE,
                "Send the body as UTF-8 text.",
            ),
            Self::Media { .. } => (
                "The request's body is not said to be of the type the application reads.",
                UNDONE,
                "Send the body with the one Content-Type the detail names.",
            ),
            Self::Json { .. } => (
                "The request's body is not JSON the application reads.",
                UNDONE,
                "Send the body as one JSON document, each member of an object named once, within the bounds the detail names.",
            ),
            Self::Unfit { .. } => (
                "The request's JSON is not the document the application reads.",
                UNDONE,
                "Send the document the route reads: the detail says where the one sent first differs from it.",
            ),
            Self::TooLarge { .. } | Self::Late | Self::Broken => self.unread(),
            Self::Unwritten => (
                "The application's answer could not be written.",
                FAULTED,
                "Report it to whoever runs the application: a handler answered with a value that cannot be written as JSON.",
            ),
            // What it says to correct is read by whoever sent the
            // delivery, so it names nothing that was wrong with it.
            #[cfg(feature = "webhook")]
            Self::Unverified { .. } => (
                "A webhook delivery was refused.",
                UNDONE,
                "If the vendor sent it, have whoever runs the application check the webhook's keys and its store of deliveries.",
            ),
            Self::Unwired { .. } => (
                "The application asked for what nothing in it gives.",
                FAULTED,
                "Report it to whoever runs the application: a handler takes what its extractor does not say it needs, or the application was not started.",
            ),
            Self::Unupgraded | Self::Handshake => self.held(),
            Self::Misdirected | Self::CrossOrigin | Self::Preflight { .. } => self.guarded(),
            #[cfg(feature = "limit")]
            Self::RateLimited { .. } | Self::LimitUnkept { .. } => self.guarded(),
            Self::Feature { refused } => {
                let [what, means, todo] = refused.explanation();
                (what, means, todo)
            }
        };
        let problem = Problem::new(code, what, means, todo).with_detail(&self.detailed());
        let problem = match self.retry_after() {
            Some(seconds) => problem.with_retry_after(Duration::from_secs(seconds)),
            None => problem,
        };
        membered(problem, self.members())
    }
}

/// `problem`, its document holding each of `members` beside its own. A
/// member the problem does not take, as one longer than it holds, is left
/// out: the refusal is answered all the same.
fn membered(problem: Problem, members: &[(&'static str, String)]) -> Problem {
    members.iter().fold(problem, |problem, (name, value)| {
        let with = problem.clone().with_member(name, value);
        with.unwrap_or(problem)
    })
}

impl Refusal {
    /// What a refusal of a body that was not read whole says happened, what
    /// it means and what to do.
    fn unread(&self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::Late => (
                "The request's body did not arrive in time.",
                UNDONE,
                "Send the request again, over a connection that carries its body sooner, or with a shorter body.",
            ),
            Self::Broken => (
                "The request's body broke off before its end.",
                UNDONE,
                "Send the request again, with its whole body.",
            ),
            _ => (
                "The request's body is longer than the application reads.",
                UNDONE,
                "Send a shorter body: the detail says how long one may be.",
            ),
        }
    }

    /// What a refusal of a connection says happened, what it means and what
    /// to do.
    fn held(&self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::Unupgraded => (
                "The request asks for no WebSocket the route speaks.",
                UNDONE,
                "Open it as a WebSocket of version 13, as the answer's Upgrade and Sec-WebSocket-Version say.",
            ),
            _ => (
                "The request's WebSocket handshake is not one RFC 6455 writes.",
                UNDONE,
                "Open it with a Connection that names the upgrade and one Sec-WebSocket-Key of sixteen random bytes in base64, as a WebSocket client does.",
            ),
        }
    }

    /// What a guard's refusal says happened, what it means and what to do.
    fn guarded(&self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::Misdirected => (
                "The request was sent to a host the application does not answer as.",
                UNDONE,
                "Send it to the application at one of its own names.",
            ),
            Self::CrossOrigin => (
                "The request was sent from a page of another origin.",
                UNDONE,
                "Send it from the application's own pages, or from an origin it lets in.",
            ),
            Self::Preflight { .. } => (
                "A browser asked to send a request the application does not let in.",
                UNDONE,
                "Send it from an origin, with a method and headers, the application lets in.",
            ),
            #[cfg(feature = "limit")]
            Self::RateLimited { .. } => (
                "The request is past a rate limit of the application's.",
                UNDONE,
                "Send it again later, once the wait the answer's Retry-After names, where it names one, has passed.",
            ),
            #[cfg(feature = "limit")]
            Self::LimitUnkept { .. } => (
                "The application could not count the request against its rate limits.",
                UNDONE,
                "Send it again later; if it goes on, have whoever runs the application check the store of its rate limits.",
            ),
            _ => (
                "The request was refused.",
                UNDONE,
                "Send the request as the application reads it.",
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

/// A feature crate's refusal says what its crate says of it, and its
/// sentence, with the component's reason beside it, is the detail.
impl Explain for FeatureRefusal {
    fn explain(&self, code: Code) -> Problem {
        let [what, means, todo] = self.explanation();
        let problem = Problem::new(code, what, means, todo).with_detail(&self.detailed());
        membered(problem, self.members())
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
