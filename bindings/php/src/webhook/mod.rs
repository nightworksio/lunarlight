//! `Lunarlight\Native\Webhook\…` and `Lunarlight\Webhook\…`: the
//! component, over the bridge's `webhook`.
//!
//! A key, a key to sign with, an ID token and what it is held to, and the
//! value of an `Authorization` header are each lent to the bridge as a
//! secret handle beside the request, which names it by its place: no
//! credential is written into a request's JSON.
//!
//! `Key`, `Sent`, `Scheme`, `Verifier`, `Verified`, `OpenId`, `Jwks`,
//! `IdTokenRules`, `IdToken`, `BotFramework`, and in a build with
//! `webhook-sign` `PrivateKey` and `Signer`, are its classes.
//! `IdTokenRules` takes a token's profile and its floor of RSA bits beside,
//! and screens a token with no key into a `Screened`. `BotFramework` checks
//! the token the Bot Framework sends with an activity into an `IdToken`.
//! Where a class takes one of the enums, `Vendor`, `Hash` or `Encoding`, it
//! takes the case or its value; `Verified::$proof` is a `Proof`, and
//! `Verified::$scheme` names the scheme it was checked under. A refusal is
//! a `Refused`, of the same reason in every language, with its `Timing`
//! where a time is not accepted, and a refusal to sign an `Unsigned`.
//!
//! The enums, the refusals and `Seen`, the store an application
//! implements, are named `Lunarlight\Webhook\…`, as an application
//! catches and implements them whichever build it runs.
//!
//! The bridge hands the engine the pure implementation of the ports of
//! `crypto`, and the application's store answers the bridge's questions
//! when a delivery is accepted once.

mod bot_framework;
mod enums;
mod id_token;
mod refused;
mod seen;
#[cfg(feature = "webhook-sign")]
mod sign;
#[cfg(feature = "webhook-sign")]
mod unsigned;
mod verified;

use std::borrow::Cow;
use std::convert::identity;

use ext_php_rs::binary::Binary;
use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::builders::ModuleBuilder;
use ext_php_rs::class::RegisteredClass;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use lunarlight_bridge::Failure;
use lunarlight_bridge::secret::Secret;
use lunarlight_bridge::webhook as bridge;
use serde_json::{Map, Value, json};

use crate::bridged::Lent;
use crate::{bridged, failure, php, time};

#[cfg(feature = "webhook-sign")]
pub(crate) use enums::UnsignedReason;
pub(crate) use bot_framework::BotFramework;
pub(crate) use enums::{Encoding, Hash, Proof, Reason, Timing, Vendor};
pub(crate) use id_token::{IdToken, IdTokenRules, Screened};
pub(crate) use refused::Refused;
pub(crate) use seen::Seen;
#[cfg(feature = "webhook-sign")]
pub(crate) use unsigned::Unsigned;
pub(crate) use verified::Verified;

/// The name of the scheme a token is checked under, as the engine names
/// it: what a delivery an `OpenId`, an `IdTokenRules` or a `BotFramework`
/// checked says it was checked under.
const OPENID: &str = "openid";

/// The header whose value is a credential, a bearer token, in lower case,
/// as a name is compared without regard to case: its value is lent to the
/// bridge as a secret, as every language hands it over.
const AUTHORIZATION: &str = "authorization";

/// The classes of the component, and of signing where the build carries it.
pub(crate) fn register(module: ModuleBuilder) -> ModuleBuilder {
    let module = module
        .enumeration::<Hash>()
        .enumeration::<Encoding>()
        .enumeration::<Proof>()
        .class::<Refused>()
        .class::<Key>()
        .class::<Sent>()
        .class::<Scheme>()
        .class::<Verifier>()
        .class::<Verified>()
        .class::<OpenId>()
        .class::<Jwks>()
        .class::<IdTokenRules>()
        .class::<Screened>()
        .class::<IdToken>()
        .class::<BotFramework>();
    #[cfg(feature = "webhook-sign")]
    let module = module
        .class::<Unsigned>()
        .class::<sign::PrivateKey>()
        .class::<sign::Signer>();
    module
}

/// What the component registers when PHP starts the extension: the
/// interface an application's store implements, and the enums whose cases
/// have methods.
///
/// # Errors
///
/// Where PHP refuses one, which it does only for a name in use.
pub(crate) fn startup() -> ext_php_rs::error::Result<()> {
    seen::startup()?;
    enums::startup()
}

/// The `Refused` for what the bridge refused, of its reason, with what it
/// is about and which time is not accepted, in the engine's words.
///
/// A failure of a reason or a time PHP knows none of is an `Error` that names
/// its kind, as `failure::case` says.
fn refusal(failure: &Failure) -> PhpException {
    let said = |name: &str| failure.detail.get(name).and_then(Value::as_str);
    let reason = Reason::try_from(failure.kind).ok();
    let timing = said("timing").map(Timing::try_from).transpose().ok();
    let why = "the engine refused for no reason PHP knows";
    let case = failure::case(failure, why, reason.zip(timing));
    case.map_or_else(identity, |(reason, timing)| {
        Refused::thrown(
            reason,
            said("what").map(str::to_owned),
            timing,
            &failure.message,
        )
    })
}

/// One key, as the vendor shows it. Nothing shows it: it is held as the
/// bridge's secret handle, which is lent to each check.
#[php_class]
#[php(name = "Lunarlight\\Native\\Webhook\\Key")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
pub struct Key {
    secret: Secret,
    id: Option<String>,
}

#[php_impl]
impl Key {
    /// The key `secret`, with the id the vendor tells it apart by.
    #[php(sensitive(secret, id))]
    pub fn __construct(secret: String, id: Option<String>) -> Self {
        Self {
            secret: Secret::new(secret.as_bytes(), None),
            id,
        }
    }

    /// What the vendor tells the key apart by.
    #[php(getter)]
    pub fn get_id(&self) -> Option<String> {
        self.id.clone()
    }

    /// The key itself. It was made from a text, so it is one.
    pub fn expose(&self) -> String {
        String::from_utf8_lossy(self.secret.expose()).into_owned()
    }
}

impl Key {
    /// A key of the text `text`, with no id.
    fn text(text: &str) -> Self {
        Self {
            secret: Secret::new(text.as_bytes(), None),
            id: None,
        }
    }

    /// The key as the bridge reads one, `{ "secret", "id" }`, its secret
    /// the place it is lent at in `lent`.
    fn given<'a>(&'a self, lent: &mut Lent<'a>) -> Value {
        json!({ "secret": lent.lend(&self.secret), "id": self.id })
    }

    fn copy(&self) -> Self {
        Self {
            secret: self.secret.clone(),
            id: self.id.clone(),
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
    url: lunarlight_secret::Secret<String>,
}

#[php_impl]
impl Sent {
    /// A delivery sent with `method`, in capitals, to `url`.
    #[php(sensitive(method, url))]
    pub fn __construct(method: String, url: String) -> Self {
        Self {
            method,
            url: lunarlight_secret::Secret::new(url),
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

impl Sent {
    /// Writes how it was sent into the bridge's `request`.
    fn written(&self, request: &mut Map<String, Value>) {
        request.insert("method".to_owned(), json!(self.method));
        request.insert("url".to_owned(), json!(self.url.expose()));
    }
}

/// What a scheme is made of, as the bridge's requests name it.
#[derive(Clone)]
enum Made {
    Vendor(String),
    Body {
        header: String,
        prefix: String,
        hash: &'static str,
        encoding: &'static str,
    },
    Stamped {
        header: String,
        label: String,
    },
    Token(String),
}

impl Made {
    /// Writes the scheme into the bridge's `request`: the vendor by its
    /// name, or a scheme of one's own.
    fn written(&self, request: &mut Map<String, Value>) {
        let (name, scheme) = match self {
            Self::Vendor(name) => ("vendor", json!(name)),
            Self::Body {
                header,
                prefix,
                hash,
                encoding,
            } => (
                "scheme",
                json!({ "kind": "body", "header": header, "prefix": prefix, "hash": hash, "encoding": encoding }),
            ),
            Self::Stamped { header, label } => (
                "scheme",
                json!({ "kind": "stamped", "header": header, "label": label }),
            ),
            Self::Token(header) => ("scheme", json!({ "kind": "token", "header": header })),
        };
        request.insert(name.to_owned(), scheme);
    }

    /// The vendor's name, or the header of a scheme made here: the name
    /// the engine gives the scheme.
    fn name(&self) -> &str {
        match self {
            Self::Vendor(name)
            | Self::Body { header: name, .. }
            | Self::Stamped { header: name, .. }
            | Self::Token(name) => name,
        }
    }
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

/// The scheme of the vendor `vendor` names, a case of `Vendor` or the
/// case's value.
fn vendor_of(vendor: &Zval) -> PhpResult<Made> {
    let name = php::backed(vendor, Vendor::CLASS_NAME)?;
    let vendors: Vec<String> = bridged::typed(bridge::vendors())?;
    if vendors.contains(&name) {
        Ok(Made::Vendor(name))
    } else {
        Err(failure::value_error(format!(
            "{name:?} is not a vendor of the catalogue"
        )))
    }
}

/// The scheme `vendor` names: a `Scheme`, or a vendor as `vendor_of` reads
/// one.
fn scheme_of(vendor: &Zval) -> PhpResult<Made> {
    match vendor.extract::<ClassRef<Scheme>>() {
        Some(scheme) => Ok(scheme.0.clone()),
        None => vendor_of(vendor),
    }
}

#[php_impl]
impl Scheme {
    /// The scheme of a vendor of the catalogue, by its case of `Vendor` or
    /// the case's value.
    ///
    /// # Errors
    ///
    /// A `ValueError` where no vendor has that name.
    pub fn vendor(vendor: &Zval) -> PhpResult<Self> {
        vendor_of(vendor).map(Self)
    }

    /// An HMAC of the body, keyed by a shared secret and written in `header`
    /// after `prefix`. A hash or an encoding that is null, or left out, is
    /// SHA-256 or hexadecimal.
    ///
    /// # Errors
    ///
    /// A `TypeError` where a hash or an encoding is not a case of its
    /// enum, or its value, and a `ValueError` where it names none.
    #[php(defaults(prefix = NO_PREFIX))]
    pub fn body(
        header: String,
        prefix: String,
        hash: Option<&Zval>,
        encoding: Option<&Zval>,
    ) -> PhpResult<Self> {
        // PHP hands a null it is given, or one a call leaves out by naming a
        // later argument, as a value, which is no case.
        let hash = match hash
            .filter(|hash| !hash.is_null())
            .map(|hash| php::backed(hash, Hash::CLASS_NAME))
            .transpose()?
            .as_deref()
        {
            None | Some("sha256") => "sha256",
            Some("sha1") => "sha1",
            Some(other) => return Err(unknown("hash", other)),
        };
        let encoding = match encoding
            .filter(|encoding| !encoding.is_null())
            .map(|encoding| php::backed(encoding, Encoding::CLASS_NAME))
            .transpose()?
            .as_deref()
        {
            None | Some("hex") => "hex",
            Some("base64") => "base64",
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
        self.0.name().to_owned()
    }
}

fn unknown(what: &str, value: &str) -> PhpException {
    failure::value_error(format!("{value:?} is no {what}"))
}

/// Whether a delivery is from the vendor it says it is from.
#[php_class]
#[php(name = "Lunarlight\\Native\\Webhook\\Verifier")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
pub struct Verifier {
    scheme: Made,
    keys: Vec<Key>,
}

#[php_impl]
impl Verifier {
    /// A verifier of `vendor`, a case of `Vendor`, its value or a `Scheme`,
    /// with the keys that are active now, each a `Key` or the text of one.
    ///
    /// # Errors
    ///
    /// A `TypeError` where a key is neither, and what `Scheme::vendor`
    /// throws.
    #[php(sensitive(keys))]
    pub fn __construct(vendor: &Zval, keys: &[&Zval]) -> PhpResult<Self> {
        let scheme = scheme_of(vendor)?;
        let mut held = Vec::new();
        for key in keys {
            if let Some(key) = key.extract::<ClassRef<Key>>() {
                held.push(key.copy());
            } else if let Some(text) = key.str() {
                held.push(Key::text(text));
            } else {
                return Err(failure::type_error("a key is a Key or its text"));
            }
        }
        Ok(Self { scheme, keys: held })
    }

    /// What was proven of a delivery, with each header's value, or its values,
    /// by its name, the body as it was received, and how it was sent, at the
    /// time `clock`, a `Lunarlight\Clock\Clock` or a PSR-20 `ClockInterface`,
    /// tells: PHP's own, where it is left out. The clock is asked once, before
    /// the delivery is checked.
    ///
    /// # Errors
    ///
    /// A `Refused`, of why the delivery is refused; a `TypeError` where `clock`
    /// is neither or its `now()` answers no date; and what its `now()` throws,
    /// as it is.
    #[php(sensitive(headers, body))]
    pub fn verify(
        &self,
        headers: &ZendHashTable,
        body: BinarySlice<u8>,
        sent: Option<&Sent>,
        clock: Option<&Zval>,
    ) -> PhpResult<Verified> {
        let mut lent = Lent::default();
        let headers = received(headers, &mut lent)?;
        let now = time::told(clock)?;
        let mut request = Map::new();
        self.scheme.written(&mut request);
        request.insert("headers".to_owned(), Value::Array(headers));
        let keys: Vec<Value> = self.keys.iter().map(|key| key.given(&mut lent)).collect();
        request.insert("keys".to_owned(), Value::Array(keys));
        request.insert("now".to_owned(), json!(now.to_string()));
        if let Some(sent) = sent {
            sent.written(&mut request);
        }
        let request = Value::Object(request).to_string();
        bridge::verify(&request, body.into(), &lent.all())
            .map(|verified| Verified::under(self.scheme.name(), verified))
            .map_err(|failure| refusal(&failure))
    }
}

/// The headers of a delivery, as PSR-7, Symfony, Laravel and
/// `getallheaders()` hand them over: each value, or each of its values, by
/// its name, written as PHP's `(string)` writes it, as the bridge reads
/// them, `[name, value]` each. The value of an `Authorization` header is a
/// credential, so it is handed to `lent` as a secret, and written as the
/// one piece that names its place.
fn received(headers: &ZendHashTable, lent: &mut Lent<'_>) -> PhpResult<Vec<Value>> {
    let mut all = Vec::new();
    for (name, values) in headers {
        let name = name.to_string();
        let credential = name.eq_ignore_ascii_case(AUTHORIZATION);
        let mut add = |value: &Zval| -> PhpResult<()> {
            // A string is read where it is, so a credential is copied only
            // into the secret that holds it.
            let value: Cow<'_, [u8]> = if value.is_null() {
                Cow::Borrowed(b"".as_slice())
            } else if let Some(bytes) = php::bytes(value) {
                Cow::Borrowed(bytes)
            } else {
                Cow::Owned(php::text(value)?)
            };
            let text = String::from_utf8_lossy(&value);
            all.push(if credential {
                let place = lent.hand(Secret::new(text.as_bytes(), None));
                json!([name, [{ "secret": place }]])
            } else {
                json!([name, text])
            });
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
    Ok(all)
}

/// Deliveries that carry a signed token instead of a signature.
#[php_class]
#[php(name = "Lunarlight\\Native\\Webhook\\OpenId")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
pub struct OpenId {
    /// The issuers, or none for Google's, which the bridge knows.
    issuers: Option<Vec<String>>,
    audience: String,
    email: lunarlight_secret::Secret<String>,
}

#[php_impl]
impl OpenId {
    /// Tokens of one of `issuers`, for `audience`, issued to `email`.
    #[php(sensitive(email))]
    pub fn __construct(issuers: Vec<String>, audience: String, email: String) -> Self {
        Self {
            issuers: Some(issuers),
            audience,
            email: lunarlight_secret::Secret::new(email),
        }
    }

    /// A Google Pub/Sub push, of a subscription with this audience and
    /// service account.
    #[php(sensitive(email))]
    pub fn google(audience: &str, email: &str) -> Self {
        Self {
            issuers: None,
            audience: audience.to_owned(),
            email: lunarlight_secret::Secret::new(email.to_owned()),
        }
    }

    /// That the token a delivery carries is the expected one, signed by one of
    /// `keys`, at the time `clock`, a `Lunarlight\Clock\Clock` or a PSR-20
    /// `ClockInterface`, tells: PHP's own, where it is left out. The clock is
    /// asked once, before the token is read.
    ///
    /// # Errors
    ///
    /// A `Refused`, of why the delivery is refused; a `TypeError` where `clock`
    /// is neither or its `now()` answers no date; and what its `now()` throws,
    /// as it is.
    #[php(sensitive(headers))]
    pub fn verify(
        &self,
        headers: &ZendHashTable,
        keys: &Jwks,
        clock: Option<&Zval>,
    ) -> PhpResult<Verified> {
        let mut lent = Lent::default();
        let headers = received(headers, &mut lent)?;
        let now = time::told(clock)?;
        let mut request = json!({
            "headers": headers,
            "jwks": keys.0,
            "audience": self.audience,
            "email": self.email.expose(),
            "now": now.to_string(),
        });
        if let (Some(issuers), Value::Object(fields)) = (&self.issuers, &mut request) {
            fields.insert("issuers".to_owned(), json!(issuers));
        }
        bridge::verify_token(&request.to_string(), &lent.all())
            .map(|verified| Verified::under(OPENID, verified))
            .map_err(|failure| refusal(&failure))
    }
}

/// An issuer's public keys, read as `crypto` reads a JWK set: a member it
/// cannot read is passed over, and the others are found.
#[php_class]
#[php(name = "Lunarlight\\Native\\Webhook\\Jwks")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
pub struct Jwks(pub(super) Value, Vec<u8>);

#[php_impl]
impl Jwks {
    /// The keys in `json`, as the issuer publishes them.
    ///
    /// # Errors
    ///
    /// A `Refused` where it is not a JSON object with a list of `keys`.
    #[php(sensitive(json))]
    pub fn read(json: BinarySlice<u8>) -> PhpResult<Self> {
        let json: &[u8] = json.into();
        bridge::check_jwks(json).map_err(|failure| refusal(&failure))?;
        bridged::typed(json).map(|keys| Self(keys, json.to_vec()))
    }

    /// The text the keys were read from. A set may hold private keys, so
    /// its text leaves only through a method whose name says it does.
    pub fn expose_json(&self) -> Binary<u8> {
        Binary::from(self.1.clone())
    }
}
