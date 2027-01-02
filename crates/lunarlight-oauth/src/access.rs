//! A JWT access token held to what an API accepts (RFC 9068), before any
//! key is asked for and then by the key its issuer publishes.

use std::time::Duration;

use jiff::Timestamp;
use lunarlight_clock::Clock;
use lunarlight_crypto::jws::Compact;
use lunarlight_crypto::{Algorithm, KeyKind, Verifier};
use lunarlight_http::Http;

use crate::answer;
use crate::error::Error;
use crate::granted::{AccessToken, unbound};
use crate::keys::ProviderKeys;
use crate::refused::AccessTokenError;
use crate::token_form::TokenForm;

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
/// An issuer that writes its access tokens another way has the API say which,
/// as a [`TokenForm`], for that issuer alone; the form then says what tells
/// the two apart.
///
/// ```
/// use lunarlight_crypto::Algorithm;
/// use lunarlight_crypto_rustcrypto::RustCrypto;
/// use lunarlight_http::{Headers, Response};
/// use lunarlight_oauth::{AccessTokenError, AccessTokens, Metadata, ProviderKeys};
/// use lunarlight_testkit::{ScriptedHttp, StoppedClock, answered};
///
/// let document = r#"{"issuer":"https://id.example","jwks_uri":"https://id.example/keys"}"#;
/// let document = Response::new(200, Headers::new(), document);
/// let keys = ProviderKeys::new(&Metadata::read(&document, "https://id.example")?)?;
///
/// let api = AccessTokens::new(keys, "https://api.example", &[Algorithm::EcdsaP256Sha256]);
/// let (http, clock) = (ScriptedHttp::default(), StoppedClock::default());
/// let refused = answered(api.check(&http, &clock, &RustCrypto::verifying(), "made up"));
/// assert_eq!(refused.expect("the fakes answer at once"), Err(AccessTokenError::Malformed));
/// // Its issuer was asked for no key.
/// http.finish().expect("no request was sent");
/// # Ok::<(), lunarlight_oauth::Error>(())
/// ```
#[derive(Debug)]
pub struct AccessTokens {
    issuers: Vec<Issuer>,
    audiences: Vec<String>,
    algorithms: Vec<Algorithm>,
    leeway: Duration,
}

/// An issuer whose tokens are taken.
#[derive(Debug)]
struct Issuer {
    keys: ProviderKeys,
    form: TokenForm,
}

impl Issuer {
    /// The issuer whose keys are `keys`, which writes its tokens as RFC 9068
    /// has it.
    fn rfc9068(keys: ProviderKeys) -> Self {
        Self {
            keys,
            form: TokenForm::rfc9068(),
        }
    }

    /// The issuer whose keys are `keys`, which writes its tokens as `form`
    /// says.
    ///
    /// # Errors
    ///
    /// As [`TokenForm::suits`] says.
    fn writing(keys: ProviderKeys, form: TokenForm) -> Result<Self, Error> {
        form.suits(keys.issuer())?;
        Ok(Self { keys, form })
    }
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
        Self::of(Issuer::rfc9068(keys), audience, algorithms)
    }

    /// The same, of an issuer that writes its tokens as `form` says, and not
    /// as RFC 9068 does.
    ///
    /// # Errors
    ///
    /// [`Reason::Setting`](crate::Reason::Setting) where the form cannot
    /// tell an access token from an ID token, is of another issuer, or names
    /// a claim by nothing; and where the issuer is a template, as
    /// `https://id.example/{tenant}` is, which is the issuer of no token.
    pub fn of_form(
        keys: ProviderKeys,
        form: TokenForm,
        audience: &str,
        algorithms: &[Algorithm],
    ) -> Result<Self, Error> {
        Ok(Self::of(Issuer::writing(keys, form)?, audience, algorithms))
    }

    /// The access tokens of `issuer` alone.
    fn of(issuer: Issuer, audience: &str, algorithms: &[Algorithm]) -> Self {
        Self {
            issuers: vec![issuer],
            audiences: vec![audience.to_owned()],
            algorithms: algorithms.to_vec(),
            leeway: Self::LEEWAY,
        }
    }

    /// They, and those of another issuer. Of two with the keys of one
    /// issuer, the first is asked.
    #[must_use]
    pub fn with_issuer(mut self, keys: ProviderKeys) -> Self {
        self.issuers.push(Issuer::rfc9068(keys));
        self
    }

    /// They, and those of another issuer, which writes them as `form` says.
    /// No other issuer's are read so.
    ///
    /// # Errors
    ///
    /// As [`of_form`](Self::of_form) says.
    pub fn with_form(mut self, keys: ProviderKeys, form: TokenForm) -> Result<Self, Error> {
        self.issuers.push(Issuer::writing(keys, form)?);
        Ok(self)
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
        self.issuers.iter().map(|issuer| issuer.keys.issuer())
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
    /// Why it is refused, in the order it is asked: [`AccessTokenError::Malformed`],
    /// [`AccessTokenError::Algorithm`], [`AccessTokenError::Issuer`], [`AccessTokenError::Type`],
    /// [`AccessTokenError::Bound`], [`AccessTokenError::Audience`], [`AccessTokenError::Expired`],
    /// [`AccessTokenError::NotYet`], [`AccessTokenError::UnknownKey`], [`AccessTokenError::UnfitKey`]
    /// and [`AccessTokenError::Signature`]; and [`AccessTokenError::Unchecked`] where its
    /// issuer's keys could not be had, as [`ProviderKeys::key`] says. It is
    /// [`AccessTokenError::Malformed`] too where a claim is not there, or is not
    /// written, as its issuer's form has it.
    pub async fn check<H, C, V>(
        &self,
        http: &H,
        clock: &C,
        verifier: &V,
        presented: &str,
    ) -> Result<AccessToken, AccessTokenError>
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
    ) -> Result<Screened<'t, '_>, AccessTokenError> {
        let read = Compact::read(presented)?;
        // One with no signature has nothing a key could check.
        if read.signature().is_empty() {
            return Err(AccessTokenError::Malformed);
        }
        let algorithm = read.algorithm(&self.algorithms)?;
        if algorithm.key() == KeyKind::Shared {
            return Err(AccessTokenError::Algorithm);
        }
        let (keys, says) = self.claimed(&read)?;
        says.timely(now, self.leeway)?;
        Ok(Screened {
            read,
            algorithm,
            keys,
            says,
        })
    }

    /// What `read` claims, and the keys of the issuer it names, with nothing
    /// of it believed yet: a claim that is not written as it has to be is
    /// the token's own fault, and not an answer of its issuer's.
    fn claimed(
        &self,
        read: &Compact<'_>,
    ) -> Result<(&ProviderKeys, AccessToken), AccessTokenError> {
        let malformed = |_| AccessTokenError::Malformed;
        let document = answer::object(read.payload()).map_err(malformed)?;
        let root = document.root();
        // The issuer is found first, since how the rest is written is its own.
        let named = answer::text(&root, "iss")
            .map_err(malformed)?
            .ok_or(AccessTokenError::Malformed)?;
        let Issuer { keys, form } = self
            .issuers
            .iter()
            .find(|issuer| issuer.keys.issuer() == named)
            .ok_or(AccessTokenError::Issuer)?;
        if !form.takes(read.member("typ")) {
            return Err(AccessTokenError::Type);
        }
        let says = AccessToken::read(&root, form).map_err(malformed)?;
        if !form.tells(&root, &says) {
            return Err(AccessTokenError::Type);
        }
        if !says.is_whole(form) {
            return Err(AccessTokenError::Malformed);
        }
        unbound(&root)?;
        if !says.is_for(&self.audiences) || form.is_apart(says.audiences()) {
            return Err(AccessTokenError::Audience);
        }
        Ok((keys, says))
    }
}

#[cfg(test)]
mod tests;
