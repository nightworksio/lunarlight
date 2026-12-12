//! `Lunarlight\Native\Webhook\PrivateKey` and `Signer`: the sending side of
//! the component, over the bridge's `sign`.

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use lunarlight_bridge::Failure;
use lunarlight_bridge::webhook as bridge;
use lunarlight_secret::Secret;
use serde_json::{Map, Value, json};

use super::{Key, Made, Sent, Unsigned, UnsignedReason, scheme_of, time};
use crate::{failure, json};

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
    Shared(Key),
    Private {
        pem: Secret<String>,
        id: Option<String>,
    },
}

impl Held {
    /// The key as the bridge reads one, written only to be handed over.
    fn given(&self) -> Value {
        match self {
            Self::Shared(key) => key.given(),
            Self::Private { pem, id } => json!({ "pem": pem.expose(), "id": id }),
        }
    }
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
    /// A signer under `vendor`, a case of `Vendor`, its value or a
    /// `Scheme`, with `key`: a `Key` or the text of one, or a `PrivateKey`.
    ///
    /// # Errors
    ///
    /// A `TypeError` where the key is none of them, and what
    /// `Scheme::vendor` throws.
    #[php(sensitive(key))]
    pub fn __construct(vendor: &Zval, key: &Zval) -> PhpResult<Self> {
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
    ) -> PhpResult<ZBox<ZendHashTable>> {
        let at = time::instant(at)?;
        let mut request = Map::new();
        self.scheme.written(&mut request);
        request.insert("key".to_owned(), self.key.given());
        request.insert("at".to_owned(), json!(at.to_string()));
        if let Some(id) = id {
            request.insert("id".to_owned(), json!(id));
        }
        if let Some(sent) = sent {
            sent.written(&mut request);
        }
        let signed = bridge::sign(&Value::Object(request).to_string(), body.into())
            .map_err(|failure| unsigned(&failure))?;
        let signed: Vec<(String, String)> = json::typed(signed)?;
        let mut headers = ZendHashTable::new();
        for (name, value) in signed {
            headers.insert(name.as_str(), value.as_str())?;
        }
        Ok(headers)
    }
}

/// The `Unsigned` for what the bridge would not sign, of its reason, in the
/// engine's words.
///
/// The reasons are the enum the extension declares from the engine's own,
/// so a failure of a reason PHP knows none of is the bridge's own, a request
/// it could not read, which no caller can have caused: an `Error` that
/// names its kind.
fn unsigned(failure: &Failure) -> PhpException {
    // Made before it is known to be needed, as a refusal is rare and a
    // closure for it would be code no refusal runs.
    let unknown = failure::failed("the engine would not sign for no reason PHP knows", failure);
    let reason = UnsignedReason::try_from(failure.kind).ok();
    reason.map_or(unknown, |reason| Unsigned::thrown(reason, &failure.message))
}
