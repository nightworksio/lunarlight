//! The one verifier, which reads every row of the catalogue.

use hmac::digest::CtOutput;
use hmac::{Hmac, KeyInit as _, Mac as _};
use jiff::{SignedDuration, Timestamp};
use lunarlight_crypto::{PublicKey, SharedKey, VerifyingKey};
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_http::Headers;
use sha1::Sha1;
use sha2::{Digest as _, Sha256};

use crate::delivery::{Delivery, Sent, key_bytes, one};
use crate::key::{Key, Keys};
use crate::refused::Refused;
use crate::scheme::{Algorithm, Hash, Scheme};
use crate::verified::{ProofKind, Verified};

/// The fewest bits of an RSA key a signature is checked with: a modulus of
/// 256 bytes without its leading zeros, which is what every implementation
/// of the catalogue measures.
const FEWEST_RSA_BITS: usize = 8 * 255 + 1;

/// Whether a delivery is from the vendor `scheme` describes.
///
/// `body` is the body as it was received, byte for byte. One that a framework
/// parsed and wrote out again is another body, and is refused. `now` is the
/// time the delivery was received, which is not the time a queue got to it.
///
/// What was proven is in the answer, and it is not the same for every vendor:
/// see [`ProofKind`].
///
/// # Errors
///
/// Why the delivery is refused.
pub fn verify(
    scheme: &Scheme<'_>,
    headers: &Headers,
    body: &[u8],
    keys: &Keys,
    now: Timestamp,
) -> Result<Verified, Refused> {
    check(
        scheme,
        &Delivery {
            sent: None,
            headers,
            body,
        },
        keys,
        now,
    )
}

/// [`verify`], for a vendor that signs the address it sends to as well.
///
/// Every other vendor is verified the same here as there, so a caller that
/// always knows the address needs only this.
///
/// # Errors
///
/// Why the delivery is refused.
pub fn verify_sent(
    scheme: &Scheme<'_>,
    sent: Sent<'_>,
    headers: &Headers,
    body: &[u8],
    keys: &Keys,
    now: Timestamp,
) -> Result<Verified, Refused> {
    check(
        scheme,
        &Delivery {
            sent: Some(sent),
            headers,
            body,
        },
        keys,
        now,
    )
}

fn check(
    scheme: &Scheme<'_>,
    delivery: &Delivery<'_>,
    keys: &Keys,
    now: Timestamp,
) -> Result<Verified, Refused> {
    if keys.0.is_empty() {
        return Err(Refused::NoKey);
    }
    if delivery.unaddressed(scheme) {
        return Err(Refused::Unaddressed);
    }
    let claim = delivery.claim(scheme)?;
    if delivery.another_body(scheme) {
        return Err(Refused::WrongSignature);
    }
    let (algorithm, keys) = chosen(scheme, delivery.headers, keys)?;
    let mut refused = Refused::WrongSignature;
    for key in keys {
        let content = delivery.content(scheme, &claim, key);
        let Some((secret, content)) = key_bytes(&scheme.key, key.secret.expose()).zip(content)
        else {
            refused = Refused::UnusableKey;
            continue;
        };
        let holds = |signature: &Vec<u8>| holds(algorithm, &secret, &content, signature);
        if !claim.signatures.iter().any(holds) {
            continue;
        }
        // The time is judged once it is known to be the vendor's, so a
        // refusal for it always means a clock or a replay.
        let tolerance = SignedDuration::from_secs(scheme.time.map_or(0, |time| time.tolerance));
        if claim
            .at
            .is_some_and(|at| now.duration_since(at).abs() > tolerance)
        {
            return Err(Refused::OutsideTolerance);
        }
        let proof = match algorithm {
            Algorithm::Token => ProofKind::Presented,
            _ => ProofKind::Signed,
        };
        // Without an id, a delivery is known by what was signed and not by
        // its signature: one signed with two keys has two signatures, and
        // sending the other would make it a new delivery.
        let id = claim.id.or_else(|| {
            (proof == ProofKind::Signed)
                .then(|| base16ct::lower::encode_string(&Sha256::digest(&content)))
        });
        return Ok(Verified {
            proof,
            id: id.map(|id| format!("{}:{id}", scheme.name)),
            until: claim.at.and_then(|at| at.checked_add(tolerance).ok()),
        });
    }
    Err(refused)
}

/// The algorithm, and the keys that may have signed the delivery.
///
/// A vendor that lets its customer choose them names both in a header. The
/// header is not signed, and it only narrows the choice: the key it names
/// still has to have made the signature.
fn chosen<'k>(
    scheme: &Scheme<'_>,
    headers: &Headers,
    keys: &'k Keys,
) -> Result<(Algorithm, Vec<&'k Key>), Refused> {
    let Some(header) = scheme.settings else {
        return Ok((scheme.algorithm, keys.0.iter().collect()));
    };
    let (algorithm, id) = match one(headers, header) {
        Err(Refused::Missing { .. }) => (scheme.algorithm, None),
        Err(refused) => return Err(refused),
        Ok(settings) => {
            let named = |wanted: &str| {
                settings
                    .split(',')
                    .filter_map(|entry| entry.trim().split_once('='))
                    .find(|(name, _)| *name == wanted)
                    .map(|(_, value)| value.to_owned())
            };
            let hash = match named("algorithm").as_deref() {
                Some("HMAC_SHA256") => Hash::Sha256,
                Some("HMAC_SHA1") => Hash::Sha1,
                _ => return Err(Refused::Algorithm),
            };
            (Algorithm::Hmac(hash), named("key"))
        }
    };
    let keys: Vec<&Key> = keys.0.iter().filter(|key| key.id == id).collect();
    if keys.is_empty() {
        return Err(Refused::UnknownKey);
    }
    Ok((algorithm, keys))
}

/// Whether `signature` is `key`'s over `content`, in time that says nothing
/// of where the two differ.
fn holds(algorithm: Algorithm, key: &SharedKey, content: &[u8], signature: &[u8]) -> bool {
    let bytes = key.secret().expose();
    match algorithm {
        // The one hash here that nothing new is signed over, so it is not
        // among the algorithms the ports name, and is checked where the
        // vendors that still sign with it are.
        Algorithm::Hmac(Hash::Sha1) => Hmac::<Sha1>::new_from_slice(bytes)
            .is_ok_and(|mac| mac.chain_update(content).verify_slice(signature).is_ok()),
        Algorithm::Hmac(Hash::Sha256) => matches!(
            crypto().verified(
                lunarlight_crypto::Algorithm::HmacSha256,
                VerifyingKey::Shared(key),
                content,
                signature,
            ),
            Ok(true)
        ),
        Algorithm::Ed25519 => signed(bytes, content, signature),
        Algorithm::Ed25519OfSha256 => signed(bytes, &Sha256::digest(content), signature),
        // The hashes are compared, so not even the length of the key shows.
        Algorithm::Token => {
            CtOutput::<Sha256>::new(Sha256::digest(bytes))
                == CtOutput::new(Sha256::digest(signature))
        }
    }
}

/// What every signature of the catalogue is checked by: the pure
/// implementation of the ports, taking an RSA key from the size the
/// catalogue takes one.
pub(crate) fn crypto() -> RustCrypto<()> {
    RustCrypto::verifying().taking_rsa_from(FEWEST_RSA_BITS)
}

/// Whether `signature` is the Ed25519 signature of `content` by the key
/// whose bytes are `key`.
///
/// The check is strict, and refuses what a lenient verifier accepts: an
/// altered signature, and a key or a point that fits more than one message.
fn signed(key: &[u8], content: &[u8], signature: &[u8]) -> bool {
    PublicKey::ed25519(key).is_ok_and(|key| {
        signed_by(
            lunarlight_crypto::Algorithm::Ed25519,
            &key,
            content,
            signature,
        )
    })
}

/// Whether `signature` is `key`'s signature of `content` under `algorithm`.
/// A key that is not one the algorithm is checked with signed nothing.
pub(crate) fn signed_by(
    algorithm: lunarlight_crypto::Algorithm,
    key: &PublicKey,
    content: &[u8],
    signature: &[u8],
) -> bool {
    matches!(
        crypto().verified(algorithm, VerifyingKey::Public(key), content, signature),
        Ok(true)
    )
}
