//! An answer that is kept: how long and by whom, the version it is, and a
//! request answered only where its client does not hold that version.

use std::convert::Infallible;
use std::fmt;
use std::sync::Arc;

use http::StatusCode;
use http::header::{CACHE_CONTROL, HeaderName};
use lunarlight_crypto::Digest;
use lunarlight_http::conditional::{Conditions, EntityTag, Revision, Weighed, not_modified_keeps};
use lunarlight_http::{CacheControl, CacheControlError};
use lunarlight_said::Sentence;

use crate::answer::{Answer, Answered, Outcome, Response, empty, vary_by};
use crate::extract::Extract;
use crate::feature::FeatureRefusal;
use crate::file::asked::conditions;
use crate::file::said;
use crate::held::holds;
use crate::incoming::Incoming;
use crate::messages;
#[cfg(feature = "compression")]
use crate::packed::stands_for;
use crate::refusal::Refusal;
use crate::wiring::Wiring;

/// The conditions a request is to be answered under, its `If-None-Match`
/// and the others of RFC 9110, section 13, for a handler to hand to
/// [`Cached::asked`] where it reads, and to [`precondition`] where it
/// changes something.
impl<C> Extract<C> for Conditions {
    type Refused = Infallible;

    fn wiring() -> Wiring {
        Wiring::nothing()
    }

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, Infallible> {
        Ok(conditions(incoming))
    }
}

/// An answer that says how long it is kept, and by whom, by a
/// `Cache-Control` (RFC 9111), and the version it is.
///
/// Its version is a [`Revision`] the handler knows, by an entity tag or the
/// time it was last changed at, or a tag [made from its
/// body](Self::etag_of_body). A handler that takes [`Conditions`] and hands
/// them over answers a client that holds the version with a `304`, which
/// says how long it is kept and which version it is and sends no body, and
/// one that asks for another with a `412`.
///
/// The body is made either way, so the `304` spares the line and not the
/// work. A handler that can tell the version without the work asks
/// [`Conditions::weigh`] first.
///
/// Its `Cache-Control` is the handler's own word: an answer to someone who
/// signed in is kept as it says, and is `private, no-store` without one. One
/// that sets a cookie is still kept by no cache that several clients share,
/// and one with a `Nonce` by none.
///
/// An answer that is no success, a refusal or a problem among them, is
/// answered as it is: how long a note is kept says nothing of there being
/// none.
///
/// ```
/// use std::task::Poll;
/// use std::time::Duration;
///
/// use lunarlight_http::{CacheControl, CacheDirective, Conditions};
/// use lunarlight_moth::{App, Cached, Refusal};
///
/// async fn rates(asked: Conditions) -> Result<Cached<&'static str>, Refusal> {
///     let minutes = CacheDirective::MaxAge(Duration::from_mins(5));
///     let kept = CacheControl::new([CacheDirective::Public, minutes])?;
///     Ok(Cached::new("1 EUR is 1.08 USD", kept).etag_of_body().asked(asked))
/// }
///
/// let app = App::new(()).get("/rates", rates)?;
/// let answered = |request: http::Request<Vec<u8>>| {
///     match lunarlight_port::poll_once(app.answer(request)) {
///         Poll::Ready(answer) => Ok(answer),
///         Poll::Pending => Err("the handler answers at once"),
///     }
/// };
/// let first = answered(http::Request::get("/rates").body(Vec::new())?)?;
/// assert_eq!(first.headers()["cache-control"], "public, max-age=300");
/// let again = http::Request::get("/rates").header("if-none-match", &first.headers()["etag"]);
/// let again = answered(again.body(Vec::new())?)?;
/// assert_eq!((again.status().as_u16(), again.body().len()), (304, 0));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone)]
pub struct Cached<A> {
    answer: A,
    kept: CacheControl,
    revision: Revision,
    of_body: bool,
    vary: Vec<String>,
    asked: Conditions,
}

impl<A> Cached<A> {
    /// `answer`, kept as `kept` says.
    #[must_use]
    pub fn new(answer: A, kept: CacheControl) -> Self {
        Self {
            answer,
            kept,
            revision: Revision::new(),
            of_body: false,
            vary: Vec::new(),
            asked: Conditions::default(),
        }
    }

    /// The same, of the version `revision`, in place of any said before.
    ///
    /// An answer told in several languages is another version in each, and
    /// its entity tag has to be another too: `Vary` keeps a cache from
    /// showing one to a reader of another, and not from taking a `304` for
    /// the one as leave to use the other. `Language::etag` of
    /// `lunarlight-moth-locale` puts the language into a tag, and a tag of
    /// the body, [`etag_of_body`](Self::etag_of_body), is another already.
    #[must_use]
    pub fn version(mut self, revision: Revision) -> Self {
        self.revision = revision;
        self
    }

    /// The same, its entity tag the SHA-256 of its body, in place of one
    /// its version has: two answers of the same bytes are one version, and
    /// a byte that differs is another.
    ///
    /// An answer whose body is still to be written, one of an
    /// [`AnswerStream`](crate::AnswerStream), has no body to take it of, and
    /// has the version it was given: two such answers of other bytes would
    /// have one tag, and a client would keep the first for the second.
    #[must_use]
    pub fn etag_of_body(mut self) -> Self {
        self.of_body = true;
        self
    }

    /// The same, depending on the request's headers `names` as well as on
    /// its path: a `Vary`, beside what the answer already depends on. A
    /// cache gives it only to a request that says the same in each.
    #[must_use]
    pub fn vary<'n>(mut self, names: impl IntoIterator<Item = &'n str>) -> Self {
        self.vary.extend(names.into_iter().map(str::to_owned));
        self
    }

    /// The same, answered under the conditions of its request.
    #[must_use]
    pub fn asked(mut self, asked: Conditions) -> Self {
        self.asked = asked;
        self
    }
}

/// How it is kept alone: what it answers is the application's.
impl<A> fmt::Debug for Cached<A> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Cached")
            .field("kept", &self.kept.to_string())
            .finish_non_exhaustive()
    }
}

impl<A: Answer> Answer for Cached<A> {
    fn answer(self) -> Answered {
        let mut answered = self.answer.answer();
        let Outcome::Response(response) = &mut answered.0 else {
            return answered;
        };
        if !response.status().is_success() {
            return answered;
        }
        let revision = if self.of_body && !holds(response) {
            let digest = Digest::of(response.body());
            self.revision
                .tagged(EntityTag::of_sha256(digest.as_bytes()))
        } else {
            self.revision
        };
        let headers = response.headers_mut();
        said(headers, CACHE_CONTROL, &self.kept.to_string());
        for (name, value) in revision.write() {
            said(headers, HeaderName::from_static(name), &value);
        }
        if !self.vary.is_empty() {
            vary_by(headers, &self.vary.join(","));
        }
        match self.asked.weigh(Some(&revision)) {
            Weighed::Holds => answered,
            Weighed::NotModified => unchanged(response, revision.tag().is_some()).answer(),
            Weighed::Failed => empty(StatusCode::PRECONDITION_FAILED).answer(),
        }
    }
}

/// The `304` in the place of `response`, whose version is `tagged` or is
/// not: with each of its headers that says nothing of a body.
fn unchanged(response: &Response, tagged: bool) -> Response {
    let mut unchanged = empty(StatusCode::NOT_MODIFIED);
    for (name, value) in response.headers() {
        if not_modified_keeps(name.as_str(), tagged) {
            unchanged.headers_mut().append(name, value.clone());
        }
    }
    #[cfg(feature = "compression")]
    stands_for(&mut unchanged, response);
    unchanged
}

/// Holds a request that changes something to the version it is for: `held`
/// is the version there is, or nothing where there is none yet.
///
/// A client that read a note at one version and changes it says so in an
/// `If-Match`, and is refused where another changed the note since, rather
/// than losing what the other wrote. One that means to make a note and no
/// more says `If-None-Match: *`. The check and the change are the handler's
/// to make as one, in a transaction or at a versionstamp: another request
/// may come between the two.
///
/// ```
/// use std::task::Poll;
///
/// use lunarlight_http::{Conditions, EntityTag, Revision};
/// use lunarlight_moth::{App, Refusal, precondition};
///
/// async fn save(asked: Conditions) -> Result<(), Refusal> {
///     let tag = EntityTag::read("\"v7\"").ok_or(Refusal::NotFound)?;
///     precondition(&asked, Some(&Revision::new().tagged(tag)))
/// }
///
/// let app = App::new(()).put("/note", save)?;
/// let status = |held: &str| -> Result<u16, Box<dyn std::error::Error>> {
///     let request = http::Request::put("/note").header("if-match", held).body(Vec::new())?;
///     match lunarlight_port::poll_once(app.answer(request)) {
///         Poll::Ready(answer) => Ok(answer.status().as_u16()),
///         Poll::Pending => Err("the handler answers at once".into()),
///     }
/// };
/// assert_eq!(status("\"v7\"")?, 204);
/// assert_eq!(status("\"v6\"")?, 412);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// # Errors
///
/// The refusal of the kind `precondition`, a `412`, made of an
/// [`OtherVersion`], where the request is for another version. A request
/// that reads and whose client holds the version is let past: its `304` is
/// [`Cached`]'s to answer.
pub fn precondition(asked: &Conditions, held: Option<&Revision>) -> Result<(), Refusal> {
    match asked.weigh(held) {
        Weighed::Holds | Weighed::NotModified => Ok(()),
        Weighed::Failed => Err(FeatureRefusal::new(
            OtherVersion,
            "precondition",
            StatusCode::PRECONDITION_FAILED,
        )
        .saying(
            OtherVersion::message(),
            [
                messages::feature_precondition_what(),
                messages::feature_precondition_means(),
                messages::feature_precondition_todo(),
            ],
        )
        .into()),
    }
}

/// That a request is for another version of what it names than there is,
/// which [`precondition`]'s refusal is made of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct OtherVersion;

impl OtherVersion {
    const fn message() -> Sentence<'static> {
        messages::feature_precondition_detail()
    }
}

impl fmt::Display for OtherVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&Self::message(), f)
    }
}

/// How an answer is kept is the application's to write, so one it cannot be
/// kept by is its fault: a `500`, a refusal of the kind `cache_control`.
impl From<CacheControlError> for Refusal {
    fn from(refused: CacheControlError) -> Self {
        FeatureRefusal::new(refused, "cache_control", StatusCode::INTERNAL_SERVER_ERROR)
            .because(Some(refused.kind()))
            .saying(
                refused.message(),
                [
                    messages::feature_cache_control_what(),
                    messages::feature_cache_control_means(),
                    messages::feature_cache_control_todo(),
                ],
            )
            .into()
    }
}

/// Answered as the refusal it is.
impl Answer for CacheControlError {
    fn answer(self) -> Answered {
        Refusal::from(self).answer()
    }
}

#[cfg(test)]
mod tests;
