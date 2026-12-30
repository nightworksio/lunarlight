//! What the surface answers where an engine does not.

use std::fmt;

use lunarlight_said::{Said, Says};
use serde_json::{Map, Value, json};

/// Why an engine did not answer, as a host is told it.
///
/// `kind` is the engine's own kind, the name the vectors expect and every
/// language shares, or one of the surface's own where what was handed in is
/// not what it reads. The message is the engine's, which names no secret it
/// was given. `detail` holds what else an engine's error says, by name, for
/// a package that builds its own error from it: the subtag a tag is refused
/// for, or every error of a message that cannot be read. It is empty for
/// most. `said` is the message of its engine's catalog the error is said
/// by, for a binding that hands it on as data of its own.
#[derive(Debug, Clone)]
pub struct Failure {
    /// The name of the kind in every language.
    pub kind: &'static str,
    /// What went wrong, in words.
    pub message: String,
    /// What else the error says, by name.
    pub detail: Map<String, Value>,
    /// What the engine's error said in no language: the id of its message
    /// and the arguments it is given, each private one marked so. It is in
    /// no JSON of the failure, and none where the engine says it in words
    /// alone. It is boxed so that a failure stays small enough to be
    /// returned by value.
    pub said: Option<Box<Said<'static>>>,
    /// The engine's own error, where one is why, which explains itself. It
    /// is in no JSON of the failure.
    #[cfg(feature = "explain")]
    pub explained: Option<Explained>,
}

/// An engine's own error, kept with its failure to be explained under a
/// code only the host knows.
///
/// An engine's error holds no secret, as no word it says may, so keeping it
/// keeps none.
#[cfg(feature = "explain")]
#[derive(Clone)]
pub struct Explained(std::sync::Arc<Kept>);

/// The error itself, boxed within what is shared, so that a failure holds
/// one pointer to it and stays small enough to be returned by value.
#[cfg(feature = "explain")]
struct Kept(Box<dyn lunarlight_problem::Explain + Send + Sync>);

#[cfg(feature = "explain")]
impl lunarlight_problem::Explain for Explained {
    fn explain(&self, code: lunarlight_problem::Code) -> lunarlight_problem::Problem {
        self.0.0.explain(code)
    }
}

#[cfg(feature = "explain")]
impl fmt::Debug for Explained {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Explained")
    }
}

/// An engine's error a failure can carry: one that explains itself where
/// the build has explanations, and any where it has none.
#[cfg(all(
    feature = "explain",
    any(
        feature = "cassette",
        feature = "locale",
        feature = "messageformat",
        feature = "redact",
        feature = "statement",
        feature = "trace",
        feature = "webhook"
    )
))]
pub(crate) trait Explains:
    lunarlight_problem::Explain + Clone + Send + Sync + 'static
{
}

#[cfg(all(
    feature = "explain",
    any(
        feature = "cassette",
        feature = "locale",
        feature = "messageformat",
        feature = "redact",
        feature = "statement",
        feature = "trace",
        feature = "webhook"
    )
))]
impl<E: lunarlight_problem::Explain + Clone + Send + Sync + 'static> Explains for E {}

/// An engine's error a failure can carry: one that explains itself where
/// the build has explanations, and any where it has none.
#[cfg(all(
    not(feature = "explain"),
    any(
        feature = "cassette",
        feature = "locale",
        feature = "messageformat",
        feature = "redact",
        feature = "statement",
        feature = "trace",
        feature = "webhook"
    )
))]
pub(crate) trait Explains {}

#[cfg(all(
    not(feature = "explain"),
    any(
        feature = "cassette",
        feature = "locale",
        feature = "messageformat",
        feature = "redact",
        feature = "statement",
        feature = "trace",
        feature = "webhook"
    )
))]
impl<E> Explains for E {}

impl Failure {
    /// The kind of a request that cannot be read: it is the caller's mistake,
    /// and no engine was asked anything.
    pub const REQUEST: &str = "request";

    /// The kind of an engine that waited for an answer no host is asked
    /// for. The surface hands every engine ports that answer at once or ask
    /// the host, so it is a fault of the surface, and never the caller's.
    pub const UNANSWERED: &str = "unanswered";

    /// The kind of a call that broke off where the library panicked, which
    /// no code of it does on purpose: a fault of the library, never the
    /// caller's. The surface panics nowhere itself; each binding catches a
    /// panic at its boundary, which it cannot cross, and tells it as this
    /// kind, with [`Failure::FAULT_SAID`] as its message, which quotes
    /// nothing a panic said.
    pub const FAULT: &str = "fault";

    /// The message of every failure of kind [`Failure::FAULT`].
    pub const FAULT_SAID: &str = "the library broke off where it panicked";

    /// A failure of `kind`, said with `message`.
    #[must_use]
    pub fn new(kind: &'static str, message: impl fmt::Display) -> Self {
        Self {
            kind,
            message: message.to_string(),
            detail: Map::new(),
            said: None,
            #[cfg(feature = "explain")]
            explained: None,
        }
    }

    /// The same, saying what `error`, the engine's own, said of itself by
    /// a message of its catalog, for a binding that hands that on rather
    /// than the words alone.
    #[must_use]
    pub fn said_by(self, error: &impl Says) -> Self {
        Self {
            said: Some(Box::new(error.said().into_owned())),
            ..self
        }
    }

    /// The same, explained as `error`, the engine's own, explains itself,
    /// where the build has explanations: one without them keeps nothing.
    ///
    /// The two builds share one body, so that what is mutated in a build
    /// of every feature is what that build runs, and no body is left that
    /// it does not compile.
    #[cfg(any(
        feature = "cassette",
        feature = "locale",
        feature = "messageformat",
        feature = "redact",
        feature = "statement",
        feature = "trace",
        feature = "webhook"
    ))]
    #[must_use]
    pub(crate) fn explained_by(self, error: &impl Explains) -> Self {
        #[cfg(feature = "explain")]
        let explained = Some(Explained(std::sync::Arc::new(Kept(Box::new(
            error.clone(),
        )))));
        #[cfg(not(feature = "explain"))]
        let _ = error;
        Self {
            #[cfg(feature = "explain")]
            explained,
            ..self
        }
    }

    /// The failure an engine's `error` is: its kind, and what it says.
    #[cfg(any(
        feature = "session",
        feature = "token",
        feature = "webauthn",
        feature = "webhook-sign"
    ))]
    #[must_use]
    pub(crate) fn of(error: &impl Kinded) -> Self {
        Self::new(Kinded::kind(error), error)
    }

    /// A request that is not JSON of the shape the function reads. The
    /// message says where, and quotes nothing of what was given, since that
    /// may hold a secret.
    #[must_use]
    pub fn request(error: &serde_json::Error) -> Self {
        Self::new(
            Self::REQUEST,
            format_args!(
                "the request cannot be read, at line {} column {}",
                error.line(),
                error.column()
            ),
        )
    }

    /// The same, saying `value` under `name` as well.
    #[must_use]
    pub fn with(mut self, name: &str, value: impl Into<Value>) -> Self {
        self.detail.insert(name.to_owned(), value.into());
        self
    }

    /// The failure as JSON, `{ "kind", "message", "detail" }`, for a host
    /// that is handed text alone.
    #[must_use]
    pub fn json(&self) -> String {
        written(&json!({ "kind": self.kind, "message": self.message, "detail": self.detail }))
    }
}

/// Two failures are told apart by their kind, their words and their detail,
/// which are written from the engine's error, so neither the error nor what
/// it said adds anything to compare: a failure a host is handed back, which
/// carries neither, is the one the engine answered.
impl PartialEq for Failure {
    fn eq(&self, other: &Self) -> bool {
        (self.kind, &self.message, &self.detail) == (other.kind, &other.message, &other.detail)
    }
}

impl Eq for Failure {}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.kind, self.message)
    }
}

impl std::error::Error for Failure {}

/// An engine's error, which names its kind as every language does, and
/// says the rest in words that quote no secret.
#[cfg(any(
    feature = "session",
    feature = "token",
    feature = "webauthn",
    feature = "webhook-sign"
))]
pub(crate) trait Kinded: fmt::Display {
    /// The name of its kind.
    fn kind(&self) -> &'static str;
}

/// The request `json` holds, read as `T`.
#[cfg(any(
    feature = "cassette",
    feature = "cloudevents",
    feature = "doctor",
    feature = "egress",
    feature = "hls",
    feature = "http",
    feature = "locale",
    feature = "messageformat",
    feature = "problem",
    feature = "redact",
    feature = "schedule",
    feature = "secret",
    feature = "session",
    feature = "statement",
    feature = "token",
    feature = "webauthn",
    feature = "webhook"
))]
pub(crate) fn read<'a, T: serde::Deserialize<'a>>(json: &'a str) -> Result<T, Failure> {
    serde_json::from_str(json).map_err(|error| Failure::request(&error))
}

/// A language tag's refusal, as the host is told it: its kind, and the
/// part of the tag it is refused for, where it names one, as `subtag` in
/// its detail, from which a package builds its own error.
#[cfg(any(feature = "locale", feature = "messageformat"))]
pub(crate) fn tag(error: &lunarlight_locale::TagError) -> Failure {
    use lunarlight_locale::TagError;
    let failure = Failure::new(error.kind(), error)
        .explained_by(error)
        .said_by(error);
    match error {
        TagError::Malformed { subtag }
        | TagError::Repeated { subtag }
        | TagError::Unregistered { subtag }
        | TagError::Unspellable { part: subtag }
        | TagError::NoLikelySubtags { language: subtag } => failure.with("subtag", subtag.as_str()),
        _ => failure,
    }
}

/// What `future` answers when it is polled once, its refusal told as
/// `refused` tells it. The ports an engine awaits here answer at once (the
/// crypto a webhook is checked with, the cassette a replay answers from), so
/// a future that is not ready then would wait for ever, and is answered as a
/// failure of its own.
///
/// # Errors
///
/// The refusal the future answers, as `refused` tells it, or a [`Failure`]
/// of kind `unanswered`, where the future waits.
#[cfg(any(
    feature = "cassette",
    feature = "token",
    feature = "webauthn",
    feature = "webhook"
))]
pub(crate) fn at_once<T, E>(
    future: impl std::future::Future<Output = Result<T, E>>,
    refused: impl FnOnce(E) -> Failure,
) -> Result<T, Failure> {
    match lunarlight_port::poll_once(future) {
        std::task::Poll::Ready(answer) => answer.map_err(refused),
        std::task::Poll::Pending => Err(Failure::new(
            Failure::UNANSWERED,
            "the engine waited for an answer the bridge never gives",
        )),
    }
}

/// `value` as JSON. Nothing that is handed out here can fail to be written:
/// every type is a tree of strings, numbers and lists.
pub(crate) fn written(value: &impl serde::Serialize) -> String {
    serde_json::to_string(value).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(any(
        feature = "cassette",
        feature = "token",
        feature = "webauthn",
        feature = "webhook"
    ))]
    #[test]
    fn a_future_that_waits_is_a_failure_of_its_own() {
        let told = |kind: &'static str| Failure::new(kind, "refused");
        assert_eq!(at_once(std::future::ready(Ok::<_, &str>(1)), told), Ok(1));
        let refused = at_once(std::future::ready(Err::<(), _>("bad_key")), told);
        assert_eq!(refused.unwrap_err().kind, "bad_key");
        let failure = at_once(std::future::pending::<Result<(), &str>>(), told).unwrap_err();
        assert_eq!(failure.kind, "unanswered");
    }

    #[test]
    fn a_request_that_cannot_be_read_says_where_and_not_what() {
        let error = serde_json::from_str::<Vec<u8>>("[1, \"hunter2\"]").unwrap_err();
        let failure = Failure::request(&error);
        assert_eq!(failure.kind, "request");
        assert_eq!(
            failure.to_string(),
            "request: the request cannot be read, at line 1 column 13"
        );
        assert!(!failure.message.contains("hunter2"));
        assert!(failure.detail.is_empty());
    }

    #[test]
    fn what_is_read_is_what_was_written() {
        #[cfg(any(
            feature = "cassette",
            feature = "cloudevents",
            feature = "doctor",
            feature = "egress",
            feature = "hls",
            feature = "http",
            feature = "locale",
            feature = "messageformat",
            feature = "problem",
            feature = "redact",
            feature = "schedule",
            feature = "statement",
            feature = "webhook"
        ))]
        assert_eq!(read::<Vec<u8>>("[1,2]"), Ok(vec![1, 2]));
        assert_eq!(written(&vec![1, 2]), "[1,2]");
    }

    #[test]
    fn failures_are_told_apart_by_their_kind_words_and_detail() {
        let failure = Failure::new("malformed", "the subtag is malformed");
        assert_eq!(failure, failure.clone());
        assert_ne!(failure, Failure::new("repeated", "the subtag is malformed"));
        assert_ne!(failure, Failure::new("malformed", "it is malformed"));
        assert_ne!(failure, failure.clone().with("subtag", "x"));
    }

    #[test]
    fn a_failure_is_written_with_what_else_it_says() {
        let failure = Failure::new("malformed", "the subtag is malformed").with("subtag", "x");
        assert_eq!(
            failure.json(),
            r#"{"detail":{"subtag":"x"},"kind":"malformed","message":"the subtag is malformed"}"#
        );
        assert_eq!(
            Failure::new(Failure::UNANSWERED, "it waited").json(),
            r#"{"detail":{},"kind":"unanswered","message":"it waited"}"#
        );
        let error: &dyn std::error::Error = &failure;
        assert_eq!(error.to_string(), "malformed: the subtag is malformed");
    }

    #[test]
    fn a_failure_carries_what_its_error_said_and_writes_none_of_it() {
        let error = lunarlight_said::Message::new("form.field", "the field is wrong".to_owned())
            .public("field", "name")
            .private("given", "hunter2");
        let plain = Failure::new("malformed", &error);
        let said = plain.clone().said_by(&error);
        assert_eq!(plain.said, None);
        assert_eq!(said.said.as_deref().map(Said::id), Some("form.field"));
        assert_eq!(
            said.said.as_deref().map(Said::json),
            Some(error.said().json())
        );
        assert_eq!(said, plain);
        assert_eq!(said.json(), plain.json());
        assert!(!format!("{said:?}").contains("hunter2"));
    }
}
