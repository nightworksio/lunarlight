//! An issuer's metadata, fetched from where it publishes it, kept, and
//! fetched again as it is due.

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use jiff::Timestamp;
use lunarlight_clock::Clock;
use lunarlight_http::Http;
use lunarlight_http::base::Fault;
use lunarlight_lock::Lock;
use lunarlight_secret::Carried;

use crate::discovery::{Metadata, WellKnown};
use crate::error::{Error, Reason};
use crate::keys::{freshness, place, within};

/// What the request for the metadata is held to the host of, by name.
const METADATA: &str = "metadata";

/// The metadata of one issuer (`OpenID` Connect Discovery 1.0; RFC 8414),
/// fetched from where it publishes it and kept, so that an application
/// that signs people in is not stopped by a provider that is out of reach
/// for a while.
///
/// What it does is bounded as [`ProviderKeys`](crate::ProviderKeys)
/// bounds a set of keys:
///
/// - One request is under way at a time. Who comes meanwhile is answered
///   from the kept metadata where there is one, and waits otherwise.
/// - While metadata is kept, or once a request failed, two requests are at
///   least [`between`](Self::between) apart, whoever asks.
/// - An answer is read as [`Metadata::read`] reads it, within
///   [`MOST_ANSWER_BYTES`](crate::MOST_ANSWER_BYTES).
///
/// It is kept as long as the answer's `Cache-Control` says (RFC 9111), but
/// no less than [`least`](Self::least) and no more than
/// [`most`](Self::most). While it cannot be fetched again it is still
/// used, until it is [`last`](Self::last) old and never after: an issuer
/// may move an endpoint, and one it left is not asked for ever.
///
/// The request goes over `https`, or to this machine, and is held to the
/// issuer's host: a client that follows redirects follows none to another
/// host, nor to plain `http`. An answer is read for the issuer it was made
/// for alone, so nobody names another.
///
/// It is held in memory and shared by reference, as one value for each
/// issuer: nothing here is global, and the client and the clock are handed
/// over with each call. A call that is dropped, as its request goes away,
/// leaves the next to ask.
///
/// ```
/// use lunarlight_http::{Headers, Method, Response};
/// use lunarlight_oauth::{ProviderMetadata, WellKnown};
/// use lunarlight_testkit::{ScriptedHttp, StoppedClock, answered};
///
/// let kept = ProviderMetadata::new(WellKnown::OpenIdConfiguration, "https://id.example")?;
/// let document = r#"{"issuer":"https://id.example","token_endpoint":"https://id.example/token"}"#;
/// let http = ScriptedHttp::default().answering(
///     Method::Get,
///     kept.url(),
///     Response::new(200, Headers::new(), document),
/// );
/// let clock = StoppedClock::default();
/// // The issuer is asked once, however often its metadata is wanted.
/// for _ in 0..2 {
///     let metadata = answered(kept.metadata(&http, &clock))
///         .expect("the fakes answer at once")?;
///     assert_eq!(metadata.token_endpoint(), Some("https://id.example/token"));
/// }
/// http.finish().expect("one request was sent");
/// # Ok::<(), lunarlight_oauth::Error>(())
/// ```
///
/// `Debug` prints the issuer and the URL whole, and the metadata kept,
/// since the issuer publishes each to anybody who asks.
#[derive(Debug)]
pub struct ProviderMetadata {
    issuer: String,
    url: String,
    /// The host of `url`, which the request is held to.
    place: Carried,
    least: Duration,
    most: Duration,
    last: Duration,
    between: Duration,
    /// Held by whoever asks the issuer, across the request.
    turn: Lock<()>,
    /// What is known, locked for a moment and never across the request.
    memory: Mutex<Memory>,
}

/// What is known of an issuer's metadata.
#[derive(Debug, Default)]
struct Memory {
    kept: Option<Kept>,
    tried: Option<Tried>,
}

/// Metadata that was read.
#[derive(Debug)]
struct Kept {
    metadata: Metadata,
    /// When it was read.
    at: Timestamp,
    /// How long it is used before it is due.
    lasts: Duration,
}

/// The last request for the metadata.
#[derive(Debug)]
struct Tried {
    /// When it was sent, and once it was answered, when it was.
    at: Timestamp,
    /// Why it gave no metadata, where it failed. None for one whose call
    /// was dropped before it was answered.
    failed: Option<Error>,
}

impl ProviderMetadata {
    /// The least metadata is kept, by default, whatever its answer says:
    /// five minutes, so that an issuer that says `max-age=0` is not asked
    /// for each sign-in.
    pub const LEAST: Duration = Duration::from_mins(5);

    /// The most metadata is kept, by default, whatever its answer says: a
    /// day, so that an endpoint the issuer moves is followed within one.
    pub const MOST: Duration = Duration::from_hours(24);

    /// How old metadata grows, by default, before it is used no more though
    /// none other could be fetched: a week. What it names is no key, and an
    /// issuer moves an endpoint seldom, so it is used longer than a set of
    /// keys is.
    pub const LAST: Duration = Duration::from_hours(168);

    /// The least time between two requests, by default: thirty seconds.
    pub const BETWEEN: Duration = Duration::from_secs(30);

    /// The metadata of `issuer`, published where `well_known` says, none
    /// fetched yet.
    ///
    /// # Errors
    ///
    /// [`Reason::Url`] where `issuer` is not one a credential may be sent
    /// to, or has a query or a fragment, as [`WellKnown::url`] says, or its
    /// host is not one a request can be held to.
    pub fn new(well_known: WellKnown, issuer: &str) -> Result<Self, Error> {
        let url = well_known.url(issuer)?;
        let place = place(&url, METADATA).ok_or_else(|| Error::url(Fault::Host))?;
        Ok(Self {
            issuer: issuer.to_owned(),
            url,
            place,
            least: Self::LEAST,
            most: Self::MOST,
            last: Self::LAST,
            between: Self::BETWEEN,
            turn: Lock::new(()),
            memory: Mutex::new(Memory::default()),
        })
    }

    /// It, keeping metadata for `least` at least, in place of
    /// [`LEAST`](Self::LEAST).
    #[must_use]
    pub const fn least(mut self, least: Duration) -> Self {
        self.least = least;
        self
    }

    /// It, keeping metadata for `most` at most, in place of
    /// [`MOST`](Self::MOST). It holds where [`least`](Self::least) is
    /// longer.
    #[must_use]
    pub const fn most(mut self, most: Duration) -> Self {
        self.most = most;
        self
    }

    /// It, using no metadata that was read `last` ago or longer, in place
    /// of [`LAST`](Self::LAST), whatever the other times say.
    #[must_use]
    pub const fn last(mut self, last: Duration) -> Self {
        self.last = last;
        self
    }

    /// It, leaving `between` at least between two requests, in place of
    /// [`BETWEEN`](Self::BETWEEN).
    #[must_use]
    pub const fn between(mut self, between: Duration) -> Self {
        self.between = between;
        self
    }

    /// The issuer whose metadata it is, as it was handed over.
    #[must_use]
    pub fn issuer(&self) -> &str {
        &self.issuer
    }

    /// Where the metadata is fetched from.
    #[must_use]
    pub fn url(&self) -> &str {
        &self.url
    }

    /// The issuer's metadata: the kept one, or fetched through `http` where
    /// that is due at the time `clock` reads.
    ///
    /// # Errors
    ///
    /// Where it could not be fetched and none is kept that is younger than
    /// [`last`](Self::last): [`Reason::Unanswered`] where nothing answered,
    /// and as [`Metadata::read`] says of the answer. The last failure is
    /// answered again until the issuer may be asked again.
    pub async fn metadata<H, C>(&self, http: &H, clock: &C) -> Result<Metadata, Error>
    where
        H: Http + ?Sized,
        C: Clock + ?Sized,
    {
        let _turn = if let Some(turn) = self.turn.try_lock() {
            turn
        } else {
            if let Some(metadata) = self.held(clock.now()) {
                return Ok(metadata);
            }
            self.turn.lock().await
        };
        // Whoever held the turn before may have fetched it.
        let now = clock.now();
        if let Some(answered) = self.answered(now) {
            return answered;
        }
        // Written before the request is sent: a call that is dropped while
        // it waits has had the issuer asked all the same.
        self.memory().tried = Some(Tried {
            at: now,
            failed: None,
        });
        match self.fetched(http).await {
            Ok((metadata, lasts)) => {
                let at = clock.now();
                *self.memory() = Memory {
                    kept: Some(Kept {
                        metadata: metadata.clone(),
                        at,
                        lasts,
                    }),
                    tried: Some(Tried { at, failed: None }),
                };
                Ok(metadata)
            }
            Err(failed) => {
                let at = clock.now();
                self.memory().tried = Some(Tried {
                    at,
                    failed: Some(failed.clone()),
                });
                self.held(at).ok_or(failed)
            }
        }
    }

    /// What is known, locked for a stretch of code that does not wait.
    fn memory(&self) -> MutexGuard<'_, Memory> {
        self.memory.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The kept metadata, where it is not past its last at `now`, whether
    /// it is due or not.
    fn held(&self, now: Timestamp) -> Option<Metadata> {
        self.memory()
            .kept
            .as_ref()
            .filter(|kept| within(kept.at, now, self.last))
            .map(|kept| kept.metadata.clone())
    }

    /// What is answered at `now` with no request, or nothing where the
    /// issuer is to be asked.
    ///
    /// Metadata that is not due answers. Where it is due, the issuer is
    /// asked unless it was within the least time, and then what is known
    /// answers: the kept metadata, though it is due, or why the last
    /// request failed. Where neither is known, as nothing was kept and the
    /// last call was dropped, the issuer is asked at once, as every sign-in
    /// waits for the first metadata.
    fn answered(&self, now: Timestamp) -> Option<Result<Metadata, Error>> {
        let memory = self.memory();
        let kept = memory
            .kept
            .as_ref()
            .filter(|kept| within(kept.at, now, self.last));
        if let Some(fresh) = kept.filter(|kept| within(kept.at, now, kept.lasts)) {
            return Some(Ok(fresh.metadata.clone()));
        }
        let tried = memory
            .tried
            .as_ref()
            .filter(|tried| within(tried.at, now, self.between))?;
        match (kept, &tried.failed) {
            (Some(kept), _) => Some(Ok(kept.metadata.clone())),
            (None, Some(failed)) => Some(Err(failed.clone())),
            (None, None) => None,
        }
    }

    /// The metadata the issuer answers through `http`, and how long it is
    /// kept.
    async fn fetched<H: Http + ?Sized>(&self, http: &H) -> Result<(Metadata, Duration), Error> {
        let mut request = WellKnown::fetching(self.url.clone());
        request.carries = vec![self.place.clone()];
        let response = http
            .send(request)
            .await
            .map_err(|_| Error::new(Reason::Unanswered))?;
        let metadata = Metadata::read(&response, &self.issuer)?;
        let lasts = freshness::of(&response.headers)
            .max(self.least)
            .min(self.most);
        Ok((metadata, lasts))
    }
}

#[cfg(test)]
mod tests;
