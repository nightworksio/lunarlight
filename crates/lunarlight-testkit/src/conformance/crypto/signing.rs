//! What every signer does, with the verifier that checks what it signs.

use lunarlight_crypto::{
    Algorithm, CryptoError, PrivateKey, SharedKey, Signer, SigningKey, Verifier, VerifyingKey,
};
use lunarlight_secret::Secret;

use super::{Failure, changed, ensure, refused, shared};

// The private keys are read from `fixtures/`, which holds those of crypto's
// the suites need, as a package holds nothing from outside its directory.
// Fixtures keep every published key a scanner of secrets would take for a
// leaked one, as the base64 of its PKCS#8.

/// The private RSA key of 2048 bits of RFC 7515, appendix A.2.
const RSA: &str = include_str!("../../../fixtures/rfc7515-a2-pkcs8.b64");

/// The private EC key on P-256 of RFC 7515, appendix A.3.
const EC: &str = include_str!("../../../fixtures/rfc7515-a3-pkcs8.b64");

/// The private Ed25519 key of RFC 8037, appendix A.
const ED25519: &str = include_str!("../../../fixtures/rfc8037-a-pkcs8.b64");

/// The private EC key on P-384 of RFC 6979, appendix A.2.6, with its public
/// half, as `vectors/crypto/drawn/` writes it.
const WIDE_EC: &str = "MIG2AgEAMBAGByqGSM49AgEGBSuBBAAiBIGeMIGbAgEBBDBrnT2tLhuMHAWxmHW2ZZ9N4jw7Znvyl7qapHdA\
    eHE32JbVck5McKgl+HLJ6mDS7fWhZANiAATsOk5BW04ZpFaGGAKfQn+l2pqLxK6S4C4GquUoazAMZN748OqQ\
    VYZgZKJUUVSAvBOAFdm3LX1XJE6o75rAxiGJZwilk2f537n1TKhLPxydsSiLIxw64NT+c0T9JTMmRyA=";

/// The algorithms of a shared key, and the bytes of each one's signature.
const SHARED: [(Algorithm, usize); 3] = [
    (Algorithm::HmacSha256, 32),
    (Algorithm::HmacSha384, 48),
    (Algorithm::HmacSha512, 64),
];

/// The algorithms of a private key, the key each signs with here, and the
/// bytes of each one's signature by it.
const PRIVATE: [(Algorithm, &str, usize); 5] = [
    (Algorithm::RsaPkcs1Sha256, RSA, 256),
    (Algorithm::RsaPssSha256, RSA, 256),
    (Algorithm::EcdsaP256Sha256, EC, 64),
    (Algorithm::EcdsaP256Sha384, EC, 64),
    (Algorithm::Ed25519, ED25519, 64),
];

/// The further algorithms of a private key, as [`PRIVATE`] has them, which an
/// implementation may leave out.
const FURTHER: [(Algorithm, &str, usize); 6] = [
    (Algorithm::RsaPkcs1Sha384, RSA, 256),
    (Algorithm::RsaPkcs1Sha512, RSA, 256),
    (Algorithm::RsaPssSha384, RSA, 256),
    (Algorithm::RsaPssSha512, RSA, 256),
    (Algorithm::EcdsaP384Sha256, WIDE_EC, 96),
    (Algorithm::EcdsaP384Sha384, WIDE_EC, 96),
];

/// What is signed, and another message it does not hold for.
const MESSAGE: &[u8] = b"lunarlight-conformance";
const OTHER_MESSAGE: &[u8] = b"lunarlight-conformance.";

/// The private key whose PKCS#8 is the base64 `body`, in the armour the
/// fixture leaves out.
fn private(body: &str) -> Result<PrivateKey, Failure> {
    let block = format!(
        "-----BEGIN PRIVATE KEY-----\n{}\n-----END PRIVATE KEY-----\n",
        body.trim()
    );
    Ok(PrivateKey::from_pem(&Secret::new(block))?)
}

/// Whether `answer` leaves `algorithm` out, which it may for one of
/// [`FURTHER`] alone.
fn left_out<T>(algorithm: Algorithm, answer: &Result<T, CryptoError>) -> bool {
    FURTHER.iter().any(|(further, _, _)| *further == algorithm)
        && matches!(answer, Err(CryptoError::Unsupported { .. }))
}

pub(super) async fn a_signature_by_a_shared_key_holds_for_its_message_and_its_key_alone<
    C: Signer + Verifier,
>(
    crypto: &C,
) -> Result<(), Failure> {
    let key = shared("HMAC_KEY", b"lunarlight-conformance-key")?;
    let other = shared("OTHER_KEY", b"lunarlight-conformance-other")?;
    for (algorithm, _) in SHARED {
        let signature = crypto
            .sign(algorithm, SigningKey::Shared(&key), MESSAGE)
            .await?;
        let holds = async |key: &SharedKey, message: &[u8], signature: &[u8]| {
            crypto
                .verify(algorithm, VerifyingKey::Shared(key), message, signature)
                .await
        };
        ensure(
            holds(&key, MESSAGE, &signature).await?,
            "a signature does not hold for the message it signed",
        )?;
        ensure(
            !holds(&key, OTHER_MESSAGE, &signature).await?,
            "a signature holds for another message",
        )?;
        ensure(
            !holds(&other, MESSAGE, &signature).await?,
            "a signature holds under another key",
        )?;
        ensure(
            !holds(&key, MESSAGE, &changed(&signature, 0)).await?,
            "a changed signature holds",
        )?;
    }
    Ok(())
}

pub(super) async fn a_signature_by_a_private_key_holds_under_its_public_half_alone<
    C: Signer + Verifier,
>(
    crypto: &C,
) -> Result<(), Failure> {
    for (algorithm, text, _) in PRIVATE.into_iter().chain(FURTHER) {
        let key = private(text)?;
        let signed = crypto
            .sign(algorithm, SigningKey::Private(&key), MESSAGE)
            .await;
        if left_out(algorithm, &signed) {
            continue;
        }
        let signature = signed?;
        let public = crypto.public(&key).await?;
        let holds = async |message: &[u8], signature: &[u8]| {
            crypto
                .verify(algorithm, VerifyingKey::Public(&public), message, signature)
                .await
        };
        ensure(
            holds(MESSAGE, &signature).await?,
            "a signature does not hold under the public half of the key that made it",
        )?;
        ensure(
            !holds(OTHER_MESSAGE, &signature).await?,
            "a signature holds for another message",
        )?;
        let last = signature.len().saturating_sub(1);
        ensure(
            !holds(MESSAGE, &changed(&signature, last)).await?,
            "a changed signature holds",
        )?;
    }
    Ok(())
}

pub(super) async fn a_signature_is_as_long_as_its_algorithm_writes_it<C: Signer + Verifier>(
    crypto: &C,
) -> Result<(), Failure> {
    let key = shared("HMAC_KEY", b"lunarlight-conformance-key")?;
    for (algorithm, length) in SHARED {
        let signature = crypto
            .sign(algorithm, SigningKey::Shared(&key), MESSAGE)
            .await?;
        ensure(
            signature.len() == length,
            "a signature is of another length",
        )?;
    }
    for (algorithm, text, length) in PRIVATE.into_iter().chain(FURTHER) {
        let key = private(text)?;
        let signed = crypto
            .sign(algorithm, SigningKey::Private(&key), MESSAGE)
            .await;
        ensure(
            left_out(algorithm, &signed) || signed?.len() == length,
            "a signature is of another length",
        )?;
    }
    Ok(())
}

/// HMAC, RSASSA-PKCS1-v1_5 and Ed25519 draw nothing, so each signs a
/// message one way; RSASSA-PSS and ECDSA may draw, and are not asked.
pub(super) async fn a_signature_that_draws_nothing_is_the_same_each_time<C: Signer + Verifier>(
    crypto: &C,
) -> Result<(), Failure> {
    let key = shared("HMAC_KEY", b"lunarlight-conformance-key")?;
    let hmac = SigningKey::Shared(&key);
    let (rsa, ed25519) = (private(RSA)?, private(ED25519)?);
    for (algorithm, key) in [
        (Algorithm::HmacSha256, hmac),
        (Algorithm::RsaPkcs1Sha256, SigningKey::Private(&rsa)),
        (Algorithm::Ed25519, SigningKey::Private(&ed25519)),
    ] {
        let once = crypto.sign(algorithm, key, MESSAGE).await?;
        let again = crypto.sign(algorithm, key, MESSAGE).await?;
        ensure(once == again, "one message was signed two ways")?;
    }
    Ok(())
}

pub(super) async fn a_key_of_another_kind_than_the_algorithm_takes_is_a_wrong_key<
    C: Signer + Verifier,
>(
    crypto: &C,
) -> Result<(), Failure> {
    let key = shared("HMAC_KEY", b"lunarlight-conformance-key")?;
    let (rsa, ed25519) = (private(RSA)?, private(ED25519)?);
    let wrong = |algorithm: Algorithm, name: &str| CryptoError::WrongKey {
        algorithm,
        name: Some(name.to_owned()),
    };
    let unnamed = |algorithm: Algorithm| CryptoError::WrongKey {
        algorithm,
        name: None,
    };
    refused(
        crypto
            .sign(
                Algorithm::HmacSha256,
                SigningKey::Private(&ed25519),
                MESSAGE,
            )
            .await,
        &unnamed(Algorithm::HmacSha256),
        "a private key signed under HMAC",
    )?;
    refused(
        crypto
            .sign(Algorithm::Ed25519, SigningKey::Shared(&key), MESSAGE)
            .await,
        &wrong(Algorithm::Ed25519, "HMAC_KEY"),
        "a shared key signed under Ed25519",
    )?;
    refused(
        crypto
            .sign(
                Algorithm::EcdsaP256Sha256,
                SigningKey::Private(&rsa),
                MESSAGE,
            )
            .await,
        &unnamed(Algorithm::EcdsaP256Sha256),
        "an RSA key signed under ECDSA",
    )?;
    refused(
        crypto
            .verify(
                Algorithm::RsaPkcs1Sha256,
                VerifyingKey::Shared(&key),
                MESSAGE,
                &[0; 256],
            )
            .await,
        &wrong(Algorithm::RsaPkcs1Sha256, "HMAC_KEY"),
        "a shared key checked a signature under RSA",
    )?;
    let public = crypto.public(&ed25519).await?;
    refused(
        crypto
            .verify(
                Algorithm::HmacSha256,
                VerifyingKey::Public(&public),
                MESSAGE,
                &[0; 32],
            )
            .await,
        &unnamed(Algorithm::HmacSha256),
        "a public key checked a signature under HMAC",
    )
}

/// RSA over SHA-1 is checked and never made, and no implementation signs
/// with it, whatever the key.
pub(super) async fn an_algorithm_that_is_checked_and_never_made_is_not_signed_with<
    C: Signer + Verifier,
>(
    crypto: &C,
) -> Result<(), Failure> {
    let rsa = private(RSA)?;
    refused(
        crypto
            .sign(Algorithm::RsaPkcs1Sha1, SigningKey::Private(&rsa), MESSAGE)
            .await,
        &CryptoError::Unsupported {
            algorithm: Algorithm::RsaPkcs1Sha1,
        },
        "a message was signed over SHA-1",
    )
}

pub(super) async fn a_signature_that_cannot_be_read_does_not_hold<C: Signer + Verifier>(
    crypto: &C,
) -> Result<(), Failure> {
    let key = shared("HMAC_KEY", b"lunarlight-conformance-key")?;
    for signature in [&[][..], &[0]] {
        ensure(
            !crypto
                .verify(
                    Algorithm::HmacSha256,
                    VerifyingKey::Shared(&key),
                    MESSAGE,
                    signature,
                )
                .await?,
            "a signature that cannot be read holds",
        )?;
        for (algorithm, text, _) in PRIVATE.into_iter().chain(FURTHER) {
            let public = crypto.public(&private(text)?).await?;
            let held = crypto
                .verify(algorithm, VerifyingKey::Public(&public), MESSAGE, signature)
                .await;
            ensure(
                left_out(algorithm, &held) || !held?,
                "a signature that cannot be read holds",
            )?;
        }
    }
    Ok(())
}
