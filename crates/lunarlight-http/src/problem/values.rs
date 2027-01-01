//! The values an application writes or reads with this crate, and the
//! answer to a JSON call, explained where one could not be.
//!
//! Each detail is the error's own sentence, which says the rule and the
//! byte where it was broken and never the text: a cookie is a session, a
//! credential, a header, an authority, a target or a percent-encoded value
//! may carry a token, and a refusal's words are withheld as they are read.

use lunarlight_problem::{Code, Explain, Problem};

use crate::base::AuthorityError;
use crate::caching::CacheControlError;
use crate::call::{CallError, CallKind};
use crate::capped::TooLong;
use crate::cookie::CookieError;
use crate::credential::{Credential, CredentialError};
use crate::csp::NameError;
use crate::form::{FormError, FormKind};
use crate::headers::HeaderError;
use crate::idempotency::IdempotencyKeyError;
use crate::jar::JarError;
use crate::messages;
use crate::percent::PercentError;
use crate::retirement::RetirementError;
use crate::shown::ShownHeadersError;
use crate::structured::StructuredError;
use crate::target::TargetError;
use crate::template::{FillError, TemplateError};

/// What it means that nothing of an answer is used.
const UNUSED: &str = "Nothing of the answer is used.";

/// What to do about an answer longer than is read.
const LESS: &str = "Ask the service for less at once, or raise how much of an answer is read.";

/// Whether the service refused, answered too much or answered with
/// something else decides what is done next: a refusal is read, a long
/// answer asked for in parts, and a page that is not JSON is most often
/// someone else answering in the service's place.
impl Explain for CallError {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self.reason() {
            CallKind::Status => (
                "The service refused the call.",
                "What the call asked for may not have been done.",
                "Read what the service said, then correct the call or ask whoever runs it.",
            ),
            CallKind::TooLong => (
                "The service's answer is longer than this application reads.",
                UNUSED,
                LESS,
            ),
            CallKind::NotJson => (
                "The service answered with something other than JSON.",
                UNUSED,
                "Check the call's address: a login page or a proxy may have answered in the \
                 service's place.",
            ),
        };
        Problem::new(code, what, means, todo).with_detail(&self.to_string())
    }
}

/// A body past what is read leaves the rest of the answer whole, so the
/// answer is still used.
impl Explain for TooLong {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "The answer's body is longer than this application reads.",
            "The answer is used without its body.",
            LESS,
        )
        .with_detail(&self.to_string())
    }
}

/// A cookie is written by the application, so the fault is its own to
/// change.
impl Explain for CookieError {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "A cookie could not be written.",
            "The cookie is neither set nor sent.",
            "Change it as the detail says; a value with other bytes in it can be written as \
             base64url first.",
        )
        .with_detail(&self.to_string())
    }
}

/// A jar refuses what a browser would refuse, which is the setter's to
/// correct and nobody's when another service set it.
impl Explain for JarError {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "A cookie was not kept.",
            "It is not sent with a later request, as a browser would not send it.",
            "Where the service that set it is yours, set it as the detail says; otherwise \
             nothing needs to be done.",
        )
        .with_detail(&self.to_string())
    }
}

/// A name a policy or a security header is given is the application's own to
/// write otherwise; the error holds nothing of it.
impl Explain for NameError {
    fn explain(&self, code: Code) -> Problem {
        Problem::saying(
            code,
            &messages::explained_name_what(),
            &messages::explained_name_means(),
            &messages::explained_name_todo(),
        )
        .detailed(self)
    }
}

/// A credential is given by whoever runs the application, most often from a
/// file or a variable that kept the line end or the space it was written
/// with, so the fault is one to take out where it is kept.
impl Explain for CredentialError {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = Credential::EXPLAINED;
        Problem::new(code, what, means, todo).with_detail(&self.to_string())
    }
}

/// A header is given by the application, and one that cannot be written as
/// one header could be read by a client as two, so the request is not
/// sent at all.
impl Explain for HeaderError {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "A request's header could not be written as one header.",
            "The request is not sent, so nothing was changed there.",
            "Name the header with a token of RFC 9110, of letters, digits and the marks it \
             allows, and give it a value in ASCII with no control character but a tab, and no \
             space or tab at either end, encoding what is past ASCII as the header's grammar \
             says, as the detail says.",
        )
        .with_detail(&self.to_string())
    }
}

/// Which headers are shown is the application's own to choose, but for those
/// that exist to carry a credential.
impl Explain for ShownHeadersError {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "A header could not be added to those that are shown, or taken from them.",
            "The headers that are shown stay as they were.",
            "Name the header with a token of RFC 9110, and leave one that carries a credential \
             withheld, as the detail says.",
        )
        .with_detail(&self.to_string())
    }
}

/// An authority is most often a part of a URL the application was given,
/// so the fault is in how that URL is written.
impl Explain for AuthorityError {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "A URL's host and port could not be read.",
            "Nothing is reached at it.",
            "Write a host, an IPv6 address in brackets, and where a port is named a `:` and \
             a number of at most 65535 after it.",
        )
        .with_detail(&self.to_string())
    }
}

/// A form past its bounds is the sender's to make smaller, or the
/// reader's to read within wider ones; a field named twice is the
/// sender's to send once.
impl Explain for FormError {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self.reason() {
            FormKind::Repeated => (
                "A form names a field more than once.",
                "Its value is not used: which one is meant cannot be told.",
                "Send the field once.",
            ),
            _ => (
                "A form could not be read.",
                "Nothing of it is used.",
                "Send a smaller form, or raise the limits it is read within.",
            ),
        };
        Problem::new(code, what, means, todo).with_detail(&self.to_string())
    }
}

/// A key is the client's, which sends it again until it is read.
impl Explain for IdempotencyKeyError {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "An idempotency key could not be read.",
            "No request is matched to an earlier one by it.",
            "Send a key of 1 to 255 bytes of printable ASCII and spaces, with no space at either end and no `\"` first, such as a UUID.",
        )
        .with_detail(&self.to_string())
    }
}

/// An escape that is broken, or bytes that are no text, are a fault of
/// whoever encoded it.
impl Explain for PercentError {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "A percent-encoded text could not be decoded.",
            "Nothing of it is used.",
            "Write each `%` that stands for itself as `%25`, and encode the text as UTF-8 \
             before its bytes are escaped.",
        )
        .with_detail(&self.to_string())
    }
}

/// A field that is read was written by someone else, and one that is
/// written holds a value the application chose.
impl Explain for StructuredError {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self {
            Self::Malformed { .. } => (
                "A structured field could not be read.",
                "Nothing of the field is used, as if it were not there.",
                "Report it to whoever sent it: the field is not written as RFC 9651 says.",
            ),
            Self::Unwritable => (
                "A structured field could not be written.",
                "Nothing is sent in the field.",
                "Keep keys and tokens to the characters RFC 9651 names, strings to printable \
                 ASCII, and numbers to the digits it writes.",
            ),
        };
        Problem::new(code, what, means, todo).with_detail(&self.to_string())
    }
}

/// A target that two servers could route apart is refused before any
/// route is chosen for it.
impl Explain for TargetError {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "A request's target is not in its normal form.",
            "The request is not routed, so nothing answers it.",
            "Send the path from the root, each segment escaped once and none of them `.` or \
             `..`, as the detail says.",
        )
        .with_detail(&self.to_string())
    }
}

/// A template is the application's own text, so the fault is its to
/// change.
impl Explain for TemplateError {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "A path template could not be read.",
            "No path is made from it.",
            "Write it from `/`, with each parameter as `{name}` between texts, as the detail \
             says.",
        )
        .with_detail(&self.to_string())
    }
}

/// The values are the caller's: each parameter is given one, and none
/// that would address another resource.
impl Explain for FillError {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "A path could not be made from its template.",
            "No request is made to it.",
            "Give each of the template's parameters one value that is neither empty, `.` nor \
             `..`, and a base without a query or a fragment.",
        )
        .with_detail(&self.to_string())
    }
}

/// What is said of an answer's keeping is the application's own to write.
impl Explain for CacheControlError {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "A `Cache-Control` could not be made.",
            "No answer says with it how long it is kept, or by whom.",
            "Give each directive once, and of two that say opposite things the one that is meant.",
        )
        .with_detail(&self.to_string())
    }
}

/// What is said of a route is the application's own to write.
impl Explain for RetirementError {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "A route's retirement could not be said.",
            "No answer of the route says that it is going.",
            "Give each moment as an RFC 3339 timestamp, the one it goes no earlier than the \
             one it is deprecated, and each target as a URL or a path.",
        )
        .with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests;
