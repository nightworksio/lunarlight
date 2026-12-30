//! `Lunarlight\Webhook\PrivateKey` and `Signer`: the sending side of
//! the component, over the crate's `sign`.

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_rand::{Random, RandomError};
use lunarlight_secret::Secret;
use lunarlight_webhook::{Outgoing, SendingKey};

use super::scheme::{Made, scheme_of};
use super::{Key, Sent, Unsigned, UnsignedReason};
use crate::openid::{at_once, dumped};
use crate::{failure, time};

/// A private key, as the PEM of its PKCS#8, with the id the signature
/// covers where the scheme signs one. It is read as it is made, as the
/// crate reads it, so a key that cannot be read is refused there and not
/// when a delivery is signed. Nothing shows it: it is held as the crate
/// holds one, as a secret, which each signature signs with.
#[php_class]
#[php(name = "Lunarlight\\Webhook\\PrivateKey")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct PrivateKey {
    key: lunarlight_crypto::PrivateKey,
    id: Option<String>,
}

#[php_impl]
impl PrivateKey {
    /// The key whose PEM is `pem`, with the id the signature covers.
    ///
    /// # Errors
    ///
    /// An `Unsigned` of `unusable_key` where `pem` is not the PEM of a
    /// private key that can be read, which names no part of it.
    #[php(sensitive(pem, id))]
    pub fn __construct(pem: &str, id: Option<String>) -> Result<Self, PhpException> {
        // A key that cannot be read signs nothing, as the packages' own
        // code says of it.
        lunarlight_crypto::PrivateKey::from_pem(&Secret::new(pem.to_owned()))
            .map(|key| Self { key, id })
            .map_err(|_| unsigned(lunarlight_webhook::Unsigned::UnusableKey))
    }

    /// The id the signature covers.
    #[php(getter)]
    pub fn get_id(&self) -> Option<String> {
        self.id.clone()
    }

    /// What a dump shows of it: its id, and the redaction of its PEM.
    ///
    /// # Errors
    ///
    /// Memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        dumped(&[("id", self.id.as_deref())], &["pem"])
    }
}

/// The key a signer holds.
enum Held {
    Shared(Key),
    Private {
        key: lunarlight_crypto::PrivateKey,
        id: Option<String>,
    },
}

/// A delivery signed under a vendor's scheme, as that vendor would sign it.
#[php_class]
#[php(name = "Lunarlight\\Webhook\\Signer")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Signer {
    scheme: Made,
    key: Held,
}

#[php_impl]
impl Signer {
    /// A signer under `vendor`, a case of `Vendor`, its value or a
    /// `Scheme`, with `key`: a `Key` or the text of one, or a `PrivateKey`.
    ///
    /// # Errors
    ///
    /// A `TypeError` where the key is none of them, and what
    /// `Scheme::vendor` throws.
    #[php(sensitive(key))]
    pub fn __construct(vendor: &Zval, key: &Zval) -> Result<Self, PhpException> {
        let scheme = scheme_of(vendor)?;
        let key = if let Some(key) = key.extract::<ClassRef<Key>>() {
            Held::Shared(key.copy())
        } else if let Some(private) = key.extract::<ClassRef<PrivateKey>>() {
            Held::Private {
                key: private.key.clone(),
                id: private.id.clone(),
            }
        } else if let Some(text) = key.str() {
            Held::Shared(Key::text(text, None))
        } else {
            return Err(failure::type_error(
                "a key is a Key, its text or a PrivateKey",
            ));
        };
        Ok(Self { scheme, key })
    }

    /// The headers that sign a delivery of `body`, each value by its name,
    /// signed at `at`, this moment where it is left out, with the id `id`
    /// and sent as `sent`, for a scheme that signs them.
    ///
    /// # Errors
    ///
    /// An `Unsigned`, of why the delivery cannot be signed.
    #[php(sensitive(body, id))]
    pub fn sign(
        &self,
        body: BinarySlice<u8>,
        at: Option<&Zval>,
        id: Option<&str>,
        sent: Option<&Sent>,
    ) -> Result<ZBox<ZendHashTable>, PhpException> {
        let at = time::instant(at)?;
        let scheme = self.scheme.engine();
        let mut outgoing = Outgoing::new(body.into(), at);
        if let Some(id) = id {
            outgoing = outgoing.id(id);
        }
        if let Some(sent) = sent {
            outgoing = outgoing.sent(sent.engine());
        }
        let signer = RustCrypto::new(Unneeded);
        let signed = match &self.key {
            Held::Shared(key) => {
                let key = key.engine();
                let signed =
                    lunarlight_webhook::sign(&signer, &scheme, SendingKey::Shared(&key), &outgoing);
                at_once(signed, unsigned)
            }
            Held::Private { key, id } => {
                let key = SendingKey::Private(key, id.as_deref());
                at_once(
                    lunarlight_webhook::sign(&signer, &scheme, key, &outgoing),
                    unsigned,
                )
            }
        }?;
        let mut headers = ZendHashTable::new();
        for (name, value) in signed.headers() {
            headers.insert(name.as_str(), value.as_str())?;
        }
        Ok(headers)
    }

    /// What a dump shows of it: the scheme it signs under, and the
    /// redaction of its key.
    ///
    /// # Errors
    ///
    /// Memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        dumped(&[("scheme", Some(self.scheme.name()))], &["key"])
    }
}

/// The `Unsigned` for what the crate would not sign, of its reason, in the
/// engine's words.
///
/// A refusal of a reason PHP has no case for is an `Error` that names its
/// kind. The extension's cases are declared from the crate's own, so no
/// build of its own crate makes one.
fn unsigned(refusal: lunarlight_webhook::Unsigned) -> PhpException {
    let kind = refusal.kind();
    let reason = UnsignedReason::try_from(kind).ok();
    reason
        .map(|reason| Unsigned::thrown(reason, refusal))
        .ok_or(kind)
        .unwrap_or_else(failure::uncased)
}

/// The source of random bytes of a signer that draws none: an Ed25519
/// signature, the one a private key signs a delivery with, is made from the
/// key and the message alone. So the signer is handed no source of them.
struct Unneeded;

impl Random for Unneeded {
    fn fill(&self, _: &mut [u8]) -> Result<(), RandomError> {
        Err(RandomError::Unavailable {
            detail: "an Ed25519 signature draws no random bytes".to_owned(),
        })
    }
}
