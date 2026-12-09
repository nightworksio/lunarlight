//! `Lunarlight\Native\Webhook\PrivateKey` and `Signer`: the sending side of
//! the package's `Signer`, over `lunarlight_webhook::sign`.

use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use lunarlight_crypto::PrivateKey as EngineKey;
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_rand::SystemRandom;
use lunarlight_secret::Secret;
use lunarlight_webhook::{Outgoing, SendingKey, Unsigned};

use super::{Key, Made, Scheme, Sent, at_once, time, vendor_of};
use crate::failure;

/// A private key, as the PEM of its PKCS#8, with the id the signature
/// covers where the scheme signs one. Nothing shows it.
#[php_class]
#[php(name = "Lunarlight\\Native\\Webhook\\PrivateKey")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
pub struct PrivateKey {
    pem: Secret<String>,
    id: Option<String>,
}

#[php_impl]
impl PrivateKey {
    /// The key whose PEM is `pem`, with the id the signature covers.
    #[php(sensitive(pem, id))]
    pub fn __construct(pem: String, id: Option<String>) -> Self {
        Self {
            pem: Secret::new(pem),
            id,
        }
    }

    /// The id the signature covers.
    #[php(getter)]
    pub fn get_id(&self) -> Option<String> {
        self.id.clone()
    }
}

/// The key a signer holds.
enum Held {
    Shared(lunarlight_webhook::Key),
    Private {
        pem: Secret<String>,
        id: Option<String>,
    },
}

/// A delivery signed under a vendor's scheme, as that vendor would sign it.
#[php_class]
#[php(name = "Lunarlight\\Native\\Webhook\\Signer")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
pub struct Signer {
    scheme: Made,
    key: Held,
}

#[php_impl]
impl Signer {
    /// A signer under `vendor`, a case of the package's `Vendor`, its value
    /// or a `Scheme`, with `key`: a `Key` or the text of one, or a
    /// `PrivateKey`.
    ///
    /// # Errors
    ///
    /// A `TypeError` where the key is none of them, and what
    /// `Scheme::vendor` throws.
    #[php(sensitive(key))]
    pub fn __construct(vendor: &Zval, key: &Zval) -> PhpResult<Self> {
        let scheme = match vendor.extract::<ClassRef<Scheme>>() {
            Some(scheme) => scheme.0.clone(),
            None => vendor_of(vendor)?,
        };
        let key = if let Some(key) = key.extract::<ClassRef<Key>>() {
            Held::Shared(key.engine())
        } else if let Some(private) = key.extract::<ClassRef<PrivateKey>>() {
            Held::Private {
                pem: private.pem.clone(),
                id: private.id.clone(),
            }
        } else if let Some(text) = key.str() {
            Held::Shared(lunarlight_webhook::Key::new(Secret::new(text.to_owned())))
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
    /// The package's `Unsigned`, of why the delivery cannot be signed.
    #[php(sensitive(body, id))]
    pub fn sign(
        &self,
        body: ext_php_rs::binary_slice::BinarySlice<u8>,
        at: Option<&Zval>,
        id: Option<&str>,
        sent: Option<&Sent>,
    ) -> PhpResult<ZBox<ZendHashTable>> {
        let body: &[u8] = body.into();
        let at = time::instant(at)?;
        let scheme = Scheme(self.scheme.clone());
        let Some(engine) = scheme.engine() else {
            return Err(failure::type_error(
                "the scheme names no vendor of the catalogue",
            ));
        };
        let mut outgoing = Outgoing::new(body, at);
        if let Some(id) = id {
            outgoing = outgoing.id(id);
        }
        if let Some(sent) = sent {
            outgoing = outgoing.sent(lunarlight_webhook::Sent::new(
                &sent.method,
                sent.url.expose(),
            ));
        }
        // The pure implementation of the ports, with the host's random
        // bytes, which an Ed25519 signature never draws from.
        let signer = RustCrypto::new(SystemRandom);
        let signed = match &self.key {
            Held::Shared(key) => at_once(lunarlight_webhook::sign(
                &signer,
                &engine,
                SendingKey::Shared(key),
                &outgoing,
            )),
            Held::Private { pem, id } => {
                // A key that cannot be read signs nothing, as the package's
                // own code says of it.
                let private =
                    EngineKey::from_pem(pem).map_err(|_| unsigned(Unsigned::UnusableKey))?;
                at_once(lunarlight_webhook::sign(
                    &signer,
                    &engine,
                    SendingKey::Private(&private, id.as_deref()),
                    &outgoing,
                ))
            }
        }?;
        let signed = signed.map_err(unsigned)?;
        let mut headers = ZendHashTable::new();
        for (name, value) in signed.headers() {
            headers.insert(name.as_str(), value.as_str())?;
        }
        Ok(headers)
    }
}

/// The package's `Unsigned` for `unsigned`.
fn unsigned(unsigned: Unsigned) -> PhpException {
    let made = failure::case("Lunarlight\\Webhook\\UnsignedReason", unsigned.kind())
        .and_then(|reason| failure::new("Lunarlight\\Webhook\\Unsigned", vec![&reason]));
    match made {
        Ok(exception) => failure::throw(exception),
        Err(failed) => failed,
    }
}
