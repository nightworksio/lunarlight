//! JSON Web Keys (RFC 7517), one at a time and as a set.

use lunarlight_secret::Secret;
use serde_json::{Map, Value};
use zeroize::Zeroizing;

use crate::algorithm::{Algorithm, Curve, KeyKind};
use crate::base64url::decode_base64url;
use crate::error::{KeyError, Reason};
use crate::private::{PrivateKey, SharedKey, SigningKey, VerifyingKey};
use crate::public::{ED25519_LENGTH, MOST_TEXT_BYTES, PublicKey};

/// How much of a JWK set is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    bytes: usize,
    keys: usize,
}

impl Limits {
    /// The reader's own limits: room for every key a provider publishes at
    /// once, several times over, 256 KiB and 64 keys.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            bytes: 256 * 1024,
            keys: 64,
        }
    }

    /// The same limits, reading at most `bytes` bytes of JSON.
    #[must_use]
    pub const fn bytes(mut self, bytes: usize) -> Self {
        self.bytes = bytes;
        self
    }

    /// The same limits, reading a set of at most `keys` keys, those passed
    /// over among them.
    #[must_use]
    pub const fn keys(mut self, keys: usize) -> Self {
        self.keys = keys;
        self
    }

    /// The most bytes of JSON.
    #[must_use]
    pub const fn most_bytes(self) -> usize {
        self.bytes
    }

    /// The most keys in the set, those passed over among them.
    #[must_use]
    pub const fn most_keys(self) -> usize {
        self.keys
    }
}

/// 256 KiB and 64 keys.
impl Default for Limits {
    fn default() -> Self {
        Self::new()
    }
}

/// One JSON Web Key: the key, and what its writer says it is for.
///
/// A JWK with private members holds a [`PrivateKey`] beside its public key,
/// and one of type `oct` holds a [`SharedKey`]. Either is a secret, so its
/// `Debug` shows the kind and never the key. The private members are taken
/// out of the parsed JSON and zeroed once they are read; the text they were
/// read from is the caller's to hold as a secret, which
/// [`Jwk::read_secret`] takes.
#[derive(Debug, Clone)]
pub struct Jwk {
    id: Option<String>,
    algorithm: Option<String>,
    usage: Option<String>,
    key: Held,
}

/// The key a JWK holds.
#[derive(Debug, Clone)]
enum Held {
    Shared(SharedKey),
    Public(PublicKey),
    Private(PrivateKey, PublicKey),
}

impl Jwk {
    /// The JWK `json` holds.
    ///
    /// # Errors
    ///
    /// Where `json` is longer than [`MOST_TEXT_BYTES`], is not a JSON object
    /// or names a member twice (RFC 7517, section 4, leaves that to a reader),
    /// or is not a key of type `RSA`, `EC` on P-256 or P-384, `OKP` on
    /// Ed25519, or `oct`, with the members that type requires.
    pub fn read(json: &[u8]) -> Result<Self, KeyError> {
        Self::text(json, None)
    }

    /// The JWK the secret `json` holds, as a private or shared key is kept.
    /// The key is named after the secret.
    ///
    /// # Errors
    ///
    /// As [`Jwk::read`], with the secret's name.
    pub fn read_secret(json: &Secret<String>) -> Result<Self, KeyError> {
        Self::text(json.expose().as_bytes(), json.name())
    }

    /// The JWK the text `json` holds, its keys named `name`.
    fn text(json: &[u8], name: Option<&str>) -> Result<Self, KeyError> {
        if json.len() > MOST_TEXT_BYTES {
            return Err(KeyError::new(Reason::TooLarge).named(name));
        }
        match read_json(json) {
            Some(Value::Object(object)) => Self::object(object, name),
            _ => Err(Reason::Json.into()),
        }
        .map_err(|error: KeyError| error.named(name))
    }

    /// The JWK `object` is, its keys named `name`.
    fn object(mut object: Map<String, Value>, name: Option<&str>) -> Result<Self, KeyError> {
        let id = text(&mut object, "kid")?;
        let algorithm = text(&mut object, "alg")?;
        let usage = text(&mut object, "use")?;
        let kind = text(&mut object, "kty")?.ok_or(Reason::Json)?;
        let key = match kind.as_str() {
            "RSA" => rsa(&mut object, name)?,
            "EC" => ec(&mut object, name)?,
            "OKP" => okp(&mut object, name)?,
            "oct" => {
                let bytes = required(&mut object, "k")?;
                Held::Shared(SharedKey::new(Secret::named_if(name, moved(bytes)))?)
            }
            _ => return Err(Reason::Unsupported.into()),
        };
        Ok(Self {
            id: id.map(|id| id.to_string()),
            algorithm: algorithm.map(|algorithm| algorithm.to_string()),
            usage: usage.map(|usage| usage.to_string()),
            key,
        })
    }

    /// The JWK of the public key `key`, with no `kid`, `alg` or `use`, for
    /// a set that is published; nothing for an ML-DSA key, which JWS gives
    /// no form.
    #[must_use]
    pub fn public_of(key: PublicKey) -> Option<Self> {
        key.jwk_members()?;
        Some(Self {
            id: None,
            algorithm: None,
            usage: None,
            key: Held::Public(key),
        })
    }

    /// The same key, named `id` by its `kid`.
    #[must_use]
    pub fn with_id(mut self, id: &str) -> Self {
        self.id = Some(id.to_owned());
        self
    }

    /// The same key, for `algorithm` alone by its `alg`: its JWS name, and
    /// none where JWS gives it none, since a JWK names an algorithm by that
    /// name alone.
    #[must_use]
    pub fn with_algorithm(mut self, algorithm: Algorithm) -> Self {
        self.algorithm = algorithm.jws().map(str::to_owned);
        self
    }

    /// The same key, for `usage` alone by its `use`: `sig` for a key that
    /// signs, `enc` for one that encrypts.
    #[must_use]
    pub fn with_usage(mut self, usage: &str) -> Self {
        self.usage = Some(usage.to_owned());
        self
    }

    /// The key as a set publishes it: the public members its type requires,
    /// and its `kid`, `alg` and `use` where it has them, in the order of
    /// their names and with no whitespace, and nothing for a shared key or
    /// an ML-DSA key, neither of which is published.
    ///
    /// A private key is written as its public half alone, so a set read from
    /// a private keystore is published without a private member in it. The
    /// members are in one order, so the same set is the same bytes in every
    /// language, and a cache or a signature over it holds.
    #[must_use]
    pub fn to_public_json(&self) -> Option<String> {
        let mut members: Vec<(&str, String)> = self
            .public()?
            .jwk_members()?
            .into_iter()
            .map(|(name, value)| (name, quoted(&value)))
            .collect();
        let named = [
            ("alg", self.algorithm()),
            ("kid", self.id()),
            ("use", self.usage()),
        ];
        members.extend(
            named
                .into_iter()
                .filter_map(|(name, value)| Some((name, quoted(value?)))),
        );
        members.sort_unstable_by_key(|(name, _)| *name);
        let written: Vec<String> = members
            .iter()
            .map(|(name, value)| format!(r#""{name}":{value}"#))
            .collect();
        Some(format!("{{{}}}", written.join(",")))
    }

    /// The key's id, its `kid`, where it has one.
    #[must_use]
    pub fn id(&self) -> Option<&str> {
        self.id.as_deref()
    }

    /// The algorithm the key is for, its `alg`, where its writer names one.
    #[must_use]
    pub fn algorithm(&self) -> Option<&str> {
        self.algorithm.as_deref()
    }

    /// What the key is for, its `use`: `sig` or `enc`, where its writer
    /// says.
    #[must_use]
    pub fn usage(&self) -> Option<&str> {
        self.usage.as_deref()
    }

    /// The kind of the key.
    #[must_use]
    pub fn kind(&self) -> KeyKind {
        match &self.key {
            Held::Shared(_) => KeyKind::Shared,
            Held::Public(key) | Held::Private(_, key) => key.kind(),
        }
    }

    /// The public key, of a key that has one: the key a JWK of public
    /// members is, and the public half of a private one.
    #[must_use]
    pub const fn public(&self) -> Option<&PublicKey> {
        match &self.key {
            Held::Public(key) | Held::Private(_, key) => Some(key),
            Held::Shared(_) => None,
        }
    }

    /// The private key, of a JWK with private members.
    #[must_use]
    pub const fn private(&self) -> Option<&PrivateKey> {
        match &self.key {
            Held::Private(key, _) => Some(key),
            Held::Public(_) | Held::Shared(_) => None,
        }
    }

    /// The shared key, of a JWK of type `oct`.
    #[must_use]
    pub const fn shared(&self) -> Option<&SharedKey> {
        match &self.key {
            Held::Shared(key) => Some(key),
            Held::Public(_) | Held::Private(..) => None,
        }
    }

    /// The key a signature is made with: the shared or the private key.
    #[must_use]
    pub const fn signing(&self) -> Option<SigningKey<'_>> {
        match &self.key {
            Held::Shared(key) => Some(SigningKey::Shared(key)),
            Held::Private(key, _) => Some(SigningKey::Private(key)),
            Held::Public(_) => None,
        }
    }

    /// The key a signature is checked with: the shared or the public key.
    #[must_use]
    pub const fn verifying(&self) -> VerifyingKey<'_> {
        match &self.key {
            Held::Shared(key) => VerifyingKey::Shared(key),
            Held::Public(key) | Held::Private(_, key) => VerifyingKey::Public(key),
        }
    }

    /// Whether the key may sign or verify under `algorithm`: it is of the
    /// kind the algorithm takes, its `alg` names that algorithm or nothing,
    /// and its `use` is `sig` or nothing.
    ///
    /// Taking the algorithm from the token or the request alone would let
    /// its sender choose how it is checked, so a verifier asks this of the
    /// key it found.
    #[must_use]
    pub fn fits(&self, algorithm: Algorithm) -> bool {
        algorithm.fits(self.kind())
            && self
                .algorithm()
                .is_none_or(|named| Algorithm::from_jws(named) == Some(algorithm))
            && self.usage().is_none_or(|usage| usage == "sig")
    }
}

/// The keys of a JWK set, as an issuer publishes them.
///
/// A member of a type, a curve or a form that is not read here, or one
/// without a member its type needs or with a value out of range, is passed
/// over, as RFC 7517 (section 5) asks, so one new key in a set does not stop
/// the others from being found. [`JwkSet::skipped`] counts them, and
/// [`JwkSet::skips`] says whether one of them named itself by an id: a token
/// that names such a key names one that cannot be used, and not one to fetch
/// the set again for. The set is still bounded by [`Limits`]: what is passed
/// over counts towards them.
#[derive(Debug, Clone, Default)]
pub struct JwkSet {
    keys: Vec<Jwk>,
    /// The `kid` of each member that was passed over, where it wrote one.
    skipped: Vec<Option<String>>,
}

impl JwkSet {
    /// The keys of the set `json` holds, within the default [`Limits`].
    ///
    /// # Errors
    ///
    /// As [`JwkSet::read_within`].
    pub fn read(json: &[u8]) -> Result<Self, KeyError> {
        Self::read_within(json, Limits::new())
    }

    /// The keys of the set `json` holds, within `limits`.
    ///
    /// # Errors
    ///
    /// Where `json` passes a limit, is not a JSON object with a list of
    /// `keys`, or names a member twice, in the set or in one of its keys.
    pub fn read_within(json: &[u8], limits: Limits) -> Result<Self, KeyError> {
        if json.len() > limits.most_bytes() {
            return Err(Reason::TooLarge.into());
        }
        let keys = match read_json(json) {
            Some(Value::Object(mut set)) => match set.remove("keys") {
                Some(Value::Array(keys)) => keys,
                _ => return Err(Reason::Json.into()),
            },
            _ => return Err(Reason::Json.into()),
        };
        if keys.len() > limits.most_keys() {
            return Err(Reason::TooLarge.into());
        }
        let mut set = Self::default();
        for key in keys {
            match key {
                Value::Object(object) => {
                    let id = object.get("kid").and_then(Value::as_str).map(str::to_owned);
                    match Jwk::object(object, None) {
                        Ok(key) => set.keys.push(key),
                        Err(_) => set.skipped.push(id),
                    }
                }
                _ => set.skipped.push(None),
            }
        }
        Ok(set)
    }

    /// A set of `keys`, in their order, to be published with
    /// [`JwkSet::to_json`].
    #[must_use]
    pub fn of(keys: impl IntoIterator<Item = Jwk>) -> Self {
        Self {
            keys: keys.into_iter().collect(),
            skipped: Vec::new(),
        }
    }

    /// The same set with `key` after its keys.
    #[must_use]
    pub fn with(mut self, key: Jwk) -> Self {
        self.keys.push(key);
        self
    }

    /// The set as an issuer publishes it, `{"keys":[…]}`: each key as
    /// [`Jwk::to_public_json`] writes it, in the order of the set, with no
    /// whitespace, and a key that is not published, a shared key or an
    /// ML-DSA key, left out. What was passed over when the set was read is
    /// not written either.
    #[must_use]
    pub fn to_json(&self) -> String {
        let keys: Vec<String> = self.keys.iter().filter_map(Jwk::to_public_json).collect();
        format!(r#"{{"keys":[{}]}}"#, keys.join(","))
    }

    /// The first key whose `kid` is `id`.
    #[must_use]
    pub fn find(&self, id: &str) -> Option<&Jwk> {
        self.keys.iter().find(|key| key.id() == Some(id))
    }

    /// Every key that was read, in the order of the set.
    pub fn iter(&self) -> impl Iterator<Item = &Jwk> {
        self.keys.iter()
    }

    /// The one key that was read, where the set holds exactly one.
    #[must_use]
    pub fn only(&self) -> Option<&Jwk> {
        match self.keys.as_slice() {
            [only] => Some(only),
            _ => None,
        }
    }

    /// How many keys were read.
    #[must_use]
    pub fn len(&self) -> usize {
        self.keys.len()
    }

    /// Whether no key was read.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }

    /// How many keys of the set were passed over.
    #[must_use]
    pub fn skipped(&self) -> usize {
        self.skipped.len()
    }

    /// Whether a member the set passed over has the `kid` `id`.
    #[must_use]
    pub fn skips(&self, id: &str) -> bool {
        self.skipped.iter().flatten().any(|skipped| skipped == id)
    }
}

impl<'a> IntoIterator for &'a JwkSet {
    type Item = &'a Jwk;
    type IntoIter = std::slice::Iter<'a, Jwk>;

    fn into_iter(self) -> Self::IntoIter {
        self.keys.iter()
    }
}

/// `text` as a JSON string. `serde_json` escapes a string as
/// `JSON.stringify` does: `"` and `\`, the controls `\b`, `\t`, `\n`,
/// `\f` and `\r` by their letters, every other control below a space as
/// `\u00XX` in lower case, and nothing else, `/` and DEL included.
pub(crate) fn quoted(text: &str) -> String {
    Value::String(text.to_owned()).to_string()
}

/// The key of type `RSA` `object` holds: public where it has no `d`, and
/// private where it has `d` and the five numbers that come with it.
fn rsa(object: &mut Map<String, Value>, name: Option<&str>) -> Result<Held, KeyError> {
    let modulus = required(object, "n")?;
    let exponent = required(object, "e")?;
    let public = PublicKey::rsa(&modulus, &exponent)?;
    let Some(private) = bytes(object, "d")? else {
        return Ok(Held::Public(public));
    };
    // A key of more than two primes is refused before its members are read.
    if object.remove("oth").is_some() {
        return Err(Reason::Unsupported.into());
    }
    let [first, second, first_exponent, second_exponent, inverse] =
        ["p", "q", "dp", "dq", "qi"].map(|member| bytes(object, member));
    let numbers = [first?, second?, first_exponent?, second_exponent?, inverse?];
    // RFC 7518 lets a key be written with `d` alone. It is read with the
    // primes, as every library signs with them, so one without is refused.
    let [
        Some(first),
        Some(second),
        Some(first_exponent),
        Some(second_exponent),
        Some(inverse),
    ] = numbers
    else {
        return Err(Reason::Unsupported.into());
    };
    let key = PrivateKey::rsa_numbers(
        &[
            &modulus,
            &exponent,
            &private,
            &first,
            &second,
            &first_exponent,
            &second_exponent,
            &inverse,
        ],
        name,
    )?;
    Ok(Held::Private(key, public))
}

/// The key of type `EC` `object` holds, on the curve its `crv` names.
fn ec(object: &mut Map<String, Value>, name: Option<&str>) -> Result<Held, KeyError> {
    let curve = text(object, "crv")?.ok_or(Reason::Json)?;
    let curve = Curve::from_jwk(&curve).ok_or(Reason::Unsupported)?;
    let x = required(object, "x")?;
    let y = required(object, "y")?;
    // RFC 7518 has each coordinate written at the full length of the curve,
    // so a shorter one is a mistake and not a smaller number.
    if [x.len(), y.len()] != [curve.length(); 2] {
        return Err(Reason::Invalid.into());
    }
    let point: Vec<u8> = [[0x04].as_slice(), x.as_slice(), y.as_slice()].concat();
    let public = PublicKey::ec(curve, &point)?;
    // A private value not at the curve's length is refused as the key is
    // read, as one from PKCS#8 is.
    match bytes(object, "d")? {
        None => Ok(Held::Public(public)),
        Some(private) => Ok(Held::Private(
            PrivateKey::ec(curve, &private, &point, name)?,
            public,
        )),
    }
}

/// The key of type `OKP` `object` holds, which is read on Ed25519 alone
/// (RFC 8037): X25519 agrees on a key and signs nothing.
fn okp(object: &mut Map<String, Value>, name: Option<&str>) -> Result<Held, KeyError> {
    if text(object, "crv")?.ok_or(Reason::Json)?.as_str() != "Ed25519" {
        return Err(Reason::Unsupported.into());
    }
    let x = required(object, "x")?;
    if x.len() != ED25519_LENGTH {
        return Err(Reason::Invalid.into());
    }
    let public = PublicKey::ed25519(&x)?;
    // A seed not of its length is refused as the key is read, as one from
    // PKCS#8 is.
    match bytes(object, "d")? {
        None => Ok(Held::Public(public)),
        Some(seed) => Ok(Held::Private(PrivateKey::ed25519(&seed, name)?, public)),
    }
}

/// The text of the member `name`, taken out of `object` into a buffer that
/// is zeroed when it is dropped. A member that is not text is refused.
fn text(
    object: &mut Map<String, Value>,
    name: &str,
) -> Result<Option<Zeroizing<String>>, KeyError> {
    match object.remove(name) {
        None => Ok(None),
        Some(Value::String(text)) => Ok(Some(Zeroizing::new(text))),
        Some(_) => Err(Reason::Json.into()),
    }
}

/// The bytes the base64url member `name` holds, where it is there. JWS
/// writes base64url without padding, and with nothing in the bits after the
/// last byte, so any other spelling is refused.
fn bytes(
    object: &mut Map<String, Value>,
    name: &str,
) -> Result<Option<Zeroizing<Vec<u8>>>, KeyError> {
    text(object, name)?
        .map(|text| {
            decode_base64url(&text)
                .map(Zeroizing::new)
                .ok_or_else(|| Reason::Encoding.into())
        })
        .transpose()
}

/// The bytes of the member `name`, which the key's type requires.
fn required(object: &mut Map<String, Value>, name: &str) -> Result<Zeroizing<Vec<u8>>, KeyError> {
    bytes(object, name)?.ok_or_else(|| Reason::Json.into())
}

/// The bytes a zeroing buffer holds, moved out of it and not copied.
fn moved(mut bytes: Zeroizing<Vec<u8>>) -> Vec<u8> {
    std::mem::take(&mut *bytes)
}

/// The JSON value `bytes` hold, read as the text they are. What
/// `serde_json` reads from bytes is UTF-8 throughout, so this reads what
/// it reads from them; read from text, a key, a set and a token share the
/// reader of JSON a binding carries for the text it is handed, and a build
/// carries no second one for bytes.
///
/// Nothing where an object in it names a member twice, however deep: one
/// reader keeps the first of the two and another the last, so a key, a
/// header or a claim would be another to each. Each member is written with
/// one colon outside a string, so where more are written than are kept, one
/// was written twice.
pub(crate) fn read_json(bytes: &[u8]) -> Option<Value> {
    let value = serde_json::from_str(std::str::from_utf8(bytes).ok()?).ok()?;
    (members_kept(&value) == members_written(bytes)).then_some(value)
}

/// How many members the objects of `json` are written with, which is how
/// many colons are outside of its strings.
fn members_written(json: &[u8]) -> usize {
    let mut within = false;
    let mut escaped = false;
    json.iter()
        .filter(|byte| {
            if within {
                // An escaped character is passed over, so an escaped quote
                // ends nothing.
                within = escaped || **byte != b'"';
                escaped = !escaped && **byte == b'\\';
                return false;
            }
            within = **byte == b'"';
            **byte == b':'
        })
        .count()
}

/// How many members the objects in `value` hold, its own among them. It
/// goes as deep as `serde_json` reads, which bounds it.
fn members_kept(value: &Value) -> usize {
    match value {
        Value::Object(members) => members
            .values()
            .map(members_kept)
            .fold(members.len(), usize::saturating_add),
        Value::Array(values) => values.iter().map(members_kept).sum(),
        _ => 0,
    }
}

#[cfg(test)]
mod tests;
