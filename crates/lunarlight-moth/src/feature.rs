//! A refusal of a feature crate's own, which the pipeline answers as it
//! answers the core's.

use std::any::Any;
use std::fmt;
use std::sync::Arc;

use http::{HeaderMap, HeaderName, HeaderValue, StatusCode};

use crate::answer::{Answer, Answered};
use crate::refusal::Refusal;

/// What a refusal says happened where its crate explains it no better.
const WHAT: &str = "The request was refused.";

/// What a refusal means where its crate explains it no better.
const MEANS: &str = "The request was not acted on.";

/// What to do about a refusal where its crate explains it no better.
const TODO: &str = "Send the request as the application reads it.";

/// A refusal of a feature crate's own: why a request is not let in, in the
/// words and under the kind of the crate that refused it.
///
/// The core names no feature crate, so it knows none of their refusals. A
/// feature crate hands one over as this: its kind, its status, its
/// sentence, the reason of the component that refused it for the log, the
/// headers its answer carries, such as a challenge, and how it explains
/// itself as a problem. The pipeline answers it as it answers each
/// [`Refusal`] of the core's, as which it is
/// [`Refusal::Feature`]: as a problem document of the type `about:blank`,
/// or under the code [`App::codes`](crate::App::codes) names for it, with
/// a line in the log that says it was refused and why.
///
/// The value it was made of is kept, so that an application names a code
/// for it by what it is, through [`FeatureRefusal::refused`].
///
/// ```
/// use std::fmt;
///
/// use http::StatusCode;
/// use lunarlight_moth::{FeatureRefusal, Refusal};
///
/// /// A refusal of a feature crate's own.
/// #[derive(Debug, PartialEq)]
/// struct Closed;
///
/// impl fmt::Display for Closed {
///     fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
///         f.write_str("the shop is closed")
///     }
/// }
///
/// let refused = FeatureRefusal::new(Closed, "closed", StatusCode::SERVICE_UNAVAILABLE)
///     .because(Some("night"))
///     .explained("The shop is closed.", "No order was taken.", "Order again in the morning.");
/// let refusal = Refusal::from(refused);
/// assert_eq!(refusal.kind(), "closed");
/// assert_eq!(refusal.status(), StatusCode::SERVICE_UNAVAILABLE);
/// assert_eq!(refusal.to_string(), "the shop is closed");
/// assert!(matches!(
///     &refusal,
///     Refusal::Feature { refused } if refused.refused::<Closed>() == Some(&Closed)
/// ));
/// ```
#[derive(Clone)]
pub struct FeatureRefusal(Box<Said>);

/// What a [`FeatureRefusal`] holds, boxed so that the refusal is small: a
/// handler's `Result` with one as its error is handed back as cheaply as
/// its value.
#[derive(Clone)]
struct Said {
    kind: &'static str,
    status: StatusCode,
    sentence: String,
    cause: Option<&'static str>,
    headers: HeaderMap,
    explained: [&'static str; 3],
    refused: Arc<dyn Any + Send + Sync>,
}

impl FeatureRefusal {
    /// The refusal `refused`, of the kind `kind`, in `snake_case`,
    /// answered with `status`. Its sentence is what `refused` displays,
    /// which says what was refused and names nothing the request carried.
    #[must_use]
    pub fn new<R>(refused: R, kind: &'static str, status: StatusCode) -> Self
    where
        R: fmt::Display + Send + Sync + 'static,
    {
        Self(Box::new(Said {
            kind,
            status,
            sentence: refused.to_string(),
            cause: None,
            headers: HeaderMap::new(),
            explained: [WHAT, MEANS, TODO],
            refused: Arc::new(refused),
        }))
    }

    /// The same, its log line naming `cause` beside its sentence: the
    /// reason of the component that refused it, by that component's own
    /// name, which its answer never says.
    #[must_use]
    pub fn because(mut self, cause: Option<&'static str>) -> Self {
        self.0.cause = cause;
        self
    }

    /// The same, its answer carrying the header `name` of `value` beside
    /// the others, such as the challenge a `401` names.
    #[must_use]
    pub fn header(mut self, name: HeaderName, value: HeaderValue) -> Self {
        self.0.headers.append(name, value);
        self
    }

    /// The same, explained as a problem by what happened, what it means
    /// and what to do, each a sentence a person can act on.
    #[must_use]
    pub fn explained(
        mut self,
        what: &'static str,
        means: &'static str,
        todo: &'static str,
    ) -> Self {
        self.0.explained = [what, means, todo];
        self
    }

    /// Its kind, in `snake_case`: what a caller matches on, whatever the
    /// message is worded as.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.0.kind
    }

    /// The status the request is answered with.
    #[must_use]
    pub const fn status(&self) -> StatusCode {
        self.0.status
    }

    /// The reason of the component that refused it, for the log, where
    /// its crate names one.
    #[must_use]
    pub const fn cause(&self) -> Option<&'static str> {
        self.0.cause
    }

    /// The headers its answer carries beside the pipeline's own.
    #[must_use]
    pub const fn headers(&self) -> &HeaderMap {
        &self.0.headers
    }

    /// What happened, what it means and what to do, as it explains itself
    /// as a problem.
    #[must_use]
    pub const fn explanation(&self) -> [&'static str; 3] {
        self.0.explained
    }

    /// The value it was made of, where that is a `T`: what an application
    /// names a code by.
    #[must_use]
    pub fn refused<T: Any>(&self) -> Option<&T> {
        (*self.0.refused).downcast_ref::<T>()
    }

    /// Its sentence, and beside it the component's reason where its crate
    /// names one: what the application's log holds of it, and a problem's
    /// detail.
    pub(crate) fn detailed(&self) -> String {
        match self.0.cause {
            Some(cause) => format!("{} ({cause})", self.0.sentence),
            None => self.0.sentence.clone(),
        }
    }
}

/// Two are alike where they say the same, whatever value each was made of.
impl PartialEq for FeatureRefusal {
    fn eq(&self, other: &Self) -> bool {
        self.0.kind == other.0.kind
            && self.0.status == other.0.status
            && self.0.sentence == other.0.sentence
            && self.0.cause == other.0.cause
            && self.0.headers == other.0.headers
            && self.0.explained == other.0.explained
    }
}

impl Eq for FeatureRefusal {}

/// Its kind, its status and its cause: its sentence is its `Display`, and
/// the value it was made of is its crate's to show.
impl fmt::Debug for FeatureRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FeatureRefusal")
            .field("kind", &self.0.kind)
            .field("status", &self.0.status)
            .field("cause", &self.0.cause)
            .finish_non_exhaustive()
    }
}

/// Its sentence.
impl fmt::Display for FeatureRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0.sentence)
    }
}

impl std::error::Error for FeatureRefusal {}

impl From<FeatureRefusal> for Refusal {
    fn from(refused: FeatureRefusal) -> Self {
        Self::Feature { refused }
    }
}

/// Answered as the application answers each refusal.
impl Answer for FeatureRefusal {
    fn answer(self) -> Answered {
        Refusal::from(self).answer()
    }
}

#[cfg(test)]
mod tests {
    use http::header::WWW_AUTHENTICATE;

    use super::*;

    /// A refusal of a feature crate's.
    #[derive(Debug, PartialEq)]
    struct Unseen;

    impl fmt::Display for Unseen {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("the request carries no pass")
        }
    }

    /// The tests' refusal, with its cause and its challenge.
    fn unseen() -> FeatureRefusal {
        FeatureRefusal::new(Unseen, "no_pass", StatusCode::UNAUTHORIZED)
            .because(Some("expired"))
            .header(WWW_AUTHENTICATE, HeaderValue::from_static("Pass"))
            .explained("No pass.", "Not let in.", "Show a pass.")
    }

    #[test]
    fn a_feature_refusal_keeps_its_kind_status_sentence_and_cause() {
        let refused = unseen();
        assert_eq!(refused.kind(), "no_pass");
        assert_eq!(refused.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(refused.to_string(), "the request carries no pass");
        assert_eq!(refused.cause(), Some("expired"));
        assert_eq!(refused.detailed(), "the request carries no pass (expired)");
        assert_eq!(refused.headers().get(WWW_AUTHENTICATE).unwrap(), "Pass");
        assert_eq!(
            refused.explanation(),
            ["No pass.", "Not let in.", "Show a pass."]
        );
        assert_eq!(refused.refused::<Unseen>(), Some(&Unseen));
        assert_eq!(refused.refused::<String>(), None);
        assert_eq!(
            format!("{refused:?}"),
            r#"FeatureRefusal { kind: "no_pass", status: 401, cause: Some("expired"), .. }"#
        );
    }

    #[test]
    fn a_feature_refusal_with_nothing_more_is_its_sentence_and_a_plain_explanation() {
        let plain = FeatureRefusal::new(Unseen, "no_pass", StatusCode::FORBIDDEN);
        assert_eq!(plain.cause(), None);
        assert_eq!(plain.detailed(), "the request carries no pass");
        assert!(plain.headers().is_empty());
        assert_eq!(plain.explanation(), [WHAT, MEANS, TODO]);
    }

    #[test]
    fn two_feature_refusals_are_alike_where_they_say_the_same() {
        assert_eq!(unseen(), unseen());
        assert_ne!(unseen(), unseen().because(None));
        assert_ne!(
            unseen(),
            FeatureRefusal::new(Unseen, "no_pass", StatusCode::UNAUTHORIZED)
        );
        let refusal = Refusal::from(unseen());
        assert_eq!(refusal.clone(), refusal);
        assert_eq!(refusal.kind(), "no_pass");
        assert_eq!(refusal.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(refusal.detailed(), "the request carries no pass (expired)");
        assert_eq!(refusal.allowed(), Vec::<http::Method>::new());
    }
}
