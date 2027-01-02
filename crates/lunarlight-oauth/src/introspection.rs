//! An opaque access token, asked after at its issuer (RFC 7662).

use std::collections::HashMap;
use std::fmt;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use jiff::Timestamp;
use lunarlight_clock::Clock;
use lunarlight_crypto::Digest;
use lunarlight_crypto::jws::MOST_COMPACT_BYTES;
use lunarlight_http::{Http, Plain, Request, Response};
use lunarlight_json::Value;
use lunarlight_secret::{Secret, SecretText};

use crate::address::{Tail, secure};
use crate::answer::{self, member, text};
use crate::client::Client;
use crate::error::{Error, Reason};
use crate::form::{Form, Secrets};
use crate::granted::{AccessToken, unbound};
use crate::keys::within;
use crate::refused::AccessTokenError;
use crate::sending::Sending;
use crate::token::sendable;
use crate::token_form::TokenForm;

/// The opaque access tokens an API accepts, each asked after at the issuer
/// that gave it (RFC 7662): a token that says nothing by itself, which the
/// issuer's introspection endpoint says is active, for whom and until when.
///
/// The API asks as a [`Client`] of the issuer's, which proves itself as it
/// does at the token endpoint. That a token is active says no more than
/// that its issuer gave it and has not taken it back: an issuer that serves
/// several APIs says so of a token meant for another. So where the API
/// names [its audience](Self::audience) or [the issuer](Self::issuer), an
/// answer that does not say the same is refused, one that leaves it out
/// among them.
///
/// An answer that lets a token through is kept for a short time, so that a
/// client that calls often has its issuer asked once, and never past the
/// token's own expiry. For so long a token that is revoked is still taken.
/// It is kept in memory under the SHA-256 of the token, which is held
/// nowhere, and at most [`MOST_KEPT`](Self::MOST_KEPT) are, the oldest let
/// go of first.
///
/// An answer that refuses a token is kept too, for [`REFUSED`](Self::REFUSED)
/// at most, so that a token the issuer knows nothing of, sent over and over,
/// has it asked once in that time. A token refused may be good by then: it
/// was given a moment before to whoever sent it. An application whose tokens
/// have to work at once keeps none, with
/// [`keep_refused`](Self::keep_refused). Refusals are kept apart, at most
/// [`MOST_REFUSED`](Self::MOST_REFUSED) of them, so that whoever makes tokens
/// up pushes out no answer that serves.
///
/// Whoever sends another token each time has the issuer asked after each.
/// [`prefix`](Self::prefix) refuses one that is not written as the issuer
/// writes its own, and a rate limit is what holds the rest.
///
/// It is shared by reference, as one value for each issuer: nothing here is
/// global, and the client that sends and the clock are handed over with
/// each call.
///
/// ```
/// use lunarlight_http::{Headers, Method, Response};
/// use lunarlight_oauth::{Client, Introspector};
/// use lunarlight_secret::Secret;
/// use lunarlight_testkit::{ScriptedHttp, StoppedClock, answered};
///
/// let endpoint = "https://id.example/introspect";
/// let client = Client::basic("notes-api", Secret::named("CLIENT_SECRET", "s3cr3t"));
/// let api = Introspector::new(endpoint, client)?.audience("https://api.example");
///
/// let answer = r#"{"active":true,"aud":"https://api.example","scope":"notes:read"}"#;
/// let http = ScriptedHttp::default().answering(
///     Method::Post,
///     endpoint,
///     Response::new(200, Headers::new(), answer),
/// );
/// let clock = StoppedClock::default();
/// for _ in 0..2 {
///     let token = answered(api.check(&http, &clock, "2YotnFZ"))
///         .expect("the fakes answer at once")?;
///     assert_eq!(token.scopes(), ["notes:read"]);
/// }
/// // The issuer was asked once.
/// http.finish().expect("one request was sent");
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub struct Introspector {
    endpoint: String,
    sending: Sending,
    client: Client,
    issuer: Option<String>,
    audiences: Vec<String>,
    leeway: Duration,
    keep: Duration,
    /// How long one that refuses a token is.
    keep_refused: Duration,
    /// What a token starts with, one of them, where any is named.
    prefixes: Vec<String>,
    /// The answers that let a token through.
    kept: Answers<AccessToken>,
    /// Those that refused one.
    refused: Answers<AccessTokenError>,
}

/// What was answered, by the SHA-256 of the token, locked for a moment and
/// never across a request.
struct Answers<T>(Mutex<HashMap<Digest, Kept<T>>>);

/// What a token was answered with.
struct Kept<T> {
    says: T,
    /// When it was answered.
    at: Timestamp,
    /// How long it is taken for.
    lasts: Duration,
}

impl<T: Clone> Answers<T> {
    /// None yet.
    fn none() -> Self {
        Self(Mutex::new(HashMap::new()))
    }

    /// All of them, locked for a stretch of code that does not wait.
    fn locked(&self) -> MutexGuard<'_, HashMap<Digest, Kept<T>>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What is kept for the token of `hash`, where it is still taken at
    /// `now`.
    fn held(&self, hash: &Digest, now: Timestamp) -> Option<T> {
        self.locked()
            .get(hash)
            .filter(|kept| within(kept.at, now, kept.lasts))
            .map(|kept| kept.says.clone())
    }

    /// Keeps `kept` for the token of `hash`, and at most `most` in all, the
    /// oldest let go of first.
    fn hold(&self, hash: Digest, kept: Kept<T>, most: usize) {
        let mut answers = self.locked();
        // One that is asked again takes its own place, and no other's.
        answers.remove(&hash);
        if answers.len() >= most {
            let oldest = answers.iter().min_by_key(|(_, kept)| kept.at);
            if let Some(oldest) = oldest.map(|(hash, _)| *hash) {
                answers.remove(&oldest);
            }
        }
        answers.insert(hash, kept);
    }
}

/// Whether `refused` says what it will say a moment later too. A token that
/// is not valid yet soon is, and one that was not checked was not refused.
const fn stays(refused: &AccessTokenError) -> bool {
    !matches!(
        refused,
        AccessTokenError::NotYet | AccessTokenError::Unchecked(_)
    )
}

impl Introspector {
    /// How far the issuer's clock and this one may differ, by default: a
    /// minute.
    pub const LEEWAY: Duration = Duration::from_mins(1);

    /// How long an answer is kept, by default: thirty seconds.
    pub const KEEP: Duration = Duration::from_secs(30);

    /// The longest an answer is kept, whatever is asked: five minutes, for
    /// which a token that is revoked is still taken.
    pub const LONGEST: Duration = Duration::from_mins(5);

    /// The most answers that are kept.
    pub const MOST_KEPT: usize = 1024;

    /// The longest an answer that refuses a token is kept: ten seconds, for
    /// which a token given in the meantime is still refused.
    pub const REFUSED: Duration = Duration::from_secs(10);

    /// The most answers that refuse a token that are kept, beside the
    /// others.
    pub const MOST_REFUSED: usize = 1024;

    /// The tokens the introspection endpoint `endpoint` answers for, asked
    /// as `client`: the `introspection_endpoint` of the issuer's
    /// [`Metadata`](crate::Metadata), where it names one.
    ///
    /// # Errors
    ///
    /// [`Reason::Url`] where `endpoint` is not one a credential may be sent
    /// to.
    pub fn new(endpoint: &str, client: Client) -> Result<Self, Error> {
        Self::over(endpoint, client, Plain::Loopback, Sending::new())
    }

    /// The same, of an endpoint that may be plain `http` to any host, as
    /// [`Grant::allowing_http`](crate::Grant::allowing_http) says: for a
    /// network the caller trusts that serves no TLS, since the token and
    /// the client's proof can be read on the way.
    ///
    /// # Errors
    ///
    /// As [`new`](Self::new) says, but for plain `http`.
    pub fn new_allowing_http(endpoint: &str, client: Client) -> Result<Self, Error> {
        let sending = Sending::new().allowing_http();
        Self::over(endpoint, client, Plain::Allowed, sending)
    }

    /// The tokens `endpoint` answers for, asked as `sending` says.
    fn over(endpoint: &str, client: Client, http: Plain, sending: Sending) -> Result<Self, Error> {
        Ok(Self {
            endpoint: secure(endpoint, Tail::Query, http)?.to_owned(),
            sending,
            client,
            issuer: None,
            audiences: Vec::new(),
            leeway: Self::LEEWAY,
            keep: Self::KEEP,
            keep_refused: Self::REFUSED,
            prefixes: Vec::new(),
            kept: Answers::none(),
            refused: Answers::none(),
        })
    }

    /// It, taking a token only where the answer names `issuer` as its
    /// `iss`. An answer need not name one (RFC 7662, section 2.2), so this
    /// is for an issuer that does.
    #[must_use]
    pub fn issuer(mut self, issuer: &str) -> Self {
        self.issuer = Some(issuer.to_owned());
        self
    }

    /// It, taking a token only where the answer names `audience` in its
    /// `aud`, or another that was named so.
    #[must_use]
    pub fn audience(mut self, audience: &str) -> Self {
        self.audiences.push(audience.to_owned());
        self
    }

    /// It, taking a token only where it starts with `prefix`, or another
    /// that was named so: for an issuer that writes each of its tokens
    /// alike, as `nwt_` and what it drew. Any other is
    /// [`AccessTokenError::Malformed`], and nobody is asked after it.
    #[must_use]
    pub fn prefix(mut self, prefix: &str) -> Self {
        self.prefixes.push(prefix.to_owned());
        self
    }

    /// It, reading an answer with `leeway` either side of its times, in
    /// place of [`LEEWAY`](Self::LEEWAY).
    #[must_use]
    pub const fn leeway(mut self, leeway: Duration) -> Self {
        self.leeway = leeway;
        self
    }

    /// It, keeping an answer for `keep`, in place of [`KEEP`](Self::KEEP),
    /// and never longer than [`LONGEST`](Self::LONGEST). One that refuses a
    /// token is kept no longer either. With none, the issuer is asked each
    /// time.
    #[must_use]
    pub fn keep(mut self, keep: Duration) -> Self {
        self.keep = keep.min(Self::LONGEST);
        self
    }

    /// It, keeping an answer that refuses a token for `keep`, in place of
    /// [`REFUSED`](Self::REFUSED), and never longer than that. With none, the
    /// issuer is asked each time after a token it refused, for an application
    /// whose tokens have to work the moment they are given: a rate limit is
    /// then all that holds whoever sends one over and over.
    #[must_use]
    pub fn keep_refused(mut self, keep: Duration) -> Self {
        self.keep_refused = keep.min(Self::REFUSED);
        self
    }

    /// The access token `presented`, where its issuer says it is one the
    /// API accepts, at the time `clock` reads: from a kept answer, or asked
    /// after through `http`. `presented` is what the request's
    /// `Authorization` carries after `Bearer`.
    ///
    /// # Errors
    ///
    /// Why it is refused: [`AccessTokenError::Malformed`] where it is no bearer
    /// token, longer than 16 KiB, or starts as none of the issuer's does,
    /// and nobody is asked after it;
    /// [`AccessTokenError::Inactive`]; [`AccessTokenError::Bound`] and [`AccessTokenError::Type`]
    /// where the answer's `token_type` is `DPoP` or any other than
    /// `Bearer`; [`AccessTokenError::Issuer`], [`AccessTokenError::Audience`],
    /// [`AccessTokenError::Expired`] and [`AccessTokenError::NotYet`]. It is
    /// [`AccessTokenError::Unchecked`] where the issuer did not answer
    /// ([`Reason::Unanswered`]), refused the API's own credentials or
    /// answered with another status than success, or answered what RFC 7662
    /// does not write.
    pub async fn check<H, C>(
        &self,
        http: &H,
        clock: &C,
        presented: &str,
    ) -> Result<AccessToken, AccessTokenError>
    where
        H: Http + ?Sized,
        C: Clock + ?Sized,
    {
        let long = presented.len() > MOST_COMPACT_BYTES;
        if long || !sendable(presented) || !self.is_prefixed(presented) {
            return Err(AccessTokenError::Malformed);
        }
        let (hash, asked) = (Digest::of(presented), clock.now());
        let says = self.kept.held(&hash, asked);
        if let Some(says) = says {
            return Ok(says);
        }
        let refused = self.refused.held(&hash, asked);
        if let Some(refused) = refused {
            return Err(refused);
        }
        let response = http
            .send(self.asking(presented)?)
            .await
            .map_err(|_| Error::new(Reason::Unanswered))?;
        let now = clock.now();
        let says = self.read(&response, now);
        self.hold(hash, &says, now);
        says
    }

    /// Whether `presented` starts as the issuer writes its tokens, where it
    /// is named how.
    fn is_prefixed(&self, presented: &str) -> bool {
        let mut prefixes = self.prefixes.iter();
        self.prefixes.is_empty() || prefixes.any(|prefix| presented.starts_with(prefix.as_str()))
    }

    /// The request that asks after `presented` (RFC 7662, section 2.1): the
    /// `token`, that it is taken for an access token, and the client's
    /// parameters.
    fn asking(&self, presented: &str) -> Result<Request, Error> {
        self.sending
            .written(&self.endpoint, &self.client, Secrets::Sent, || {
                let mut form = Form::new();
                form.secret("token", &Secret::named("access_token", presented))?;
                form.plain("token_type_hint", "access_token")?;
                form.then(&self.client.form()?)?;
                Ok(form)
            })
    }

    /// What `response` says of a token, where the API accepts it at `now`.
    fn read(&self, response: &Response, now: Timestamp) -> Result<AccessToken, AccessTokenError> {
        let document = answer::object(answer::body(response)?)?;
        let root = document.root();
        match member(&root, "active").map(|active| active.value()) {
            Some(Value::Bool(true)) => {}
            Some(Value::Bool(false)) => return Err(AccessTokenError::Inactive),
            _ => return Err(Error::new(Reason::Malformed).into()),
        }
        unbound(&root)?;
        // A refresh token is active too, and one that was stolen is not to
        // open an API: an answer that says what type a token is, says it.
        match text(&root, "token_type")?.map(str::to_ascii_lowercase) {
            None => {}
            Some(kind) if kind == "bearer" => {}
            Some(kind) if kind == "dpop" => return Err(AccessTokenError::Bound),
            Some(_) => return Err(AccessTokenError::Type),
        }
        let says = AccessToken::read(&root, &TokenForm::rfc9068())?;
        if self.issuer.is_some() && says.issuer() != self.issuer.as_deref() {
            return Err(AccessTokenError::Issuer);
        }
        if !self.audiences.is_empty() && !says.is_for(&self.audiences) {
            return Err(AccessTokenError::Audience);
        }
        says.timely(now, self.leeway)?;
        Ok(says)
    }

    /// Keeps what a token of `hash` was answered with at `now`: `says`, for
    /// as long as it is kept, and no longer than until the token expires,
    /// the leeway not counted; or its refusal, for a moment, where it stays.
    fn hold(&self, hash: Digest, says: &Result<AccessToken, AccessTokenError>, now: Timestamp) {
        match says {
            Ok(says) => {
                let left = says.expires().map_or(self.keep, |ends| {
                    Duration::try_from(ends.duration_since(now)).unwrap_or_default()
                });
                let kept = Kept {
                    says: says.clone(),
                    at: now,
                    lasts: self.keep.min(left),
                };
                self.kept.hold(hash, kept, Self::MOST_KEPT);
            }
            Err(refused) if stays(refused) => {
                let kept = Kept {
                    says: refused.clone(),
                    at: now,
                    lasts: self.keep.min(self.keep_refused),
                };
                self.refused.hold(hash, kept, Self::MOST_REFUSED);
            }
            Err(_) => {}
        }
    }
}

/// Shows where it asks and what it asks for, and nothing that was answered.
impl fmt::Debug for Introspector {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // A token may be written into the query of an endpoint.
        let endpoint = SecretText::plain(self.endpoint.as_str()).without_credentials();
        f.debug_struct("Introspector")
            .field("endpoint", &endpoint)
            .field("client", &self.client)
            .field("issuer", &self.issuer)
            .field("audiences", &self.audiences)
            .field("prefixes", &self.prefixes)
            .field("kept", &self.kept.locked().len())
            .field("refused", &self.refused.locked().len())
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests;
