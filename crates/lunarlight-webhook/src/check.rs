//! The one verifier, which reads every row of the catalogue.

use jiff::SignedDuration;
use lunarlight_clock::Clock;
use lunarlight_crypto::{Digest, PublicKey, SharedKey, Verifier, VerifyingKey, hmac_holds};
use lunarlight_http::Headers;

use crate::delivery::{Delivery, Sent, key_bytes, one};
use crate::key::{Key, Keys};
use crate::refused::{Timing, VerifyError};
use crate::scheme::{Algorithm, Hash, Scheme};
use crate::verified::{ProofKind, Verified};

/// Whether a delivery is from the vendor `scheme` describes.
///
/// `body` is the body as it was received, byte for byte. One that a framework
/// parsed and wrote out again is another body, and is refused. `clock` tells
/// the time a signed time is judged against, and is read once a signature
/// holds, and only where the scheme signs a time. A delivery a queue gets to
/// later is judged by a clock that tells when it was received, such as one
/// stopped at that time.
///
/// What was proven is in the answer, and it is not the same for every vendor:
/// see [`ProofKind`].
///
/// Every signature but HMAC-SHA1's is checked through `verifier`, the
/// implementation of `crypto`'s port the caller chose, which is asked of
/// HMAC-SHA256 and Ed25519. The one in `lunarlight-crypto-rustcrypto`, with
/// its `ed25519` feature, answers both at once.
///
/// # Errors
///
/// Why the delivery is refused. A key the verifier refuses is
/// [`VerifyError::UnusableKey`], as one the scheme cannot read is.
pub fn verify(
    verifier: &impl Verifier,
    scheme: &Scheme<'_>,
    headers: &Headers,
    body: &[u8],
    keys: &Keys,
    clock: &impl Clock,
) -> impl Future<Output = Result<Verified, VerifyError>> + Send {
    check(verifier, scheme, None, headers, body, keys, clock)
}

/// [`verify`], for a vendor that signs the address it sends to as well.
///
/// Every other vendor is verified the same here as there, so a caller that
/// always knows the address needs only this.
///
/// # Errors
///
/// As [`verify`].
pub fn verify_sent(
    verifier: &impl Verifier,
    scheme: &Scheme<'_>,
    sent: Sent<'_>,
    headers: &Headers,
    body: &[u8],
    keys: &Keys,
    clock: &impl Clock,
) -> impl Future<Output = Result<Verified, VerifyError>> + Send {
    check(verifier, scheme, Some(sent), headers, body, keys, clock)
}

/// What [`verify`] and [`verify_sent`] answer. The delivery is put together
/// inside the future, so that it borrows each of its parts for as long as
/// the caller lent that part.
async fn check(
    verifier: &impl Verifier,
    scheme: &Scheme<'_>,
    sent: Option<Sent<'_>>,
    headers: &Headers,
    body: &[u8],
    keys: &Keys,
    clock: &impl Clock,
) -> Result<Verified, VerifyError> {
    let delivery = Delivery {
        sent,
        headers,
        body,
    };
    if keys.0.is_empty() {
        return Err(VerifyError::NoKey);
    }
    if delivery.unaddressed(scheme) {
        return Err(VerifyError::Unaddressed);
    }
    let claim = delivery.claim(scheme)?;
    if delivery.another_body(scheme) {
        return Err(VerifyError::WrongSignature);
    }
    let (algorithm, keys) = chosen(scheme, delivery.headers, keys)?;
    let mut refused = VerifyError::WrongSignature;
    for key in keys {
        let content = delivery.content(scheme, &claim, key);
        let Some((secret, content)) = key_bytes(&scheme.key, key.secret.expose()).zip(content)
        else {
            refused = VerifyError::UnusableKey;
            continue;
        };
        match held(verifier, algorithm, &secret, &content, &claim.signatures).await {
            Ok(true) => {}
            Ok(false) => continue,
            Err(unusable) => {
                refused = unusable;
                continue;
            }
        }
        // The time is judged once it is known to be the vendor's, so a
        // refusal for it always means a clock or a replay.
        let tolerance = SignedDuration::from_secs(scheme.time.map_or(0, |time| time.tolerance));
        if let Some(at) = claim.at {
            let since = clock.now().duration_since(at);
            if since.abs() > tolerance {
                let timing = if since.is_negative() {
                    Timing::IssuedAhead
                } else {
                    Timing::Expired
                };
                return Err(VerifyError::OutsideTolerance { timing });
            }
        }
        let proof = match algorithm {
            Algorithm::Token => ProofKind::Presented,
            _ => ProofKind::Signed,
        };
        // Without an id, a delivery is known by what was signed and not by
        // its signature: one signed with two keys has two signatures, and
        // sending the other would make it a new delivery.
        let id = claim
            .id
            .or_else(|| (proof == ProofKind::Signed).then(|| Digest::of(&content).hex()));
        return Ok(Verified {
            scheme: scheme.name.to_owned(),
            proof,
            id: id.map(|id| format!("{}:{id}", scheme.name)),
            until: claim.at.and_then(|at| at.checked_add(tolerance).ok()),
            digest: Some(Digest::of(body).hex()),
            key: key.id.clone(),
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
) -> Result<(Algorithm, Vec<&'k Key>), VerifyError> {
    let Some(header) = scheme.settings else {
        return Ok((scheme.algorithm, keys.0.iter().collect()));
    };
    let (algorithm, id) = match one(headers, header) {
        Err(VerifyError::Missing { .. }) => (scheme.algorithm, None),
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
                _ => return Err(VerifyError::Algorithm),
            };
            (Algorithm::Hmac(hash), named("key"))
        }
    };
    let keys: Vec<&Key> = keys.0.iter().filter(|key| key.id == id).collect();
    if keys.is_empty() {
        return Err(VerifyError::UnknownKey);
    }
    Ok((algorithm, keys))
}

/// Whether any of `signatures` is `key`'s over `content`, trying them in
/// turn until one is.
///
/// # Errors
///
/// [`VerifyError::UnusableKey`], where the verifier refuses the key.
async fn held(
    verifier: &impl Verifier,
    algorithm: Algorithm,
    key: &SharedKey,
    content: &[u8],
    signatures: &[Vec<u8>],
) -> Result<bool, VerifyError> {
    for signature in signatures {
        if holds(verifier, algorithm, key, content, signature).await? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Whether `signature` is `key`'s over `content`, in time that says nothing
/// of where the two differ.
///
/// # Errors
///
/// [`VerifyError::UnusableKey`], where the verifier refuses the key.
async fn holds(
    verifier: &impl Verifier,
    algorithm: Algorithm,
    key: &SharedKey,
    content: &[u8],
    signature: &[u8],
) -> Result<bool, VerifyError> {
    let bytes = key.secret().expose();
    match algorithm {
        // The one hash here that nothing new is signed over, so it is not
        // among the algorithms the ports name, and is checked where the
        // vendors that still sign with it are.
        Algorithm::Hmac(Hash::Sha1) => Ok(hmac_holds(
            key,
            lunarlight_crypto::Hash::Sha1,
            content,
            signature,
        )),
        Algorithm::Hmac(Hash::Sha256) => {
            let key = VerifyingKey::Shared(key);
            checked(verifier.verify(
                lunarlight_crypto::Algorithm::HmacSha256,
                key,
                content,
                signature,
            ))
            .await
        }
        Algorithm::Ed25519 => signed(verifier, bytes, content, signature).await,
        Algorithm::Ed25519OfSha256 => {
            signed(verifier, bytes, Digest::of(content).as_bytes(), signature).await
        }
        // Compared as `secret` compares a credential, in time that follows
        // the length presented, so not even the length of the key shows.
        Algorithm::Token => Ok(lunarlight_secret::same(bytes, signature)),
    }
}

/// Whether `signature` is the Ed25519 signature of `content` by the key
/// whose bytes are `key`. A key that is not 32 bytes signed nothing.
///
/// How strictly it is checked is the verifier's to say; every
/// implementation of the port refuses what a lenient verifier accepts: an
/// altered signature, and a key or a point that fits more than one message.
///
/// # Errors
///
/// [`VerifyError::UnusableKey`], where the verifier refuses the key.
async fn signed(
    verifier: &impl Verifier,
    key: &[u8],
    content: &[u8],
    signature: &[u8],
) -> Result<bool, VerifyError> {
    match PublicKey::ed25519(key) {
        Ok(key) => {
            signed_by(
                verifier,
                lunarlight_crypto::Algorithm::Ed25519,
                &key,
                content,
                signature,
            )
            .await
        }
        Err(_) => Ok(false),
    }
}

/// Whether `signature` is `key`'s signature of `content` under `algorithm`,
/// as `verifier` checks it.
///
/// # Errors
///
/// [`VerifyError::UnusableKey`], where the verifier refuses the key: it is not
/// one the verifier checks with, such as an RSA key of a size it does not
/// take, or the verifier does not check the algorithm at all.
pub(crate) async fn signed_by(
    verifier: &impl Verifier,
    algorithm: lunarlight_crypto::Algorithm,
    key: &PublicKey,
    content: &[u8],
    signature: &[u8],
) -> Result<bool, VerifyError> {
    checked(verifier.verify(algorithm, VerifyingKey::Public(key), content, signature)).await
}

/// What a verifier answered, with its refusal of the key or the algorithm
/// as the key that cannot be used. Which of them it was is the verifier's
/// to know: to the caller each is a setting to correct.
async fn checked(
    answer: impl Future<Output = Result<bool, lunarlight_crypto::CryptoError>>,
) -> Result<bool, VerifyError> {
    answer.await.map_err(|_| VerifyError::UnusableKey)
}

#[cfg(test)]
mod tests;
