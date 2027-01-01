//! What every implementation of the crypto ports does.
//!
//! Each suite holds what the port's documentation promises and what can be
//! seen through the port alone: that what is signed is checked, what is
//! sealed opens and nothing else does, two sides agree one secret, and each
//! refusal is of the kind the port names. A real implementation and
//! [`FakeCrypto`](crate::FakeCrypto) both pass them, so no case asks for a
//! published signature or a sealed value byte for byte: those are each
//! adapter's vectors. Where a refusal comes before anything is drawn from a
//! source of random bytes is seen only through that source, so it is each
//! implementation's own test.
//!
//! No key here is a credential. The private keys are those RFC 7515's
//! appendices A.2 and A.3, RFC 8037's appendix A and RFC 8291's section 5
//! publish to test against.

use lunarlight_crypto::{
    AGREED_LENGTH, AgreementPrivateKey, AgreementPublicKey, Algorithm, AuthSecret, BOX_SEAL_BYTES,
    BoxPrivateKey, BoxSealer, Cipher, Coding, CryptoError, KeyAgreement, MOST_PUSH_BYTES,
    NONCE_LENGTH, PUSH_RECORD_SIZE, PrivateKey, PushSealer, SALT_LENGTH, SEALED_SALT_LENGTH,
    Sealer, Sealing, SharedKey, Signer, SigningKey, Subscription, TAG_LENGTH, Verifier,
    VerifyingKey,
};
use lunarlight_secret::Secret;

use super::{Failure, ensure};

crate::suite! {
    /// What every [`Signer`] does, with the [`Verifier`] that checks what it
    /// signs: a signature holds for the message and the key that made it and
    /// for nothing else, is as long as its algorithm writes it, is the same
    /// each time where the algorithm draws nothing, a key of another kind
    /// than the algorithm takes is refused as [`CryptoError::WrongKey`],
    /// and an algorithm that is checked and never made is not signed with.
    pub fn signing_conformance<C: Signer + Verifier>:
        a_signature_by_a_shared_key_holds_for_its_message_and_its_key_alone,
        a_signature_by_a_private_key_holds_under_its_public_half_alone,
        a_signature_is_as_long_as_its_algorithm_writes_it,
        a_signature_that_draws_nothing_is_the_same_each_time,
        a_key_of_another_kind_than_the_algorithm_takes_is_a_wrong_key,
        a_signature_that_cannot_be_read_does_not_hold,
        an_algorithm_that_is_checked_and_never_made_is_not_signed_with,
}

crate::suite! {
    /// What every [`Sealer`] does, with each [`Cipher`]: a value opens under
    /// the key it was sealed under, for its purpose and bound to its data,
    /// with its cipher, and under nothing else and changed in no way; it is
    /// a salt, a nonce, the value and a tag; and two values sealed alike are
    /// sealed two ways, each with a salt and a nonce of its own. And a value
    /// of one form opens as none of the other, so nothing reads the earlier
    /// form but what asks for it; that it is read then is each adapter's
    /// vectors', as nothing seals in it.
    pub fn sealer_conformance<C: Sealer>:
        a_sealed_value_opens_under_its_key_for_its_purpose_and_its_data,
        a_sealed_value_is_a_salt_a_nonce_the_value_and_a_tag,
        a_value_sealed_twice_is_sealed_two_ways,
        a_sealed_value_does_not_open_under_another_key_purpose_or_data,
        a_value_sealed_with_one_cipher_does_not_open_with_the_other,
        a_changed_or_cut_sealed_value_does_not_open,
        a_value_of_one_form_does_not_open_as_one_of_the_other,
}

crate::suite! {
    /// What every [`BoxSealer`] does: a box opens under the private key whose
    /// public half it was sealed for, and under no other and changed in no
    /// way; it is [`BOX_SEAL_BYTES`] longer than its value; and two boxes of
    /// one value differ.
    pub fn box_sealer_conformance<C: BoxSealer>:
        a_box_opens_under_the_key_it_was_sealed_for,
        a_box_is_longer_than_its_value_by_what_seals_it,
        a_value_boxed_twice_is_boxed_two_ways,
        a_box_does_not_open_under_another_key,
        a_changed_or_cut_box_does_not_open,
}

crate::suite! {
    /// What every [`KeyAgreement`] does: two keys agree one secret whichever
    /// side asks, another key agrees another, a public half is the same each
    /// time, and a scalar that is zero or not below the curve's order is
    /// refused.
    pub fn key_agreement_conformance<C: KeyAgreement>:
        two_keys_agree_one_secret_whichever_side_asks,
        another_key_agrees_another_secret,
        a_public_half_is_the_same_each_time,
        a_scalar_that_is_zero_or_not_below_the_order_is_refused,
}

crate::suite! {
    /// What every [`PushSealer`] does, with the [`KeyAgreement`] that makes a
    /// browser's public half: a push message opens for its browser alone,
    /// without its padding, and is one record under a header that names its
    /// key; a coded body opens under its keying material alone, and records
    /// swapped or cut do not; a message past [`MOST_PUSH_BYTES`] is
    /// [`CryptoError::TooLong`]; and a coding the header cannot write is
    /// [`CryptoError::Uncodable`].
    pub fn push_sealer_conformance<C: PushSealer + KeyAgreement>:
        a_push_message_opens_for_its_browser_alone,
        a_push_message_is_one_record_under_a_header_that_names_its_key,
        a_push_message_is_padded_as_asked_and_opens_without_its_padding,
        a_message_past_the_most_a_push_holds_is_too_long,
        a_changed_or_cut_push_message_does_not_open,
        a_coded_body_opens_under_its_keying_material_alone,
        a_body_is_coded_under_a_header_of_its_salt_record_size_and_key_id,
        records_swapped_or_cut_do_not_open,
        a_coding_the_header_cannot_write_is_uncodable,
}

// The private keys are read from `fixtures/`, which holds those of crypto's
// the suites need, as a package holds nothing from outside its directory.
// Fixtures keep every published key a scanner of secrets would take for a
// leaked one, as the base64 of its PKCS#8.

/// The private RSA key of 2048 bits of RFC 7515, appendix A.2.
const RSA: &str = include_str!("../../fixtures/rfc7515-a2-pkcs8.b64");

/// The private EC key on P-256 of RFC 7515, appendix A.3.
const EC: &str = include_str!("../../fixtures/rfc7515-a3-pkcs8.b64");

/// The private Ed25519 key of RFC 8037, appendix A.
const ED25519: &str = include_str!("../../fixtures/rfc8037-a-pkcs8.b64");

/// The browser's and the sender's private keys of RFC 8291, section 5.
const RECEIVER: &str = "q1dXpw3UpT5VOmu_cf_v6ih07Aems3njxI-JWgLcM94";
const SENDER: &str = "yfWPiYE-n46HLnH0KqZOF1fJJU3MYrct3AELtAQ-oRw";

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

/// What is signed, and another message it does not hold for.
const MESSAGE: &[u8] = b"lunarlight-conformance";
const OTHER_MESSAGE: &[u8] = b"lunarlight-conformance.";

/// A value no text holds, so an implementation that keeps values as text
/// fails.
const VALUE: &[u8] = &[0, 0xff, b'\n', 0x80, b'v', b'a', b'l', b'u', b'e'];

/// What a value is sealed for, and what it is not.
const PURPOSE: &str = "lunarlight-conformance";
const BOUND: &[u8] = b"record 1";

/// A value in the earlier form with each cipher, sealed by Node's OpenSSL
/// under the bytes of `the App's key` for `token`, bound to `bound`.
const EARLIER: [(Cipher, [u8; 38]); 2] = [
    (
        Cipher::Aes256Gcm,
        [
            0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x47, 0xec,
            0x34, 0x9f, 0xd8, 0x4f, 0x0d, 0xda, 0x1c, 0x48, 0x2d, 0x08, 0x63, 0x72, 0xfa, 0x4e,
            0xc7, 0xdf, 0x8d, 0xde, 0xac, 0x7f, 0x83, 0x0d, 0x93, 0xc1,
        ],
    ),
    (
        Cipher::ChaCha20Poly1305,
        [
            0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x23, 0x31,
            0x50, 0x89, 0x03, 0x25, 0x6f, 0x5f, 0xb8, 0x5b, 0x5c, 0x63, 0x6d, 0xc3, 0xde, 0x7b,
            0x46, 0x9c, 0x36, 0x6c, 0xbe, 0xbc, 0xb3, 0xb0, 0xf6, 0x0f,
        ],
    ),
];

/// The bytes of a coded body's header with no key id, and of a record of
/// the body the suite codes in records.
const CODED_HEADER: usize = SALT_LENGTH + 5;
const RECORD_SIZE: u32 = 25;
const RECORD: usize = 25;

/// Where the first two records of a body coded in records end.
const FIRST: usize = CODED_HEADER + RECORD;
const SECOND: usize = FIRST + RECORD;

/// The sum of `parts`, which are lengths far below the most there can be.
fn sum(parts: &[usize]) -> usize {
    parts.iter().fold(0, |sum, part| sum.saturating_add(*part))
}

fn sealing(cipher: Cipher) -> Sealing<'static> {
    Sealing::new(PURPOSE, BOUND).with_cipher(cipher)
}

fn shared(name: &str, bytes: &[u8]) -> Result<SharedKey, Failure> {
    Ok(SharedKey::new(Secret::named(name, bytes.to_vec()))?)
}

/// The private key whose PKCS#8 is the base64 `body`, in the armour the
/// fixture leaves out.
fn private(body: &str) -> Result<PrivateKey, Failure> {
    let block = format!(
        "-----BEGIN PRIVATE KEY-----\n{}\n-----END PRIVATE KEY-----\n",
        body.trim()
    );
    Ok(PrivateKey::from_pem(&Secret::new(block))?)
}

fn agreement_key(name: &str, base64url: &str) -> Result<AgreementPrivateKey, Failure> {
    Ok(AgreementPrivateKey::from_base64url(&Secret::named(
        name,
        base64url.to_owned(),
    ))?)
}

/// The agreement key whose scalar is `scalar`.
fn scalar_key(scalar: [u8; 32]) -> Result<AgreementPrivateKey, Failure> {
    Ok(AgreementPrivateKey::new(&Secret::named(
        "ECDH",
        scalar.to_vec(),
    ))?)
}

fn box_key(name: &str, byte: u8) -> Result<BoxPrivateKey, Failure> {
    Ok(BoxPrivateKey::new(&Secret::named(name, vec![byte; 32]))?)
}

fn auth(byte: u8) -> Result<AuthSecret, Failure> {
    Ok(AuthSecret::new(&Secret::named("AUTH", vec![byte; 16]))?)
}

/// `bytes` with the byte at `at` changed.
fn changed(bytes: &[u8], at: usize) -> Vec<u8> {
    let mut changed = bytes.to_vec();
    if let Some(byte) = changed.get_mut(at) {
        *byte ^= 1;
    }
    changed
}

/// Fails with `otherwise` unless `answer` is the refusal `expected`.
fn refused<T>(
    answer: Result<T, CryptoError>,
    expected: &CryptoError,
    otherwise: &str,
) -> Result<(), Failure> {
    match answer {
        Err(error) if error == *expected => Ok(()),
        Err(error) => Err(Failure::new(format!(
            "{otherwise}: it was refused as {error}"
        ))),
        Ok(_) => Err(Failure::new(otherwise)),
    }
}

fn unsealed(name: &str) -> CryptoError {
    CryptoError::Unsealed {
        name: Some(name.to_owned()),
    }
}

async fn a_signature_by_a_shared_key_holds_for_its_message_and_its_key_alone<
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

async fn a_signature_by_a_private_key_holds_under_its_public_half_alone<C: Signer + Verifier>(
    crypto: &C,
) -> Result<(), Failure> {
    for (algorithm, text, _) in PRIVATE {
        let key = private(text)?;
        let public = crypto.public(&key).await?;
        let signature = crypto
            .sign(algorithm, SigningKey::Private(&key), MESSAGE)
            .await?;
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

async fn a_signature_is_as_long_as_its_algorithm_writes_it<C: Signer + Verifier>(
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
    for (algorithm, text, length) in PRIVATE {
        let key = private(text)?;
        let signature = crypto
            .sign(algorithm, SigningKey::Private(&key), MESSAGE)
            .await?;
        ensure(
            signature.len() == length,
            "a signature is of another length",
        )?;
    }
    Ok(())
}

/// HMAC, RSASSA-PKCS1-v1_5 and Ed25519 draw nothing, so each signs a
/// message one way; RSASSA-PSS and ECDSA may draw, and are not asked.
async fn a_signature_that_draws_nothing_is_the_same_each_time<C: Signer + Verifier>(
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

async fn a_key_of_another_kind_than_the_algorithm_takes_is_a_wrong_key<C: Signer + Verifier>(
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
async fn an_algorithm_that_is_checked_and_never_made_is_not_signed_with<C: Signer + Verifier>(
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

async fn a_signature_that_cannot_be_read_does_not_hold<C: Signer + Verifier>(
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
        for (algorithm, text, _) in PRIVATE {
            let public = crypto.public(&private(text)?).await?;
            ensure(
                !crypto
                    .verify(algorithm, VerifyingKey::Public(&public), MESSAGE, signature)
                    .await?,
                "a signature that cannot be read holds",
            )?;
        }
    }
    Ok(())
}

async fn a_sealed_value_opens_under_its_key_for_its_purpose_and_its_data<C: Sealer>(
    crypto: &C,
) -> Result<(), Failure> {
    let key = shared("SEALING_KEY", b"lunarlight-conformance-key")?;
    for cipher in Cipher::ALL {
        for plain in [VALUE, b""] {
            let sealed = crypto.seal(&key, sealing(cipher), plain).await?;
            let opened = crypto.open(&key, sealing(cipher), &sealed).await?;
            ensure(
                opened.expose().as_slice() == plain,
                "a sealed value opened as another",
            )?;
        }
    }
    Ok(())
}

async fn a_sealed_value_is_a_salt_a_nonce_the_value_and_a_tag<C: Sealer>(
    crypto: &C,
) -> Result<(), Failure> {
    let key = shared("SEALING_KEY", b"lunarlight-conformance-key")?;
    for cipher in Cipher::ALL {
        for plain in [VALUE, b""] {
            let sealed = crypto.seal(&key, sealing(cipher), plain).await?;
            ensure(
                sealed.len() == sum(&[SEALED_SALT_LENGTH, NONCE_LENGTH, plain.len(), TAG_LENGTH]),
                "a sealed value is longer or shorter than its salt, its nonce, the value and its tag",
            )?;
            ensure(
                plain.is_empty() || !sealed.windows(plain.len()).any(|window| window == plain),
                "a sealed value shows the value",
            )?;
        }
    }
    Ok(())
}

async fn a_value_sealed_twice_is_sealed_two_ways<C: Sealer>(crypto: &C) -> Result<(), Failure> {
    let key = shared("SEALING_KEY", b"lunarlight-conformance-key")?;
    for cipher in Cipher::ALL {
        let once = crypto.seal(&key, sealing(cipher), VALUE).await?;
        let again = crypto.seal(&key, sealing(cipher), VALUE).await?;
        ensure(once != again, "one value was sealed alike twice")?;
        let salts = once.get(..SEALED_SALT_LENGTH) != again.get(..SEALED_SALT_LENGTH);
        ensure(salts, "two values were sealed with one salt")?;
        let drawn = sum(&[SEALED_SALT_LENGTH, NONCE_LENGTH]);
        let nonces = once.get(SEALED_SALT_LENGTH..drawn) != again.get(SEALED_SALT_LENGTH..drawn);
        ensure(nonces, "two values were sealed with one nonce")?;
    }
    Ok(())
}

async fn a_sealed_value_does_not_open_under_another_key_purpose_or_data<C: Sealer>(
    crypto: &C,
) -> Result<(), Failure> {
    let key = shared("SEALING_KEY", b"lunarlight-conformance-key")?;
    let other = shared("OTHER_KEY", b"lunarlight-conformance-other")?;
    for cipher in Cipher::ALL {
        let sealed = crypto.seal(&key, sealing(cipher), VALUE).await?;
        refused(
            crypto.open(&other, sealing(cipher), &sealed).await,
            &unsealed("OTHER_KEY"),
            "a value opened under another key",
        )?;
        refused(
            crypto
                .open(
                    &key,
                    Sealing::new("another purpose", BOUND).with_cipher(cipher),
                    &sealed,
                )
                .await,
            &unsealed("SEALING_KEY"),
            "a value opened for another purpose",
        )?;
        let bound = Sealing::new(PURPOSE, b"record 2").with_cipher(cipher);
        let opened = crypto.open(&key, bound, &sealed).await;
        let why = unsealed("SEALING_KEY");
        refused(opened, &why, "a value opened bound to other data")?;
    }
    Ok(())
}

async fn a_value_sealed_with_one_cipher_does_not_open_with_the_other<C: Sealer>(
    crypto: &C,
) -> Result<(), Failure> {
    let key = shared("SEALING_KEY", b"lunarlight-conformance-key")?;
    for (cipher, other) in [
        (Cipher::Aes256Gcm, Cipher::ChaCha20Poly1305),
        (Cipher::ChaCha20Poly1305, Cipher::Aes256Gcm),
    ] {
        let sealed = crypto.seal(&key, sealing(cipher), VALUE).await?;
        refused(
            crypto.open(&key, sealing(other), &sealed).await,
            &unsealed("SEALING_KEY"),
            "a value opened with another cipher than it was sealed with",
        )?;
    }
    Ok(())
}

async fn a_changed_or_cut_sealed_value_does_not_open<C: Sealer>(crypto: &C) -> Result<(), Failure> {
    let key = shared("SEALING_KEY", b"lunarlight-conformance-key")?;
    for cipher in Cipher::ALL {
        let sealed = crypto.seal(&key, sealing(cipher), VALUE).await?;
        let last = sealed.len().saturating_sub(1);
        let drawn = sum(&[SEALED_SALT_LENGTH, NONCE_LENGTH]);
        let mut damaged: Vec<Vec<u8>> = [
            0,
            SEALED_SALT_LENGTH,
            drawn,
            sum(&[drawn, VALUE.len()]),
            last,
        ]
        .into_iter()
        .map(|at| changed(&sealed, at))
        .collect();
        let short = sum(&[drawn, TAG_LENGTH]).saturating_sub(1);
        damaged.extend([
            sealed.get(..last).unwrap_or_default().to_vec(),
            sealed.get(..short).unwrap_or_default().to_vec(),
            vec![],
        ]);
        for damaged in damaged {
            refused(
                crypto.open(&key, sealing(cipher), &damaged).await,
                &unsealed("SEALING_KEY"),
                "a changed or cut sealed value opened",
            )?;
        }
    }
    Ok(())
}

async fn a_value_of_one_form_does_not_open_as_one_of_the_other<C: Sealer>(
    crypto: &C,
) -> Result<(), Failure> {
    let key = shared("SEALING_KEY", b"the App's key")?;
    let token = Sealing::new("token", b"bound");
    for (cipher, earlier) in EARLIER {
        let token = token.with_cipher(cipher);
        refused(
            crypto.open(&key, token, &earlier).await,
            &unsealed("SEALING_KEY"),
            "a value of the earlier form opened without being asked for",
        )?;
        let sealed = crypto.seal(&key, token, VALUE).await?;
        let short = sum(&[NONCE_LENGTH, TAG_LENGTH]).saturating_sub(1);
        for other in [
            sealed.as_slice(),
            sealed.get(..short).unwrap_or_default(),
            &[],
        ] {
            refused(
                crypto.open_earlier(&key, token, other).await,
                &unsealed("SEALING_KEY"),
                "what is not of the earlier form opened as one that is",
            )?;
        }
    }
    Ok(())
}

async fn a_box_opens_under_the_key_it_was_sealed_for<C: BoxSealer>(
    crypto: &C,
) -> Result<(), Failure> {
    let key = box_key("BOX_KEY", 7)?;
    let to = crypto.box_public(&key).await?;
    for plain in [VALUE, b""] {
        let sealed = crypto.seal_box(&to, plain).await?;
        let opened = crypto.open_box(&key, &sealed).await?;
        ensure(
            opened.expose().as_slice() == plain,
            "a box opened as another value",
        )?;
    }
    Ok(())
}

async fn a_box_is_longer_than_its_value_by_what_seals_it<C: BoxSealer>(
    crypto: &C,
) -> Result<(), Failure> {
    let to = crypto.box_public(&box_key("BOX_KEY", 7)?).await?;
    for plain in [VALUE, b""] {
        let sealed = crypto.seal_box(&to, plain).await?;
        ensure(
            sealed.len() == sum(&[plain.len(), BOX_SEAL_BYTES]),
            "a box is longer or shorter than its value and what seals it",
        )?;
    }
    Ok(())
}

async fn a_value_boxed_twice_is_boxed_two_ways<C: BoxSealer>(crypto: &C) -> Result<(), Failure> {
    let to = crypto.box_public(&box_key("BOX_KEY", 7)?).await?;
    let once = crypto.seal_box(&to, VALUE).await?;
    let again = crypto.seal_box(&to, VALUE).await?;
    ensure(once != again, "one value was boxed alike twice")
}

async fn a_box_does_not_open_under_another_key<C: BoxSealer>(crypto: &C) -> Result<(), Failure> {
    let to = crypto.box_public(&box_key("BOX_KEY", 7)?).await?;
    let sealed = crypto.seal_box(&to, VALUE).await?;
    refused(
        crypto.open_box(&box_key("OTHER_KEY", 8)?, &sealed).await,
        &unsealed("OTHER_KEY"),
        "a box opened under another key",
    )
}

async fn a_changed_or_cut_box_does_not_open<C: BoxSealer>(crypto: &C) -> Result<(), Failure> {
    let key = box_key("BOX_KEY", 7)?;
    let sealed = crypto
        .seal_box(&crypto.box_public(&key).await?, VALUE)
        .await?;
    let last = sealed.len().saturating_sub(1);
    let mut damaged: Vec<Vec<u8>> = [0, 32, BOX_SEAL_BYTES, last]
        .into_iter()
        .map(|at| changed(&sealed, at))
        .collect();
    damaged.extend([
        sealed.get(..last).unwrap_or_default().to_vec(),
        sealed
            .get(..BOX_SEAL_BYTES - 1)
            .unwrap_or_default()
            .to_vec(),
        vec![],
    ]);
    for damaged in damaged {
        refused(
            crypto.open_box(&key, &damaged).await,
            &unsealed("BOX_KEY"),
            "a changed or cut box opened",
        )?;
    }
    Ok(())
}

async fn two_keys_agree_one_secret_whichever_side_asks<C: KeyAgreement>(
    crypto: &C,
) -> Result<(), Failure> {
    let (receiver, sender) = (
        agreement_key("RECEIVER", RECEIVER)?,
        agreement_key("SENDER", SENDER)?,
    );
    let receiver_public = crypto.agreement_public(&receiver).await?;
    let sender_public = crypto.agreement_public(&sender).await?;
    ensure(
        receiver_public != sender_public,
        "two keys have one public half",
    )?;
    let ours = crypto.agree(&receiver, &sender_public).await?;
    let theirs = crypto.agree(&sender, &receiver_public).await?;
    ensure(
        ours.expose() == theirs.expose(),
        "two keys agreed another secret as each side asked",
    )?;
    ensure(
        ours.expose().len() == AGREED_LENGTH,
        "a secret is of another length",
    )
}

async fn another_key_agrees_another_secret<C: KeyAgreement>(crypto: &C) -> Result<(), Failure> {
    let receiver = agreement_key("RECEIVER", RECEIVER)?;
    let sender_public = crypto
        .agreement_public(&agreement_key("SENDER", SENDER)?)
        .await?;
    let ours = crypto.agree(&receiver, &sender_public).await?;
    let third = crypto.agree(&scalar_key([1; 32])?, &sender_public).await?;
    ensure(
        ours.expose() != third.expose(),
        "two keys agreed one secret with a third",
    )
}

async fn a_public_half_is_the_same_each_time<C: KeyAgreement>(crypto: &C) -> Result<(), Failure> {
    let receiver = agreement_key("RECEIVER", RECEIVER)?;
    let once = crypto.agreement_public(&receiver).await?;
    let again = crypto.agreement_public(&receiver).await?;
    ensure(once == again, "one key has two public halves")
}

async fn a_scalar_that_is_zero_or_not_below_the_order_is_refused<C: KeyAgreement>(
    crypto: &C,
) -> Result<(), Failure> {
    let sender_public = crypto
        .agreement_public(&agreement_key("SENDER", SENDER)?)
        .await?;
    let refusal = CryptoError::Refused {
        name: Some("ECDH".to_owned()),
    };
    let order = [
        0xff, 0xff, 0xff, 0xff, 0x00, 0x00, 0x00, 0x00, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
        0xff, 0xbc, 0xe6, 0xfa, 0xad, 0xa7, 0x17, 0x9e, 0x84, 0xf3, 0xb9, 0xca, 0xc2, 0xfc, 0x63,
        0x25, 0x51,
    ];
    for scalar in [[0; 32], order, [0xff; 32]] {
        let key = scalar_key(scalar)?;
        refused(
            crypto.agreement_public(&key).await,
            &refusal,
            "a scalar outside the curve has a public half",
        )?;
        refused(
            crypto.agree(&key, &sender_public).await,
            &refusal,
            "a scalar outside the curve agreed a secret",
        )?;
    }
    Ok(())
}

/// The browser of RFC 8291 and its subscription, its public half as the
/// implementation makes it.
async fn browser<C: KeyAgreement>(
    crypto: &C,
) -> Result<(AgreementPrivateKey, Subscription), Failure> {
    let key = agreement_key("RECEIVER", RECEIVER)?;
    let public = crypto.agreement_public(&key).await?;
    Ok((key, Subscription::new(public, auth(7)?)))
}

async fn a_push_message_opens_for_its_browser_alone<C: PushSealer + KeyAgreement>(
    crypto: &C,
) -> Result<(), Failure> {
    let (key, to) = browser(crypto).await?;
    let sealed = crypto.seal_push(&to, VALUE, 0).await?;
    let opened = crypto.open_push(&key, to.auth(), &sealed).await?;
    ensure(
        opened.expose().as_slice() == VALUE,
        "a push message opened as another",
    )?;
    refused(
        crypto
            .open_push(&agreement_key("SENDER", SENDER)?, to.auth(), &sealed)
            .await,
        &unsealed("SENDER"),
        "a push message opened for another browser",
    )?;
    refused(
        crypto.open_push(&key, &auth(8)?, &sealed).await,
        &unsealed("RECEIVER"),
        "a push message opened under another auth secret",
    )?;
    let again = crypto.seal_push(&to, VALUE, 0).await?;
    ensure(sealed != again, "one message was sealed alike twice")
}

async fn a_push_message_is_one_record_under_a_header_that_names_its_key<
    C: PushSealer + KeyAgreement,
>(
    crypto: &C,
) -> Result<(), Failure> {
    let (_, to) = browser(crypto).await?;
    let sealed = crypto.seal_push(&to, VALUE, 0).await?;
    let header = SALT_LENGTH + 5 + lunarlight_crypto::AGREEMENT_PUBLIC_LENGTH;
    ensure(
        sealed.len() == sum(&[header, VALUE.len(), 1, TAG_LENGTH]),
        "a push message is not one record of the message, its delimiter and its tag",
    )?;
    ensure(
        sealed.get(SALT_LENGTH..SALT_LENGTH + 4) == Some(&PUSH_RECORD_SIZE.to_be_bytes()[..]),
        "a push message's header names another record size",
    )?;
    let key_id = sealed.get(SALT_LENGTH + 5..header).unwrap_or_default();
    ensure(
        sealed
            .get(SALT_LENGTH + 4)
            .map(|length| usize::from(*length))
            == Some(key_id.len())
            && AgreementPublicKey::new(key_id).is_ok()
            && key_id != to.public().as_bytes(),
        "a push message's key id is not the public half of a key made for it",
    )
}

async fn a_push_message_is_padded_as_asked_and_opens_without_its_padding<
    C: PushSealer + KeyAgreement,
>(
    crypto: &C,
) -> Result<(), Failure> {
    let (key, to) = browser(crypto).await?;
    let plain = crypto.seal_push(&to, VALUE, 0).await?;
    let padded = crypto.seal_push(&to, VALUE, 100).await?;
    ensure(
        padded.len() == sum(&[plain.len(), 100]),
        "a push message is padded by another number of bytes",
    )?;
    let opened = crypto.open_push(&key, to.auth(), &padded).await?;
    ensure(
        opened.expose().as_slice() == VALUE,
        "a padded push message opened with its padding",
    )
}

async fn a_message_past_the_most_a_push_holds_is_too_long<C: PushSealer + KeyAgreement>(
    crypto: &C,
) -> Result<(), Failure> {
    let (key, to) = browser(crypto).await?;
    let too_long = CryptoError::TooLong {
        limit: MOST_PUSH_BYTES,
    };
    let longest = vec![b'x'; MOST_PUSH_BYTES];
    refused(
        crypto
            .seal_push(&to, &[longest.as_slice(), b"x"].concat(), 0)
            .await,
        &too_long,
        "a message past the most a push holds was sealed",
    )?;
    refused(
        crypto.seal_push(&to, b"x", MOST_PUSH_BYTES).await,
        &too_long,
        "a message padded past the most a push holds was sealed",
    )?;
    refused(
        crypto.seal_push(&to, b"x", usize::MAX).await,
        &too_long,
        "a message padded past every length was sealed",
    )?;
    let sealed = crypto.seal_push(&to, &longest, 0).await?;
    let opened = crypto.open_push(&key, to.auth(), &sealed).await?;
    ensure(
        opened.expose() == &longest,
        "the longest message did not open as itself",
    )
}

async fn a_changed_or_cut_push_message_does_not_open<C: PushSealer + KeyAgreement>(
    crypto: &C,
) -> Result<(), Failure> {
    let (key, to) = browser(crypto).await?;
    let sealed = crypto.seal_push(&to, VALUE, 0).await?;
    let last = sealed.len().saturating_sub(1);
    let mut damaged: Vec<Vec<u8>> = [0, SALT_LENGTH + 4, SALT_LENGTH + 30, last]
        .into_iter()
        .map(|at| changed(&sealed, at))
        .collect();
    damaged.extend([sealed.get(..last).unwrap_or_default().to_vec(), vec![]]);
    for damaged in damaged {
        refused(
            crypto.open_push(&key, to.auth(), &damaged).await,
            &unsealed("RECEIVER"),
            "a changed or cut push message opened",
        )?;
    }
    Ok(())
}

async fn a_coded_body_opens_under_its_keying_material_alone<C: PushSealer + KeyAgreement>(
    crypto: &C,
) -> Result<(), Failure> {
    let key = shared("IKM", b"lunarlight-conformance-ikm")?;
    for plain in [VALUE, b""] {
        let sealed = crypto
            .seal_coded(&key, Coding::new(25, b"a1"), plain)
            .await?;
        let opened = crypto.open_coded(&key, &sealed).await?;
        ensure(
            opened.expose().as_slice() == plain,
            "a coded body opened as another",
        )?;
        refused(
            crypto
                .open_coded(&shared("OTHER_IKM", b"lunarlight-conformance")?, &sealed)
                .await,
            &unsealed("OTHER_IKM"),
            "a coded body opened under other keying material",
        )?;
    }
    Ok(())
}

async fn a_body_is_coded_under_a_header_of_its_salt_record_size_and_key_id<
    C: PushSealer + KeyAgreement,
>(
    crypto: &C,
) -> Result<(), Failure> {
    let key = shared("IKM", b"lunarlight-conformance-ikm")?;
    let sealed = crypto
        .seal_coded(&key, Coding::new(25, b"a1"), VALUE)
        .await?;
    ensure(
        sealed.get(SALT_LENGTH..SALT_LENGTH + 7) == Some(&[0, 0, 0, 25, 2, b'a', b'1'][..]),
        "a coded body's header is not its record size and its key id",
    )?;
    let again = crypto
        .seal_coded(&key, Coding::new(25, b"a1"), VALUE)
        .await?;
    ensure(
        sealed.get(..SALT_LENGTH) != again.get(..SALT_LENGTH),
        "two bodies were coded under one salt",
    )
}

/// A body of five records of 25 bytes, each the 8 bytes of the body that
/// fit beside a delimiter and a tag: swapped, or one cut off, it does not
/// open, wherever the records are told apart.
async fn records_swapped_or_cut_do_not_open<C: PushSealer + KeyAgreement>(
    crypto: &C,
) -> Result<(), Failure> {
    let key = shared("IKM", b"lunarlight-conformance-ikm")?;
    let plain = [b'r'; 40];
    let sealed = crypto
        .seal_coded(&key, Coding::new(RECORD_SIZE, b""), &plain)
        .await?;
    let (Some(first), Some(second)) = (sealed.get(CODED_HEADER..FIRST), sealed.get(FIRST..SECOND))
    else {
        return Err(Failure::new("a coded body is shorter than two records"));
    };
    let mut swapped = sealed.get(..CODED_HEADER).unwrap_or_default().to_vec();
    swapped.extend([second, first].concat());
    swapped.extend(sealed.get(SECOND..).unwrap_or_default());
    for damaged in [
        swapped,
        sealed.get(..FIRST).unwrap_or_default().to_vec(),
        sealed.get(..SECOND).unwrap_or_default().to_vec(),
        sealed
            .get(..sealed.len().saturating_sub(1))
            .unwrap_or_default()
            .to_vec(),
    ] {
        refused(
            crypto.open_coded(&key, &damaged).await,
            &unsealed("IKM"),
            "records swapped or cut opened",
        )?;
    }
    Ok(())
}

async fn a_coding_the_header_cannot_write_is_uncodable<C: PushSealer + KeyAgreement>(
    crypto: &C,
) -> Result<(), Failure> {
    let key = shared("IKM", b"lunarlight-conformance-ikm")?;
    refused(
        crypto.seal_coded(&key, Coding::new(17, b""), VALUE).await,
        &CryptoError::Uncodable,
        "a body was coded in records of 17 bytes",
    )?;
    refused(
        crypto
            .seal_coded(&key, Coding::new(18, &[7; 256]), VALUE)
            .await,
        &CryptoError::Uncodable,
        "a body was coded under a key id of 256 bytes",
    )?;
    let fewest = crypto
        .seal_coded(&key, Coding::new(18, &[7; 255]), VALUE)
        .await?;
    let opened = crypto.open_coded(&key, &fewest).await?;
    ensure(
        opened.expose().as_slice() == VALUE,
        "a body in records of the fewest bytes under the longest key id did not open",
    )
}

#[cfg(test)]
mod tests;
