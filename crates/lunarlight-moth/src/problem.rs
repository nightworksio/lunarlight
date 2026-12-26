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
use crate::failure::Failure;
use crate::feature::FeatureRefusal;
use crate::file::FileError;
#[cfg(feature = "schedule")]
use crate::jobs::JobError;
use crate::redirect::RedirectError;
use crate::refusal::Refusal;
use crate::router::RouteError;
use crate::start::StartError;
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

/// A piece of work that failed, by whether trying again may do it; its
/// reason is the detail.
impl Explain for Failure {
    fn explain(&self, code: Code) -> Problem {
        let means = if self.passes() {
            "It is tried again after its wait, and given up after its last try."
        } else {
            "It is given up at once, as trying again would only fail again."
        };
        let said = [
            "A piece of work was not done.",
            means,
            "Read why in the detail, and mend what the work needs.",
        ];
        Problem::of(code, said, self)
    }
}

#[cfg(test)]
mod tests {
    use http::Method;
    use lunarlight_http::TemplateError;

    use super::*;
    use crate::wiring::{Need, Unwired};

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        REFUSED = "ACME-1" { status: 400, title: "Refused", docs: "See the detail." }
    }

    #[cfg(feature = "audit")]
    #[test]
    fn an_audit_error_says_whose_it_is_and_names_no_field_s_value() {
        use crate::audit::{AuditError, Field};
        use lunarlight_store::StoreError;
        let what = |error: AuditError| error.explain(REFUSED).what().to_owned();
        assert_eq!(
            what(AuditError::TooLong {
                field: Field::Actor,
                most: 256
            }),
            "An audit entry does not fit the log."
        );
        assert_eq!(
            what(AuditError::Clock),
            "An audit entry could not be given its key."
        );
        assert_eq!(
            what(AuditError::Store {
                fault: StoreError::unavailable("down")
            }),
            "The audit log's store failed."
        );
        assert_eq!(
            what(AuditError::Taken),
            "An audit entry's key holds an entry already."
        );
        let unreadable = AuditError::Unreadable {
            entry: "x".to_owned(),
        }
        .explain(REFUSED);
        assert_eq!(
            unreadable.what(),
            "The audit log holds what it does not write."
        );
        assert_eq!(
            unreadable.detail(),
            Some("the audit log holds no entry it can read at `x`")
        );
    }

    #[test]
    fn work_that_failed_says_whether_it_is_tried_again_with_its_reason_as_the_detail() {
        let again = Failure::again("the service is down").explain(REFUSED);
        assert_eq!(again.what(), "A piece of work was not done.");
        let means = again.means();
        assert!(means.starts_with("It is tried again"), "{means}");
        assert_eq!(again.detail(), Some("the service is down"));
        let never = Failure::never("the account is gone").explain(REFUSED);
        let means = never.means();
        assert!(means.starts_with("It is given up at once"), "{means}");
        assert_eq!(never.detail(), Some("the account is gone"));
    }

    #[test]
    fn a_body_not_read_whole_is_sent_again_and_one_too_long_shorter() {
        for (refusal, what, todo) in [
            (
                Refusal::Late,
                "The request's body did not arrive in time.",
                "Send the request again, over",
            ),
            (
                Refusal::Broken,
                "The request's body broke off before its end.",
                "Send the request again, with its whole body.",
            ),
            (
                Refusal::TooLarge { most: 1 },
                "The request's body is longer than the application reads.",
                "Send a shorter body",
            ),
        ] {
            let explained = refusal.explain(REFUSED);
            assert_eq!(explained.what(), what);
            assert_eq!(explained.means(), UNDONE);
            assert!(explained.todo().starts_with(todo), "{}", explained.todo());
            assert_eq!(explained.detail(), Some(refusal.to_string().as_str()));
        }
    }

    #[test]
    fn a_guards_refusal_explains_itself_and_a_rate_limits_names_its_wait() {
        let misdirected = Refusal::Misdirected.explain(REFUSED);
        assert!(
            misdirected
                .what()
                .starts_with("The request was sent to a host")
        );
        assert_eq!(misdirected.retry_after(), None);
        let crossed = Refusal::CrossOrigin.explain(REFUSED);
        assert!(
            crossed
                .what()
                .starts_with("The request was sent from a page")
        );
        let preflight = Refusal::Preflight {
            refused: crate::CorsRefused::Origin,
        }
        .explain(REFUSED);
        assert!(preflight.what().starts_with("A browser asked"));
        assert_eq!(
            preflight.detail(),
            Some(
                "the request's preflight asks for what the application does not let in (origin: its origin is not one the application lets in)"
            )
        );
        assert_eq!(Refusal::NotFound.guarded().0, "The request was refused.");
    }

    #[cfg(feature = "limit")]
    #[test]
    fn a_rate_limits_refusal_names_its_wait_and_a_store_that_failed_none() {
        let limited = Refusal::RateLimited {
            limit: Some("sign-in".to_owned()),
            wait: Some(Duration::from_millis(1500)),
        }
        .explain(REFUSED);
        assert!(
            limited
                .what()
                .starts_with("The request is past a rate limit")
        );
        assert_eq!(limited.retry_after(), Some(Duration::from_secs(2)));
        let unkept = Refusal::LimitUnkept {
            fault: lunarlight_store::StoreError::unavailable("down").into(),
        }
        .explain(REFUSED);
        assert!(unkept.what().starts_with("The application could not count"));
        assert_eq!(unkept.retry_after(), None);
    }

    #[cfg(feature = "sse")]
    #[test]
    fn an_event_not_published_says_what_its_publisher_does_next() {
        for (unsent, todo) in [
            (Unsent::Full, "Wait for room"),
            (Unsent::Gone, "Stop publishing"),
            (Unsent::TooLong { most: 8 }, "Write the event"),
        ] {
            let problem = unsent.explain(REFUSED);
            assert_eq!(problem.what(), "An event was not published to its stream.");
            assert!(problem.todo().starts_with(todo), "{}", problem.todo());
            assert_eq!(problem.detail(), Some(unsent.to_string().as_str()));
        }
    }

    #[test]
    fn a_cors_that_cannot_be_set_says_what_to_name() {
        for (error, todo) in [
            (CorsError::Origin, "Name each origin"),
            (CorsError::Credentials, "List the origins"),
        ] {
            let problem = error.explain(REFUSED);
            assert!(problem.todo().starts_with(todo), "{}", problem.todo());
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
    }

    #[test]
    fn each_refusal_explains_itself_with_its_own_sentence_as_the_detail() {
        let name = || "id".to_owned();
        for (refusal, what, means) in [
            (Refusal::NotFound, "Nothing is found", UNDONE),
            (
                Refusal::MethodNotAllowed {
                    allowed: vec![Method::GET],
                },
                "The request's method",
                UNDONE,
            ),
            (
                Refusal::Parameter { name: name() },
                "A value in the request's path",
                UNDONE,
            ),
            (Refusal::Query, "The request's query cannot", UNDONE),
            (
                Refusal::Missing { name: name() },
                "The request's query lacks",
                UNDONE,
            ),
            (
                Refusal::Repeated { name: name() },
                "The request's query gives",
                UNDONE,
            ),
            (
                Refusal::Unreadable { name: name() },
                "A value of the request",
                UNDONE,
            ),
            (Refusal::Text, "The request's body is not text", UNDONE),
            (
                Refusal::Media {
                    expected: "application/json",
                },
                "The request's body is not said",
                UNDONE,
            ),
            (
                Refusal::Json {
                    fault: lunarlight_json::Error::new(lunarlight_json::Kind::End, "", 0),
                },
                "The request's body is not JSON",
                UNDONE,
            ),
            (
                Refusal::Unfit { line: 1, column: 1 },
                "The request's JSON",
                UNDONE,
            ),
            (
                Refusal::TooLarge { most: 1 },
                "The request's body is longer",
                UNDONE,
            ),
            (Refusal::Unwritten, "The application's answer", FAULTED),
            (
                Refusal::Unwired {
                    need: Need::parameter("id"),
                },
                "The application asked for what nothing",
                FAULTED,
            ),
            (
                Refusal::Unupgraded,
                "The request asks for no WebSocket",
                UNDONE,
            ),
            (
                Refusal::Handshake,
                "The request's WebSocket handshake",
                UNDONE,
            ),
        ] {
            let explained = refusal.explain(REFUSED);
            assert_eq!(explained.code(), REFUSED);
            assert!(explained.what().starts_with(what), "{}", explained.what());
            assert_eq!(explained.means(), means);
            assert_ne!(explained.todo(), "");
            // The detail is withheld as every problem's is, which leaves a
            // sentence of the refusal's own as it is.
            assert_eq!(
                explained.detail(),
                Some(refusal.detailed().as_str()),
                "{what}"
            );
        }
    }

    #[cfg(feature = "webhook")]
    #[test]
    fn a_delivery_not_verified_says_why_in_its_detail_and_not_in_its_document() {
        let forged = Refusal::Unverified {
            refused: lunarlight_webhook::Refused::WrongSignature,
        }
        .explain(REFUSED);
        assert_eq!(forged.what(), "A webhook delivery was refused.");
        assert_eq!(forged.means(), UNDONE);
        assert!(!forged.todo().contains("signature"));
        assert_eq!(
            forged.detail(),
            Some(
                "the request is not a delivery the route's webhook verifies (wrong_signature: no key verifies the delivery)"
            )
        );
    }

    #[test]
    fn a_file_and_a_redirect_not_made_explain_themselves_as_their_refusals() {
        let file = FileError::Name.explain(REFUSED);
        assert_eq!(file.what(), "The application could not answer with a file.");
        assert_eq!(file.means(), FAULTED);
        assert_eq!(
            file.detail(),
            Some("a file's name is not one segment of a path (name)")
        );
        assert_eq!(file, Refusal::from(FileError::Name).explain(REFUSED));
        assert_ne!(file, FileError::Media.explain(REFUSED));
        let redirect = RedirectError::Character { at: 3 }.explain(REFUSED);
        assert_eq!(
            redirect.what(),
            "The place the request asks to be sent on to is not one the application sends to."
        );
        assert_eq!(redirect.means(), UNDONE);
        assert_eq!(
            redirect.detail(),
            Some(
                "a redirect's place holds a character a URL does not write as it is, at byte 3 (character)"
            )
        );
        assert_ne!(redirect, RedirectError::Login.explain(REFUSED));
    }

    #[test]
    fn a_test_s_request_not_answered_says_what_to_write_again_or_what_waits() {
        let header = Unasked::Header.explain(REFUSED);
        assert_eq!(header.what(), "A test's request was not answered.");
        assert_eq!(
            header.means(),
            "The application answered nothing, so the test has no answer to check."
        );
        assert_eq!(
            header.todo(),
            "Write the part of the request the detail names as a request carries it."
        );
        assert_eq!(
            header.detail(),
            Some("a test's request has a header that cannot be written")
        );
        let waits = Unasked::Waits.explain(REFUSED);
        assert_eq!(
            waits.todo(),
            "Hand the application ports that answer at once, as a test's fakes do, or run it on a host that waits."
        );
        assert_eq!(
            waits.detail(),
            Some("the application did not answer a test's request at once")
        );
    }

    #[test]
    fn an_answer_not_as_expected_names_what_was_expected_and_never_the_answer() {
        let body = b"a body of the application's".to_vec();
        let answer = crate::TestAnswer::new(http::Response::new(body));
        let unmet = answer.status(404).unwrap_err();
        assert_eq!(unmet.kind(), "unmet");
        let explained = unmet.explain(REFUSED);
        assert_eq!(
            explained.what(),
            "An answer is not what a test expected of it."
        );
        assert_eq!(
            explained.means(),
            "The application answered, and its answer is another than the test's check names."
        );
        assert_eq!(
            explained.todo(),
            "Read the answer the error shows beside what was expected, and change the application or the check."
        );
        assert_eq!(explained.detail(), Some("expected the status 404"));
        assert!(unmet.answer().contains("a body of the application's"));
        assert!(!unmet.expected().contains("a body of the application's"));
    }

    #[test]
    fn a_feature_crate_s_refusal_explains_itself_in_its_crate_s_words() {
        let refused = FeatureRefusal::new(
            "the request carries no pass",
            "no_pass",
            http::StatusCode::UNAUTHORIZED,
        )
        .because(Some("expired"))
        .explained("No pass.", "Not let in.", "Show a pass.");
        let explained = refused.explain(REFUSED);
        assert_eq!(explained.what(), "No pass.");
        assert_eq!(explained.means(), "Not let in.");
        assert_eq!(explained.todo(), "Show a pass.");
        assert_eq!(
            explained.detail(),
            Some("the request carries no pass (expired)")
        );
        assert_eq!(Refusal::from(refused).explain(REFUSED), explained);
    }

    #[test]
    fn a_feature_crate_s_refusal_explains_itself_with_its_members() {
        let long = "a".repeat(lunarlight_problem::MOST_MEMBER_BYTES);
        let refused = FeatureRefusal::new("off", "invalid", http::StatusCode::IM_A_TEAPOT)
            .member(
                "errors",
                &lunarlight_json::New::Raw(r#"[{"pointer":"/name"}]"#),
            )
            .member("long", &lunarlight_json::New::String(&long))
            .member("cut", &lunarlight_json::New::Bool(false));
        let explained = refused.explain(REFUSED);
        let members: Vec<(&str, &str)> = explained.members().collect();
        assert_eq!(
            members,
            [("errors", r#"[{"pointer":"/name"}]"#), ("cut", "false")],
            "one the problem does not take is left out, and those after it are kept"
        );
        assert_eq!(Refusal::from(refused).explain(REFUSED), explained);
        assert_eq!(Refusal::NotFound.explain(REFUSED).members().count(), 0);
    }

    #[test]
    fn a_route_that_cannot_be_added_says_how_to_write_it() {
        let template = RouteError::Template {
            written: "notes".to_owned(),
            fault: TemplateError::Relative,
        }
        .explain(REFUSED);
        assert_eq!(
            template.what(),
            "A route of the application cannot be added."
        );
        assert!(template.todo().starts_with("Write the route's template"));
        assert!(
            template
                .detail()
                .is_some_and(|detail| detail.contains("`notes`"))
        );
        let repeated = RouteError::Repeated {
            method: Method::GET,
            written: "/notes/{id}".to_owned(),
        }
        .explain(REFUSED);
        assert!(repeated.todo().starts_with("Route the method"));
        assert!(repeated.means().starts_with("The application is not built"));
        let twice = RouteError::FallbackRepeated.explain(REFUSED);
        assert!(twice.todo().starts_with("Answer every path"));
        let grouped = RouteError::FallbackGrouped.explain(REFUSED);
        assert!(grouped.todo().starts_with("Add the fallback to"));
    }

    #[test]
    fn a_failed_start_names_its_step_and_its_fault_in_the_detail() {
        let fault = std::io::Error::other("the database refused the connection");
        let failed = StartError::Failed {
            step: "migrations".to_owned(),
            fault: Box::new(fault),
        }
        .explain(REFUSED);
        assert_eq!(failed.what(), "The application did not start.");
        assert!(failed.means().starts_with("It serves no request"));
        assert!(failed.todo().starts_with("Mend what the step"));
        assert_eq!(
            failed.detail(),
            Some("the start step `migrations` failed: the database refused the connection")
        );
    }

    #[test]
    fn a_start_refused_names_what_is_not_wired_or_not_run() {
        let unrun = StartError::Unrun {
            work: vec!["its workflows"],
        }
        .explain(REFUSED);
        assert!(unrun.todo().starts_with("Serve it on a host"));
        assert_eq!(
            unrun.detail(),
            Some("the application keeps what its host does not run: its workflows")
        );
        let need = Need::parameter("id");
        let unwired = Unwired::of("GET /notes", None, vec![need]).collect();
        let refused = StartError::Unwired { unwired }.explain(REFUSED);
        assert_eq!(refused.what(), "The application did not start.");
        assert!(refused.todo().starts_with("Give each route"));
        assert_eq!(
            refused.detail(),
            Some(
                "the application lacks what its routes take: GET /notes takes the path's `id`, which its template does not name"
            )
        );
    }

    #[cfg(feature = "schedule")]
    #[test]
    fn a_job_says_whose_fault_it_is_and_a_failed_one_its_fault_in_the_detail() {
        let repeated = JobError::Repeated {
            name: "sweep".to_owned(),
        }
        .explain(REFUSED);
        assert_eq!(repeated.what(), "A job of the application cannot be added.");
        assert!(repeated.todo().starts_with("Give each"));
        assert_eq!(
            repeated.detail(),
            Some("the application has a job `sweep` already")
        );
        let unknown = JobError::Unknown {
            name: "sweep".to_owned(),
        }
        .explain(REFUSED);
        assert!(unknown.what().starts_with("A job the host fired"));
        assert_eq!(unknown.means(), "Nothing was run.");
        let failed = JobError::Failed {
            name: "sweep".to_owned(),
            fault: Box::new(std::io::Error::other("the disk is full")),
        }
        .explain(REFUSED);
        assert_eq!(failed.what(), "A job of the application failed.");
        assert!(failed.todo().starts_with("Mend what the job"));
        assert_eq!(
            failed.detail(),
            Some("the job `sweep` failed: the disk is full")
        );
    }
}
