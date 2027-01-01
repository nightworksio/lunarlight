//! JSON Web Signatures in their compact form (RFC 7515, section 7.1): what
//! is signed, a token read within bounds, and its signature checked through
//! the [`Verifier`] port.
//!
//! A token is three parts in base64url, joined by dots: a header, the
//! payload and the signature, where the signature is made over the first two
//! as they are written. Every reader of one makes the same choices, and each
//! is a way to be fooled when it is made differently, so they are made here
//! once:
//!
//! - The token is read within a bound, in exactly three parts, each in the
//!   one spelling of base64url JWS writes, and the header is a JSON object
//!   whose `kid`, where it has one, is text, as section 4.1.4 has it. An
//!   object that names a member twice, however deep in the header, is
//!   refused: section 4 leaves a reader to refuse it or to keep the last,
//!   and one that kept the first would check another algorithm or key.
//!   A signature longer than the longest any algorithm here makes is no
//!   signature, whatever key is named; it is told once the key is, so that
//!   a key that cannot be used is said first.
//! - The algorithm is the header's `alg`, and is taken only where the caller
//!   accepts it: a list a token chooses from is a token that chooses how it
//!   is checked. A header that marks any member as critical, with `crit`,
//!   asks for an extension that is not understood here, and is refused
//!   (section 4.1.11) as [`JwsError::Critical`], a refusal of its own: an
//!   issuer that starts to use an extension is told apart from one that
//!   signs with an algorithm that is not accepted.
//! - The key is the one the header's `kid` names in a [`JwkSet`], or with no
//!   `kid` the only key the set holds, and it has to fit the algorithm by
//!   its kind, its `alg` and its `use` ([`Jwk::fits`]). A `kid` that names a
//!   member the set passed over is a key that cannot be used, and not one
//!   that is unknown: fetching the set again does not make it readable.
//!
//! - A token that carries its key's certificates in `x5c` (section 4.1.6)
//!   is checked by the first of them, once the chain is checked to roots
//!   the caller gives ([`Compact::verify_chained`]): a token never chooses
//!   whom it trusts. Each certificate is in base64 with its padding, as
//!   section 4.1.6 writes it, and there are at most [`MOST_CHAIN`].
//!
//! What the payload says is the caller's to read: a JWT's claims are JSON,
//! and what a claim means is the caller's rule. A JWT a caller signs has
//! its header written by [`jwt_header`], or by [`typed_jwt_header`] under a
//! type of its own, and its [`Claims`] in the order the caller adds them, so
//! the bytes signed are the caller's, and the same in every language.

use std::fmt;

use lunarlight_said::Message;
use lunarlight_secret::{REDACTED, Secret};
use serde_json::{Map, Value};

use crate::algorithm::Algorithm;
use crate::base64url::{decode_base64url, encode_base64url};
use crate::encoding::decode_base64;
use crate::error::CryptoError;
use crate::jwk::{Jwk, JwkSet, read_json};
use crate::messages;
use crate::port::{Signer, Verifier};
use crate::private::{SigningKey, VerifyingKey};
use crate::public::MOST_RSA_BITS;
use crate::x509::{Certificate, ChainError, Check, MOST_CHAIN};

mod claims;

pub use claims::{Claims, claimed_instant, claimed_whole, jwt_header, typed_jwt_header};

/// The most bytes a token is read from, unless the caller says otherwise:
/// room for a header, the claims of any token an issuer hands out, and the
/// longest signature.
pub const MOST_COMPACT_BYTES: usize = 16 * 1024;

/// The most bytes of a signature: one by the longest RSA key a signature is
/// checked with, which is longer than any other algorithm's.
pub const MOST_SIGNATURE_BYTES: usize = MOST_RSA_BITS.div_ceil(8);

/// Why a token is refused before or while its signature is checked.
///
/// It names what is wrong and never a part of the token.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum JwsError {
    /// The token is not in its form: longer than is read, not three parts,
    /// a part that is not base64url, a header that is not a JSON object or
    /// whose `kid` is not text; or, once its key is found, a signature
    /// longer than any algorithm makes.
    Malformed,
    /// The header names an algorithm that is not accepted, or none.
    Algorithm,
    /// The header marks a member as critical, with `crit`: it asks for an
    /// extension that is not understood here.
    Critical,
    /// The header names a key the set does not hold, or names none where the
    /// set holds more than one.
    UnknownKey,
    /// The key that was found is not one for the algorithm: of another kind,
    /// or its `alg` or its `use` says it is for something else.
    UnfitKey,
    /// The key that was named cannot be used: the set passed it over, or the
    /// verifier refuses it or the algorithm.
    UnusableKey,
    /// The signature is not the key's signature of what the token signs.
    WrongSignature,
    /// The certificates the token carries do not vouch for its key, as the
    /// chain's refusal says.
    Chain(ChainError),
}

impl JwsError {
    /// The refusal's name, in `snake_case`: the same in every language,
    /// whatever the message is worded as.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::Malformed => "malformed",
            Self::Algorithm => "algorithm",
            Self::Critical => "critical",
            Self::UnknownKey => "unknown_key",
            Self::UnfitKey => "unfit_key",
            Self::UnusableKey => "unusable_key",
            Self::WrongSignature => "wrong_signature",
            Self::Chain(chain) => chain.kind(),
        }
    }
}

impl JwsError {
    fn message(self) -> Message<'static> {
        match self {
            Self::Malformed => messages::jws_malformed(),
            Self::Algorithm => messages::jws_algorithm(),
            Self::Critical => messages::jws_critical(),
            Self::UnknownKey => messages::jws_unknown_key(),
            Self::UnfitKey => messages::jws_unfit_key(),
            Self::UnusableKey => messages::jws_unusable_key(),
            Self::WrongSignature => messages::jws_wrong_signature(),
            Self::Chain(chain) => messages::jws_chain(&chain).into_owned(),
        }
    }
}

lunarlight_said::says!(JwsError);

impl std::error::Error for JwsError {}

/// What a token signs: its header and its payload, each in base64url,
/// joined by a dot.
///
/// The header is the caller's to write, with the `alg` the token is signed
/// under; the bytes are signed as they are given, so a writer that wants the
/// same token from every language writes the same bytes.
#[must_use]
pub fn signing_input(header: &[u8], payload: &[u8]) -> String {
    format!("{}.{}", encode_base64url(header), encode_base64url(payload))
}

/// The token of `signing_input` and `signature`: the input, a dot, and the
/// signature in base64url.
#[must_use]
pub fn compact(signing_input: &str, signature: &[u8]) -> String {
    format!("{signing_input}.{}", encode_base64url(signature))
}

/// The token of `header` and `payload`, signed by `signer` with `key` under
/// `algorithm`. It is a bearer's credential, so it is answered as a secret.
///
/// # Errors
///
/// As [`Signer::sign`] refuses the key or the algorithm.
pub fn sign<'a, S: Signer + ?Sized>(
    signer: &'a S,
    algorithm: Algorithm,
    key: SigningKey<'a>,
    header: &'a [u8],
    payload: &'a [u8],
) -> impl Future<Output = Result<Secret<String>, CryptoError>> + Send + 'a {
    signed(signer, algorithm, key, header, payload)
}

/// What [`sign`] answers, as a future of a type nobody names, which `sign`
/// promises is `Send`.
async fn signed<S: Signer + ?Sized>(
    signer: &S,
    algorithm: Algorithm,
    key: SigningKey<'_>,
    header: &[u8],
    payload: &[u8],
) -> Result<Secret<String>, CryptoError> {
    let input = signing_input(header, payload);
    let signature = signer.sign(algorithm, key, input.as_bytes()).await?;
    Ok(Secret::new(compact(&input, &signature)))
}

/// A token in the compact form, read and found in its form: its header, its
/// payload and its signature, and what the signature is made over.
///
/// A token is a bearer's credential and its payload is often personal, so
/// its `Debug` shows the algorithm and the key it names, and nothing else.
#[derive(Clone)]
pub struct Compact<'a> {
    signed: &'a str,
    header: Map<String, Value>,
    payload: Vec<u8>,
    signature: Vec<u8>,
}

impl<'a> Compact<'a> {
    /// The token `token`, within [`MOST_COMPACT_BYTES`].
    ///
    /// # Errors
    ///
    /// As [`Compact::read_within`].
    pub fn read(token: &'a str) -> Result<Self, JwsError> {
        Self::read_within(token, MOST_COMPACT_BYTES)
    }

    /// The token `token`, of at most `most` bytes.
    ///
    /// # Errors
    ///
    /// [`JwsError::Malformed`] where it is longer, is not three parts each
    /// in base64url without padding, or has a header that is not a JSON
    /// object, names a member twice, or has a `kid` that is not text.
    pub fn read_within(token: &'a str, most: usize) -> Result<Self, JwsError> {
        if token.len() > most {
            return Err(JwsError::Malformed);
        }
        let mut parts = token.split('.');
        let (Some(head), Some(body), Some(written), None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return Err(JwsError::Malformed);
        };
        let decoded = |part: &str| decode_base64url(part).ok_or(JwsError::Malformed);
        let Some(Value::Object(header)) = read_json(&decoded(head)?) else {
            return Err(JwsError::Malformed);
        };
        // A key is named by text alone (RFC 7515, section 4.1.4): a `kid`
        // of another type names no key, and is not read as naming none.
        if header.get("kid").is_some_and(|id| !id.is_string()) {
            return Err(JwsError::Malformed);
        }
        let payload = decoded(body)?;
        let signature = decoded(written)?;
        // Three parts and two dots: what is signed ends at the second.
        let signed = token
            .get(..head.len().saturating_add(body.len()).saturating_add(1))
            .ok_or(JwsError::Malformed)?;
        Ok(Self {
            signed,
            header,
            payload,
            signature,
        })
    }

    /// What the signature is made over: the header and the payload as they
    /// were presented, and the dot between them.
    #[must_use]
    pub const fn signing_input(&self) -> &'a str {
        self.signed
    }

    /// The header's member `name`, where it is text.
    #[must_use]
    pub fn member(&self, name: &str) -> Option<&str> {
        self.header.get(name).and_then(Value::as_str)
    }

    /// The key the header names, its `kid`, where it names one.
    #[must_use]
    pub fn key_id(&self) -> Option<&str> {
        self.member("kid")
    }

    /// The payload's bytes.
    #[must_use]
    pub fn payload(&self) -> &[u8] {
        &self.payload
    }

    /// The signature's bytes.
    #[must_use]
    pub fn signature(&self) -> &[u8] {
        &self.signature
    }

    /// The claims the token makes of itself, its payload as a JSON object,
    /// read without its signature checked.
    ///
    /// For a party that hands a token on and has to know what it says of
    /// itself first, such as which audience it names. Nothing it says is
    /// taken on its word here: whoever the token is for checks its
    /// signature. A token with no signature at all is not taken for one.
    ///
    /// Nor is one with an object that names a member twice, however deep in
    /// the payload: one reader keeps the first of the two and another the
    /// last, so such a token says one thing here and another to whoever
    /// reads it next.
    ///
    /// # Errors
    ///
    /// [`JwsError::Malformed`] where the signature is empty, or the payload
    /// is not a JSON object or names a member twice.
    pub fn unverified_claims(&self) -> Result<Map<String, Value>, JwsError> {
        if self.signature.is_empty() {
            return Err(JwsError::Malformed);
        }
        match read_json(&self.payload) {
            Some(Value::Object(claims)) => Ok(claims),
            _ => Err(JwsError::Malformed),
        }
    }

    /// The algorithm the header names, where it is one of `accepted` and the
    /// header marks no member as critical.
    ///
    /// It is asked before a key is looked for, so that no token chooses how
    /// it is checked. A name is read as [`Algorithm::from_jws`] reads it.
    ///
    /// # Errors
    ///
    /// [`JwsError::Critical`] where the header has a `crit`, whatever it
    /// lists, and [`JwsError::Algorithm`] where it names no algorithm or one
    /// that is not accepted.
    pub fn algorithm(&self, accepted: &[Algorithm]) -> Result<Algorithm, JwsError> {
        if self.header.contains_key("crit") {
            return Err(JwsError::Critical);
        }
        self.member("alg")
            .and_then(Algorithm::from_jws)
            .filter(|algorithm| accepted.contains(algorithm))
            .ok_or(JwsError::Algorithm)
    }

    /// The key of `keys` the token is checked with under `algorithm`: the
    /// one its `kid` names, or with no `kid` the only key the set holds.
    ///
    /// # Errors
    ///
    /// [`JwsError::UnknownKey`] where the set holds no key by that id, or
    /// with no id holds other than one key; [`JwsError::UnusableKey`] where
    /// the id names a member the set passed over; and
    /// [`JwsError::UnfitKey`] where the key does not fit `algorithm`.
    pub fn key<'k>(&self, keys: &'k JwkSet, algorithm: Algorithm) -> Result<&'k Jwk, JwsError> {
        let key = match self.key_id() {
            Some(id) => keys.find(id).ok_or(if keys.skips(id) {
                JwsError::UnusableKey
            } else {
                JwsError::UnknownKey
            })?,
            None => keys.only().ok_or(JwsError::UnknownKey)?,
        };
        if key.fits(algorithm) {
            Ok(key)
        } else {
            Err(JwsError::UnfitKey)
        }
    }

    /// Whether the token's signature is `key`'s under `algorithm`, as
    /// `verifier` checks it.
    ///
    /// # Errors
    ///
    /// [`JwsError::UnfitKey`] where the key does not fit the algorithm,
    /// [`JwsError::Malformed`] where the signature is longer than
    /// [`MOST_SIGNATURE_BYTES`], [`JwsError::UnusableKey`] where the verifier
    /// refuses the key or the algorithm, and [`JwsError::WrongSignature`]
    /// where the signature does not hold.
    pub fn verify<'s>(
        &'s self,
        verifier: &'s impl Verifier,
        algorithm: Algorithm,
        key: &'s Jwk,
    ) -> impl Future<Output = Result<(), JwsError>> + Send + 's {
        self.verified(verifier, algorithm, key)
    }

    /// Whether one of `keys` signed the token under `algorithm`, as
    /// `verifier` checks it: the key the token names, as [`Compact::key`]
    /// finds it, which is one worth checking with, an RSA key of `floor`
    /// bits and more, and of `fewest` and more where the caller asks for
    /// more.
    ///
    /// Leading zero bytes add no bits, and the key is measured without them:
    /// a short key padded with zeros is still short. A key below the floor
    /// every implementation keeps cannot be used at all; one between it and
    /// the caller's is a key the caller does not take for this, and is
    /// unfit. Whether an Ed25519 key's bytes are a point worth checking with
    /// is the signature check's to say, which refuses one that fits more
    /// than one message.
    ///
    /// # Errors
    ///
    /// As [`Compact::key`]; [`JwsError::UnusableKey`] where the key is a
    /// shared one or an RSA key below `floor`, as
    /// [`PublicKey::takes_from`](crate::PublicKey::takes_from) says;
    /// [`JwsError::UnfitKey`] where it is one below `fewest`; and as
    /// [`Compact::verify`].
    pub fn verify_among<'s>(
        &'s self,
        verifier: &'s impl Verifier,
        keys: &'s JwkSet,
        algorithm: Algorithm,
        floor: usize,
        fewest: usize,
    ) -> impl Future<Output = Result<(), JwsError>> + Send + 's {
        self.among(verifier, keys, algorithm, (floor, fewest))
    }

    /// The certificates the header's `x5c` carries, the key's own first.
    ///
    /// # Errors
    ///
    /// [`JwsError::UnknownKey`] where the header carries none, and
    /// [`JwsError::Malformed`] where `x5c` is not a list of one to
    /// [`MOST_CHAIN`] certificates, each in base64 with its padding.
    pub fn certificates(&self) -> Result<Vec<Certificate>, JwsError> {
        let listed = self.header.get("x5c").ok_or(JwsError::UnknownKey)?;
        let Value::Array(listed) = listed else {
            return Err(JwsError::Malformed);
        };
        if listed.is_empty() || listed.len() > MOST_CHAIN {
            return Err(JwsError::Malformed);
        }
        listed
            .iter()
            .map(|written| {
                let der = written.as_str().and_then(decode_base64);
                der.and_then(|der| Certificate::read(&der).ok())
                    .ok_or(JwsError::Malformed)
            })
            .collect()
    }

    /// Whether the token's signature is under `algorithm` by the key of the
    /// first certificate its `x5c` carries, once `check` finds the chain
    /// vouches for that key, as `verifier` checks both. It answers that
    /// certificate, whose subject says whose key it is.
    ///
    /// # Errors
    ///
    /// As [`Compact::certificates`]; [`JwsError::Chain`] where the chain
    /// does not vouch for its key; and those of [`Compact::verify`], where
    /// the key does not fit the algorithm or does not hold.
    pub fn verify_chained<'s>(
        &'s self,
        verifier: &'s impl Verifier,
        algorithm: Algorithm,
        check: &'s Check<'s>,
    ) -> impl Future<Output = Result<Certificate, JwsError>> + Send + 's {
        self.chained(verifier, algorithm, check)
    }

    /// What [`Compact::verify_chained`] answers, as a future of a type
    /// nobody names, which `verify_chained` promises is `Send`.
    async fn chained(
        &self,
        verifier: &impl Verifier,
        algorithm: Algorithm,
        check: &Check<'_>,
    ) -> Result<Certificate, JwsError> {
        let chain = self.certificates()?;
        check
            .verify(verifier, &chain)
            .await
            .map_err(JwsError::Chain)?;
        let mut chain = chain.into_iter();
        let own = chain.next().ok_or(JwsError::UnknownKey)?;
        if own.key().kind() != algorithm.key() {
            return Err(JwsError::UnfitKey);
        }
        self.holds(verifier, algorithm, own.key().into()).await?;
        Ok(own)
    }

    /// What [`Compact::verify_among`] answers, as a future of a type nobody
    /// names, which `verify_among` promises is `Send`.
    async fn among(
        &self,
        verifier: &impl Verifier,
        keys: &JwkSet,
        algorithm: Algorithm,
        (floor, fewest): (usize, usize),
    ) -> Result<(), JwsError> {
        let key = self.key(keys, algorithm)?;
        let public = key.public();
        if !public.is_some_and(|key| key.takes_from(floor)) {
            return Err(JwsError::UnusableKey);
        }
        if !public.is_some_and(|key| key.takes_from(fewest)) {
            return Err(JwsError::UnfitKey);
        }
        self.verified(verifier, algorithm, key).await
    }

    /// What [`Compact::verify`] answers, as a future of a type nobody names,
    /// which `verify` promises is `Send`.
    async fn verified(
        &self,
        verifier: &impl Verifier,
        algorithm: Algorithm,
        key: &Jwk,
    ) -> Result<(), JwsError> {
        if !key.fits(algorithm) {
            return Err(JwsError::UnfitKey);
        }
        self.holds(verifier, algorithm, key.verifying()).await
    }

    /// Whether the signature is `key`'s under `algorithm`: a signature
    /// longer than any algorithm makes is no signature.
    async fn holds(
        &self,
        verifier: &impl Verifier,
        algorithm: Algorithm,
        key: VerifyingKey<'_>,
    ) -> Result<(), JwsError> {
        if self.signature.len() > MOST_SIGNATURE_BYTES {
            return Err(JwsError::Malformed);
        }
        let holds = verifier
            .verify(algorithm, key, self.signed.as_bytes(), &self.signature)
            .await
            .map_err(|_| JwsError::UnusableKey)?;
        if holds {
            Ok(())
        } else {
            Err(JwsError::WrongSignature)
        }
    }
}

/// Shows the algorithm and the key the header names, and nothing the token
/// says or signs.
impl fmt::Debug for Compact<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Compact")
            .field("alg", &self.member("alg"))
            .field("kid", &self.key_id())
            .field("payload", &format_args!("{REDACTED}"))
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests;
