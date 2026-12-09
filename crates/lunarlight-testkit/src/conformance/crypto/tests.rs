use std::sync::atomic::{AtomicU8, Ordering};

use lunarlight_crypto::{AGREED_LENGTH, BoxPublicKey, PublicKey};

use super::*;
use crate::FakeCrypto;
use crate::testing::finished;

/// One way an implementation of the ports is written wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Flaw {
    /// It signs with a key of another kind than the algorithm takes.
    SignsWithAnyKey,
    /// It refuses such a key as an algorithm it does not carry out.
    RefusesAsUnsupported,
    /// It holds every signature it is asked about.
    HoldsAnything,
    /// It leaves the last byte off a signature.
    SignsShort,
    /// It signs one message another way each time.
    SignsAtRandom,
    /// It opens a value for whatever purpose and data it is asked.
    IgnoresTheSealing,
    /// It seals with the nonce it sealed with before.
    SealsAlike,
    /// It writes a byte after a sealed value.
    SealsLonger,
    /// It opens a sealed value too short to be one as nothing.
    OpensTheCut,
    /// It refuses to open without naming the key.
    NamesNoKey,
    /// It boxes with the key pair it boxed with before.
    BoxesAlike,
    /// It writes a byte after a box.
    BoxesLonger,
    /// It opens a box under whatever key it is asked.
    BoxOpensForAnyKey,
    /// It opens a box too short to be one as nothing.
    BoxOpensTheCut,
    /// It agrees a secret with the other side's half alone.
    AgreesAlone,
    /// It takes a scalar outside the curve as another.
    TakesAnyScalar,
    /// It answers another public half each time.
    HalvesDiffer,
    /// It opens a push message for whatever browser it is asked.
    PushOpensForAnyBrowser,
    /// It pads a push message by a byte more than the padding asked for.
    PadsMore,
    /// It refuses a message too long as one it cannot seal.
    TooLongAsUnsealable,
    /// It opens a push message too short to be one as nothing.
    PushOpensTheCut,
    /// It codes with the salt it coded with before.
    CodesAlike,
    /// It codes in records it cannot write as the fewest it can.
    CodesAnyCoding,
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
}

impl Signer for Flawed {
    async fn sign(
        &self,
        algorithm: Algorithm,
        key: SigningKey<'_>,
        message: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        let mut signed = match self.0.sign(algorithm, key, message).await {
            Err(CryptoError::WrongKey { .. }) if self.is(Flaw::SignsWithAnyKey) => vec![0; 32],
            Err(CryptoError::WrongKey { algorithm, .. }) if self.is(Flaw::RefusesAsUnsupported) => {
                return Err(CryptoError::Unsupported { algorithm });
            }
            signed => signed?,
        };
        if self.is(Flaw::SignsShort) {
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
        match self.0.verify(algorithm, key, message, signature).await {
            Err(CryptoError::WrongKey { algorithm, .. }) if self.is(Flaw::RefusesAsUnsupported) => {
                Err(CryptoError::Unsupported { algorithm })
            }
            Ok(_) if self.is(Flaw::HoldsAnything) => Ok(true),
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
        if self.is(Flaw::SealsAlike) {
            return FakeCrypto::new().seal(key, sealing, plain).await;
        }
        let mut sealed = self.0.seal(key, sealing, plain).await?;
        if self.is(Flaw::SealsLonger) {
            sealed.push(0);
        }
        Ok(sealed)
    }

    async fn open(
        &self,
        key: &SharedKey,
        sealing: Sealing<'_>,
        sealed: &[u8],
    ) -> Result<Secret<Vec<u8>>, CryptoError> {
        if self.is(Flaw::OpensTheCut) && sealed.len() < NONCE_LENGTH + TAG_LENGTH {
            return Ok(Secret::new(vec![]));
        }
        let sealing = if self.is(Flaw::IgnoresTheSealing) {
            super::sealing()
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
        match self.0.open(key, sealing, sealed).await {
            Err(CryptoError::Unsealed { .. }) if self.is(Flaw::NamesNoKey) => {
                Err(CryptoError::Unsealed { name: None })
            }
            opened => opened,
        }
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
        if self.is(Flaw::BoxOpensTheCut) && sealed.len() < BOX_SEAL_BYTES {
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
        self.0.open_box(key, sealed).await
    }

    async fn box_public(&self, key: &BoxPrivateKey) -> Result<BoxPublicKey, CryptoError> {
        self.0.box_public(key).await
    }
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
        } else {
            padding
        };
        match self.0.seal_push(to, plain, padding).await {
            Err(CryptoError::TooLong { .. }) if self.is(Flaw::TooLongAsUnsealable) => {
                Err(CryptoError::Unsealable { name: None })
            }
            sealed => sealed,
        }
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
        if self.is(Flaw::PushOpensForAnyBrowser) {
            let receiver = agreement_key("RECEIVER", RECEIVER).unwrap();
            return self.0.open_push(&receiver, auth, sealed).await;
        }
        self.0.open_push(key, auth, sealed).await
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
        match self.0.open_coded(key, sealed).await {
            Err(_) if self.is(Flaw::OpensAnything) => Ok(Secret::new(vec![])),
            opened => opened,
        }
    }
}

/// The names of the cases every suite fails for `flawed`.
fn failed(flawed: &Flawed) -> Vec<String> {
    [
        finished(signing_conformance().run(flawed)),
        finished(sealer_conformance().run(flawed)),
        finished(box_sealer_conformance().run(flawed)),
        finished(key_agreement_conformance().run(flawed)),
        finished(push_sealer_conformance().run(flawed)),
    ]
    .into_iter()
    .filter_map(Result::err)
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

const WRONG_KEY: &str = "a key of another kind than the algorithm takes is a wrong key";
const CHANGED_VALUE: &str = "a changed or cut sealed value does not open";
const CHANGED_BOX: &str = "a changed or cut box does not open";

/// Each flaw, and the cases it fails.
const EXPECTED: &[(Flaw, &[&str])] = &[
    (Flaw::SignsWithAnyKey, &[WRONG_KEY]),
    (Flaw::RefusesAsUnsupported, &[WRONG_KEY]),
    (
        Flaw::HoldsAnything,
        &[
            "a signature by a shared key holds for its message and its key alone",
            "a signature by a private key holds under its public half alone",
            "a signature that cannot be read does not hold",
        ],
    ),
    (
        Flaw::SignsShort,
        &["a signature is as long as its algorithm writes it"],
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
        Flaw::SealsAlike,
        &["a value sealed twice is sealed two ways"],
    ),
    (
        Flaw::SealsLonger,
        &[
            "a sealed value is a nonce the value and a tag",
            CHANGED_VALUE,
        ],
    ),
    (Flaw::OpensTheCut, &[CHANGED_VALUE]),
    (
        Flaw::NamesNoKey,
        &[
            "a sealed value does not open under another key purpose or data",
            CHANGED_VALUE,
        ],
    ),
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
        Flaw::PushOpensTheCut,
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
    (Flaw::CodesShort, &["records swapped or cut do not open"]),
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
