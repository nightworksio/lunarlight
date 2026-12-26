//! A JWT access token held to what an API accepts (RFC 9068), before any
//! key is asked for and then by the key its issuer publishes.

use std::time::Duration;

use jiff::Timestamp;
use lunarlight_clock::Clock;
use lunarlight_crypto::jws::Compact;
use lunarlight_crypto::{Algorithm, KeyKind, Verifier};
use lunarlight_http::Http;

use crate::answer;
use crate::granted::{AccessToken, unbound};
use crate::keys::ProviderKeys;
use crate::refused::Refused;

/// What a JWT access token's header says it is (RFC 9068, section 2.1).
const TYPE: &str = "at+jwt";

/// What a media type may be written with before it, which a `typ` may leave
/// out (RFC 7515, section 4.1.9).
const APPLICATION: &str = "application/";

/// The JWT access tokens an API accepts (RFC 9068): of which issuers, for
/// which audience, and signed how.
///
/// The API names each of these, and a token chooses none: what it says of
/// its issuer only picks among those named, its key is the one that issuer
/// publishes ([`ProviderKeys`]) and never one it carries or links to, and
/// its algorithm is one the API takes (RFC 8725, sections 3.1 and 3.8).
///
/// A token says it is an access token by its `typ`, `at+jwt`. An ID token
/// does not, so none passes for one, though the same issuer signed it with
/// the same key and it is for the same audience (RFC 8725, section 3.11).
///
/// ```
/// use lunarlight_crypto::Algorithm;
/// use lunarlight_crypto_rustcrypto::RustCrypto;
/// use lunarlight_http::{Headers, Response};
/// use lunarlight_oauth::{AccessTokens, Metadata, ProviderKeys, Refused};
/// use lunarlight_testkit::{FakeClock, ScriptedHttp, answered};
///
/// let document = r#"{"issuer":"https://id.example","jwks_uri":"https://id.example/keys"}"#;
/// let document = Response::new(200, Headers::new(), document);
/// let keys = ProviderKeys::new(&Metadata::read(&document, "https://id.example")?)?;
///
/// let api = AccessTokens::new(keys, "https://api.example", &[Algorithm::EcdsaP256Sha256]);
/// let (http, clock) = (ScriptedHttp::default(), FakeClock::default());
/// let refused = answered(api.check(&http, &clock, &RustCrypto::verifying(), "made up"));
/// assert_eq!(refused.expect("the fakes answer at once"), Err(Refused::Malformed));
/// // Its issuer was asked for no key.
/// http.finish().expect("no request was sent");
/// # Ok::<(), lunarlight_oauth::Error>(())
/// ```
#[derive(Debug)]
pub struct AccessTokens {
    issuers: Vec<ProviderKeys>,
    audiences: Vec<String>,
    algorithms: Vec<Algorithm>,
    leeway: Duration,
}

/// A token that could pass: all it says is as it has to be, and its
/// signature is still to be checked.
struct Screened<'t, 'k> {
    read: Compact<'t>,
    algorithm: Algorithm,
    keys: &'k ProviderKeys,
    says: AccessToken,
}

impl AccessTokens {
    /// How far the issuer's clock and this one may differ, by default: a
    /// minute.
    pub const LEEWAY: Duration = Duration::from_mins(1);

    /// The access tokens of the issuer whose keys are `keys`, for the API
    /// `audience` names, signed with one of `algorithms`.
    ///
    /// The audience is what the issuer writes as `aud`: the API's own
    /// identifier, most often its URL (RFC 8707). An algorithm of a shared
    /// secret is never taken, though it is named, since nobody publishes
    /// the secret; and with none named, no token is.
    #[must_use]
    pub fn new(keys: ProviderKeys, audience: &str, algorithms: &[Algorithm]) -> Self {
        Self {
            issuers: vec![keys],
            audiences: vec![audience.to_owned()],
            algorithms: algorithms.to_vec(),
            leeway: Self::LEEWAY,
        }
    }

    /// They, and those of another issuer. Of two with the keys of one
    /// issuer, the first is asked.
    #[must_use]
    pub fn with_issuer(mut self, keys: ProviderKeys) -> Self {
        self.issuers.push(keys);
        self
    }

    /// They, and those for another name the API is known by.
    #[must_use]
    pub fn with_audience(mut self, audience: &str) -> Self {
        self.audiences.push(audience.to_owned());
        self
    }

    /// They, read with `leeway` either side of their times, in place of
    /// [`LEEWAY`](Self::LEEWAY).
    #[must_use]
    pub const fn leeway(mut self, leeway: Duration) -> Self {
        self.leeway = leeway;
        self
    }

    /// The issuers named, in their order: those the API's
    /// [`ProtectedResource`](crate::ProtectedResource) lists.
    pub fn issuers(&self) -> impl Iterator<Item = &str> {
        self.issuers.iter().map(ProviderKeys::issuer)
    }

    /// The access token `presented`, where it is one the API accepts at the
    /// time `clock` reads: `presented` is what the request's
    /// `Authorization` carries after `Bearer`.
    ///
    /// Its signature is checked last, by `verifier`: the issuer's keys are
    /// asked for through `http`, where none that is kept will do, and only
    /// for a token that could pass. So a stranger has no issuer asked for a
    /// token of another audience, or one that expired.
    ///
    /// # Errors
    ///
    /// Why it is refused, in the order it is asked: [`Refused::Malformed`],
    /// [`Refused::Type`], [`Refused::Algorithm`], [`Refused::Bound`],
    /// [`Refused::Issuer`], [`Refused::Audience`], [`Refused::Expired`],
    /// [`Refused::NotYet`], [`Refused::UnknownKey`], [`Refused::UnfitKey`]
    /// and [`Refused::Signature`]; and [`Refused::Unchecked`] where its
    /// issuer's keys could not be had, as [`ProviderKeys::key`] says.
    pub async fn check<H, C, V>(
        &self,
        http: &H,
        clock: &C,
        verifier: &V,
        presented: &str,
    ) -> Result<AccessToken, Refused>
    where
        H: Http + ?Sized,
        C: Clock + ?Sized,
        V: Verifier,
    {
        let Screened {
            read,
            algorithm,
            keys,
            says,
        } = self.screened(presented, clock.now())?;
        let set = keys.key(http, clock, read.key_id(), algorithm).await?;
        let key = read.key(&set, algorithm)?;
        read.verify(verifier, algorithm, key).await?;
        Ok(says)
    }

    /// The token `presented` held at `now` to all but its signature.
    fn screened<'t>(
        &self,
        presented: &'t str,
        now: Timestamp,
    ) -> Result<Screened<'t, '_>, Refused> {
        let read = Compact::read(presented)?;
        // One with no signature has nothing a key could check.
        if read.signature().is_empty() {
            return Err(Refused::Malformed);
        }
        if !read.member("typ").is_some_and(is_access_token) {
            return Err(Refused::Type);
        }
        let algorithm = read.algorithm(&self.algorithms)?;
        if algorithm.key() == KeyKind::Shared {
            return Err(Refused::Algorithm);
        }
        let says = claims(read.payload())?;
        let keys = self
            .issuers
            .iter()
            .find(|keys| says.issuer() == Some(keys.issuer()))
            .ok_or(Refused::Issuer)?;
        if !says.is_for(&self.audiences) {
            return Err(Refused::Audience);
        }
        says.timely(now, self.leeway)?;
        Ok(Screened {
            read,
            algorithm,
            keys,
            says,
        })
    }
}

/// What the claims `payload` say, with nothing of it believed yet: a claim
/// that is not written as it has to be is the token's own fault, and not an
/// answer of its issuer's.
fn claims(payload: &[u8]) -> Result<AccessToken, Refused> {
    let document = answer::object(payload).map_err(|_| Refused::Malformed)?;
    let root = document.root();
    let says = AccessToken::read(&root).map_err(|_| Refused::Malformed)?;
    if !says.is_whole() {
        return Err(Refused::Malformed);
    }
    unbound(&root)?;
    Ok(says)
}

/// Whether `typ` says a JWT is an access token: `at+jwt`, in any case, as a
/// media type's name is read, with `application/` before it or not.
fn is_access_token(typ: &str) -> bool {
    let typ = typ.to_ascii_lowercase();
    typ.strip_prefix(APPLICATION).unwrap_or(&typ) == TYPE
}

#[cfg(test)]
mod tests;
