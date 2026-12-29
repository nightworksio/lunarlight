//! `Lunarlight\Crypto\Jws`, what a token in the compact form (RFC 7515)
//! signs and how it is written and signed, and `Compact`, a token read and
//! checked as the crate reads and checks one.
//!
//! A token is a bearer's credential and its payload is often personal, so
//! a `Compact` is held as a secret is: a dump shows the algorithm and the
//! key its header names and nothing else, it has no string, it cannot be
//! serialised, and the token it is read from is a `SensitiveParameter`. A
//! token written or signed here is answered as a `Secret`. Its signature
//! is checked as a native process checks it, with aws-lc, through the
//! crate's own steps, which answer at once.

use ext_php_rs::binary::Binary;
use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use lunarlight_crypto::jws;
use lunarlight_crypto_native::AwsLc;

use super::drawn::drawing;
use super::private::signing;
use super::{Algorithm, Certificate, Check, Jwk, JwkSet, JwsError};
use crate::number::count;
use crate::secret::Secret;
use crate::thrown::{made_by_factories, unmade_object};

/// What a token signs, and how it is written and signed. Only its static
/// methods are called.
#[php_class]
#[php(name = "Lunarlight\\Crypto\\Jws")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Jws;

#[php_impl]
impl Jws {
    /// The most bytes a token is read from, unless the caller says
    /// otherwise: room for a header, the claims of any token an issuer
    /// hands out, and the longest signature.
    const MOST_COMPACT_BYTES: usize = jws::MOST_COMPACT_BYTES;

    /// The most bytes of a signature: one by the longest RSA key a
    /// signature is checked with, longer than any other algorithm's.
    const MOST_SIGNATURE_BYTES: usize = jws::MOST_SIGNATURE_BYTES;

    /// What a token signs: `header` and `payload`, each in base64url,
    /// joined by a dot. The bytes are signed as they are given.
    #[php(sensitive(payload))]
    pub fn signing_input(header: BinarySlice<u8>, payload: BinarySlice<u8>) -> String {
        jws::signing_input(header.into(), payload.into())
    }

    /// The token of `input`, what a token signs, and `signature`: the
    /// input, a dot, and the signature in base64url. It is a bearer's
    /// credential, so a `Secret`, as `sign()` answers one.
    #[php(sensitive(input, signature))]
    pub fn compact(input: &str, signature: BinarySlice<u8>) -> Secret {
        Secret::made(jws::compact(input, signature.into()).as_bytes(), None)
    }

    /// The token of `header` and `payload` signed by `key` under
    /// `algorithm`, as `Signer::sign()` takes a key: a bearer's
    /// credential, so a `Secret`.
    ///
    /// # Errors
    ///
    /// As `Signer::sign()`.
    #[php(sensitive(key, payload))]
    pub fn sign(
        algorithm: Algorithm,
        key: &Zval,
        header: BinarySlice<u8>,
        payload: BinarySlice<u8>,
    ) -> Result<Secret, PhpException> {
        let input = jws::signing_input(header.into(), payload.into());
        let signature = signing(algorithm, key, |key| {
            drawing(None, |drawn| {
                AwsLc::new(drawn).signed(algorithm.read(), key, input.as_bytes())
            })
        })?;
        Ok(Secret::made(
            jws::compact(&input, &signature).as_bytes(),
            None,
        ))
    }

    /// The header of a JWT signed under `algorithm`: `alg`, `typ` as `JWT`
    /// or as the type of its own that is given, and `kid` where one is
    /// given, in that order with no space; `null` where JWS gives the
    /// algorithm no name.
    pub fn jwt_header(
        algorithm: Algorithm,
        kid: Option<&str>,
        typ: Option<&str>,
    ) -> Option<String> {
        match typ {
            Some(typ) => jws::typed_jwt_header(algorithm.read(), typ, kid),
            None => jws::jwt_header(algorithm.read(), kid),
        }
    }
}

/// A token in the compact form, read and found in its form: its header,
/// its payload and its signature. It is held as a secret: a dump shows the
/// algorithm and the key its header names alone.
#[php_class]
#[php(name = "Lunarlight\\Crypto\\Compact")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Compact(Option<lunarlight_secret::Secret<String>>);

#[php_impl]
impl Compact {
    /// The token `token`, of at most `most` bytes, `Jws::MOST_COMPACT_BYTES`
    /// where it is left out.
    ///
    /// # Errors
    ///
    /// A `JwsError` of `JwsReason::Malformed` where it is longer, is not
    /// three parts each in base64url without padding, or has a header that
    /// is not a JSON object or whose `kid` is there and not text; a
    /// `ValueError` where `most` is below 0.
    #[php(sensitive(token))]
    pub fn read(token: &str, most: Option<i64>) -> Result<Self, PhpException> {
        let most = most.map_or(Ok(jws::MOST_COMPACT_BYTES), |most| count(most, "most"))?;
        jws::Compact::read_within(token, most).map_err(JwsError::thrown)?;
        Ok(Self(Some(lunarlight_secret::Secret::new(token.to_owned()))))
    }

    /// What the signature is made over: the header and the payload as they
    /// were presented, and the dot between them.
    ///
    /// # Errors
    ///
    /// An `Error` where the token was not made by the extension.
    pub fn signing_input(&self) -> Result<String, PhpException> {
        Ok(self.token()?.signing_input().to_owned())
    }

    /// The header's member `name`, where it is text.
    ///
    /// # Errors
    ///
    /// As `signingInput()`.
    pub fn member(&self, name: &str) -> Result<Option<String>, PhpException> {
        Ok(self.token()?.member(name).map(str::to_owned))
    }

    /// The key the header names, its `kid`, where it names one.
    ///
    /// # Errors
    ///
    /// As `signingInput()`.
    pub fn key_id(&self) -> Result<Option<String>, PhpException> {
        Ok(self.token()?.key_id().map(str::to_owned))
    }

    /// The payload's bytes.
    ///
    /// # Errors
    ///
    /// As `signingInput()`.
    pub fn payload(&self) -> Result<Binary<u8>, PhpException> {
        Ok(Binary::from(self.token()?.payload().to_vec()))
    }

    /// The signature's bytes.
    ///
    /// # Errors
    ///
    /// As `signingInput()`.
    pub fn signature(&self) -> Result<Binary<u8>, PhpException> {
        Ok(Binary::from(self.token()?.signature().to_vec()))
    }

    /// The claims the token makes of itself, its payload as the JSON
    /// object it is, as `json_decode($payload, true)` reads it, without its
    /// signature checked: for a party that hands a token on and has to know
    /// what it says of itself first. Whoever the token is for checks its
    /// signature. A token with no signature is not taken for one.
    ///
    /// # Errors
    ///
    /// A `JwsError` of `JwsReason::Malformed` where the signature is empty,
    /// or the payload is not a JSON object or names a member twice.
    pub fn unverified_claims(&self) -> Result<Zval, PhpException> {
        let claims = self
            .token()?
            .unverified_claims()
            .map_err(JwsError::thrown)?;
        crate::bridged::php(&serde_json::Value::Object(claims))
    }

    /// The algorithm the header names, where it is one of `accepted` and
    /// the header marks no member as critical: no token chooses how it is
    /// checked.
    ///
    /// # Errors
    ///
    /// A `JwsError` of `JwsReason::Critical` where the header has a
    /// `crit`, and of `JwsReason::Algorithm` where it names no algorithm
    /// or one that is not accepted; a `TypeError` where one of `accepted`
    /// is no `Algorithm`.
    pub fn algorithm(&self, accepted: &ZendHashTable) -> Result<Algorithm, PhpException> {
        let accepted = Algorithm::list(accepted)?;
        let named = self
            .token()?
            .algorithm(&accepted)
            .map_err(JwsError::thrown)?;
        Algorithm::of_crate(named)
    }

    /// The key of `keys` the token is checked with under `algorithm`: the
    /// one its `kid` names, or with no `kid` the only key the set holds.
    ///
    /// # Errors
    ///
    /// A `JwsError` of `JwsReason::UnknownKey` where the set holds no key
    /// by that id, or with no id holds other than one key; of
    /// `JwsReason::UnusableKey` where the id names a member the set passed
    /// over; and of `JwsReason::UnfitKey` where the key does not fit.
    #[php(sensitive(keys))]
    pub fn key(&self, keys: &JwkSet, algorithm: Algorithm) -> Result<Jwk, PhpException> {
        let found = self.token()?.key(&keys.0, algorithm.read());
        found.cloned().map(Jwk::of).map_err(JwsError::thrown)
    }

    /// Checks that the token's signature is `key`'s under `algorithm`.
    ///
    /// # Errors
    ///
    /// A `JwsError` of `JwsReason::UnfitKey` where the key does not fit
    /// the algorithm, of `JwsReason::Malformed` where the signature is
    /// longer than `Jws::MOST_SIGNATURE_BYTES`, of `JwsReason::UnusableKey`
    /// where the key or the algorithm is refused, and of
    /// `JwsReason::WrongSignature` where the signature does not hold.
    #[php(sensitive(key))]
    pub fn verify(&self, algorithm: Algorithm, key: &Jwk) -> Result<(), PhpException> {
        let verifier = AwsLc::verifying();
        let token = self.token()?;
        let checked = token.verify(&verifier, algorithm.read(), key.jwk()?);
        at_once(checked, jws::JwsError::UnusableKey).map_err(JwsError::thrown)
    }

    /// The certificates the header's `x5c` carries, the key's own first.
    ///
    /// # Errors
    ///
    /// A `JwsError` of `JwsReason::UnknownKey` where the header carries
    /// none, and of `JwsReason::Malformed` where `x5c` is not a list of one
    /// to `Certificate::MOST_CHAIN` certificates, each in base64 with its
    /// padding.
    pub fn certificates(&self) -> Result<Vec<Certificate>, PhpException> {
        let read = self.token()?.certificates().map_err(JwsError::thrown)?;
        Ok(read.into_iter().map(Certificate::of).collect())
    }

    /// Checks that the token's signature is under `algorithm` by the key
    /// of the first certificate its `x5c` carries, once `check` finds the
    /// chain vouches for that key, and answers that certificate, whose
    /// subject says whose key it is. A token never chooses whom it trusts:
    /// the roots are the check's.
    ///
    /// # Errors
    ///
    /// As `certificates()`; a `JwsError` of `JwsReason::Chain` where the
    /// chain does not vouch for its key, whose `chain()` says why; and
    /// those of `verify()`, where the key does not fit the algorithm or
    /// does not hold.
    pub fn verify_chained(
        &self,
        algorithm: Algorithm,
        check: &Check,
    ) -> Result<Certificate, PhpException> {
        let verifier = AwsLc::verifying();
        let (token, check) = (self.token()?, check.read());
        let checked = token.verify_chained(&verifier, algorithm.read(), &check);
        at_once(checked, jws::JwsError::UnusableKey)
            .map(Certificate::of)
            .map_err(JwsError::thrown)
    }

    /// What a dump shows of it: the algorithm and the key its header
    /// names, and nothing it says or signs.
    ///
    /// # Errors
    ///
    /// As `signingInput()`, and memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let token = self.token()?;
        let mut shown = ZendHashTable::new();
        shown.insert("alg", token.member("alg"))?;
        shown.insert("kid", token.key_id())?;
        Ok(shown)
    }
}

impl Compact {
    /// The token it holds, read again, as it was read when it was made.
    ///
    /// # Errors
    ///
    /// An `Error` where it holds none, which only an object PHP made with
    /// no constructor does, and PHP makes none of a final class of the
    /// extension.
    fn token(&self) -> Result<jws::Compact<'_>, PhpException> {
        let token = self.0.as_ref().ok_or(unmade_object())?;
        jws::Compact::read_within(token.expose(), usize::MAX).map_err(JwsError::thrown)
    }
}

/// What `future` answers when it is polled once. The native backend
/// answers every question at once, so a future that waits would wait for
/// ever; it is answered as `waiting`, a refusal made before it is known to
/// be needed, as a branch for it would be code nothing runs.
///
/// # Errors
///
/// The refusal the future answers.
pub(crate) fn at_once<T, E>(
    future: impl Future<Output = Result<T, E>>,
    waiting: E,
) -> Result<T, E> {
    let mut answered = Err(waiting);
    if let std::task::Poll::Ready(answer) = lunarlight_port::poll_once(future) {
        answered = answer;
    }
    answered
}
