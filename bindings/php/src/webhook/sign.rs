//! `Lunarlight\Webhook\PrivateKey` and `Signer`: the sending side of
//! the component, over the bridge's `sign`.

use std::convert::identity;

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use lunarlight_bridge::Failure;
use lunarlight_bridge::secret::Secret;
use lunarlight_bridge::webhook as bridge;
use serde_json::{Map, Value, json};

use super::scheme::{Made, scheme_of};
use super::{Key, Sent, Unsigned, UnsignedReason, dumped, keyed};
use crate::lent::Lent;
use crate::{bridged, failure, time};

/// A private key, as the PEM of its PKCS#8, with the id the signature
/// covers where the scheme signs one. It is read as it is made, as the
/// crate reads it, so a key that cannot be read is refused there and not
/// when a delivery is signed. Nothing shows it: it is held as the bridge's
/// secret handle, which is lent to each signature.
#[php_class]
#[php(name = "Lunarlight\\Webhook\\PrivateKey")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct PrivateKey {
    pem: Secret,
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
        let pem = Secret::new(pem.as_bytes(), None);
        bridge::check_private_key(&pem).map_err(|failure| unsigned(&failure))?;
        Ok(Self { pem, id })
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
    Private { pem: Secret, id: Option<String> },
}

impl Held {
    /// The key as the bridge reads one, `{ "secret", "id" }` or
    /// `{ "pem", "id" }`, its secret the place it is lent at in `lent`.
    fn given<'a>(&'a self, lent: &mut Lent<'a>) -> Value {
        match self {
            Self::Shared(key) => key.given(lent),
            Self::Private { pem, id } => keyed("pem", lent.lend(pem), id.as_deref()),
        }
    }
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
                pem: private.pem.clone(),
                id: private.id.clone(),
            }
        } else if let Some(text) = key.str() {
            Held::Shared(Key::text(text))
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
        let mut lent = Lent::default();
        let mut request = Map::new();
        self.scheme.written(&mut request);
        request.insert("key".to_owned(), self.key.given(&mut lent));
        request.insert("at".to_owned(), json!(at.to_string()));
        if let Some(id) = id {
            request.insert("id".to_owned(), json!(id));
        }
        if let Some(sent) = sent {
            sent.written(&mut request);
        }
        let request = Value::Object(request).to_string();
        let signed = bridge::sign(&request, body.into(), &lent.all())
            .map_err(|failure| unsigned(&failure))?;
        let signed: Vec<(String, String)> = bridged::typed(signed)?;
        let mut headers = ZendHashTable::new();
        for (name, value) in signed {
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

/// The `Unsigned` for what the bridge would not sign, of its reason, in the
/// engine's words.
///
/// A failure of a reason PHP knows none of is an `Error` that names its
/// kind, as `failure::case` says.
fn unsigned(failure: &Failure) -> PhpException {
    let reason = UnsignedReason::try_from(failure.kind).ok();
    let why = "the engine would not sign for no reason PHP knows";
    let reason = failure::case(failure, why, reason);
    reason.map_or_else(identity, |reason| Unsigned::thrown(reason, failure))
}
