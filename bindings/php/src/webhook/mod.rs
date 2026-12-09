//! `Lunarlight\Native\Webhook\…`: the classes of
//! `nightworksio/lunarlight-webhook`, over `lunarlight-webhook`.
//!
//! `Key`, `Sent`, `Scheme`, `Verifier`, `Verified`, `OpenId`, `Jwks`,
//! `IdTokenRules`, `IdToken`, and in a build with `webhook-sign`
//! `PrivateKey` and `Signer`, take and give what the package's classes of
//! the same names do. Where the
//! package takes one of its enums, `Vendor`, `Hash` or `Encoding`, the native
//! class takes the case or its value; `Verified::$proof` is the package's
//! `Proof`. A refusal is the package's `Refused`, of the same reason, and a
//! refusal to sign its `Unsigned`.
//!
//! The engine takes the ports of `crypto`, and the extension hands it the
//! pure implementation of them, which answers at once: each engine's future
//! is polled once, and is ready.

mod id_token;
#[cfg(feature = "webhook-sign")]
mod sign;
mod time;
mod verified;

use std::future::Future;
use std::pin::pin;
use std::task::{Context, Poll, Waker};

use ext_php_rs::builders::ModuleBuilder;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_http::Headers;
use lunarlight_secret::Secret;
use lunarlight_webhook::{Encoding, Hash, Refused, openid, vendors};

use crate::{failure, php};

pub(crate) use id_token::{IdToken, IdTokenRules};
pub(crate) use verified::Verified;

/// The classes of the component, and of signing where the build carries it.
pub(crate) fn register(module: ModuleBuilder) -> ModuleBuilder {
    let module = module
        .class::<Key>()
        .class::<Sent>()
        .class::<Scheme>()
        .class::<Verifier>()
        .class::<Verified>()
        .class::<OpenId>()
        .class::<Jwks>()
        .class::<IdTokenRules>()
        .class::<IdToken>();
    #[cfg(feature = "webhook-sign")]
    let module = module.class::<sign::PrivateKey>().class::<sign::Signer>();
    module
}

/// What every signature is checked with: the pure implementation of the
/// ports, taking an RSA key from the size every implementation of the
/// engine takes one.
fn verifier() -> RustCrypto<()> {
    RustCrypto::verifying().taking_rsa_from(openid::FEWEST_RSA_BITS)
}

/// What `future` answers when it is polled once. The extension waits for
/// nothing, so a future that is not ready then would wait for ever, and is
/// an `Error`, which no caller can have caused.
fn at_once<T>(future: impl Future<Output = T>) -> PhpResult<T> {
    match pin!(future).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(answer) => Ok(answer),
        Poll::Pending => Err(failure::failed(
            "the engine did not answer",
            "it waited for what the extension never gives",
        )),
    }
}

/// The package's `Refused` for `refused`. Where the store threw, it is the
/// package that says what of that is kept: an exception of a store may quote
/// the address it connects with, and the package withholds it.
fn refusal(refused: &Refused, thrown: Option<Zval>) -> PhpException {
    let what = match refused {
        Refused::Missing { what }
        | Refused::Repeated { what }
        | Refused::Malformed { what }
        | Refused::WrongClaim { what } => Some(what.as_str()),
        _ => None,
    };
    let made = match thrown {
        Some(thrown) => failure::call("Lunarlight\\Webhook\\Refused::unkept", vec![&thrown]),
        None => failure::case("Lunarlight\\Webhook\\Reason", refused.kind())
            .and_then(|reason| failure::new("Lunarlight\\Webhook\\Refused", vec![&reason, &what])),
    };
    match made {
        Ok(exception) => failure::throw(exception),
        Err(failed) => failed,
    }
}

/// One key, as the vendor shows it. Nothing shows it.
#[php_class]
#[php(name = "Lunarlight\\Native\\Webhook\\Key")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
pub struct Key {
    secret: Secret<String>,
    id: Option<String>,
}

#[php_impl]
impl Key {
    /// The key `secret`, with the id the vendor tells it apart by.
    #[php(sensitive(secret, id))]
    pub fn __construct(secret: String, id: Option<String>) -> Self {
        Self {
            secret: Secret::new(secret),
            id,
        }
    }

    /// What the vendor tells the key apart by.
    #[php(getter)]
    pub fn get_id(&self) -> Option<String> {
        self.id.clone()
    }

    /// The key itself.
    pub fn expose(&self) -> String {
        self.secret.expose().clone()
    }
}

impl Key {
    fn engine(&self) -> lunarlight_webhook::Key {
        let key = lunarlight_webhook::Key::new(self.secret.clone());
        match &self.id {
            Some(id) => key.with_id(id.clone()),
            None => key,
        }
    }
}

/// How a delivery was sent, for the vendors whose signature covers it.
/// Nothing shows the URL.
#[php_class]
#[php(name = "Lunarlight\\Native\\Webhook\\Sent")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
pub struct Sent {
    method: String,
    url: Secret<String>,
}

#[php_impl]
impl Sent {
    /// A delivery sent with `method`, in capitals, to `url`.
    #[php(sensitive(method, url))]
    pub fn __construct(method: String, url: String) -> Self {
        Self {
            method,
            url: Secret::new(url),
        }
    }

    /// The method it was sent with.
    #[php(getter)]
    pub fn get_method(&self) -> String {
        self.method.clone()
    }

    /// The address, with whatever is in it.
    pub fn expose(&self) -> String {
        self.url.expose().clone()
    }
}

/// What a scheme is made of. The engine's scheme borrows its texts, so the
/// native class holds them and makes the engine's at each verification.
#[derive(Clone)]
enum Made {
    Vendor(&'static str),
    Body {
        header: String,
        prefix: String,
        hash: Hash,
        encoding: Encoding,
    },
    Stamped {
        header: String,
        label: String,
    },
    Token(String),
}

/// How one vendor proves that a delivery is its own.
#[php_class]
#[php(name = "Lunarlight\\Native\\Webhook\\Scheme")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
pub struct Scheme(Made);

/// The prefix of a signature that is written alone.
const NO_PREFIX: &str = "";

/// What the signatures of a stamped scheme are named, where nothing else is
/// asked.
const STAMP_LABEL: &str = "v1";

/// The scheme of the vendor `vendor` names, a case of the package's `Vendor`
/// or the case's value.
fn vendor_of(vendor: &Zval) -> PhpResult<Made> {
    let name = php::backed(vendor, "Lunarlight\\Webhook\\Vendor")?;
    vendors::named(&name)
        .map(|scheme| Made::Vendor(scheme.name()))
        .ok_or_else(|| {
            PhpException::new(
                format!("{name:?} is not a vendor of the catalogue"),
                0,
                ext_php_rs::zend::ce::value_error(),
            )
        })
}

#[php_impl]
impl Scheme {
    /// The scheme of a vendor of the catalogue, by its case of the package's
    /// `Vendor` or the case's value.
    ///
    /// # Errors
    ///
    /// A `ValueError` where no vendor has that name.
    pub fn vendor(vendor: &Zval) -> PhpResult<Self> {
        vendor_of(vendor).map(Self)
    }

    /// An HMAC of the body, keyed by a shared secret and written in `header`
    /// after `prefix`.
    ///
    /// # Errors
    ///
    /// A `TypeError` where a hash or an encoding is not a case of the
    /// package's enum, or its value, and a `ValueError` where it names none.
    #[php(defaults(prefix = NO_PREFIX))]
    pub fn body(
        header: String,
        prefix: String,
        hash: Option<&Zval>,
        encoding: Option<&Zval>,
    ) -> PhpResult<Self> {
        let hash = match hash
            .map(|hash| php::backed(hash, "Lunarlight\\Webhook\\Hash"))
            .transpose()?
            .as_deref()
        {
            None | Some("sha256") => Hash::Sha256,
            Some("sha1") => Hash::Sha1,
            Some(other) => return Err(unknown("hash", other)),
        };
        let encoding = match encoding
            .map(|encoding| php::backed(encoding, "Lunarlight\\Webhook\\Encoding"))
            .transpose()?
            .as_deref()
        {
            None | Some("hex") => Encoding::Hex,
            Some("base64") => Encoding::Base64,
            Some(other) => return Err(unknown("encoding of a signature", other)),
        };
        Ok(Self(Made::Body {
            header,
            prefix,
            hash,
            encoding,
        }))
    }

    /// An HMAC-SHA256 of the time and the body, written in `header` as
    /// `t=<unix seconds>,<label>=<hex>`.
    #[php(defaults(label = STAMP_LABEL))]
    pub fn stamped(header: String, label: String) -> Self {
        Self(Made::Stamped { header, label })
    }

    /// A token both sides know, sent in `header` as it is.
    pub fn token(header: String) -> Self {
        Self(Made::Token(header))
    }

    /// The vendor's name, or the header of a scheme made here.
    #[php(getter)]
    pub fn get_name(&self) -> String {
        match &self.0 {
            Made::Vendor(name) => (*name).to_owned(),
            Made::Body { header, .. } | Made::Stamped { header, .. } | Made::Token(header) => {
                header.clone()
            }
        }
    }
}

impl Scheme {
    /// The engine's scheme.
    fn engine(&self) -> Option<lunarlight_webhook::Scheme<'_>> {
        match &self.0 {
            Made::Vendor(name) => vendors::named(name),
            Made::Body {
                header,
                prefix,
                hash,
                encoding,
            } => Some(lunarlight_webhook::Scheme::body(
                header, prefix, *hash, *encoding,
            )),
            Made::Stamped { header, label } => {
                Some(lunarlight_webhook::Scheme::stamped_labelled(header, label))
            }
            Made::Token(header) => Some(lunarlight_webhook::Scheme::token(header)),
        }
    }
}

fn unknown(what: &str, value: &str) -> PhpException {
    PhpException::new(
        format!("{value:?} is no {what}"),
        0,
        ext_php_rs::zend::ce::value_error(),
    )
}

/// Whether a delivery is from the vendor it says it is from.
#[php_class]
#[php(name = "Lunarlight\\Native\\Webhook\\Verifier")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
pub struct Verifier {
    scheme: Made,
    keys: Vec<lunarlight_webhook::Key>,
}

#[php_impl]
impl Verifier {
    /// A verifier of `vendor`, a case of the package's `Vendor`, its value or
    /// a `Scheme`, with the keys that are active now, each a `Key` or the
    /// text of one.
    ///
    /// # Errors
    ///
    /// A `TypeError` where a key is neither, and what `Scheme::vendor`
    /// throws.
    #[php(sensitive(keys))]
    pub fn __construct(vendor: &Zval, keys: &[&Zval]) -> PhpResult<Self> {
        let scheme = match vendor.extract::<ClassRef<Scheme>>() {
            Some(scheme) => scheme.0.clone(),
            None => vendor_of(vendor)?,
        };
        let mut engine = Vec::new();
        for key in keys {
            if let Some(key) = key.extract::<ClassRef<Key>>() {
                engine.push(key.engine());
            } else if let Some(text) = key.str() {
                engine.push(lunarlight_webhook::Key::new(Secret::new(text.to_owned())));
            } else {
                return Err(failure::type_error("a key is a Key or its text"));
            }
        }
        Ok(Self {
            scheme,
            keys: engine,
        })
    }

    /// What was proven of a delivery, with each header's value, or its
    /// values, by its name, the body as it was received, how it was sent,
    /// and when it was received: this moment, where that is left out.
    ///
    /// # Errors
    ///
    /// The package's `Refused`, of why the delivery is refused.
    #[php(sensitive(headers, body))]
    pub fn verify(
        &self,
        headers: &ZendHashTable,
        body: ext_php_rs::binary_slice::BinarySlice<u8>,
        sent: Option<&Sent>,
        now: Option<&Zval>,
    ) -> PhpResult<Verified> {
        let body: &[u8] = body.into();
        let headers = received(headers)?;
        let now = time::instant(now)?;
        let scheme = Scheme(self.scheme.clone());
        let Some(engine) = scheme.engine() else {
            return Err(failure::type_error(
                "the scheme names no vendor of the catalogue",
            ));
        };
        let keys: lunarlight_webhook::Keys = self.keys.iter().cloned().collect();
        let verifier = verifier();
        let verified = match sent {
            Some(sent) => {
                let address = lunarlight_webhook::Sent::new(&sent.method, sent.url.expose());
                at_once(lunarlight_webhook::verify_sent(
                    &verifier, &engine, address, &headers, body, &keys, now,
                ))
            }
            None => at_once(lunarlight_webhook::verify(
                &verifier, &engine, &headers, body, &keys, now,
            )),
        }?;
        verified
            .map(Verified::from)
            .map_err(|refused| refusal(&refused, None))
    }
}

/// The headers of a delivery, as PSR-7, Symfony, Laravel and
/// `getallheaders()` hand them over: each value, or each of its values, by
/// its name, written as PHP's `(string)` writes it.
fn received(headers: &ZendHashTable) -> PhpResult<Headers> {
    let mut all = Vec::new();
    for (name, values) in headers {
        let name = name.to_string();
        let mut add = |value: &Zval| -> PhpResult<()> {
            let value = if value.is_null() {
                Vec::new()
            } else {
                php::text(value)?
            };
            all.push((name.clone(), String::from_utf8_lossy(&value).into_owned()));
            Ok(())
        };
        match values.array() {
            Some(values) => {
                for value in values.values() {
                    add(value)?;
                }
            }
            None => add(values)?,
        }
    }
    Ok(Headers::received(all))
}

/// Deliveries that carry a signed token instead of a signature.
#[php_class]
#[php(name = "Lunarlight\\Native\\Webhook\\OpenId")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
pub struct OpenId {
    issuers: Vec<String>,
    audience: String,
    email: Secret<String>,
}

#[php_impl]
impl OpenId {
    /// Tokens of one of `issuers`, for `audience`, issued to `email`.
    #[php(sensitive(email))]
    pub fn __construct(issuers: Vec<String>, audience: String, email: String) -> Self {
        Self {
            issuers,
            audience,
            email: Secret::new(email),
        }
    }

    /// A Google Pub/Sub push, of a subscription with this audience and
    /// service account.
    #[php(sensitive(email))]
    pub fn google(audience: &str, email: &str) -> Self {
        let expected = openid::Expected::google(audience, email);
        Self {
            issuers: expected
                .issuers
                .iter()
                .map(|issuer| (*issuer).to_owned())
                .collect(),
            audience: audience.to_owned(),
            email: Secret::new(email.to_owned()),
        }
    }

    /// That the token a delivery carries is the expected one, signed by one
    /// of `keys`.
    ///
    /// # Errors
    ///
    /// The package's `Refused`, of why the delivery is refused.
    #[php(sensitive(headers))]
    pub fn verify(
        &self,
        headers: &ZendHashTable,
        keys: &Jwks,
        now: Option<&Zval>,
    ) -> PhpResult<Verified> {
        let headers = received(headers)?;
        let now = time::instant(now)?;
        let issuers: Vec<&str> = self.issuers.iter().map(String::as_str).collect();
        let expected = openid::Expected {
            issuers: &issuers,
            audience: &self.audience,
            email: self.email.expose(),
        };
        let verifier = verifier();
        at_once(openid::verify(&verifier, &headers, &keys.0, &expected, now))?
            .map(Verified::from)
            .map_err(|refused| refusal(&refused, None))
    }
}

/// An issuer's public keys.
#[php_class]
#[php(name = "Lunarlight\\Native\\Webhook\\Jwks")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
pub struct Jwks(pub(super) openid::Jwks);

#[php_impl]
impl Jwks {
    /// The keys in `json`, as the issuer publishes them.
    ///
    /// # Errors
    ///
    /// The package's `Refused` where it is not a JSON object with a list of
    /// `keys`.
    #[php(sensitive(json))]
    pub fn read(json: ext_php_rs::binary_slice::BinarySlice<u8>) -> PhpResult<Self> {
        openid::Jwks::read(json.into())
            .map(Self)
            .map_err(|refused| refusal(&refused, None))
    }
}
