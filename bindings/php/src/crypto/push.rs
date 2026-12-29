//! `Lunarlight\Crypto\AgreementPublicKey` and `AgreementPrivateKey`, the
//! halves of a key pair a secret is agreed with on P-256, and `AuthSecret`
//! and `Subscription`, what Web Push hands a sender: the browser's point,
//! `p256dh`, and its `auth` secret, which a push message is sealed for
//! (RFC 8291).
//!
//! A public point is checked before it is used, as RFC 8291 asks: one that
//! is not on the curve can give away the private scalar it is multiplied
//! by.

use ext_php_rs::binary::Binary;
use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use lunarlight_crypto::{AGREEMENT_PRIVATE_LENGTH, AGREEMENT_PUBLIC_LENGTH, AUTH_LENGTH};
use lunarlight_crypto_rustcrypto::RustCrypto;

use super::drawn::drawing;
use super::key::{dumped, exposed, text};
use super::{CryptoError, KeyError};
use crate::secret::Secret;

/// The public half of a key pair a secret is agreed with: a point on
/// P-256 with both of its coordinates, `0x04` and then `x` and `y`, as a
/// browser hands out `p256dh`. It is no secret, so its bytes are shown.
/// Whether it is on the curve is asked where it is used.
#[php_class]
#[php(name = "Lunarlight\\Crypto\\AgreementPublicKey")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct AgreementPublicKey(lunarlight_crypto::AgreementPublicKey);

#[php_impl]
impl AgreementPublicKey {
    /// How many bytes a point is.
    const LENGTH: usize = AGREEMENT_PUBLIC_LENGTH;

    /// The key whose point `bytes` writes. A browser's point says which
    /// browser it is, so no trace shows it.
    ///
    /// # Errors
    ///
    /// A `KeyError` of `Reason::Invalid` where they are not 65 bytes, and
    /// of `Reason::Unsupported` where they do not start with `0x04`: a
    /// compressed point, which Web Push never hands out.
    #[php(sensitive(bytes))]
    pub fn __construct(bytes: BinarySlice<u8>) -> Result<Self, PhpException> {
        lunarlight_crypto::AgreementPublicKey::new(bytes.into())
            .map(Self)
            .map_err(KeyError::thrown)
    }

    /// The key whose point `text` writes in base64url without padding, as a
    /// browser hands out `p256dh`.
    ///
    /// # Errors
    ///
    /// A `KeyError` of `Reason::Encoding` where it is not so written, and
    /// those of the constructor.
    #[php(name = "fromBase64url", sensitive(text))]
    pub fn from_base64url(text: BinarySlice<u8>) -> Result<Self, PhpException> {
        // Bytes that are no text are written in no base64url.
        let text = String::from_utf8_lossy(text.into());
        lunarlight_crypto::AgreementPublicKey::from_base64url(&text)
            .map(Self)
            .map_err(KeyError::thrown)
    }

    /// The point's 65 bytes.
    pub fn bytes(&self) -> Binary<u8> {
        Binary::from(self.0.as_bytes().to_vec())
    }

    /// The point in base64url without padding, as `p256dh` is written.
    #[php(name = "base64url")]
    pub fn base64url(&self) -> String {
        self.0.to_base64url()
    }
}

/// The private half of a key pair a secret is agreed with: a scalar on
/// P-256, its 32 bytes big-endian, which opens the push messages sealed
/// for its public half. It is held as the crate holds it, in a secret no
/// printer of PHP reaches: a dump shows its name and its redaction, it has
/// no string, it cannot be serialised, and its bytes leave only through
/// `exposeBytes()`.
#[php_class]
#[php(name = "Lunarlight\\Crypto\\AgreementPrivateKey")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct AgreementPrivateKey(lunarlight_crypto::AgreementPrivateKey);

#[php_impl]
impl AgreementPrivateKey {
    /// How many bytes a scalar is.
    const LENGTH: usize = AGREEMENT_PRIVATE_LENGTH;

    /// The key whose scalar is `key`, named `name` where its configuration
    /// gives it one, which is shown wherever the key would be.
    ///
    /// # Errors
    ///
    /// A `KeyError` of `Reason::Invalid` where it is not 32 bytes.
    #[php(sensitive(key))]
    pub fn __construct(key: BinarySlice<u8>, name: Option<&str>) -> Result<Self, PhpException> {
        let secret = lunarlight_secret::Secret::named_if(name, <&[u8]>::from(key).to_vec());
        lunarlight_crypto::AgreementPrivateKey::new(&secret)
            .map(Self)
            .map_err(KeyError::thrown)
    }

    /// The key whose scalar is `secret`'s bytes, named after it.
    ///
    /// # Errors
    ///
    /// A `KeyError` of `Reason::Invalid` where they are not 32 bytes.
    #[php(sensitive(secret))]
    pub fn of(secret: &Secret) -> Result<Self, PhpException> {
        lunarlight_crypto::AgreementPrivateKey::new(&secret.0)
            .map(Self)
            .map_err(KeyError::thrown)
    }

    /// The key whose scalar `secret` writes in base64url without padding,
    /// named after it.
    ///
    /// # Errors
    ///
    /// A `KeyError` of `Reason::Encoding` where it is not so written, and
    /// of `Reason::Invalid` where it is not 32 bytes, each naming the
    /// secret.
    #[php(name = "fromBase64url", sensitive(secret))]
    pub fn from_base64url(secret: &Secret) -> Result<Self, PhpException> {
        lunarlight_crypto::AgreementPrivateKey::from_base64url(&text(secret))
            .map(Self)
            .map_err(KeyError::thrown)
    }

    /// The name of the secret the key was read from, or `null` where it
    /// has none.
    #[php(getter)]
    pub fn get_name(&self) -> Option<String> {
        self.0.name().map(str::to_owned)
    }

    /// How it is shown wherever its bytes would be: `[REDACTED:NAME]`, or
    /// `[REDACTED]` where it has no name.
    pub fn redacted(&self) -> String {
        self.0.secret().redacted()
    }

    /// The scalar's bytes, for the code that agrees or opens with them and
    /// nothing else: whatever is done with what it answers is done by a
    /// caller that wrote `expose`.
    pub fn expose_bytes(&self) -> Binary<u8> {
        exposed(self.0.secret())
    }

    /// The public half: what is handed out so that others can agree a
    /// secret with it, or seal push messages for it.
    ///
    /// # Errors
    ///
    /// A `CryptoError` of `Failure::Refused` where the scalar is zero or
    /// not below the curve's order.
    pub fn public(&self) -> Result<AgreementPublicKey, PhpException> {
        RustCrypto::verifying()
            .agreement_public_half(&self.0)
            .map(AgreementPublicKey)
            .map_err(|error| CryptoError::thrown(error, None))
    }

    /// The secret the key agrees with `with`: the `x` coordinate of the
    /// point they make together, 32 bytes, as a secret with no name. What
    /// a protocol derives a key from it with is the protocol's.
    ///
    /// # Errors
    ///
    /// A `CryptoError` of `Failure::Refused` where `with` is not a point on
    /// the curve, or the scalar is zero or not below the curve's order.
    pub fn agree(&self, with: &AgreementPublicKey) -> Result<Secret, PhpException> {
        let agreed = RustCrypto::verifying()
            .agreed(&self.0, &with.0)
            .map_err(|error| CryptoError::thrown(error, None))?;
        // What the crate made, held as bytes of any length: a shared secret
        // is another secret than the key, and the crate says what it keeps.
        Ok(Secret(agreed.derived(agreed.expose().as_slice())))
    }

    /// What the push message `sealed` holds, for the browser whose private
    /// key this is and whose `auth` secret is `auth`, as a secret with no
    /// name: a message may carry one.
    ///
    /// # Errors
    ///
    /// A `CryptoError` of `Failure::Unsealed` where it was sealed for
    /// another browser, changed since, or is not a coded body, and of
    /// `Failure::Refused` where the scalar is not one of the curve's.
    #[php(sensitive(sealed))]
    pub fn open_push(
        &self,
        auth: &AuthSecret,
        sealed: BinarySlice<u8>,
    ) -> Result<Secret, PhpException> {
        RustCrypto::verifying()
            .opened_push(&self.0, &auth.0, sealed.into())
            .map(Secret)
            .map_err(|error| CryptoError::thrown(error, None))
    }

    /// What a dump shows of it: its name and its redaction.
    ///
    /// # Errors
    ///
    /// Memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        dumped(self.0.secret())
    }
}

/// The secret a browser makes for one push subscription and hands out as
/// `auth` (RFC 8291, section 3.2), which a sender mixes into every
/// message's key, so that only a sender it was handed to can make a
/// message the browser takes. It is held as the crate holds it, in a
/// secret no printer of PHP reaches: a dump shows its name and its
/// redaction, it has no string, it cannot be serialised, and its bytes
/// leave only through `exposeBytes()`.
#[php_class]
#[php(name = "Lunarlight\\Crypto\\AuthSecret")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct AuthSecret(lunarlight_crypto::AuthSecret);

#[php_impl]
impl AuthSecret {
    /// How many bytes an authentication secret is.
    const LENGTH: usize = AUTH_LENGTH;

    /// The secret whose bytes are `secret`, named `name` where its
    /// configuration gives it one.
    ///
    /// # Errors
    ///
    /// A `KeyError` of `Reason::Invalid` where they are not 16 bytes.
    #[php(sensitive(secret))]
    pub fn __construct(secret: BinarySlice<u8>, name: Option<&str>) -> Result<Self, PhpException> {
        let secret = lunarlight_secret::Secret::named_if(name, <&[u8]>::from(secret).to_vec());
        lunarlight_crypto::AuthSecret::new(&secret)
            .map(Self)
            .map_err(KeyError::thrown)
    }

    /// The secret whose bytes are `secret`'s, named after it.
    ///
    /// # Errors
    ///
    /// A `KeyError` of `Reason::Invalid` where they are not 16 bytes.
    #[php(sensitive(secret))]
    pub fn of(secret: &Secret) -> Result<Self, PhpException> {
        lunarlight_crypto::AuthSecret::new(&secret.0)
            .map(Self)
            .map_err(KeyError::thrown)
    }

    /// The secret `secret` writes in base64url without padding, as a
    /// browser hands out `auth`, named after it.
    ///
    /// # Errors
    ///
    /// A `KeyError` of `Reason::Encoding` where it is not so written, and
    /// of `Reason::Invalid` where it is not 16 bytes, each naming the
    /// secret.
    #[php(name = "fromBase64url", sensitive(secret))]
    pub fn from_base64url(secret: &Secret) -> Result<Self, PhpException> {
        lunarlight_crypto::AuthSecret::from_base64url(&text(secret))
            .map(Self)
            .map_err(KeyError::thrown)
    }

    /// The name of the secret it was read from, or `null` where it has
    /// none.
    #[php(getter)]
    pub fn get_name(&self) -> Option<String> {
        self.0.name().map(str::to_owned)
    }

    /// How it is shown wherever its bytes would be: `[REDACTED:NAME]`, or
    /// `[REDACTED]` where it has no name.
    pub fn redacted(&self) -> String {
        self.0.secret().redacted()
    }

    /// Its bytes, for the code that seals or opens with them and nothing
    /// else: whatever is done with what it answers is done by a caller that
    /// wrote `expose`.
    pub fn expose_bytes(&self) -> Binary<u8> {
        exposed(self.0.secret())
    }

    /// What a dump shows of it: its name and its redaction.
    ///
    /// # Errors
    ///
    /// Memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        dumped(self.0.secret())
    }
}

/// What a sender is handed of a push subscription to seal messages for it:
/// the browser's public key and its `auth` secret. The secret is reached
/// through `auth()` alone, and a dump shows the key and the secret's
/// redaction.
#[php_class]
#[php(name = "Lunarlight\\Crypto\\Subscription")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Subscription(pub(crate) lunarlight_crypto::Subscription);

#[php_impl]
impl Subscription {
    /// The subscription of the browser whose key is `public` and whose
    /// `auth` secret is `auth`.
    #[php(sensitive(auth))]
    pub fn __construct(public: &AgreementPublicKey, auth: &AuthSecret) -> Self {
        Self(lunarlight_crypto::Subscription::new(
            public.0,
            auth.0.clone(),
        ))
    }

    /// The subscription a browser's `p256dh` and `auth` write, each in
    /// base64url without padding, as the Push API hands them out.
    ///
    /// # Errors
    ///
    /// A `KeyError` as either refuses: the key first.
    #[php(name = "fromBase64url", sensitive(p256dh, auth))]
    pub fn from_base64url(p256dh: BinarySlice<u8>, auth: &Secret) -> Result<Self, PhpException> {
        let public = AgreementPublicKey::from_base64url(p256dh)?;
        let auth = AuthSecret::from_base64url(auth)?;
        Ok(Self(lunarlight_crypto::Subscription::new(public.0, auth.0)))
    }

    /// The browser's public key.
    #[php(getter)]
    pub fn get_public(&self) -> AgreementPublicKey {
        AgreementPublicKey(*self.0.public())
    }

    /// The browser's `auth` secret, which shows nothing of itself.
    pub fn auth(&self) -> AuthSecret {
        AuthSecret(self.0.auth().clone())
    }

    /// `plain` sealed as a push message for the browser, followed by
    /// `padding` zero bytes, so that its length says less of what it
    /// holds: one record of `Coding::PUSH_RECORD_SIZE` under the keys a key
    /// pair drawn for it agrees with the browser's, its scalar drawn from
    /// `random`, a `Random\Randomizer`, PHP's own where it is left out,
    /// and drawn again where it is not one of the curve's, then its salt.
    ///
    /// # Errors
    ///
    /// A `CryptoError` of `Failure::TooLong` where `plain` and `padding`
    /// are more than `Coding::MOST_PUSH_BYTES` together, or `padding` is
    /// below zero, asked first; of `Failure::Refused` where the browser's
    /// key is not a point on the curve; of `Failure::Unsealable` where the
    /// randomizer gives no bytes or four draws give no scalar; and a
    /// `TypeError` for a randomizer of another type.
    #[php(sensitive(plain), defaults(padding = 0))]
    pub fn seal(
        &self,
        plain: BinarySlice<u8>,
        padding: i64,
        random: Option<&Zval>,
    ) -> Result<Binary<u8>, PhpException> {
        let plain = <&[u8]>::from(plain);
        drawing(random, |drawn| {
            // A padding below zero pads with no count of bytes there is, so
            // nothing is sealed for it.
            let padding =
                usize::try_from(padding).map_err(|_| lunarlight_crypto::CryptoError::TooLong {
                    limit: lunarlight_crypto::MOST_PUSH_BYTES,
                })?;
            RustCrypto::new(drawn).sealed_push(&self.0, plain, padding)
        })
        .map(Binary::from)
    }

    /// What a dump shows of it: the browser's key in base64url, and the
    /// redaction of its `auth` secret.
    ///
    /// # Errors
    ///
    /// Memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let mut shown = ZendHashTable::new();
        shown.insert("public", self.0.public().to_base64url())?;
        shown.insert("auth", self.0.auth().secret().redacted())?;
        Ok(shown)
    }
}
