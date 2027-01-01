//! `Lunarlight\OAuth\Assertion`, a JWT a client proves itself with or
//! presents as its grant (RFC 7523), over the crate's.

use std::time::Duration;

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;
use lunarlight_crypto_native::AwsLc;

use super::OAuthError;
use crate::crypto::{Algorithm, drawing_or, signing};
use crate::number::count;
use crate::polled::at_once;
use crate::secret::Secret;
use crate::steps::Steps;
use crate::time::given;

/// A JWT one party makes about another for an audience (RFC 7523): a
/// client's own proof (`private_key_jwt` or `client_secret_jwt`), or a
/// service account's grant. Its claims are written in one order, `iss`,
/// `sub`, `aud`, `iat`, `exp` and `jti`, then those added with `claim()`,
/// unless `order()` names another. It holds no key: `sign()` is handed one.
#[php_class]
#[php(name = "Lunarlight\\OAuth\\Assertion")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Assertion(lunarlight_oauth::Assertion);

#[php_impl]
impl Assertion {
    /// The assertion `issuer` makes about `subject`, for `audience`, issued
    /// at `at`, a `DateTimeInterface`, in the whole second it is in, and
    /// lasting `lasts` seconds. For a client's proof the issuer and the
    /// subject are both its id, and the audience is the token endpoint
    /// (RFC 7523, section 3).
    ///
    /// # Errors
    ///
    /// A `TypeError` where `at` is no date the engines read, and a
    /// `ValueError` where `lasts` is below zero.
    pub fn __construct(
        issuer: &str,
        subject: &str,
        audience: &str,
        at: &Zval,
        lasts: i64,
    ) -> Result<Self, PhpException> {
        let (at, lasts) = (given(at)?, count(lasts, "a lifetime")?);
        let made = lunarlight_oauth::Assertion::new(
            issuer,
            subject,
            audience,
            at,
            Duration::from_secs(lasts),
        );
        Ok(Self(made))
    }

    /// The same assertion, with `id` as its `jti`, which a service that
    /// refuses an assertion it has seen remembers it by.
    pub fn id(&self, id: &str) -> Self {
        Self(self.0.clone().id(id))
    }

    /// The same assertion, naming the key it is signed by as `keyId`, its
    /// header's `kid`.
    pub fn key_id(&self, keyId: &str) -> Self {
        Self(self.0.clone().key_id(keyId))
    }

    /// The same assertion, with the claim `name` set to `value`, such as
    /// Google's `scope`.
    pub fn claim(&self, name: &str, value: &str) -> Self {
        Self(self.0.clone().claim(name, value))
    }

    /// The same assertion, writing its claims in `names`' order: those it
    /// names first, each where it is named, and the rest after them.
    /// `signingInput()` refuses an order that names a claim twice.
    pub fn order(&self, names: Steps<'_>) -> Self {
        Self(self.0.clone().order(&names.all()))
    }

    /// Its header and its claims, each in base64url, joined by a dot: what
    /// is signed under `algorithm`, for a caller whose key is held where
    /// nothing reads it, as a key vault holds one.
    ///
    /// # Errors
    ///
    /// An `OAuthError` of `bad_setting` where a claim is named twice, its
    /// own and one added together, or the order names one twice, and of
    /// `unsigned` where JWS gives the algorithm no name.
    pub fn signing_input(&self, algorithm: Algorithm) -> Result<String, PhpException> {
        let input = self.0.signing_input(algorithm.read());
        input.map_err(OAuthError::thrown)
    }

    /// The assertion, signed with `key`, a `SharedKey`, a `PrivateKey` or a
    /// `Secret` that holds one, under `algorithm`: a credential, so a
    /// `Secret`.
    ///
    /// # Errors
    ///
    /// As `signingInput()`, and an `OAuthError` of `unsigned` where the key
    /// does not sign under the algorithm, with the crypto failure in its
    /// `$failure`. A `CryptoError` where the secret holds no key, and a
    /// `TypeError` for a key of another type.
    #[php(sensitive(key))]
    pub fn sign(&self, algorithm: Algorithm, key: &Zval) -> Result<Secret, PhpException> {
        let signed = signing(algorithm, key, |key| {
            drawing_or(
                None,
                |drawn| {
                    let signer = AwsLc::new(drawn);
                    let pending = async {
                        let made = self.0.sign(&signer, algorithm.read(), key).await;
                        made.map_err(Some)
                    };
                    at_once(pending, None)
                },
                OAuthError::after,
            )
        })?;
        Ok(Secret::of_text(&signed))
    }
}
