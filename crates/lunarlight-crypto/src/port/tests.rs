use std::future::ready;
use std::sync::Arc;

use super::*;
use crate::testing::{self, ED_PKCS8, armoured_secret};
use crate::{KeyKind, Reason};

/// A port that answers with what it was handed, so a test can see that
/// every wrapper hands each argument on unchanged.
struct Echo;

impl Signer for Echo {
    fn sign(
        &self,
        algorithm: Algorithm,
        key: SigningKey<'_>,
        message: &[u8],
    ) -> impl Future<Output = Result<Vec<u8>, CryptoError>> + Send {
        ready(key.fitting(algorithm).map(|key| {
            [
                algorithm.jws().as_bytes(),
                key.name().unwrap_or_default().as_bytes(),
                message,
            ]
            .join(&b'|')
        }))
    }

    fn public(
        &self,
        key: &PrivateKey,
    ) -> impl Future<Output = Result<PublicKey, CryptoError>> + Send {
        ready(match key.kind() {
            KeyKind::Ed25519 => Ok(PublicKey::ed25519(&[7; 32]).unwrap()),
            _ => Err(CryptoError::Refused {
                name: key.name().map(str::to_owned),
            }),
        })
    }
}

impl Verifier for Echo {
    fn verify(
        &self,
        algorithm: Algorithm,
        key: VerifyingKey<'_>,
        message: &[u8],
        signature: &[u8],
    ) -> impl Future<Output = Result<bool, CryptoError>> + Send {
        ready(key.fitting(algorithm).map(|_| message == signature))
    }
}

impl Sealer for Echo {
    fn seal(
        &self,
        key: &SharedKey,
        sealing: Sealing<'_>,
        plain: &[u8],
    ) -> impl Future<Output = Result<Vec<u8>, CryptoError>> + Send {
        ready(Ok([
            key.name().unwrap_or_default().as_bytes(),
            sealing.purpose.as_bytes(),
            sealing.bound,
            plain,
        ]
        .join(&b'|')))
    }

    fn open(
        &self,
        key: &SharedKey,
        sealing: Sealing<'_>,
        sealed: &[u8],
    ) -> impl Future<Output = Result<Secret<Vec<u8>>, CryptoError>> + Send {
        let head = [
            key.name().unwrap_or_default().as_bytes(),
            sealing.purpose.as_bytes(),
            sealing.bound,
            b"",
        ]
        .join(&b'|');
        ready(
            sealed
                .strip_prefix(head.as_slice())
                .map(|plain| Secret::new(plain.to_vec()))
                .ok_or(CryptoError::Unsealed {
                    name: key.name().map(str::to_owned),
                }),
        )
    }
}

fn shared() -> SharedKey {
    SharedKey::from_text(&Secret::named("HOOK", "Jefe".to_owned())).unwrap()
}

fn private() -> PrivateKey {
    PrivateKey::from_pem(&armoured_secret("ED", "PRIVATE KEY", ED_PKCS8)).unwrap()
}

/// What `signer` answers for each method.
fn signed(signer: &impl Signer) -> (Result<Vec<u8>, CryptoError>, Result<PublicKey, CryptoError>) {
    let shared = shared();
    (
        testing::ready(signer.sign(Algorithm::HmacSha256, (&shared).into(), b"body")),
        testing::ready(signer.public(&private())),
    )
}

fn verified(verifier: &impl Verifier) -> Result<bool, CryptoError> {
    let shared = shared();
    testing::ready(verifier.verify(Algorithm::HmacSha384, (&shared).into(), b"same", b"same"))
}

fn sealed(sealer: &impl Sealer) -> (Vec<u8>, Vec<u8>) {
    let key = shared();
    let sealing = Sealing::new("token", b"record");
    let closed = testing::ready(sealer.seal(&key, sealing, b"ghs_minted")).unwrap();
    let opened = testing::ready(sealer.open(&key, sealing, &closed)).unwrap();
    (closed, opened.expose().clone())
}

#[test]
fn an_implementation_answers_with_what_it_was_handed() {
    let (signature, public) = signed(&Echo);
    assert_eq!(signature.unwrap(), b"HS256|HOOK|body");
    assert_eq!(public.unwrap(), PublicKey::ed25519(&[7; 32]).unwrap());
    assert_eq!(verified(&Echo), Ok(true));
    assert_eq!(
        sealed(&Echo),
        (
            b"HOOK|token|record|ghs_minted".to_vec(),
            b"ghs_minted".to_vec()
        )
    );
    let refused = testing::ready(Echo.verify(Algorithm::Ed25519, (&shared()).into(), b"m", b"m"));
    assert_eq!(
        refused,
        Err(CryptoError::WrongKey {
            algorithm: Algorithm::Ed25519,
            name: Some("HOOK".to_owned())
        })
    );
    let other = Sealing::new("other", b"record");
    let (sealed, _) = sealed(&Echo);
    assert_eq!(
        testing::ready(Echo.open(&shared(), other, &sealed)).unwrap_err(),
        CryptoError::Unsealed {
            name: Some("HOOK".to_owned())
        }
    );
}

#[test]
fn every_wrapper_of_a_port_answers_as_the_port_does() {
    let expected = (signed(&Echo), verified(&Echo), sealed(&Echo));
    let answers = |signer: &dyn Fn() -> _, verifier: &dyn Fn() -> _, sealer: &dyn Fn() -> _| {
        (signer(), verifier(), sealer())
    };
    let boxed: Box<dyn DynSigner> = Box::new(Echo);
    let boxed_verifier: Box<dyn DynVerifier> = Box::new(Echo);
    let boxed_sealer: Box<dyn DynSealer> = Box::new(Echo);
    assert_eq!(
        answers(&|| signed(&boxed), &|| verified(&boxed_verifier), &|| {
            sealed(&boxed_sealer)
        }),
        expected
    );
    let object: &dyn DynSigner = &Echo;
    let verifier_object: &dyn DynVerifier = &Echo;
    let sealer_object: &dyn DynSealer = &Echo;
    assert_eq!(
        answers(&|| signed(&object), &|| verified(&verifier_object), &|| {
            sealed(&sealer_object)
        }),
        expected
    );
    let sent: Arc<dyn DynSigner + Send> = Arc::new(Echo);
    let sent_verifier: Arc<dyn DynVerifier + Send> = Arc::new(Echo);
    let sent_sealer: Arc<dyn DynSealer + Send> = Arc::new(Echo);
    assert_eq!(
        answers(&|| signed(&sent), &|| verified(&sent_verifier), &|| sealed(
            &sent_sealer
        )),
        expected
    );
    let held = Box::new(Echo);
    assert_eq!(
        answers(&|| signed(&held), &|| verified(&held), &|| sealed(&held)),
        expected
    );
    let borrowed = &&Echo;
    assert_eq!(
        answers(&|| signed(borrowed), &|| verified(borrowed), &|| sealed(
            borrowed
        )),
        expected
    );
}

#[test]
fn a_boxed_port_answers_as_the_port_does() {
    let shared = shared();
    let private = private();
    let sealing = Sealing::new("token", b"");
    assert_eq!(
        testing::ready(Echo.sign_boxed(Algorithm::HmacSha512, (&shared).into(), b"m")),
        Ok(b"HS512|HOOK|m".to_vec())
    );
    assert!(testing::ready(Echo.public_boxed(&private)).is_ok());
    assert_eq!(
        testing::ready(Echo.verify_boxed(Algorithm::HmacSha256, (&shared).into(), b"a", b"b")),
        Ok(false)
    );
    let sealed = testing::ready(Echo.seal_boxed(&shared, sealing, b"x")).unwrap();
    assert_eq!(
        testing::ready(Echo.open_boxed(&shared, sealing, &sealed))
            .unwrap()
            .expose()
            .as_slice(),
        b"x"
    );
}

#[test]
fn what_a_value_is_sealed_for_is_its_purpose_and_its_bound_data() {
    let sealing = Sealing::new("token", b"bound");
    assert_eq!(
        sealing,
        Sealing {
            purpose: "token",
            bound: b"bound"
        }
    );
    assert_eq!((NONCE_LENGTH, TAG_LENGTH), (12, 16));
}

#[test]
fn a_key_refused_by_the_implementation_is_named() {
    let rsa = PrivateKey::from_pem(&armoured_secret(
        "RSA",
        "PRIVATE KEY",
        crate::testing::RSA_PKCS8,
    ))
    .unwrap();
    assert_eq!(
        testing::ready(Echo.public(&rsa)),
        Err(CryptoError::Refused {
            name: Some("RSA".to_owned())
        })
    );
    assert_eq!(
        SharedKey::from_text(&Secret::new(String::new()))
            .unwrap_err()
            .reason(),
        Reason::Invalid
    );
}

impl BoxSealer for Echo {
    fn seal_box(
        &self,
        to: &BoxPublicKey,
        plain: &[u8],
    ) -> impl Future<Output = Result<Vec<u8>, CryptoError>> + Send {
        ready(Ok([to.as_bytes().as_slice(), plain].concat()))
    }

    fn open_box(
        &self,
        key: &BoxPrivateKey,
        sealed: &[u8],
    ) -> impl Future<Output = Result<Secret<Vec<u8>>, CryptoError>> + Send {
        ready(
            sealed
                .strip_prefix(key.secret().expose().as_slice())
                .map(|plain| Secret::new(plain.to_vec()))
                .ok_or(CryptoError::Unsealed {
                    name: key.name().map(str::to_owned),
                }),
        )
    }

    fn box_public(
        &self,
        key: &BoxPrivateKey,
    ) -> impl Future<Output = Result<BoxPublicKey, CryptoError>> + Send {
        ready(
            BoxPublicKey::new(key.secret().expose()).map_err(|_| CryptoError::Refused {
                name: key.name().map(str::to_owned),
            }),
        )
    }
}

/// What `sealer` answers for each method, for a key whose public half is
/// its own bytes, as `Echo` has it.
fn boxed(sealer: &impl BoxSealer) -> (Vec<u8>, Vec<u8>, BoxPublicKey) {
    let key = BoxPrivateKey::new(&Secret::named("BOX", vec![3; 32])).unwrap();
    let public = testing::ready(sealer.box_public(&key)).unwrap();
    let closed = testing::ready(sealer.seal_box(&public, b"ghs_minted")).unwrap();
    let opened = testing::ready(sealer.open_box(&key, &closed)).unwrap();
    (closed, opened.expose().clone(), public)
}

#[test]
fn every_wrapper_of_the_box_port_answers_as_the_port_does() {
    let expected = boxed(&Echo);
    assert_eq!(expected.0, [[3; 32].as_slice(), b"ghs_minted"].concat());
    assert_eq!(expected.1, b"ghs_minted");
    let boxed_sealer: Box<dyn DynBoxSealer> = Box::new(Echo);
    assert_eq!(boxed(&boxed_sealer), expected);
    let object: &dyn DynBoxSealer = &Echo;
    assert_eq!(boxed(&object), expected);
    let sent: Arc<dyn DynBoxSealer + Send> = Arc::new(Echo);
    assert_eq!(boxed(&sent), expected);
    assert_eq!(boxed(&Box::new(Echo)), expected);
    assert_eq!(boxed(&&Echo), expected);
    let key = BoxPrivateKey::new(&Secret::named("BOX", vec![4; 32])).unwrap();
    assert_eq!(
        testing::ready(Echo.open_box_boxed(&key, &expected.0)).unwrap_err(),
        CryptoError::Unsealed {
            name: Some("BOX".to_owned())
        }
    );
    let public = testing::ready(Echo.box_public_boxed(&key)).unwrap();
    let sealed = testing::ready(Echo.seal_box_boxed(&public, b"x")).unwrap();
    assert_eq!(
        testing::ready(Echo.open_box(&key, &sealed))
            .unwrap()
            .expose(),
        b"x"
    );
}
