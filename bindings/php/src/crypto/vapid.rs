//! `Lunarlight\Crypto\Vapid`, the token an application server signs to
//! name itself to a push service (RFC 8292), with its `VapidKey`, the
//! `Subject` it is reached at and the `VapidClaims` it makes, and
//! `VapidError` and its `VapidReason`, why a key, a contact or a claim is
//! not one a token is signed with.
//!
//! A `VapidKey` holds a private key, so it is held as one: a dump shows
//! the public half a browser subscribes with and the private half's
//! redaction, it has no string, it cannot be serialised, and the key it is
//! made of is a `SensitiveParameter`. A token is a bearer's credential, so
//! it is answered as a `Secret`, and the `Authorization` value that
//! carries it as a `SecretText`. It is signed with aws-lc, through the
//! crate's own steps, which answer at once.

use std::time::Duration;

use ext_php_rs::boxed::ZBox;
use ext_php_rs::exception::PhpException;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use lunarlight_crypto::vapid;
use lunarlight_crypto_native::AwsLc;

use super::drawn::drawing;
use super::jws::at_once;
use super::{KeyError, PrivateKey, PublicKey};
use crate::entries::invalid_argument_exception;
use crate::failure;
use crate::number::count;
#[cfg(feature = "problem")]
use crate::problem::{Code, Explain, PhpInterfaceExplain, Problem, explained};
use crate::secret::{Secret, SecretText};
use crate::thrown::{Made, made_by_factories, thrown_by_factories, unmade_object};
use crate::time::instant;

/// A VAPID key: a private key on P-256, and its public half as the
/// application server key a browser subscribes with. It is made by `of()`
/// and `fromBase64url()` alone.
#[php_class]
#[php(name = "Lunarlight\\Crypto\\VapidKey")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct VapidKey(pub(crate) Option<vapid::VapidKey>);

#[php_impl]
impl VapidKey {
    /// The VAPID key of `key`, which carries its public point.
    ///
    /// # Errors
    ///
    /// A `VapidError` of `VapidReason::Curve` where it is not on P-256,
    /// and of `VapidReason::Unpaired` where it carries no public point.
    #[php(sensitive(key))]
    pub fn of(key: &PrivateKey) -> Result<Self, PhpException> {
        let made = vapid::VapidKey::new(key.key()?.clone());
        made.map(|key| Self(Some(key))).map_err(VapidError::thrown)
    }

    /// The VAPID key of `point`, the uncompressed public point, and
    /// `scalar`, the secret whose text is the private value, each in
    /// base64url, as a Web Push library writes them, named after the
    /// secret.
    ///
    /// # Errors
    ///
    /// A `KeyError` where either is not base64url, the scalar is not of 32
    /// bytes, or the two are no key on P-256.
    #[php(name = "fromBase64url", sensitive(scalar))]
    pub fn from_base64url(point: &str, scalar: &Secret) -> Result<Self, PhpException> {
        let made = vapid::VapidKey::from_base64url(point, &super::key::text(scalar));
        made.map(|key| Self(Some(key))).map_err(KeyError::thrown)
    }

    /// The private key.
    ///
    /// # Errors
    ///
    /// An `Error` where the key was not made by the extension, which PHP
    /// never makes of a final class of it.
    pub fn private(&self) -> Result<PrivateKey, PhpException> {
        Ok(PrivateKey::of(self.held()?.private().clone()))
    }

    /// The public half.
    ///
    /// # Errors
    ///
    /// As `private()`.
    pub fn public(&self) -> Result<PublicKey, PhpException> {
        Ok(PublicKey::of(self.held()?.public().clone()))
    }

    /// The public half as the application server key a browser
    /// subscribes with: its uncompressed point in base64url.
    ///
    /// # Errors
    ///
    /// As `private()`.
    pub fn application_server_key(&self) -> Result<String, PhpException> {
        Ok(self.held()?.application_server_key().to_owned())
    }

    /// What a dump shows of it: its public half, and the private half's
    /// redaction.
    ///
    /// # Errors
    ///
    /// As `private()`, and memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let held = self.held()?;
        let mut shown = ZendHashTable::new();
        shown.insert("public", held.application_server_key())?;
        shown.insert("private", held.private().pkcs8_der().redacted())?;
        Ok(shown)
    }
}

impl VapidKey {
    /// The key it holds.
    pub(crate) fn held(&self) -> Result<&vapid::VapidKey, PhpException> {
        self.0.as_ref().ok_or_else(unmade_object)
    }
}

/// Whom the push service reaches about the application server: a
/// `mailto:` address or an `https:` address. It is made by `of()` alone.
#[php_class]
#[php(name = "Lunarlight\\Crypto\\Subject")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Subject(Option<vapid::Subject>);

#[php_impl]
impl Subject {
    /// The contact `text`.
    ///
    /// # Errors
    ///
    /// A `VapidError` of `VapidReason::Subject` where it is not a `mailto:`
    /// address with a mailbox or an `https:` address with a host, of at
    /// most `Vapid::MOST_SUBJECT_BYTES` characters a URI holds unencoded.
    pub fn of(text: &str) -> Result<Self, PhpException> {
        let made = vapid::Subject::new(text);
        made.map(|subject| Self(Some(subject)))
            .map_err(VapidError::thrown)
    }

    /// The contact, as it was given.
    ///
    /// # Errors
    ///
    /// An `Error` where it was not made by the extension.
    pub fn text(&self) -> Result<String, PhpException> {
        Ok(self.held()?.as_str().to_owned())
    }
}

impl Subject {
    /// The contact it holds.
    pub(crate) fn held(&self) -> Result<&vapid::Subject, PhpException> {
        self.0.as_ref().ok_or_else(unmade_object)
    }
}

/// What a token says: the push service's origin it is for, when it
/// expires, and the contact. It is made by `of()` alone.
#[php_class]
#[php(name = "Lunarlight\\Crypto\\VapidClaims")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct VapidClaims(Option<vapid::Claims>);

#[php_impl]
impl VapidClaims {
    /// The claims of a token for `audience`, the push service's origin,
    /// reaching `subject`, made at `now`, a `DateTimeInterface`, or at this
    /// moment where it is left out, and good for `lifetime` seconds,
    /// `Vapid::LIFETIME` where it is left out.
    ///
    /// # Errors
    ///
    /// A `VapidError` of `VapidReason::Audience` where the audience is no
    /// origin, of `https://` and a host with nothing after it; of
    /// `VapidReason::Lifetime` where the lifetime is under a second or
    /// past `Vapid::MOST_LIFETIME`; and a `TypeError` where `now` is no
    /// date.
    pub fn of(
        audience: &str,
        subject: &Subject,
        now: Option<&Zval>,
        lifetime: Option<i64>,
    ) -> Result<Self, PhpException> {
        let lifetime = lifetime.map_or(Ok(vapid::LIFETIME.as_secs()), |given| {
            count(given, "lifetime").map_err(|_| VapidError::thrown(vapid::VapidError::Lifetime))
        })?;
        let claims = vapid::Claims::new(
            audience,
            subject.held()?,
            instant(now)?,
            Duration::from_secs(lifetime),
        );
        claims
            .map(|claims| Self(Some(claims)))
            .map_err(VapidError::thrown)
    }

    /// The push service's origin the token is for.
    ///
    /// # Errors
    ///
    /// An `Error` where the claims were not made by the extension.
    pub fn audience(&self) -> Result<String, PhpException> {
        Ok(self.held()?.audience().to_owned())
    }

    /// When the token expires, in seconds since the Unix epoch.
    ///
    /// # Errors
    ///
    /// As `audience()`.
    pub fn expires(&self) -> Result<i64, PhpException> {
        Ok(self.held()?.expires())
    }

    /// The contact.
    ///
    /// # Errors
    ///
    /// As `audience()`.
    pub fn subject(&self) -> Result<Subject, PhpException> {
        Ok(Subject(Some(self.held()?.subject().clone())))
    }
}

impl VapidClaims {
    /// The claims it holds.
    fn held(&self) -> Result<&vapid::Claims, PhpException> {
        self.0.as_ref().ok_or_else(unmade_object)
    }
}

/// The token an application server signs, and the `Authorization` value
/// that carries it. Only its static methods are called.
#[php_class]
#[php(name = "Lunarlight\\Crypto\\Vapid")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Vapid;

#[php_impl]
impl Vapid {
    /// The seconds a token is good for unless the caller says otherwise.
    const LIFETIME: u64 = vapid::LIFETIME.as_secs();

    /// The most seconds a token is good for (RFC 8292, section 2).
    const MOST_LIFETIME: u64 = vapid::MOST_LIFETIME.as_secs();

    /// The most bytes of a contact.
    const MOST_SUBJECT_BYTES: usize = vapid::MOST_SUBJECT_BYTES;

    /// The most bytes of a push service's origin.
    const MOST_AUDIENCE_BYTES: usize = vapid::MOST_AUDIENCE_BYTES;

    /// The header of every token, as it is signed.
    const HEADER: &str = vapid::HEADER;

    /// The token `claims` make, signed by `key` under ES256: a bearer's
    /// credential, so a `Secret`. ECDSA's nonce is drawn from the
    /// system's source of random bytes, so each token is checked rather
    /// than compared.
    ///
    /// # Errors
    ///
    /// A `CryptoError` of `Failure::Refused` where the key's public half is
    /// not its own.
    #[php(sensitive(key))]
    pub fn token(key: &VapidKey, claims: &VapidClaims) -> Result<Secret, PhpException> {
        let (key, claims) = (key.held()?, claims.held()?);
        let token = drawing(None, |drawn| {
            let refused = lunarlight_crypto::CryptoError::Refused { name: None };
            at_once(vapid::token(&AwsLc::new(drawn), key, claims), refused)
        })?;
        // A token is signed with the key and is no spelling of it: it is
        // handed over as the crate made it.
        Ok(Secret::of_text(&token))
    }

    /// The `Authorization` value of `token` and `key`: `vapid t=`, the
    /// token, `, k=` and the application server key, the token a secret
    /// of the text.
    ///
    /// # Errors
    ///
    /// An `Error` where the key was not made by the extension, and a
    /// `ValueError` where the token is not UTF-8.
    #[php(sensitive(token, key))]
    pub fn authorization(token: &Secret, key: &VapidKey) -> Result<SecretText, PhpException> {
        Ok(SecretText(vapid::authorization(
            &token.text()?,
            key.held()?,
        )))
    }
}

/// Why a key, a contact or a claim is not one a token is signed with, by
/// the name each has in every language. An object PHP makes with no
/// constructor holds the first, which PHP never makes of a final class of
/// an extension.
#[php_enum]
#[php(name = "Lunarlight\\Crypto\\VapidReason")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VapidReason {
    /// The key is not on P-256, the one curve ES256 signs on.
    #[default]
    #[php(value = "curve")]
    Curve,
    /// The key carries no public half beside its private value.
    #[php(value = "unpaired")]
    Unpaired,
    /// The contact is not a `mailto:` or an `https:` address.
    #[php(value = "subject")]
    Subject,
    /// The push service is not named by an origin.
    #[php(value = "audience")]
    Audience,
    /// The token would be good for less than a second, or too long.
    #[php(value = "lifetime")]
    Lifetime,
}

/// A key, a contact or a claim that is not one a token is signed with:
/// why. It names what is wrong and never the value, so it may be printed.
#[php_class]
#[cfg_attr(
    feature = "problem",
    php(implements(crate::problem::PhpInterfaceRefusal))
)]
#[php(name = "Lunarlight\\Crypto\\VapidError")]
#[php(extends(ce = invalid_argument_exception, stub = "\\InvalidArgumentException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = thrown_by_factories)]
pub struct VapidError {
    reason: VapidReason,
    refusal: vapid::VapidError,
}

/// A key of another curve, which PHP never makes of a final class of an
/// extension with no constructor.
impl Default for VapidError {
    fn default() -> Self {
        Self {
            reason: VapidReason::default(),
            refusal: vapid::VapidError::Curve,
        }
    }
}

#[php_impl]
impl VapidError {
    /// Why it is not one a token is signed with.
    #[php(getter)]
    pub fn get_reason(&self) -> VapidReason {
        self.reason
    }

    /// Why it is not one a token is signed with.
    pub fn reason(&self) -> VapidReason {
        self.reason
    }

    /// Why, in `snake_case`: the name of the reason, the same in every
    /// language.
    pub fn kind(&self) -> &'static str {
        self.reason.into()
    }
}

impl VapidError {
    /// The crate's refusal, to be thrown. One of a kind PHP has no case for yet
    /// is an `Error` that names it, which no build of the extension's own crate
    /// makes.
    fn thrown(error: vapid::VapidError) -> PhpException {
        let unknown = error.kind();
        let made = VapidReason::try_from(error.kind()).ok().map(|reason| {
            Made::of(
                Self {
                    reason,
                    refusal: error,
                },
                &error,
            )
        });
        made.map(Made::thrown)
            .ok_or(unknown)
            .unwrap_or_else(failure::uncased)
    }
}

/// A key, a contact or a claim that is refused turns into the problem its
/// caller sees, under the code the caller gives it, as the crate explains
/// it.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for VapidError {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        Ok(explained(&self.refusal, code))
    }
}
