//! An `OpenID` provider's signing keys, fetched from where its metadata
//! says they are, kept, and fetched again as they are due.

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use jiff::Timestamp;
use lunarlight_clock::Clock;
use lunarlight_crypto::jws::Compact;
use lunarlight_crypto::{Algorithm, Jwk, JwkSet, KeyError, KeyKind, Limits};
use lunarlight_http::base::{Fault, host_and_port, origin_of};
use lunarlight_http::{Http, Method, Plain, Request};
use lunarlight_lock::Lock;
use lunarlight_secret::{Bound, Carried, Secret, SecretText};

use crate::address::{Tail, secure};
use crate::answer;
use crate::discovery::Metadata;
use crate::error::{Error, Reason};

pub(crate) mod freshness;

/// The member of a provider's metadata that says where its keys are.
const JWKS_URI: &str = "jwks_uri";

/// What a key set is asked for as: the media type RFC 7517 registers
/// (section 8.5.2), and plain JSON, which most providers answer it as.
const ACCEPTED: &str = "application/jwk-set+json, application/json";

/// The keys an `OpenID` provider signs its ID tokens with (RFC 7517),
/// fetched from the `jwks_uri` of its metadata and kept, for the check of
/// each token it signs.
///
/// A provider changes its keys, and signs with one no kept set holds
/// (`OpenID` Connect Core 1.0, section 10.1.1). So a set is fetched again
/// once it is due, and once more for a token that names a key it does not
/// hold. Whoever presents a token chooses the key it names, so a stranger
/// could have the provider asked for each made-up name. What they can have
/// done here is bounded:
///
/// - One request is under way at a time. Who comes meanwhile is answered
///   from the kept set where it holds the key, and waits otherwise.
/// - While a set is kept, or once a request failed, two requests are at
///   least [`between`](Self::between) apart, whoever asks and whatever for.
/// - An answer is read within [`limits`](Self::limits), on its bytes and on
///   its keys.
///
/// A set is kept as long as the answer's `Cache-Control` says (RFC 9111),
/// but no less than [`least`](Self::least) and no more than
/// [`most`](Self::most). While it cannot be fetched again it is still used,
/// until it is [`last`](Self::last) old and never after: a key its provider
/// took back is not trusted for as long as somebody keeps the provider out
/// of reach.
///
/// It is made from [`Metadata`] alone, which was read for the issuer that
/// was asked, so nobody names another place for the keys. The request goes
/// over `https`, or to this machine, and is held to the host of that URL:
/// a client that follows redirects follows none to another host, nor to
/// plain `http`.
///
/// It is held in memory and shared by reference, as one value for each
/// provider: nothing here is global, and the client and the clock are
/// handed over with each call. A call that is dropped, as its request goes
/// away, leaves the next to ask.
///
/// One that several requests of a Cloudflare Worker share is waited for inside
/// `apart` of `lunarlight-apart`: the runtime ends a request that waits for
/// another alone, and never drops what one it cut still held.
///
/// ```
/// use lunarlight_crypto::Algorithm;
/// use lunarlight_http::{Headers, Method, Response};
/// use lunarlight_oauth::{Metadata, ProviderKeys, Reason};
/// use lunarlight_testkit::{ScriptedHttp, StoppedClock, answered};
///
/// let document = r#"{"issuer":"https://id.example","jwks_uri":"https://id.example/keys"}"#;
/// let document = Response::new(200, Headers::new(), document);
/// let keys = ProviderKeys::new(&Metadata::read(&document, "https://id.example")?)?;
///
/// let clock = StoppedClock::default();
/// let http = ScriptedHttp::default().answering(
///     Method::Get,
///     "https://id.example/keys",
///     Response::new(200, Headers::new(), r#"{"keys":[]}"#),
/// );
/// // The provider is asked once, however many tokens name keys it has not.
/// for made_up in ["one", "two"] {
///     let refused = answered(keys.key(&http, &clock, Some(made_up), Algorithm::Ed25519))
///         .expect("the fakes answer at once")
///         .unwrap_err();
///     assert_eq!(refused.reason(), Reason::UnknownKey);
/// }
/// http.finish().expect("one request was sent");
/// # Ok::<(), lunarlight_oauth::Error>(())
/// ```
///
/// `Debug` prints the URL the keys are fetched from whole, since the
/// provider publishes it in its [`Metadata`], and each key's public half,
/// which it publishes for whoever checks its tokens. A private or a shared
/// key, which no provider should publish, is shown by its kind alone.
#[derive(Debug)]
pub struct ProviderKeys {
    issuer: String,
    uri: String,
    /// The host of `uri`, which the request is held to.
    place: Carried,
    least: Duration,
    most: Duration,
    last: Duration,
    between: Duration,
    limits: Limits,
    /// Held by whoever asks the provider, across the request.
    turn: Lock<()>,
    /// What is known, locked for a moment and never across the request.
    memory: Mutex<Memory>,
}

/// What is known of a provider's keys.
#[derive(Debug, Default)]
struct Memory {
    kept: Option<Kept>,
    tried: Option<Tried>,
}

/// A set that was read.
#[derive(Debug)]
struct Kept {
    keys: JwkSet,
    /// When it was read.
    at: Timestamp,
    /// How long it is used before it is due.
    lasts: Duration,
}

/// The last request for the set.
#[derive(Debug)]
struct Tried {
    /// When it was sent, and once it was answered, when it was.
    at: Timestamp,
    /// Why it gave no set, where it failed. None for one whose call was
    /// dropped before it was answered.
    failed: Option<Error>,
}

/// The key a token is checked with, as its header names it.
#[derive(Debug, Clone, Copy)]
struct Wanted<'a> {
    id: Option<&'a str>,
    algorithm: Algorithm,
}

impl Wanted<'_> {
    /// The set of the one key of `keys` that is wanted.
    ///
    /// Two keys of a set may share an id where they are of two kinds (RFC
    /// 7517, section 4.5), so the one of that id that fits is taken, and not
    /// the first. A token names its key where the set holds several
    /// (`OpenID` Connect Core 1.0, section 10.1), so one that names none is
    /// checked by the only key there is.
    ///
    /// # Errors
    ///
    /// [`Reason::UnknownKey`] where a key is named that the set does not
    /// hold, and [`Reason::UnfitKey`] where no key it holds is for the
    /// algorithm, or none is named and there is not one alone.
    fn among(self, keys: &JwkSet) -> Result<JwkSet, Error> {
        let fits = |key: &&Jwk| key.fits(self.algorithm);
        let found = match self.id {
            Some(id) => {
                if keys.find(id).is_none() && !keys.skips(id) {
                    return Err(Error::new(Reason::UnknownKey));
                }
                keys.iter().filter(|key| key.id() == Some(id)).find(fits)
            }
            None => keys.only().filter(fits),
        };
        found
            .map(|key| JwkSet::of([key.clone()]))
            .ok_or_else(|| Error::new(Reason::UnfitKey))
    }
}

/// Whether less than `lasts` has passed from `at` to `now`. A clock set
/// back to before `at` cannot say how much has, so it is none that has not.
pub(crate) fn within(at: Timestamp, now: Timestamp, lasts: Duration) -> bool {
    Duration::try_from(now.duration_since(at)).is_ok_and(|passed| passed < lasts)
}

impl ProviderKeys {
    /// The least a set is kept, by default, whatever its answer says: five
    /// minutes, so that a provider that says `max-age=0` is not asked for
    /// each token.
    pub const LEAST: Duration = Duration::from_mins(5);

    /// The most a set is kept, by default, whatever its answer says: a day,
    /// so that a key its provider takes back is let go of within one.
    pub const MOST: Duration = Duration::from_hours(24);

    /// How old a set grows, by default, before it is used no more though no
    /// other could be fetched: two days, a day past the longest it is kept.
    pub const LAST: Duration = Duration::from_hours(48);

    /// The least time between two requests, by default: thirty seconds.
    pub const BETWEEN: Duration = Duration::from_secs(30);

    /// The keys of the provider `metadata` is of, none fetched yet.
    ///
    /// # Errors
    ///
    /// [`Reason::Malformed`] where the metadata names no `jwks_uri` that was
    /// read, which an `OpenID` provider's does (`OpenID` Connect Discovery
    /// 1.0, section 3), and [`Reason::Url`] where it is plain `http` to
    /// another host than this machine, as metadata read allowing `http` may
    /// name, or its host is not one a request can be held to. Each names the
    /// endpoint.
    pub fn new(metadata: &Metadata) -> Result<Self, Error> {
        let at = |error: Error| error.at_endpoint(JWKS_URI);
        let uri = metadata
            .jwks_uri()
            .ok_or_else(|| at(Error::new(Reason::Malformed)))?;
        let uri = secure(uri, Tail::Query, Plain::Loopback).map_err(at)?;
        let place = place(uri, JWKS_URI).ok_or_else(|| at(Error::url(Fault::Host)))?;
        Ok(Self {
            issuer: metadata.issuer().to_owned(),
            uri: uri.to_owned(),
            place,
            least: Self::LEAST,
            most: Self::MOST,
            last: Self::LAST,
            between: Self::BETWEEN,
            limits: Limits::new(),
            turn: Lock::new(()),
            memory: Mutex::new(Memory::default()),
        })
    }

    /// It, keeping a set for `least` at least, in place of
    /// [`LEAST`](Self::LEAST).
    #[must_use]
    pub const fn least(mut self, least: Duration) -> Self {
        self.least = least;
        self
    }

    /// It, keeping a set for `most` at most, in place of
    /// [`MOST`](Self::MOST). It holds where [`least`](Self::least) is
    /// longer.
    #[must_use]
    pub const fn most(mut self, most: Duration) -> Self {
        self.most = most;
        self
    }

    /// It, using no set that was read `last` ago or longer, in place of
    /// [`LAST`](Self::LAST), whatever the other times say.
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

    /// It, reading an answer within `limits`, in place of 256 KiB and 64
    /// keys.
    #[must_use]
    pub const fn limits(mut self, limits: Limits) -> Self {
        self.limits = limits;
        self
    }

    /// The issuer whose keys they are, as its metadata was read for it.
    #[must_use]
    pub fn issuer(&self) -> &str {
        &self.issuer
    }

    /// Where the keys are fetched from: the `jwks_uri` of the metadata.
    #[must_use]
    pub fn jwks_uri(&self) -> &str {
        &self.uri
    }

    /// The set of the one key a token is checked with, whose header names
    /// `id` as its `kid`, where it names one, and `algorithm`: from the kept
    /// set, or fetched through `http` where that is due at the time `clock`
    /// reads, or does not hold the key.
    ///
    /// The answer is a set, as what checks a token takes one, and holds no
    /// key but the one that is for the algorithm.
    ///
    /// # Errors
    ///
    /// [`Reason::UnknownKey`] where the provider publishes no key of that
    /// id, and [`Reason::UnfitKey`] where the key it publishes is for
    /// another algorithm or use, or cannot be read, or the token names none
    /// and there is not one alone; an algorithm of a shared secret fits no
    /// key a provider publishes. Where the set could not be fetched and none
    /// that is kept has the key: [`Reason::Unanswered`] where nothing
    /// answered; [`Reason::RateLimited`], [`Reason::Busy`] and
    /// [`Reason::Refused`] for a status that is no success, a redirect not followed among them;
    /// [`Reason::TooLarge`] for an answer past the limits; and
    /// [`Reason::Malformed`] for one that is no key set. The last failure is
    /// answered again until the provider may be asked again.
    pub async fn key<H, C>(
        &self,
        http: &H,
        clock: &C,
        id: Option<&str>,
        algorithm: Algorithm,
    ) -> Result<JwkSet, Error>
    where
        H: Http + ?Sized,
        C: Clock + ?Sized,
    {
        if algorithm.key() == KeyKind::Shared {
            return Err(Error::new(Reason::UnfitKey));
        }
        let wanted = Wanted { id, algorithm };
        let _turn = if let Some(turn) = self.turn.try_lock() {
            turn
        } else {
            if let Some(key) = self.held(wanted, clock.now()) {
                return Ok(key);
            }
            self.turn.lock().await
        };
        // Whoever held the turn before may have fetched what is wanted.
        let now = clock.now();
        if let Some(answered) = self.answered(wanted, now) {
            return answered;
        }
        // Written before the request is sent: a call that is dropped while
        // it waits has had the provider asked all the same.
        self.memory().tried = Some(Tried {
            at: now,
            failed: None,
        });
        match self.fetched(http).await {
            Ok((keys, lasts)) => {
                let at = clock.now();
                let found = wanted.among(&keys);
                *self.memory() = Memory {
                    kept: Some(Kept { keys, at, lasts }),
                    tried: Some(Tried { at, failed: None }),
                };
                found
            }
            Err(failed) => {
                let at = clock.now();
                self.memory().tried = Some(Tried {
                    at,
                    failed: Some(failed.clone()),
                });
                self.held(wanted, at).ok_or(failed)
            }
        }
    }

    /// The set of the one key the JWS `token` is checked with, as
    /// [`key`](Self::key) answers it for the `kid` and the `alg` its header
    /// names.
    ///
    /// Nothing the token says is believed: its header says which key to look
    /// for, and what checks the token takes the algorithms it accepts. A
    /// caller that holds a token to its issuer, its audience and its times
    /// first asks a provider nothing for a token that cannot pass.
    ///
    /// # Errors
    ///
    /// [`Reason::Malformed`] where `token` is no JWS in the compact form,
    /// marks a member of its header as critical or names no algorithm JWS
    /// registers a signature under, and as [`key`](Self::key) says.
    pub async fn key_of<H, C>(&self, http: &H, clock: &C, token: &str) -> Result<JwkSet, Error>
    where
        H: Http + ?Sized,
        C: Clock + ?Sized,
    {
        let malformed = |_| Error::new(Reason::Malformed);
        let token = Compact::read(token).map_err(malformed)?;
        let algorithm = token.algorithm(&Algorithm::ALL).map_err(malformed)?;
        self.key(http, clock, token.key_id(), algorithm).await
    }

    /// What is known, locked for a stretch of code that does not wait.
    fn memory(&self) -> MutexGuard<'_, Memory> {
        self.memory.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The key `wanted` of the kept set, where that holds it and is not past
    /// its last at `now`, whether it is due or not.
    fn held(&self, wanted: Wanted<'_>, now: Timestamp) -> Option<JwkSet> {
        self.memory()
            .kept
            .as_ref()
            .filter(|kept| within(kept.at, now, self.last))
            .and_then(|kept| wanted.among(&kept.keys).ok())
    }

    /// What `wanted` is answered at `now` with no request, or nothing where
    /// the provider is to be asked.
    ///
    /// A set that is not due answers for every key it holds. For any other,
    /// the provider is asked unless it was within the least time, and then
    /// what is known answers: the kept set, though it is due, or why the
    /// last request failed. Where neither is known, as nothing was kept and
    /// the last call was dropped, the provider is asked at once, as every
    /// sign-in waits for the first set.
    fn answered(&self, wanted: Wanted<'_>, now: Timestamp) -> Option<Result<JwkSet, Error>> {
        let memory = self.memory();
        let kept = memory
            .kept
            .as_ref()
            .filter(|kept| within(kept.at, now, self.last));
        let found = kept.map(|kept| wanted.among(&kept.keys));
        let due = kept.is_none_or(|kept| !within(kept.at, now, kept.lasts));
        let unknown = matches!(&found, Some(Err(error)) if error.reason() == Reason::UnknownKey);
        if !due && !unknown {
            return found;
        }
        let tried = memory
            .tried
            .as_ref()
            .filter(|tried| within(tried.at, now, self.between))?;
        match (found, &tried.failed) {
            (Some(Ok(key)), _) => Some(Ok(key)),
            (_, Some(failed)) => Some(Err(failed.clone())),
            (found, None) => found,
        }
    }

    /// The set the provider answers through `http`, and how long it is
    /// kept.
    async fn fetched<H: Http + ?Sized>(&self, http: &H) -> Result<(JwkSet, Duration), Error> {
        let mut request = Request::new(Method::Get, SecretText::plain(self.uri.as_str()))
            .accepting(ACCEPTED)
            .at_most(self.limits.most_bytes());
        request.carries = vec![self.place.clone()];
        let response = http
            .send(request)
            .await
            .map_err(|_| Error::new(Reason::Unanswered))?;
        let body = answer::body_within(&response, self.limits.most_bytes())?;
        let keys = JwkSet::read_within(body, self.limits).map_err(|refused| unread(&refused))?;
        let lasts = freshness::of(&response.headers)
            .max(self.least)
            .min(self.most);
        Ok((keys, lasts))
    }
}

/// Why an answer is no key set: more keys than are read, or no set.
fn unread(refused: &KeyError) -> Error {
    Error::new(match refused.reason() {
        lunarlight_crypto::Reason::TooLarge => Reason::TooLarge,
        _ => Reason::Malformed,
    })
}

/// The host of `uri`, as a request is held to one: by a secret named `name`
/// bound to it, of which a request keeps the name and the hosts alone. What
/// is fetched there is no secret; what is held is where it comes from. None
/// where the host is neither a name DNS writes nor an address.
pub(crate) fn place(uri: &str, name: &'static str) -> Option<Carried> {
    let origin = origin_of(uri)?;
    let (scheme, authority) = origin.split_once("://")?;
    let (host, _) = host_and_port(authority).ok()?;
    let bound = Bound::new([host]).ok()?;
    let bound = if scheme == "http" {
        bound.over_plain()
    } else {
        bound
    };
    Secret::<String>::named(name, "").bound_to(bound).carried()
}

#[cfg(test)]
mod tests;
