//! Signing and checking through the ports, by a library, with keys RFC
//! 7515 and RFC 8037 publish.

use std::error::Error as _;

use lunarlight_crypto::Curve;
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_http::Headers;
use lunarlight_testkit::{FakeRandom, StoppedClock};

use super::*;
use crate::cavage::tests::{DATE_SENT, DIGEST_SENT, request};
use crate::cavage::{AlgorithmName, Bounds, Demands, Presented};
use crate::testing::{ec, ed25519, now, rsa, shared};

const COVERED: [&str; 4] = ["(request-target)", "host", "date", "digest"];

fn unsigned() -> Headers {
    Headers::received([
        ("Host", "inbox.example"),
        ("Date", DATE_SENT),
        ("Digest", DIGEST_SENT),
    ])
}

/// The request with the header `input` signs it with.
fn signed(
    input: &Input,
    algorithm: Algorithm,
    key: SigningKey<'_>,
) -> Result<Headers, SignatureError> {
    let mut headers = unsigned();
    let header = now(input.sign(
        &RustCrypto::new(FakeRandom::seeded(7)),
        algorithm,
        key,
        &request(&headers),
    ))?;
    headers.add("Signature", header.as_str().into());
    Ok(headers)
}

/// The signature `headers` carry as it meets demands of nothing but when
/// it was signed, at the time the request was sent.
fn met<'p>(presented: &'p Presented, headers: &Headers) -> Met<'p> {
    let sent = StoppedClock::at("2027-01-15T08:00:00Z".parse().unwrap());
    presented
        .meets(&Demands::new(&[]), &request(headers), &sent)
        .unwrap()
}

fn verified(
    headers: &Headers,
    algorithm: Algorithm,
    key: VerifyingKey<'_>,
) -> Result<(), SignatureError> {
    let presented = Presented::find(headers, Bounds::new()).unwrap();
    now(met(&presented, headers).verify(
        &RustCrypto::new(FakeRandom::seeded(7)),
        algorithm,
        key,
        &request(headers),
    ))
}

#[test]
fn an_rsa_key_signs_as_rsa_sha256_says_and_the_signature_holds() {
    let key = rsa();
    let input =
        Input::new("https://a.example/key", COVERED).with_algorithm(AlgorithmName::RsaSha256);
    let headers = signed(&input, Algorithm::RsaPkcs1Sha256, key.signing().unwrap()).unwrap();
    // RSASSA-PKCS1-v1_5 signs the same bytes the same way every time: this
    // is the signature OpenSSL makes of the signing string with the key.
    assert_eq!(
        headers.get("signature").unwrap().expose().as_str(),
        r#"keyId="https://a.example/key",algorithm="rsa-sha256",headers="(request-target) host date digest",signature="K45iuZpXBU5jVsYgbvYhFctZ4x1z9UCp+zKmbZIK3AL0i9RQ84MaC4Z8yW1lBQV2HMnVEa7K2VaAosQIJBIIMzeTcs62H7gt98PEJycCkt+wXIMMNRDr9ByNmQGv3LJXand8M/cIJwqoEWqWtTMy3uMjora574Ue4qROhN0zmXqEljkSg2dpiCRawPwmhHk3Jv2FEn8aUbnGKui1Dv6DRTPo3hh/2f3DSBerNlhFMAUt/xszvcPgi5iUmbOG27wkghLzM87cwkppJBFigcFY5jj60cwy5s8GbSE/BS8MSTzS/xCaHFPvg4im6yyXjrEoBU1Qo+eRZcqTX5ISRDuJsA==""#
    );
    assert_eq!(
        verified(&headers, Algorithm::RsaPkcs1Sha256, key.verifying()),
        Ok(())
    );
    let mut changed = headers.clone();
    changed.set("Digest", "SHA-256=AAAA".into());
    assert_eq!(
        verified(&changed, Algorithm::RsaPkcs1Sha256, key.verifying()),
        Err(SignatureError::Forged)
    );
}

#[test]
fn hs2019_and_no_name_leave_the_algorithm_to_the_key() {
    let rsa = rsa();
    let ed = ed25519();
    let shared = shared();
    for input in [
        Input::new("k", COVERED).with_algorithm(AlgorithmName::Hs2019),
        Input::new("k", COVERED),
    ] {
        for (algorithm, signing, verifying) in [
            (
                Algorithm::RsaPkcs1Sha256,
                rsa.signing().unwrap(),
                rsa.verifying(),
            ),
            (
                Algorithm::RsaPssSha512,
                rsa.signing().unwrap(),
                rsa.verifying(),
            ),
            (Algorithm::Ed25519, ed.signing().unwrap(), ed.verifying()),
            (
                Algorithm::HmacSha256,
                shared.signing().unwrap(),
                shared.verifying(),
            ),
        ] {
            let headers = signed(&input, algorithm, signing).unwrap();
            assert_eq!(verified(&headers, algorithm, verifying), Ok(()));
        }
        // A signature made under one algorithm does not hold under another.
        let headers = signed(&input, Algorithm::RsaPkcs1Sha256, rsa.signing().unwrap()).unwrap();
        assert_eq!(
            verified(&headers, Algorithm::RsaPssSha512, rsa.verifying()),
            Err(SignatureError::Forged)
        );
    }
}

#[test]
fn a_name_that_says_the_algorithm_must_say_the_one_the_key_is_used_with() {
    let rsa = rsa();
    let shared = shared();
    let input = Input::new("k", COVERED).with_algorithm(AlgorithmName::RsaSha256);
    let wrong = Err(SignatureError::Algorithm {
        used: Algorithm::RsaPssSha512,
    });
    assert_eq!(
        signed(&input, Algorithm::RsaPssSha512, rsa.signing().unwrap()).map(|_| ()),
        wrong
    );
    let headers = signed(&input, Algorithm::RsaPkcs1Sha256, rsa.signing().unwrap()).unwrap();
    assert_eq!(
        verified(&headers, Algorithm::RsaPssSha512, rsa.verifying()),
        wrong
    );
    let input = Input::new("k", COVERED).with_algorithm(AlgorithmName::HmacSha256);
    let headers = signed(&input, Algorithm::HmacSha256, shared.signing().unwrap()).unwrap();
    assert_eq!(
        verified(&headers, Algorithm::HmacSha256, shared.verifying()),
        Ok(())
    );
    assert_eq!(
        verified(&headers, Algorithm::HmacSha512, shared.verifying()),
        Err(SignatureError::Algorithm {
            used: Algorithm::HmacSha512
        })
    );
}

#[test]
fn an_ecdsa_signature_travels_as_der() {
    let key = ec();
    let input = Input::new("k", COVERED).with_algorithm(AlgorithmName::EcdsaSha256);
    let headers = signed(&input, Algorithm::EcdsaP256Sha256, key.signing().unwrap()).unwrap();
    let presented = Presented::find(&headers, Bounds::new()).unwrap();
    let fixed = Curve::P256
        .signature_from_der(presented.signature())
        .expect("the header carries DER");
    assert_eq!(fixed.len(), 64);
    assert_eq!(
        verified(&headers, Algorithm::EcdsaP256Sha256, key.verifying()),
        Ok(())
    );
    // The same signature at its fixed length is not what a sender sends.
    let mut unconverted = unsigned();
    let header = input.header(&fixed).unwrap();
    unconverted.add("Signature", header.as_str().into());
    assert_eq!(
        verified(&unconverted, Algorithm::EcdsaP256Sha256, key.verifying()),
        Err(SignatureError::Forged)
    );
    // Before it is called no signature, the request is held to its
    // signing string and the name to the algorithm.
    // Only one received is held so, as a header given is not.
    let incomplete = Headers::received(
        unconverted
            .iter()
            .filter(|(name, _)| !name.eq_ignore_ascii_case("digest"))
            .map(|(name, value)| (name.clone(), value.expose().to_string()))
            .chain([("Digest".to_owned(), "a\nb".to_owned())]),
    );
    assert_eq!(
        verified(&incomplete, Algorithm::EcdsaP256Sha256, key.verifying()),
        Err(SignatureError::Refused(CheckError::Broken {
            name: "digest".to_owned()
        }))
    );
    assert_eq!(
        verified(&unconverted, Algorithm::EcdsaP384Sha384, key.verifying()),
        Err(SignatureError::Algorithm {
            used: Algorithm::EcdsaP384Sha384
        })
    );
}

/// A signer that answers what it is told to.
struct Answers(Vec<u8>);

impl Signer for Answers {
    fn sign(
        &self,
        _algorithm: Algorithm,
        _key: SigningKey<'_>,
        _message: &[u8],
    ) -> impl Future<Output = Result<Vec<u8>, CryptoError>> + Send {
        std::future::ready(Ok(self.0.clone()))
    }

    fn public(
        &self,
        _key: &lunarlight_crypto::PrivateKey,
    ) -> impl Future<Output = Result<lunarlight_crypto::PublicKey, CryptoError>> + Send {
        std::future::ready(Err(CryptoError::Refused { name: None }))
    }
}

#[test]
fn an_ecdsa_signature_of_another_length_is_no_signature_to_send() {
    let key = ec();
    let headers = unsigned();
    let input = Input::new("k", COVERED);
    let sign = |answer: Vec<u8>, algorithm| {
        now(input.sign(
            &Answers(answer),
            algorithm,
            key.signing().unwrap(),
            &request(&headers),
        ))
    };
    assert_eq!(
        sign(vec![1; 63], Algorithm::EcdsaP256Sha256),
        Err(SignatureError::Crypto(CryptoError::Refused { name: None }))
    );
    let der = Curve::P256.signature_to_der(&[1; 64]).unwrap();
    assert_eq!(
        sign(vec![1; 64], Algorithm::EcdsaP256Sha256),
        Ok(input.header(&der).unwrap())
    );
    // Any other algorithm's signature is sent as the signer made it.
    assert_eq!(
        sign(vec![1; 63], Algorithm::Ed25519),
        Ok(input.header(&[1; 63]).unwrap())
    );
}

#[test]
fn a_request_without_a_signing_string_is_neither_signed_nor_checked() {
    let key = rsa();
    let input = Input::new("k", ["x-gone"]);
    let missing = SignatureError::Refused(CheckError::Missing {
        name: "x-gone".to_owned(),
    });
    assert_eq!(
        signed(&input, Algorithm::RsaPkcs1Sha256, key.signing().unwrap()).map(|_| ()),
        Err(missing.clone())
    );
    let mut headers = unsigned();
    headers.add(
        "Signature",
        r#"keyId="k",headers="date x-gone",signature="AAE=""#.into(),
    );
    assert_eq!(
        verified(&headers, Algorithm::RsaPkcs1Sha256, key.verifying()),
        Err(missing)
    );
    // A header that cannot be written is found before anything is signed.
    let unwritable = Input::new("a\"b", COVERED);
    assert_eq!(
        signed(
            &unwritable,
            Algorithm::RsaPkcs1Sha256,
            key.signing().unwrap()
        )
        .map(|_| ()),
        Err(SignatureError::Refused(CheckError::KeyId))
    );
}

#[test]
fn a_key_the_library_refuses_is_a_crypto_error() {
    let rsa = rsa();
    let shared = shared();
    let input = Input::new("k", COVERED);
    assert!(matches!(
        signed(&input, Algorithm::RsaPkcs1Sha256, shared.signing().unwrap()),
        Err(SignatureError::Crypto(CryptoError::WrongKey { .. }))
    ));
    let headers = signed(&input, Algorithm::RsaPkcs1Sha256, rsa.signing().unwrap()).unwrap();
    assert!(matches!(
        verified(&headers, Algorithm::RsaPkcs1Sha256, shared.verifying()),
        Err(SignatureError::Crypto(CryptoError::WrongKey { .. }))
    ));
}

#[test]
fn every_signature_error_has_a_kind_a_sentence_and_its_cause() {
    let refused = SignatureError::from(CheckError::Target);
    let algorithm = SignatureError::Algorithm {
        used: Algorithm::Ed25519,
    };
    let crypto = SignatureError::from(CryptoError::Refused { name: None });
    let forged = SignatureError::Forged;
    assert_eq!(
        [
            refused.kind(),
            algorithm.kind(),
            crypto.kind(),
            forged.kind()
        ],
        ["target", "algorithm", "crypto", "forged"]
    );
    assert_eq!(
        forged.to_string(),
        "the signature is not the key's signature of the message"
    );
    assert!(forged.source().is_none());
    assert_eq!(refused.to_string(), CheckError::Target.to_string());
    assert_eq!(
        algorithm.to_string(),
        "the signature's algorithm does not name EdDSA, the algorithm its key is used with"
    );
    assert_eq!(
        crypto.to_string(),
        CryptoError::Refused { name: None }.to_string()
    );
    assert!(refused.source().is_some());
    assert!(algorithm.source().is_none());
    assert!(crypto.source().is_some());
}

#[test]
fn a_signature_that_meets_its_demands_is_verified_after_the_request_is_gone() {
    let key = rsa();
    let input = Input::new("k", COVERED);
    let headers = signed(&input, Algorithm::RsaPkcs1Sha256, key.signing().unwrap()).unwrap();
    let presented = Presented::find(&headers, Bounds::new()).unwrap();
    let sent = StoppedClock::at("2027-01-15T08:00:00Z".parse().unwrap());
    let met = presented
        .meets(&Demands::new(&[]), &request(&headers), &sent)
        .unwrap();
    assert_eq!(met.presented(), &presented);
    let owned = met.into_owned();
    drop(presented);
    assert_eq!(owned.presented().input().key_id(), "k");
    assert_eq!(
        now(owned.verify(
            &RustCrypto::new(FakeRandom::seeded(7)),
            Algorithm::RsaPkcs1Sha256,
            key.verifying(),
            &request(&headers),
        )),
        Ok(())
    );
}
