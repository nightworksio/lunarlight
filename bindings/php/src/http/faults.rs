//! The refusals of what a client reads of an answer, each with the enum of
//! its kinds: a JSON call's answer that is not the JSON it should be, a
//! next page that is not followed, a part that came back otherwise than it
//! was asked for, and a session that is not opened. Each says what the
//! crate says, and what a service said only withheld: a body and a URL may
//! each carry a credential.

use crate::entries::runtime_exception;
use crate::http::refusal::{kinds, refusal};
#[cfg(feature = "problem")]
use crate::problem::{Explain, PhpInterfaceExplain};
use crate::thrown::thrown_by_factories;

kinds!(
    /// Why the answer to a JSON call is not the JSON it should be.
    CallKind = "Lunarlight\\Http\\CallKind", default Status, [
        /// The status is no success.
        Status = "Status": "status",
        /// The body was longer than the most bytes of it that were read.
        TooLong = "TooLong": "too_long",
        /// The answer names a media type that is not JSON.
        NotJson = "NotJson": "not_json",
    ]
);

refusal!(
    /// The answer to a JSON call is not the JSON it should be: why, the
    /// status it came with, for a refusal what the service said, withheld,
    /// and for an answer too long the most bytes of it that were read.
    CallError = "Lunarlight\\Http\\CallError" extends runtime_exception "\\RuntimeException",
    of lunarlight_http::CallError, reason CallKind, with {
        /// The most characters of a refusal's body that it quotes.
        const MOST_SAID: i64 = 300;

        /// The status the answer came with.
        #[php(getter)]
        pub fn get_status(&self) -> i64 {
            let status = self.refusal.as_ref().map(lunarlight_http::CallError::status);
            status.map_or(0, i64::from)
        }

        /// What a refusal's body said, withheld and at most `MOST_SAID`
        /// characters of it, or `null` for another kind or a body not read:
        /// a service that repeats the token it was handed repeats it there,
        /// and the withholder takes it out.
        #[php(getter)]
        pub fn get_said(&self) -> Option<String> {
            let said = self.refusal.as_ref().and_then(|refusal| refusal.said());
            said.map(|said| said.as_str().to_owned())
        }

        /// For `too_long`, the most bytes of the body that were read, the
        /// limit that held, or `null` for another kind or where none held.
        #[php(getter)]
        pub fn get_most(&self) -> Option<i64> {
            let most = self.refusal.as_ref().and_then(lunarlight_http::CallError::most);
            most.map(crate::number::whole)
        }
    }
);

kinds!(
    /// Why the next page a response names is not followed.
    NextPageFault = "Lunarlight\\Http\\NextPageFault", default TooLong, [
        /// The `Link` fields are longer than are read together.
        TooLong = "TooLong": "too_long",
        /// They hold more links, or a link more parameters, than are read.
        TooMany = "TooMany": "too_many",
        /// They are not written as RFC 8288 writes them.
        Malformed = "Malformed": "malformed",
        /// The next page is at another origin than the page that names it,
        /// or at none.
        Elsewhere = "Elsewhere": "elsewhere",
    ]
);

refusal!(
    /// The next page a response names, not followed: why, and the origin it
    /// is at where it is elsewhere and has one. An origin holds no
    /// credential, so it is shown; the page's path and query, which a
    /// service may sign, are not.
    NextPageError = "Lunarlight\\Http\\NextPageError" extends runtime_exception "\\RuntimeException",
    of lunarlight_http::NextPageError, reason NextPageFault, with {
        /// The origin the next page is at, where it is elsewhere and at one.
        #[php(getter)]
        pub fn get_origin(&self) -> Option<String> {
            match self.refusal.as_ref() {
                Some(lunarlight_http::NextPageError::Elsewhere(origin)) => origin.clone(),
                _ => None,
            }
        }
    }
);

kinds!(
    /// What came back that is not the part asked for.
    PartKind = "Lunarlight\\Http\\PartKind", default Partial, [
        /// A part came back where the whole was asked for.
        Partial = "Partial": "partial",
        /// The whole came back where a part was asked for.
        Whole = "Whole": "whole",
        /// The part asked for is not in the whole: a `416`.
        Unsatisfiable = "Unsatisfiable": "unsatisfiable",
        /// The status is neither the whole, a part nor a `416`.
        Status = "Status": "status",
        /// A part came back without one `Content-Range` that names it.
        ContentRange = "ContentRange": "content_range",
        /// The part that came back is not the one asked for.
        OtherPart = "OtherPart": "other_part",
    ]
);

refusal!(
    /// What came back, held to the range a request asked for, that is not
    /// what was asked: why, and nothing of the answer.
    PartError = "Lunarlight\\Http\\PartError" extends runtime_exception "\\RuntimeException",
    of lunarlight_http::PartError, reason PartKind
);

kinds!(
    /// Why a session is not opened.
    SessionKind = "Lunarlight\\Http\\SessionKind", default Refused, [
        /// The sign-in was answered with no success.
        Refused = "Refused": "refused",
        /// The answer that should open it carried no session.
        Unopened = "Unopened": "unopened",
    ]
);

refusal!(
    /// A session that is not opened: why, and the status of the answer that
    /// opened none.
    SessionError = "Lunarlight\\Http\\SessionError" extends runtime_exception "\\RuntimeException",
    of lunarlight_http::SessionError, reason SessionKind, with {
        /// The status of the answer that opened no session.
        #[php(getter)]
        pub fn get_status(&self) -> i64 {
            let status = self.refusal.as_ref().map(lunarlight_http::SessionError::status);
            status.map_or(0, i64::from)
        }
    }
);

kinds!(
    /// Why the next page a response names, read as written, is not taken.
    Untaken = "Lunarlight\\Http\\Untaken", default Unreadable, [
        /// Its target is no URI reference: it holds white space, a control
        /// character or a `<`, which no client sends as it is.
        Unreadable = "Unreadable": "unreadable",
        /// It is at another origin than the page that names it, or at none.
        Elsewhere = "Elsewhere": "elsewhere",
    ]
);
