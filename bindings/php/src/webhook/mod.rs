//! `Lunarlight\Webhook\…`: the component, over its crate.
//!
//! A key, a key to sign with, an ID token and what it is held to, the URL a
//! delivery was sent to, the address a pushed token is issued to and an
//! issuer's keys are each held as `secret`'s secret, which nothing prints,
//! and handed to the crate as one: no credential is written into JSON or
//! copied into a text of its own on the way.
//!
//! `Key`, `Sent`, `Scheme`, `Verifier`, `Verified`, `OpenId`, `Jwks`,
//! `IdTokenRules`, `IdToken`, `BotFramework`, `Endorsement`, and in a
//! build with `webhook-sign` `PrivateKey` and `Signer`, are its classes.
//! A `Scheme` takes the tolerance of its signed time and a bound on the
//! signatures a delivery carries from its caller, as the crate's does.
//! `IdTokenRules` takes a token's profile and its floor of RSA bits beside,
//! and screens a token with no key into a `Screened`. `BotFramework` checks
//! the token the Bot Framework sends with an activity into an `IdToken`.
//! Where a class takes one of the enums, `Vendor`, `Hash` or `Encoding`, it
//! takes the case or its value; `Verified::$proof` is a `Proof`, and
//! `Verified::$scheme` names the scheme it was checked under, as the engine
//! names it. A refusal is a `Refused`, of the same reason in every
//! language, with its `Timing` where a time is not accepted, and a refusal
//! to sign an `Unsigned`.
//!
//! The crate is handed the pure implementation of the ports of `crypto`,
//! which answers at once, so each of its futures is polled once and is
//! ready. The application's store is asked on the thread of the request
//! when a delivery is accepted once.

mod bot_framework;
mod endorsement;
mod enums;
mod id_token;
mod refused;
mod scheme;
mod seen;
#[cfg(feature = "webhook-sign")]
mod sign;
#[cfg(feature = "webhook-sign")]
mod unsigned;
mod verified;

use std::borrow::Cow;

use ext_php_rs::binary::Binary;
use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::boxed::ZBox;
use ext_php_rs::builders::ModuleBuilder;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use jiff::Timestamp;
use lunarlight_crypto::JwkSet;
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_http::Headers;
use lunarlight_secret::Secret;
use lunarlight_webhook::openid;
use serde_json::Value;

use crate::identity::Classes;
use crate::{failure, php, time};

pub(crate) use bot_framework::BotFramework;
pub(crate) use endorsement::Endorsement;
#[cfg(feature = "webhook-sign")]
pub(crate) use enums::UnsignedReason;
pub(crate) use enums::{Encoding, Hash, Proof, Reason, Timing, Vendor};
pub(crate) use id_token::{IdToken, IdTokenRules, Screened};
pub(crate) use refused::Refused;
pub(crate) use scheme::Scheme;
use scheme::{Bounds, Made, bounded_of};
pub(crate) use seen::Seen;
#[cfg(feature = "webhook-sign")]
pub(crate) use unsigned::Unsigned;
pub(crate) use verified::Verified;

/// What every signature is checked with: the pure implementation of the
/// ports, taking an RSA key from the size every implementation of the
/// engine takes one.
fn verifier() -> RustCrypto<()> {
    RustCrypto::verifying().taking_rsa_from(openid::FEWEST_RSA_BITS)
}

/// The moment the caller's clock, or PHP's, told just before the call, as
/// the crate reads the time. A PHP value is not `Sync`, so the crate cannot
/// hold the caller's clock, and it is asked once, before the crate is.
#[derive(Debug, Clone, Copy)]
struct At(Timestamp);

impl lunarlight_clock::Clock for At {
    fn now(&self) -> Timestamp {
        self.0
    }
}

/// What `future`, one of the crate's, answers when it is polled once, its
/// refusal thrown as `refused` makes it. The crate is handed ports that
/// answer at once, so a future that waits would wait for ever: it is an
/// `Error` no call makes.
///
/// # Errors
///
/// What `refused` makes of the refusal, and that `Error`.
fn at_once<T, E>(
    future: impl Future<Output = Result<T, E>>,
    refused: impl FnOnce(E) -> PhpException,
) -> Result<T, PhpException> {
    let mut answered = None;
    if let std::task::Poll::Ready(answer) = lunarlight_port::poll_once(future) {
        answered = Some(answer.map_err(refused));
    }
    answered
        .ok_or((
            "the engine waited for an answer",
            "its ports answer at once",
        ))
        .map_err(failure::unmet)?
}

/// What a dump shows in place of a credential: the redaction a secret with
/// no name shows.
const REDACTED: &str = lunarlight_secret::REDACTED;

/// What a dump shows of a class that holds credentials: each of `shown`,
/// none of which is one, and in place of each of `held` its redaction.
///
/// # Errors
///
/// Memory for the array.
fn dumped(
    shown: &[(&str, Option<&str>)],
    held: &[&str],
) -> Result<ZBox<ZendHashTable>, PhpException> {
    let mut dump = ZendHashTable::new();
    for (name, value) in shown {
        dump.insert(*name, *value)?;
    }
    for name in held {
        dump.insert(*name, REDACTED)?;
    }
    Ok(dump)
}

/// The classes of the component, and of signing where the build carries it.
pub(crate) fn register(module: ModuleBuilder) -> ModuleBuilder {
    let module = module
        .enumeration::<Hash>()
        .enumeration::<Encoding>()
        .enumeration::<Proof>()
        .identity_class::<Refused>()
        .identity_class::<Key>()
        .identity_class::<Sent>()
        .identity_class::<Scheme>()
        .identity_class::<Verifier>()
        .identity_class::<Verified>()
        .identity_class::<OpenId>()
        .identity_class::<Jwks>()
        .identity_class::<IdTokenRules>()
        .identity_class::<Screened>()
        .identity_class::<IdToken>()
        .identity_class::<BotFramework>()
        .identity_class::<Endorsement>();
    #[cfg(feature = "webhook-sign")]
    let module = module
        .identity_class::<Unsigned>()
        .identity_class::<sign::PrivateKey>()
        .identity_class::<sign::Signer>();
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

/// The `Refused` the crate refused with, of its reason, with what it is
/// about and which time is not accepted, in the engine's words.
///
/// A refusal of a reason or a time PHP has no case for is an `Error` that
/// names its kind. The extension's cases are declared from the crate's own,
/// so no build of its own crate makes one.
fn refusal(refused: lunarlight_webhook::Refused) -> PhpException {
    use lunarlight_webhook::Refused as Engine;

    let kind = refused.kind();
    let what = match &refused {
        Engine::Missing { what }
        | Engine::Repeated { what }
        | Engine::Malformed { what }
        | Engine::WrongClaim { what } => Some(what.clone()),
        Engine::Unkept { reason } => Some(reason.to_string()),
        _ => None,
    };
    let timing = match &refused {
        Engine::OutsideTolerance { timing } => Timing::try_from(timing.name()).map(Some),
        _ => Ok(None),
    };
    let reason = Reason::try_from(refused.kind()).ok();
    let case = reason.zip(timing.ok());
    case.map(|(reason, timing)| Refused::thrown(reason, what, timing, refused))
        .ok_or(kind)
        .unwrap_or_else(failure::uncased)
}

/// One key, as the vendor shows it. Nothing shows it: it is held as a
/// secret, which each check hands the crate.
#[php_class]
#[php(name = "Lunarlight\\Webhook\\Key")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Key {
    secret: Secret<String>,
    id: Option<String>,
}

#[php_impl]
impl Key {
    /// The key `secret`, with the id the vendor tells it apart by.
    #[php(sensitive(secret, id))]
    pub fn __construct(secret: &str, id: Option<String>) -> Self {
        Self::text(secret, id)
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

    /// What a dump shows of it: its id, and its redaction.
    ///
    /// # Errors
    ///
    /// Memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        dumped(&[("id", self.id.as_deref())], &["secret"])
    }
}

impl Key {
    /// The key of the text `text`, with the id `id`.
    fn text(text: &str, id: Option<String>) -> Self {
        Self {
            secret: Secret::new(text),
            id,
        }
    }

    /// The key as the crate takes one.
    fn engine(&self) -> lunarlight_webhook::Key {
        let key = lunarlight_webhook::Key::new(self.secret.clone());
        match &self.id {
            Some(id) => key.with_id(id.as_str()),
            None => key,
        }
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
#[php(name = "Lunarlight\\Webhook\\Sent")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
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

    /// What a dump shows of it: its method, and the redaction of its
    /// address, which may carry a credential.
    ///
    /// # Errors
    ///
    /// Memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        dumped(&[("method", Some(&self.method))], &["url"])
    }
}

impl Sent {
    /// How it was sent, as the crate takes it: the URL is lent from the
    /// secret that holds it, and copied nowhere.
    fn engine(&self) -> lunarlight_webhook::Sent<'_> {
        lunarlight_webhook::Sent::new(&self.method, self.url.expose())
    }
}

/// Whether a delivery is from the vendor it says it is from.
#[php_class]
#[php(name = "Lunarlight\\Webhook\\Verifier")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Verifier {
    scheme: Made,
    bounds: Bounds,
    keys: Vec<Key>,
}

#[php_impl]
impl Verifier {
    /// A verifier of `vendor`, a case of `Vendor`, its value or a `Scheme`,
    /// with the bounds the scheme was given, and the keys that are active
    /// now, each a `Key` or the text of one.
    ///
    /// # Errors
    ///
    /// A `TypeError` where a key is neither, and what `Scheme::vendor`
    /// throws.
    #[php(sensitive(keys))]
    pub fn __construct(vendor: &Zval, keys: &[&Zval]) -> Result<Self, PhpException> {
        let (scheme, bounds) = bounded_of(vendor)?;
        let mut held = Vec::new();
        for key in keys {
            if let Some(key) = key.extract::<ClassRef<Key>>() {
                held.push(key.copy());
            } else if let Some(text) = key.str() {
                held.push(Key::text(text, None));
            } else {
                return Err(failure::type_error("a key is a Key or its text"));
            }
        }
        Ok(Self {
            scheme,
            bounds,
            keys: held,
        })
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
    ) -> Result<Verified, PhpException> {
        let headers = received(headers)?;
        let at = At(time::told(clock)?);
        let scheme = self.bounds.applied(self.scheme.engine());
        let keys: lunarlight_webhook::Keys = self.keys.iter().map(Key::engine).collect();
        let (crypto, body): (_, &[u8]) = (verifier(), body.into());
        let verified = match sent {
            Some(sent) => at_once(
                lunarlight_webhook::verify_sent(
                    &crypto,
                    &scheme,
                    sent.engine(),
                    &headers,
                    body,
                    &keys,
                    &at,
                ),
                refusal,
            ),
            None => at_once(
                lunarlight_webhook::verify(&crypto, &scheme, &headers, body, &keys, &at),
                refusal,
            ),
        };
        verified.map(Verified::new)
    }

    /// What a dump shows of it: the scheme it checks under, and the
    /// redaction of its keys.
    ///
    /// # Errors
    ///
    /// Memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        dumped(&[("scheme", Some(self.scheme.name()))], &["keys"])
    }
}

/// The headers of a delivery, as PSR-7, Symfony, Laravel and
/// `getallheaders()` hand them over: each value, or each of its values, by
/// its name, written as PHP's `(string)` writes it, held as a message
/// arrived with them.
fn received(headers: &ZendHashTable) -> Result<Headers, PhpException> {
    let mut all = Vec::new();
    for (name, values) in headers {
        let name = name.to_string();
        let mut add = |value: &Zval| -> Result<(), PhpException> {
            // A string is read where it is, so a credential is copied only
            // into the header that holds it.
            let value: Cow<'_, [u8]> = if value.is_null() {
                Cow::Borrowed(b"".as_slice())
            } else if let Some(bytes) = php::bytes(value) {
                Cow::Borrowed(bytes)
            } else {
                Cow::Owned(php::text(value)?)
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
#[php(name = "Lunarlight\\Webhook\\OpenId")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct OpenId {
    /// The issuers, or none for Google's, which the crate knows.
    issuers: Option<Vec<String>>,
    audience: String,
    email: Secret<String>,
}

#[php_impl]
impl OpenId {
    /// Tokens of one of `issuers`, for `audience`, issued to `email`.
    #[php(sensitive(email))]
    pub fn __construct(issuers: Vec<String>, audience: String, email: String) -> Self {
        Self {
            issuers: Some(issuers),
            audience,
            email: Secret::new(email),
        }
    }

    /// A Google Pub/Sub push, of a subscription with this audience and
    /// service account.
    #[php(sensitive(email))]
    pub fn google(audience: &str, email: &str) -> Self {
        Self {
            issuers: None,
            audience: audience.to_owned(),
            email: Secret::new(email),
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
    ) -> Result<Verified, PhpException> {
        let headers = received(headers)?;
        let at = At(time::told(clock)?);
        // The address is lent from the secret that holds it, as the crate
        // takes it, and copied nowhere.
        let mut expected = openid::Expected::google(&self.audience, self.email.expose());
        let issuers: Vec<&str> = self.issuers.iter().flatten().map(String::as_str).collect();
        if self.issuers.is_some() {
            expected.issuers = &issuers;
        }
        let crypto = verifier();
        let verified = openid::verify(&crypto, &headers, &keys.keys, &expected, &at);
        at_once(verified, refusal).map(Verified::new)
    }

    /// What a dump shows of it: its audience, and the redaction of the
    /// address its tokens are issued to.
    ///
    /// # Errors
    ///
    /// Memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        dumped(&[("audience", Some(&self.audience))], &["email"])
    }
}

/// An issuer's public keys, read as `crypto` reads a JWK set: a member it
/// cannot read is passed over, and the others are found. The text they were
/// read from is held as a secret, as a set may hold private keys.
#[php_class]
#[php(name = "Lunarlight\\Webhook\\Jwks")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Jwks {
    keys: JwkSet,
    text: Secret<Vec<u8>>,
    /// The id of each member, which the issuer publishes: what a dump
    /// shows.
    ids: Vec<String>,
}

#[php_impl]
impl Jwks {
    /// The keys in `json`, as the issuer publishes them.
    ///
    /// # Errors
    ///
    /// A `Refused` where it is not a JSON object with a list of `keys`.
    #[php(sensitive(json))]
    pub fn read(json: BinarySlice<u8>) -> Result<Self, PhpException> {
        let json: &[u8] = json.into();
        let keys = JwkSet::read(json)
            .map_err(|error| refusal(lunarlight_webhook::Refused::from(error)))?;
        Ok(Self {
            keys,
            text: Secret::new(json),
            ids: ids(json),
        })
    }

    /// The text the keys were read from. A set may hold private keys, so
    /// its text leaves only through a method whose name says it does.
    pub fn expose_json(&self) -> Binary<u8> {
        Binary::from(self.text.expose().clone())
    }

    /// What a dump shows of it: the id of each key, which the issuer
    /// publishes, and the redaction of its text, which may hold private
    /// keys.
    ///
    /// # Errors
    ///
    /// Memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let mut dump = dumped(&[], &["json"])?;
        dump.insert("ids", self.ids.clone())?;
        Ok(dump)
    }
}

/// The `kid` of each member of the set `json` writes, in its order, where
/// it is a text: what the set's dump shows. The set was read already, so
/// it is JSON, and the tree is dropped once the ids are taken.
fn ids(json: &[u8]) -> Vec<String> {
    let set = serde_json::from_slice::<Value>(json).unwrap_or_default();
    let keys = set.get("keys").and_then(Value::as_array);
    keys.into_iter()
        .flatten()
        .filter_map(|key| key.get("kid").and_then(Value::as_str))
        .map(str::to_owned)
        .collect()
}
