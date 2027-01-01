//! What a service answered a request with, as the error of any client of
//! one holds it: the status, the service's own code for a refusal, how long
//! it asked to be left alone, an excerpt of what it said, the limit an
//! answer too long was read within, or why nothing answered at all.
//!
//! Every client of a service keeps these beside its own reasons, and a
//! caller reads them the same way whichever client it has: `status()`,
//! `code()`, `retry_after()`, `said()` and `unanswered_by()`. So a client's
//! error holds one [`ServiceAnswer`] and answers each from it, and keeps
//! for itself only what is its own: its kinds, its vendor, a place in a
//! schema.
//!
//! How the parts are read from an answer is each client's: one service
//! names its wait in a header and another in its body, and each writes
//! what it says in a shape of its own. What is the same is what is kept,
//! and that none of it can show a credential: the words are a
//! [`Quoted`], which withholds as it is made, the code is withheld the
//! same way, and why nothing answered is an [`HttpError`], whose URL and
//! account are withheld as it is made.

use std::fmt;
use std::time::Duration;

use lunarlight_said::{Message, Says, Sentence};
use lunarlight_withheld::Quoted;

use crate::call::CallError;
use crate::capped::TooLong;
use crate::error::HttpError;
use crate::messages;

/// What a service answered, or why nothing did; nothing of either where an
/// error is the request's own.
///
/// It is as wide as a status, a wait and a pointer: what a refusal rarely
/// holds is kept behind the pointer, so an error that holds one stays
/// small enough to hand back by value.
///
/// Its `Debug` shows every part, and none of them can hold a credential:
/// each text was withheld as it was made.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ServiceAnswer {
    status: Option<u16>,
    retry_after: Option<Duration>,
    rest: Option<Box<Rest>>,
}

/// What an answer rarely holds, kept in one allocation.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct Rest {
    code: Option<Quoted>,
    said: Option<Quoted>,
    long: Option<TooLong>,
    unanswered: Option<HttpError>,
    /// The refusal of the JSON call the answer was read from, whole, for
    /// the `source` of the error that holds the answer.
    call: Option<CallError>,
}

impl ServiceAnswer {
    /// Nothing answered and nothing failed to: the error is the request's
    /// own, refused before it was sent or for what a success held.
    pub const NONE: Self = Self {
        status: None,
        retry_after: None,
        rest: None,
    };

    /// The answer of a service that answered `status`.
    #[must_use]
    pub const fn of(status: u16) -> Self {
        Self {
            status: Some(status),
            retry_after: None,
            rest: None,
        }
    }

    /// That nothing answered, as the client's `error` says.
    #[must_use]
    pub fn unanswered(error: HttpError) -> Self {
        Self::NONE.with(|rest| rest.unanswered = Some(error))
    }

    /// The same answer, named by the service's own `code` for the refusal,
    /// where it named one. The code is withheld as it is kept, as what the
    /// service said is: a word a service names a refusal by is left as it
    /// is, and a credential written in its place is not kept.
    #[must_use]
    pub fn coded(self, code: Option<&str>) -> Self {
        self.with(|rest| rest.code = code.map(Quoted::new))
    }

    /// The same answer, asking to be left alone for `retry_after`, where
    /// the service asked.
    #[must_use]
    pub const fn waiting(mut self, retry_after: Option<Duration>) -> Self {
        self.retry_after = retry_after;
        self
    }

    /// The same answer, quoting `said`, which was withheld as it was made.
    #[must_use]
    pub fn saying(self, said: Option<Quoted>) -> Self {
        self.with(|rest| rest.said = said)
    }

    /// The same answer, longer than was read, within the limit `long`
    /// names.
    #[must_use]
    pub fn cut(self, long: TooLong) -> Self {
        self.with(|rest| rest.long = Some(long))
    }

    /// The same answer, its rarer parts as `change` leaves them, and none
    /// kept where they hold nothing: two answers that hold the same are
    /// equal however they were made.
    fn with(mut self, change: impl FnOnce(&mut Rest)) -> Self {
        let mut rest = self.rest.take().map(|rest| *rest).unwrap_or_default();
        change(&mut rest);
        self.rest = (rest != Rest::default()).then(|| Box::new(rest));
        self
    }

    /// The status the service answered with, where it answered.
    #[must_use]
    pub const fn status(&self) -> Option<u16> {
        self.status
    }

    /// The service's own code for the refusal, where it named one.
    #[must_use]
    pub fn code(&self) -> Option<&str> {
        self.rest.as_deref()?.code.as_ref().map(Quoted::as_str)
    }

    /// How long the service asked to be left alone, where it asked. The
    /// wait is the service's word, with no ceiling: whoever waits decides
    /// how long is too long.
    #[must_use]
    pub const fn retry_after(&self) -> Option<Duration> {
        self.retry_after
    }

    /// What the service said, with every credential withheld, where its
    /// client kept an excerpt.
    #[must_use]
    pub fn said(&self) -> Option<&Quoted> {
        self.rest.as_deref()?.said.as_ref()
    }

    /// The answer too long, and the limit it names, where the answer was
    /// longer than was read.
    #[must_use]
    pub fn too_long(&self) -> Option<TooLong> {
        self.rest.as_deref()?.long
    }

    /// The most bytes of an answer too long that were read: the limit that
    /// held as the client read it, and nothing where the answer names
    /// none.
    #[must_use]
    pub fn most(&self) -> Option<usize> {
        TooLong::most_of(self.too_long())
    }

    /// What a message says of the limit after its own sentence, as
    /// [`TooLong::clause`] words it: nothing where the answer was not too
    /// long, or was read within no limit.
    ///
    /// A client's message for an answer too long ends with it, whatever the
    /// answer holds, so no client asks first whether there is a limit to
    /// name.
    #[must_use]
    pub fn clause(&self) -> impl fmt::Display {
        self.too_long().unwrap_or(TooLong::new(usize::MAX)).clause()
    }

    /// The client's account of why nothing answered, where nothing did.
    #[must_use]
    pub fn unanswered_by(&self) -> Option<&HttpError> {
        self.rest.as_deref()?.unanswered.as_ref()
    }

    /// The error beneath, for the `source` of the error that holds the
    /// answer: the refusal of the JSON call it was made from, or why
    /// nothing answered, where nothing did. An answer put together part by
    /// part has none, each part being the error's own.
    #[must_use]
    pub fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        let rest = self.rest.as_deref()?;
        if let Some(call) = &rest.call {
            return Some(call as &(dyn std::error::Error + 'static));
        }
        rest.unanswered
            .as_ref()
            .map(|error| error as &(dyn std::error::Error + 'static))
    }

    /// Writes `reason`, then what a client's message says of the answer
    /// straight after it: `: ` and the client's account where nothing
    /// answered, and otherwise the limit an answer too long was read
    /// within, as [`TooLong::clause`] words it, and the status as ` (429)`.
    ///
    /// A client's `Display` begins with it and goes on with what is its
    /// own, so each message opens alike and no client words the opening
    /// itself.
    ///
    /// # Errors
    ///
    /// What `f` answers a write with.
    pub fn fmt_after(&self, reason: &dyn fmt::Display, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(reason, f)?;
        if let Some(error) = self.unanswered_by() {
            return write!(f, ": {error}");
        }
        write!(f, "{}", self.clause())?;
        match self.status {
            Some(status) => write!(f, " ({status})"),
            None => Ok(()),
        }
    }

    /// `reason`, with around it what [`fmt_after`](Self::fmt_after) writes
    /// after it, as a message: for a client whose own error is one.
    #[must_use]
    pub fn around(&self, reason: &dyn Says) -> Message<'static> {
        if let Some(error) = self.unanswered_by() {
            return messages::answer_unanswered(reason, error).into_owned();
        }
        let said = match self.most() {
            Some(most) => messages::answer_limit(reason, most).into_owned(),
            None => Message::of(reason).into_owned(),
        };
        match self.status {
            Some(status) => messages::answer_status(&said, status).into_owned(),
            None => said,
        }
    }

    /// `message`, with what the service said after it, private, where it
    /// said anything: for a client whose own error quotes it, which says it
    /// last, after the wait and whatever else it names of the answer.
    #[must_use]
    pub fn quoted_after(&self, message: &dyn Says) -> Message<'static> {
        match self.said().map(Quoted::as_str) {
            None | Some("") => Message::of(message).into_owned(),
            Some(words) => messages::answer_said(message, words).into_owned(),
        }
    }
}

/// What an error that holds an answer explains itself with, the same
/// whatever service answered: each of its sentences of what happened, what
/// it means and what to do. Which service it was is said in the problem's
/// detail, the error's own sentence. What only one service means, such as
/// the scopes a token needs there, is that client's to say.
impl ServiceAnswer {
    /// What it means that a request was refused before it was sent.
    #[must_use]
    pub const fn explained_unasked() -> Sentence<'static> {
        messages::explained_service_unasked()
    }

    /// What it means that a service's answer is refused.
    #[must_use]
    pub const fn explained_unused() -> Sentence<'static> {
        messages::explained_service_unused()
    }

    /// That nothing answered.
    #[must_use]
    pub const fn explained_unanswered() -> (Sentence<'static>, Sentence<'static>, Sentence<'static>)
    {
        (
            messages::explained_service_unanswered_what(),
            messages::explained_service_unanswered_means(),
            messages::explained_service_unanswered_todo(),
        )
    }

    /// That the service asked for a wait: its rate limit was reached, or it
    /// cannot answer now.
    #[must_use]
    pub const fn explained_waiting() -> (Sentence<'static>, Sentence<'static>, Sentence<'static>) {
        (
            messages::explained_service_waiting_what(),
            messages::explained_service_unused(),
            messages::explained_service_waiting_todo(),
        )
    }

    /// That the service's answer is not what its API writes.
    #[must_use]
    pub const fn explained_unread() -> (Sentence<'static>, Sentence<'static>, Sentence<'static>) {
        (
            messages::explained_service_unread_what(),
            messages::explained_service_unused(),
            messages::explained_service_unread_todo(),
        )
    }
}

/// What a JSON call's refusal holds of its answer: the status, for a
/// refusal what the service said, and for an answer too long the limit it
/// was read within. Why the call was refused is the caller's to keep, as
/// the kind of its own error.
///
/// The refusal itself is kept whole beside them and is the answer's
/// [`source`](ServiceAnswer::source), so the error that holds the answer
/// names the call's refusal as its cause. It is kept behind the answer's
/// pointer: the answer is no wider for it, and an answer made from a
/// refusal is equal only to another made from an equal one.
impl From<CallError> for ServiceAnswer {
    fn from(call: CallError) -> Self {
        let answered = Self::of(call.status()).saying(call.said().cloned());
        let answered = match call.too_long() {
            Some(long) => answered.cut(long),
            None => answered,
        };
        answered.with(|rest| rest.call = Some(call))
    }
}

/// Nothing answered: the client's error, as [`ServiceAnswer::unanswered`]
/// keeps it.
impl From<HttpError> for ServiceAnswer {
    fn from(error: HttpError) -> Self {
        Self::unanswered(error)
    }
}

/// An answer longer than was read, of whatever status, named by the limit
/// that held.
impl From<TooLong> for ServiceAnswer {
    fn from(long: TooLong) -> Self {
        Self::NONE.cut(long)
    }
}

/// Gives an error that holds a [`ServiceAnswer`] the methods a caller reads
/// the answer by, each answered from it.
///
/// A client's error names itself, the field that holds its answer, and the
/// parts it answers, each the method of [`ServiceAnswer`] of that name:
/// `status`, `code`, `retry_after`, `said`, `most` and `unanswered_by`.
/// No client writes one of them itself, so each is spelled and typed the
/// same in every client. A doc comment before a part is added to what the
/// method's own says, for what is true of that client alone. A client that
/// answers `said` depends on `lunarlight-secret`, whose `Quoted` it
/// answers.
///
/// After `where`, it names what the error is made of an answer by, and no
/// client writes that itself either:
///
/// - `unanswered => Kind::Unanswered` writes `unanswered(HttpError)`, an
///   error of the kind that holds how far the request got, keeping the
///   client's account, and `From<HttpError>` by it, so a flow hands a
///   client's error on as its own.
/// - `too_long => Kind::TooLong` writes `From<TooLong>`, an error of that
///   kind that names the limit that held.
/// - `answered` writes `answered(status, code, retry_after, said)` for the
///   crate's own use: the same error, holding what the service answered.
///
/// The first two make the error with its own `new(kind)`.
///
/// ```
/// use lunarlight_http::ServiceAnswer;
///
/// pub struct Refused {
///     answered: ServiceAnswer,
/// }
///
/// lunarlight_http::answers!(Refused.answered:
///     status,
///     /// As the `Retry-After` of a 429 asked.
///     retry_after,
/// );
///
/// let refused = Refused {
///     answered: ServiceAnswer::of(429),
/// };
/// assert_eq!(refused.status(), Some(429));
/// assert_eq!(refused.retry_after(), None);
/// ```
#[macro_export]
macro_rules! answers {
    (@part $field:ident [$(#[$more:meta])*] status) => {
        /// The status the service answered with, where it answered one
        /// that is part of the reason.
        #[doc = ""]
        $(#[$more])*
        #[must_use]
        pub const fn status(&self) -> ::core::option::Option<u16> {
            self.$field.status()
        }
    };
    (@part $field:ident [$(#[$more:meta])*] code) => {
        /// The service's own code for the refusal, where it named one.
        #[doc = ""]
        $(#[$more])*
        #[must_use]
        pub fn code(&self) -> ::core::option::Option<&str> {
            self.$field.code()
        }
    };
    (@part $field:ident [$(#[$more:meta])*] retry_after) => {
        /// How long the service asked to be left alone, where it asked.
        #[doc = ""]
        $(#[$more])*
        #[must_use]
        pub const fn retry_after(&self) -> ::core::option::Option<::core::time::Duration> {
            self.$field.retry_after()
        }
    };
    (@part $field:ident [$(#[$more:meta])*] said) => {
        /// What the service said of a refusal, with anything that reads as
        /// a credential withheld.
        #[doc = ""]
        $(#[$more])*
        #[must_use]
        pub fn said(&self) -> ::core::option::Option<&$crate::Quoted> {
            self.$field.said()
        }
    };
    (@part $field:ident [$(#[$more:meta])*] most) => {
        /// The most bytes of an answer too long that were read: the limit
        /// that held as the client read it, which may be less than the
        /// request asked for where an egress policy reads less.
        #[doc = ""]
        $(#[$more])*
        #[must_use]
        pub fn most(&self) -> ::core::option::Option<usize> {
            self.$field.most()
        }
    };
    (@part $field:ident [$(#[$more:meta])*] unanswered_by) => {
        /// The client's account of why nothing answered, where nothing
        /// did.
        #[doc = ""]
        $(#[$more])*
        #[must_use]
        pub fn unanswered_by(&self) -> ::core::option::Option<&$crate::HttpError> {
            self.$field.unanswered_by()
        }
    };
    (@made $error:ident $field:ident unanswered $kind:path) => {
        impl $error {
            /// The client's `error`: nothing answered.
            #[must_use]
            pub fn unanswered(error: $crate::HttpError) -> Self {
                let mut unanswered = Self::new($kind(error.unanswered()));
                unanswered.$field = $crate::ServiceAnswer::unanswered(error);
                unanswered
            }
        }

        /// Nothing answered: the client's error, as `unanswered` keeps it,
        /// so that a flow hands it on as its own.
        impl ::core::convert::From<$crate::HttpError> for $error {
            fn from(error: $crate::HttpError) -> Self {
                Self::unanswered(error)
            }
        }
    };
    (@made $error:ident $field:ident too_long $kind:path) => {
        /// An answer longer than is read, named by the limit that held.
        impl ::core::convert::From<$crate::TooLong> for $error {
            fn from(long: $crate::TooLong) -> Self {
                let mut too_long = Self::new($kind);
                too_long.$field = $crate::ServiceAnswer::from(long);
                too_long
            }
        }
    };
    (@made $error:ident $field:ident answered) => {
        impl $error {
            /// The same error, the service having answered `status` with
            /// its own `code`, asked to wait `retry_after`, and said
            /// `said`.
            #[must_use]
            pub(crate) fn answered(
                mut self,
                status: u16,
                code: ::core::option::Option<&str>,
                retry_after: ::core::option::Option<::core::time::Duration>,
                said: ::core::option::Option<$crate::Quoted>,
            ) -> Self {
                self.$field = $crate::ServiceAnswer::of(status)
                    .coded(code)
                    .waiting(retry_after)
                    .saying(said);
                self
            }
        }
    };
    ($error:ident . $field:ident where $($made:ident $(=> $kind:path)?),+ $(,)?) => {
        $($crate::answers!(@made $error $field $made $($kind)?);)+
    };
    ($error:ident . $field:ident : $($(#[$more:meta])* $part:ident),+ $(,)?) => {
        impl $error {
            $($crate::answers!(@part $field [$(#[$more])*] $part);)+
        }
    };
}

#[cfg(test)]
mod tests;
