use std::sync::atomic::{AtomicU8, Ordering};

use lunarlight_crypto::{
    AGREED_LENGTH, AGREEMENT_PUBLIC_LENGTH, Algorithm, BOX_SEAL_BYTES, BoxPrivateKey, BoxPublicKey,
    PrivateKey, PublicKey, SigningKey, VerifyingKey,
};

use super::boxed::box_key;
use super::*;
use crate::FakeCrypto;
use crate::conformance::Failures;
use crate::testing::finished;

/// One way an implementation of the ports is written wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Flaw {
    /// It signs with a key of another kind than the algorithm takes.
    SignsWithAnyKey,
    /// It refuses such a key as an algorithm it does not carry out.
    RefusesAsUnsupported,
    /// It refuses a key of another kind without naming it.
    NamesNoWrongKey,
    /// It signs under ECDSA with a private key of any kind.
    SignsUnderEcdsaWithAnyKey,
    /// It answers a check under a key of another kind as a signature that
    /// does not hold.
    ChecksWithAnyKey,
    /// It holds every signature it is asked about.
    HoldsAnything,
    /// It checks a signature by a shared key under a key of its own.
    HoldsUnderAnyKey,
    /// It holds a signature with its first or its last byte changed.
    HoldsAnEndChanged,
    /// It holds a signature by a public key too short to be one.
    HoldsUnreadable,
    /// It leaves the last byte off a signature.
    SignsShort,
    /// It leaves the last byte off a signature by a private key.
    SignsPrivateShort,
    /// It leaves the last byte off a signature on P-384.
    SignsWideShort,
    /// It leaves out RSA over SHA-256, which every one is asked for.
    LeavesOutRs256,
    /// It leaves out each algorithm an implementation may, as it may.
    LeavesOutWhatItMay,
    /// It signs one message another way each time.
    SignsAtRandom,
    /// It signs over SHA-1, which is only ever checked.
    SignsOverSha1,
    /// It opens a value for whatever purpose and data it is asked.
    IgnoresTheSealing,
    /// It seals and opens with one cipher whichever it is asked for.
    IgnoresTheCipher,
    /// It seals with the nonce it sealed with before.
    SealsAlike,
    /// It seals each value with one salt, and a nonce of its own.
    SaltsAlike,
    /// It writes a byte after a sealed value.
    SealsLonger,
    /// It writes the value as it is between the salt and the nonce, and
    /// the tag.
    SealsInTheClear,
    /// It opens a sealed value with a byte after it.
    OpensLonger,
    /// It opens a sealed value a byte too short to be one as nothing.
    OpensTheCut,
    /// It refuses to open without naming the key.
    NamesNoKey,
    /// It opens a value of the earlier form without being asked for one.
    OpensTheEarlier,
    /// It opens a value of today's form as one of the earlier.
    OpensEitherAsEarlier,
    /// It opens a value of the earlier form too short to be one as nothing.
    OpensTheCutEarlier,
    /// It boxes with the key pair it boxed with before.
    BoxesAlike,
    /// It writes a byte after a box.
    BoxesLonger,
    /// It opens a box under whatever key it is asked.
    BoxOpensForAnyKey,
    /// It opens a box too short to be one as nothing, where the box is not
    /// empty: it asks a box for bytes, not for the seal's length.
    BoxOpensTheCut,
    /// It opens a box with a byte after its value.
    BoxOpensLonger,
    /// It agrees a secret with the other side's half alone.
    AgreesAlone,
    /// It takes a scalar outside the curve as another.
    TakesAnyScalar,
    /// It answers another public half each time.
    HalvesDiffer,
    /// It answers one public half for every key.
    OneHalf,
    /// It opens a push message for whatever browser it is asked.
    PushOpensForAnyBrowser,
    /// It opens a push message under whatever auth secret it is asked.
    PushOpensUnderAnyAuth,
    /// It opens a push message with a byte after it.
    PushOpensLonger,
    /// It writes a byte after a push message.
    PushSealsLonger,
    /// It writes another record size in a push message's header.
    NamesAnotherRecordSize,
    /// It writes a key id that is no public key in a push message's header.
    PushNamesNoKey,
    /// It pads a push message by a byte more than the padding asked for.
    PadsMore,
    /// It pads a push message only as far as the most a push holds.
    PadsWhatFits,
    /// It adds the padding to the message's length with wrapping, so a
    /// padding past every length is none.
    WrapsPadding,
    /// It refuses a message too long as one it cannot seal.
    TooLongAsUnsealable,
    /// It opens a push message too short to be one as nothing.
    PushOpensTheCut,
    /// It reads a push message's key id at the length of a public half,
    /// whatever length its header says.
    PushReadsAnyKeyIdLength,
    /// It codes with the salt it coded with before.
    CodesAlike,
    /// It codes in records it cannot write as the fewest it can.
    CodesAnyCoding,
    /// It codes under the first 255 bytes of a longer key id.
    CodesLongKeyIds,
    /// It codes under no key id whatever it is asked.
    CodesUnderNoKeyId,
    /// It opens a coded body with a byte after it.
    CodedOpensLonger,
    /// It opens a coded body whose first two records are in each other's
    /// place.
    OpensRecordsInAnyOrder,
    /// It leaves all but the first bytes off a coded body.
    CodesShort,
    /// It opens what it cannot open as nothing.
    OpensAnything,
}

/// The fake with one flaw.
struct Flawed(FakeCrypto, Flaw, AtomicU8);

impl Flawed {
    fn new(flaw: Flaw) -> Self {
        Self(FakeCrypto::new(), flaw, AtomicU8::new(0))
    }

    fn is(&self, flaw: Flaw) -> bool {
        self.1 == flaw
    }

    /// A number that is one more each time it is asked.
    fn counted(&self) -> u8 {
        self.2.fetch_add(1, Ordering::Relaxed).wrapping_add(1)
    }

    /// Refuses `algorithm` where it leaves it out.
    fn carries_out(&self, algorithm: Algorithm) -> Result<(), CryptoError> {
        let out = match self.1 {
            Flaw::LeavesOutRs256 => algorithm == Algorithm::RsaPkcs1Sha256,
            Flaw::LeavesOutWhatItMay => matches!(
                algorithm,
                Algorithm::RsaPkcs1Sha384
                    | Algorithm::RsaPkcs1Sha512
                    | Algorithm::RsaPssSha384
                    | Algorithm::RsaPssSha512
                    | Algorithm::EcdsaP384Sha256
                    | Algorithm::EcdsaP384Sha384
            ),
            _ => false,
        };
        if out {
            return Err(CryptoError::Unsupported { algorithm });
        }
        Ok(())
    }
}

impl Signer for Flawed {
    async fn sign(
        &self,
        algorithm: Algorithm,
        key: SigningKey<'_>,
        message: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        self.carries_out(algorithm)?;
        let mut signed = match self.0.sign(algorithm, key, message).await {
            Err(CryptoError::WrongKey { .. }) if self.is(Flaw::SignsWithAnyKey) => vec![0; 32],
            Err(CryptoError::WrongKey { algorithm, .. }) if self.is(Flaw::RefusesAsUnsupported) => {
                return Err(CryptoError::Unsupported { algorithm });
            }
            Err(CryptoError::WrongKey { algorithm, .. }) if self.is(Flaw::NamesNoWrongKey) => {
                return Err(CryptoError::WrongKey {
                    algorithm,
                    name: None,
                });
            }
            Err(CryptoError::WrongKey {
                algorithm: Algorithm::EcdsaP256Sha256,
                ..
            }) if self.is(Flaw::SignsUnderEcdsaWithAnyKey) => vec![0; 64],
            Err(CryptoError::Unsupported {
                algorithm: Algorithm::RsaPkcs1Sha1,
            }) if self.is(Flaw::SignsOverSha1) => vec![0; 256],
            signed => signed?,
        };
        if self.is(Flaw::SignsShort)
            || (self.is(Flaw::SignsPrivateShort) && matches!(key, SigningKey::Private(_)))
            || (self.is(Flaw::SignsWideShort) && signed.len() == 96)
        {
            signed.pop();
        }
        if self.is(Flaw::SignsAtRandom) {
            signed[0] ^= self.counted();
        }
        Ok(signed)
    }

    async fn public(&self, key: &PrivateKey) -> Result<PublicKey, CryptoError> {
        self.0.public(key).await
    }
}

impl Verifier for Flawed {
    async fn verify(
        &self,
        algorithm: Algorithm,
        key: VerifyingKey<'_>,
        message: &[u8],
        signature: &[u8],
    ) -> Result<bool, CryptoError> {
        self.carries_out(algorithm)?;
        let own = shared("HMAC_KEY", b"lunarlight-conformance-key").unwrap();
        let key = match key {
            VerifyingKey::Shared(_) if self.is(Flaw::HoldsUnderAnyKey) => {
                VerifyingKey::Shared(&own)
            }
            VerifyingKey::Public(_) if self.is(Flaw::HoldsUnreadable) && signature.len() < 2 => {
                return Ok(true);
            }
            key => key,
        };
        match self.0.verify(algorithm, key, message, signature).await {
            Err(CryptoError::WrongKey { algorithm, .. }) if self.is(Flaw::RefusesAsUnsupported) => {
                Err(CryptoError::Unsupported { algorithm })
            }
            Err(CryptoError::WrongKey { .. }) if self.is(Flaw::ChecksWithAnyKey) => Ok(false),
            Ok(_) if self.is(Flaw::HoldsAnything) => Ok(true),
            Ok(false) if self.is(Flaw::HoldsAnEndChanged) => {
                let last = signature.len().saturating_sub(1);
                let first = changed(signature, 0);
                let end = changed(signature, last);
                Ok(self.0.verify(algorithm, key, message, &first).await?
                    || self.0.verify(algorithm, key, message, &end).await?)
            }
            verified => verified,
        }
    }
}

impl Sealer for Flawed {
    async fn seal(
        &self,
        key: &SharedKey,
        sealing: Sealing<'_>,
        plain: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        let sealing = if self.is(Flaw::IgnoresTheCipher) {
            sealing.with_cipher(Cipher::Aes256Gcm)
        } else {
            sealing
        };
        if self.is(Flaw::SealsAlike) {
            return FakeCrypto::new().seal(key, sealing, plain).await;
        }
        let mut sealed = self.0.seal(key, sealing, plain).await?;
        if self.is(Flaw::SealsLonger) {
            sealed.push(0);
        }
        let drawn = sum(&[SEALED_SALT_LENGTH, NONCE_LENGTH]);
        if self.is(Flaw::SealsInTheClear) {
            sealed[drawn..sum(&[drawn, plain.len()])].copy_from_slice(plain);
        }
        if self.is(Flaw::SaltsAlike) {
            sealed[..SEALED_SALT_LENGTH].fill(0);
        }
        Ok(sealed)
    }

    async fn open(
        &self,
        key: &SharedKey,
        sealing: Sealing<'_>,
        sealed: &[u8],
    ) -> Result<Secret<Vec<u8>>, CryptoError> {
        let cut = SEALED_SALT_LENGTH + NONCE_LENGTH + TAG_LENGTH - 1;
        if self.is(Flaw::OpensTheCut) && sealed.len() == cut {
            return Ok(Secret::new(vec![]));
        }
        if self.is(Flaw::OpensTheEarlier) && EARLIER.iter().any(|(_, one)| one == sealed) {
            return Ok(Secret::new(b"ghs_minted".to_vec()));
        }
        let sealing = if self.is(Flaw::IgnoresTheSealing) {
            super::sealing(sealing.cipher)
        } else if self.is(Flaw::IgnoresTheCipher) {
            sealing.with_cipher(Cipher::Aes256Gcm)
        } else {
            sealing
        };
        let sealed = if self.is(Flaw::SealsLonger) {
            sealed
                .get(..sealed.len().saturating_sub(1))
                .unwrap_or_default()
        } else {
            sealed
        };
        let opened = match self.0.open(key, sealing, sealed).await {
            Err(CryptoError::Unsealed { .. }) if self.is(Flaw::NamesNoKey) => {
                Err(CryptoError::Unsealed { name: None })
            }
            opened => opened,
        };
        longer(opened, self.is(Flaw::OpensLonger))
    }

    async fn open_earlier(
        &self,
        key: &SharedKey,
        sealing: Sealing<'_>,
        sealed: &[u8],
    ) -> Result<Secret<Vec<u8>>, CryptoError> {
        if self.is(Flaw::OpensEitherAsEarlier) {
            return self.0.open(key, sealing, sealed).await;
        }
        if self.is(Flaw::OpensTheCutEarlier) && sealed.len() < NONCE_LENGTH + TAG_LENGTH {
            return Ok(Secret::new(vec![]));
        }
        self.0.open_earlier(key, sealing, sealed).await
    }
}

impl BoxSealer for Flawed {
    async fn seal_box(&self, to: &BoxPublicKey, plain: &[u8]) -> Result<Vec<u8>, CryptoError> {
        if self.is(Flaw::BoxesAlike) {
            return FakeCrypto::new().seal_box(to, plain).await;
        }
        let mut sealed = self.0.seal_box(to, plain).await?;
        if self.is(Flaw::BoxesLonger) {
            sealed.push(0);
        }
        Ok(sealed)
    }

    async fn open_box(
        &self,
        key: &BoxPrivateKey,
        sealed: &[u8],
    ) -> Result<Secret<Vec<u8>>, CryptoError> {
        if self.is(Flaw::BoxOpensTheCut) && !sealed.is_empty() && sealed.len() < BOX_SEAL_BYTES {
            return Ok(Secret::new(vec![]));
        }
        if self.is(Flaw::BoxOpensForAnyKey) {
            return self
                .0
                .open_box(&box_key("BOX_KEY", 7).unwrap(), sealed)
                .await;
        }
        let sealed = if self.is(Flaw::BoxesLonger) {
            sealed
                .get(..sealed.len().saturating_sub(1))
                .unwrap_or_default()
        } else {
            sealed
        };
        longer(
            self.0.open_box(key, sealed).await,
            self.is(Flaw::BoxOpensLonger),
        )
    }

    async fn box_public(&self, key: &BoxPrivateKey) -> Result<BoxPublicKey, CryptoError> {
        self.0.box_public(key).await
    }
}

/// `opened` with a byte after it where `longer` says so.
fn longer(
    opened: Result<Secret<Vec<u8>>, CryptoError>,
    longer: bool,
) -> Result<Secret<Vec<u8>>, CryptoError> {
    let mut opened = opened?;
    if longer {
        let mut bytes = opened.expose().clone();
        bytes.push(0);
        opened = Secret::new(bytes);
    }
    Ok(opened)
}

impl Flawed {
    /// `key`, or a key of the curve in its place where the flaw takes any.
    async fn taken(&self, key: &AgreementPrivateKey) -> AgreementPrivateKey {
        if self.is(Flaw::TakesAnyScalar) && self.0.agreement_public(key).await.is_err() {
            return scalar_key([1; 32]).unwrap();
        }
        key.clone()
    }
}

impl KeyAgreement for Flawed {
    async fn agree(
        &self,
        key: &AgreementPrivateKey,
        with: &AgreementPublicKey,
    ) -> Result<Secret<[u8; AGREED_LENGTH]>, CryptoError> {
        if self.is(Flaw::AgreesAlone) {
            return self.0.agree(&scalar_key([2; 32]).unwrap(), with).await;
        }
        self.0.agree(&self.taken(key).await, with).await
    }

    async fn agreement_public(
        &self,
        key: &AgreementPrivateKey,
    ) -> Result<AgreementPublicKey, CryptoError> {
        if self.is(Flaw::HalvesDiffer) {
            return self
                .0
                .agreement_public(&scalar_key([self.counted(); 32]).unwrap())
                .await;
        }
        if self.is(Flaw::OneHalf) {
            return self.0.agreement_public(&scalar_key([1; 32]).unwrap()).await;
        }
        self.0.agreement_public(&self.taken(key).await).await
    }
}

impl PushSealer for Flawed {
    async fn seal_push(
        &self,
        to: &Subscription,
        plain: &[u8],
        padding: usize,
    ) -> Result<Vec<u8>, CryptoError> {
        let padding = if self.is(Flaw::PadsMore) && padding > 0 {
            padding.saturating_add(1)
        } else if self.is(Flaw::PadsWhatFits) && plain.len() <= MOST_PUSH_BYTES {
            padding.min(MOST_PUSH_BYTES.saturating_sub(plain.len()))
        } else if self.is(Flaw::WrapsPadding) && plain.len().checked_add(padding).is_none() {
            0
        } else {
            padding
        };
        let mut sealed = match self.0.seal_push(to, plain, padding).await {
            Err(CryptoError::TooLong { .. }) if self.is(Flaw::TooLongAsUnsealable) => {
                return Err(CryptoError::Unsealable { name: None });
            }
            sealed => sealed?,
        };
        if self.is(Flaw::PushSealsLonger) {
            sealed.push(0);
        }
        if self.is(Flaw::NamesAnotherRecordSize) {
            sealed[SALT_LENGTH..SALT_LENGTH + 4].copy_from_slice(&4095_u32.to_be_bytes());
        }
        if self.is(Flaw::PushNamesNoKey) {
            sealed[SALT_LENGTH + 5..SALT_LENGTH + 5 + AGREEMENT_PUBLIC_LENGTH].fill(0);
        }
        Ok(sealed)
    }

    async fn open_push(
        &self,
        key: &AgreementPrivateKey,
        auth: &AuthSecret,
        sealed: &[u8],
    ) -> Result<Secret<Vec<u8>>, CryptoError> {
        if self.is(Flaw::PushOpensTheCut) && sealed.is_empty() {
            return Ok(Secret::new(vec![]));
        }
        if self.is(Flaw::PushReadsAnyKeyIdLength) && sealed.len() > SALT_LENGTH + 4 {
            let mut read = sealed.to_vec();
            read[SALT_LENGTH + 4] = u8::try_from(AGREEMENT_PUBLIC_LENGTH).unwrap();
            return self.0.open_push(key, auth, &read).await;
        }
        if self.is(Flaw::PushOpensForAnyBrowser) {
            let receiver = agreement_key("RECEIVER", RECEIVER).unwrap();
            return self.0.open_push(&receiver, auth, sealed).await;
        }
        if self.is(Flaw::PushOpensUnderAnyAuth) {
            return self
                .0
                .open_push(key, &super::auth(7).unwrap(), sealed)
                .await;
        }
        longer(
            self.0.open_push(key, auth, sealed).await,
            self.is(Flaw::PushOpensLonger),
        )
    }

    async fn seal_coded(
        &self,
        key: &SharedKey,
        coding: Coding<'_>,
        plain: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        if self.is(Flaw::CodesAlike) {
            return FakeCrypto::new().seal_coded(key, coding, plain).await;
        }
        let coding = if self.is(Flaw::CodesAnyCoding) {
            let key_id = coding.key_id.get(..255).unwrap_or(coding.key_id);
            Coding::new(coding.record_size.max(18), key_id)
        } else if self.is(Flaw::CodesLongKeyIds) {
            let key_id = coding.key_id.get(..255).unwrap_or(coding.key_id);
            Coding::new(coding.record_size, key_id)
        } else if self.is(Flaw::CodesUnderNoKeyId) {
            Coding::new(coding.record_size, b"")
        } else {
            coding
        };
        let mut sealed = self.0.seal_coded(key, coding, plain).await?;
        if self.is(Flaw::CodesShort) {
            sealed.truncate(30);
        }
        Ok(sealed)
    }

    async fn open_coded(
        &self,
        key: &SharedKey,
        sealed: &[u8],
    ) -> Result<Secret<Vec<u8>>, CryptoError> {
        let opened = self.0.open_coded(key, sealed).await;
        if self.is(Flaw::OpensRecordsInAnyOrder)
            && opened.is_err()
            && let Some(back) = swapped(sealed)
        {
            return self.0.open_coded(key, &back).await;
        }
        match opened {
            Err(_) if self.is(Flaw::OpensAnything) => Ok(Secret::new(vec![])),
            opened => longer(opened, self.is(Flaw::CodedOpensLonger)),
        }
    }
}

/// `sealed`, a coded body, with its first two records in each other's
/// place, where it holds two: its header read as RFC 8188 writes it, and
/// not as the suite counts it.
fn swapped(sealed: &[u8]) -> Option<Vec<u8>> {
    let size: [u8; 4] = sealed.get(SALT_LENGTH..SALT_LENGTH + 4)?.try_into().ok()?;
    let size = usize::try_from(u32::from_be_bytes(size)).ok()?;
    let header = SALT_LENGTH + 5 + usize::from(*sealed.get(SALT_LENGTH + 4)?);
    let middle = header.checked_add(size)?;
    let end = middle.checked_add(size)?;
    let first = sealed.get(header..middle)?;
    let second = sealed.get(middle..end)?;
    let rest = sealed.get(end..)?;
    Some([sealed.get(..header)?, second, first, rest].concat())
}

/// What every suite fails for `flawed`.
fn failures(flawed: &Flawed) -> Vec<Failures> {
    [
        finished(signing_conformance().run(flawed)),
        finished(sealer_conformance().run(flawed)),
        finished(box_sealer_conformance().run(flawed)),
        finished(key_agreement_conformance().run(flawed)),
        finished(push_sealer_conformance().run(flawed)),
    ]
    .into_iter()
    .filter_map(Result::err)
    .collect()
}

/// The names of the cases every suite fails for `flawed`.
fn failed(flawed: &Flawed) -> Vec<String> {
    failures(flawed)
        .iter()
        .flat_map(|failures| failures.cases().map(str::to_owned).collect::<Vec<_>>())
        .collect()
}

/// The fake passes again and again, so a second run over what a first
/// counted passes as well.
#[test]
fn the_fake_passes_every_suite_again_and_again() {
    let crypto = FakeCrypto::new();
    for _ in 0..2 {
        assert_eq!(finished(signing_conformance().run(&crypto)), Ok(()));
        assert_eq!(finished(sealer_conformance().run(&crypto)), Ok(()));
        assert_eq!(finished(box_sealer_conformance().run(&crypto)), Ok(()));
        assert_eq!(finished(key_agreement_conformance().run(&crypto)), Ok(()));
        assert_eq!(finished(push_sealer_conformance().run(&crypto)), Ok(()));
    }
}

/// What the port lets an implementation leave out is no fault of it.
#[test]
fn an_implementation_passes_without_the_algorithms_it_may_leave_out() {
    let crypto = Flawed::new(Flaw::LeavesOutWhatItMay);
    assert_eq!(finished(signing_conformance().run(&crypto)), Ok(()));
}

const WRONG_KEY: &str = "a key of another kind than the algorithm takes is a wrong key";
const OTHER_FORM: &str = "a value of one form does not open as one of the other";
const CHANGED_VALUE: &str = "a changed or cut sealed value does not open";
const CHANGED_BOX: &str = "a changed or cut box does not open";

/// Each flaw, and the cases it fails.
const EXPECTED: &[(Flaw, &[&str])] = &[
    (Flaw::SignsWithAnyKey, &[WRONG_KEY]),
    (Flaw::RefusesAsUnsupported, &[WRONG_KEY]),
    (Flaw::NamesNoWrongKey, &[WRONG_KEY]),
    (Flaw::SignsUnderEcdsaWithAnyKey, &[WRONG_KEY]),
    (Flaw::ChecksWithAnyKey, &[WRONG_KEY]),
    (
        Flaw::HoldsAnything,
        &[
            "a signature by a shared key holds for its message and its key alone",
            "a signature by a private key holds under its public half alone",
            "a signature that cannot be read does not hold",
        ],
    ),
    (
        Flaw::HoldsUnderAnyKey,
        &["a signature by a shared key holds for its message and its key alone"],
    ),
    (
        Flaw::HoldsAnEndChanged,
        &[
            "a signature by a shared key holds for its message and its key alone",
            "a signature by a private key holds under its public half alone",
        ],
    ),
    (
        Flaw::HoldsUnreadable,
        &["a signature that cannot be read does not hold"],
    ),
    (
        Flaw::SignsOverSha1,
        &["an algorithm that is checked and never made is not signed with"],
    ),
    (
        Flaw::SignsShort,
        &["a signature is as long as its algorithm writes it"],
    ),
    (
        Flaw::SignsPrivateShort,
        &["a signature is as long as its algorithm writes it"],
    ),
    (
        Flaw::SignsWideShort,
        &[
            "a signature by a private key holds under its public half alone",
            "a signature is as long as its algorithm writes it",
        ],
    ),
    (
        Flaw::LeavesOutRs256,
        &[
            "a signature by a private key holds under its public half alone",
            "a signature is as long as its algorithm writes it",
            "a signature that cannot be read does not hold",
        ],
    ),
    (
        Flaw::SignsAtRandom,
        &["a signature that draws nothing is the same each time"],
    ),
    (
        Flaw::IgnoresTheSealing,
        &["a sealed value does not open under another key purpose or data"],
    ),
    (
        Flaw::IgnoresTheCipher,
        &["a value sealed with one cipher does not open with the other"],
    ),
    (
        Flaw::SealsAlike,
        &["a value sealed twice is sealed two ways"],
    ),
    (
        Flaw::SaltsAlike,
        &[
            "a sealed value opens under its key for its purpose and its data",
            "a value sealed twice is sealed two ways",
        ],
    ),
    (
        Flaw::SealsLonger,
        &[
            "a sealed value is a salt a nonce the value and a tag",
            CHANGED_VALUE,
        ],
    ),
    (
        Flaw::SealsInTheClear,
        &["a sealed value is a salt a nonce the value and a tag"],
    ),
    (
        Flaw::OpensLonger,
        &["a sealed value opens under its key for its purpose and its data"],
    ),
    (Flaw::OpensTheCut, &[CHANGED_VALUE]),
    (
        Flaw::NamesNoKey,
        &[
            "a sealed value does not open under another key purpose or data",
            CHANGED_VALUE,
        ],
    ),
    (Flaw::OpensTheEarlier, &[OTHER_FORM]),
    (Flaw::OpensEitherAsEarlier, &[OTHER_FORM]),
    (Flaw::OpensTheCutEarlier, &[OTHER_FORM]),
    (Flaw::BoxesAlike, &["a value boxed twice is boxed two ways"]),
    (
        Flaw::BoxesLonger,
        &[
            "a box is longer than its value by what seals it",
            CHANGED_BOX,
        ],
    ),
    (
        Flaw::BoxOpensForAnyKey,
        &["a box does not open under another key"],
    ),
    (Flaw::BoxOpensTheCut, &[CHANGED_BOX]),
    (
        Flaw::BoxOpensLonger,
        &["a box opens under the key it was sealed for"],
    ),
    (
        Flaw::AgreesAlone,
        &[
            "two keys agree one secret whichever side asks",
            "another key agrees another secret",
        ],
    ),
    (
        Flaw::TakesAnyScalar,
        &["a scalar that is zero or not below the order is refused"],
    ),
    (Flaw::HalvesDiffer, &["a public half is the same each time"]),
    (
        Flaw::OneHalf,
        &["two keys agree one secret whichever side asks"],
    ),
    (
        Flaw::PushOpensUnderAnyAuth,
        &["a push message opens for its browser alone"],
    ),
    (
        Flaw::PushOpensLonger,
        &["a push message opens for its browser alone"],
    ),
    (
        Flaw::PushSealsLonger,
        &["a push message is one record under a header that names its key"],
    ),
    (
        Flaw::NamesAnotherRecordSize,
        &["a push message is one record under a header that names its key"],
    ),
    (
        Flaw::PushNamesNoKey,
        &["a push message is one record under a header that names its key"],
    ),
    (
        Flaw::PushOpensForAnyBrowser,
        &["a push message opens for its browser alone"],
    ),
    (
        Flaw::PadsMore,
        &["a push message is padded as asked and opens without its padding"],
    ),
    (
        Flaw::TooLongAsUnsealable,
        &["a message past the most a push holds is too long"],
    ),
    (
        Flaw::PadsWhatFits,
        &["a message past the most a push holds is too long"],
    ),
    (
        Flaw::WrapsPadding,
        &["a message past the most a push holds is too long"],
    ),
    (
        Flaw::PushOpensTheCut,
        &["a changed or cut push message does not open"],
    ),
    (
        Flaw::PushReadsAnyKeyIdLength,
        &["a changed or cut push message does not open"],
    ),
    (
        Flaw::CodesAlike,
        &["a body is coded under a header of its salt record size and key id"],
    ),
    (
        Flaw::CodesAnyCoding,
        &["a coding the header cannot write is uncodable"],
    ),
    (
        Flaw::CodesLongKeyIds,
        &["a coding the header cannot write is uncodable"],
    ),
    (
        Flaw::CodesUnderNoKeyId,
        &["a body is coded under a header of its salt record size and key id"],
    ),
    (
        Flaw::CodedOpensLonger,
        &["a coded body opens under its keying material alone"],
    ),
    (Flaw::CodesShort, &["records swapped or cut do not open"]),
    (
        Flaw::OpensRecordsInAnyOrder,
        &["records swapped or cut do not open"],
    ),
    (
        Flaw::OpensAnything,
        &[
            "a coded body opens under its keying material alone",
            "records swapped or cut do not open",
        ],
    ),
];

#[test]
fn each_flaw_fails_the_case_that_is_about_it() {
    for &(flaw, fails) in EXPECTED {
        let failed = failed(&Flawed::new(flaw));
        for case in fails {
            assert!(
                failed.iter().any(|failed| failed == case),
                "{flaw:?} did not fail \"{case}\": {failed:?}"
            );
        }
    }
}

/// Where a case checks several things, the flaws that pass the first
/// checks of their case, and what each case says it found.
const SAID: &[(Flaw, &str)] = &[
    (Flaw::NamesNoWrongKey, "a shared key signed under Ed25519"),
    (
        Flaw::SignsUnderEcdsaWithAnyKey,
        "an RSA key signed under ECDSA",
    ),
    (
        Flaw::ChecksWithAnyKey,
        "a shared key checked a signature under RSA",
    ),
    (
        Flaw::HoldsUnderAnyKey,
        "a signature holds under another key",
    ),
    (Flaw::HoldsAnEndChanged, "a changed signature holds"),
    (
        Flaw::HoldsUnreadable,
        "a signature that cannot be read holds",
    ),
    (Flaw::SignsPrivateShort, "a signature is of another length"),
    (Flaw::SealsInTheClear, "a sealed value shows the value"),
    (Flaw::OpensLonger, "a sealed value opened as another"),
    (
        Flaw::OpensTheEarlier,
        "a value of the earlier form opened without being asked for",
    ),
    (
        Flaw::OpensTheCutEarlier,
        "what is not of the earlier form opened as one that is",
    ),
    (Flaw::BoxOpensLonger, "a box opened as another value"),
    (Flaw::OneHalf, "two keys have one public half"),
    (
        Flaw::PushOpensUnderAnyAuth,
        "a push message opened under another auth secret",
    ),
    (Flaw::PushOpensLonger, "a push message opened as another"),
    (
        Flaw::PushSealsLonger,
        "a push message is not one record of the message, its delimiter and its tag",
    ),
    (
        Flaw::NamesAnotherRecordSize,
        "a push message's header names another record size",
    ),
    (
        Flaw::PushNamesNoKey,
        "a push message's key id is not the public half of a key made for it",
    ),
    (
        Flaw::PadsWhatFits,
        "a message padded past the most a push holds was sealed",
    ),
    (
        Flaw::WrapsPadding,
        "a message padded past every length was sealed",
    ),
    (
        Flaw::CodesLongKeyIds,
        "a body was coded under a key id of 256 bytes",
    ),
    (
        Flaw::CodesUnderNoKeyId,
        "a coded body's header is not its record size and its key id",
    ),
    (Flaw::CodedOpensLonger, "a coded body opened as another"),
];

#[test]
fn a_flaw_past_the_first_checks_of_its_case_fails_the_check_about_it() {
    for &(flaw, said) in SAID {
        let failures: Vec<String> = failures(&Flawed::new(flaw))
            .iter()
            .map(ToString::to_string)
            .collect();
        assert!(
            failures.iter().any(|failures| failures.contains(said)),
            "{flaw:?} did not say \"{said}\": {failures:?}"
        );
    }
}

/// A failure says why, so a reader of a run need not open the suite.
#[test]
fn a_refusal_of_another_kind_says_what_it_was() {
    let failures = finished(signing_conformance().run(&Flawed::new(Flaw::RefusesAsUnsupported)))
        .unwrap_err()
        .to_string();
    assert!(
        failures.contains("a private key signed under HMAC: it was refused as no signature of HS256 is made or checked here"),
        "{failures}"
    );
}
