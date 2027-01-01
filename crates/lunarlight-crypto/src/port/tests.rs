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
                algorithm.to_string().as_bytes(),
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

    /// What is after the name of the form, opened as `open` opens it, so
    /// that neither answers for the other.
    fn open_earlier(
        &self,
        key: &SharedKey,
        sealing: Sealing<'_>,
        sealed: &[u8],
    ) -> impl Future<Output = Result<Secret<Vec<u8>>, CryptoError>> + Send {
        self.open(
            key,
            sealing,
            sealed.strip_prefix(EARLIER).unwrap_or_default(),
        )
    }
}

/// What `Echo` has before a value in the earlier form.
const EARLIER: &[u8] = b"earlier|";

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

fn sealed(sealer: &impl Sealer) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    let key = shared();
    let sealing = Sealing::new("token", b"record");
    let closed = testing::ready(sealer.seal(&key, sealing, b"ghs_minted")).unwrap();
    let opened = testing::ready(sealer.open(&key, sealing, &closed)).unwrap();
    let earlier = [EARLIER, &closed].concat();
    let read = testing::ready(sealer.open_earlier(&key, sealing, &earlier)).unwrap();
    assert!(
        testing::ready(sealer.open(&key, sealing, &earlier)).is_err(),
        "the earlier form is opened by name alone"
    );
    assert!(testing::ready(sealer.open_earlier(&key, sealing, &closed)).is_err());
    (closed, opened.expose().clone(), read.expose().clone())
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
            b"ghs_minted".to_vec(),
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
    let (sealed, ..) = sealed(&Echo);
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
    let earlier = [EARLIER, &sealed].concat();
    assert_eq!(
        testing::ready(Echo.open_earlier_boxed(&shared, sealing, &earlier))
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
            bound: b"bound",
            cipher: Cipher::Aes256Gcm,
        }
    );
    assert_eq!(
        sealing.with_cipher(Cipher::ChaCha20Poly1305).cipher,
        Cipher::ChaCha20Poly1305
    );
    assert_eq!(Cipher::default(), Cipher::Aes256Gcm);
    assert_eq!((SEALED_SALT_LENGTH, NONCE_LENGTH, TAG_LENGTH), (16, 12, 16));
}

#[test]
fn each_cipher_derives_a_key_of_its_own() {
    let sealing = Sealing::new("token", b"bound");
    assert_eq!(sealing.info().concat(), b"token");
    assert_eq!(
        sealing
            .with_cipher(Cipher::ChaCha20Poly1305)
            .info()
            .concat(),
        b"token\0ChaCha20-Poly1305"
    );
    assert_eq!(Sealing::new("", b"").info().concat(), b"");
}

#[test]
fn a_cipher_is_named_as_its_standard_writes_it_and_found_by_that_name() {
    let names: Vec<_> = Cipher::ALL.into_iter().map(Cipher::name).collect();
    assert_eq!(names, ["AES-256-GCM", "ChaCha20-Poly1305"]);
    for cipher in Cipher::ALL {
        assert_eq!(Cipher::named(cipher.name()), Some(cipher));
    }
    assert_eq!(Cipher::named("chacha20-poly1305"), None);
    assert_eq!(Cipher::named("XChaCha20-Poly1305"), None);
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

/// A point that stands for the public half of a key whose 32 bytes are all
/// `byte`, as `Echo` has it.
fn point(byte: u8) -> AgreementPublicKey {
    let mut point = [byte; 65];
    point[0] = 4;
    AgreementPublicKey::new(&point).unwrap()
}

impl KeyAgreement for Echo {
    fn agree(
        &self,
        key: &AgreementPrivateKey,
        with: &AgreementPublicKey,
    ) -> impl Future<Output = Result<Secret<[u8; AGREED_LENGTH]>, CryptoError>> + Send {
        let mut agreed = [0; AGREED_LENGTH];
        for (byte, (ours, theirs)) in agreed
            .iter_mut()
            .zip(key.secret().expose().iter().zip(&with.as_bytes()[1..]))
        {
            *byte = ours ^ theirs;
        }
        ready(Ok(Secret::new(agreed)))
    }

    fn agreement_public(
        &self,
        key: &AgreementPrivateKey,
    ) -> impl Future<Output = Result<AgreementPublicKey, CryptoError>> + Send {
        let first = key.secret().expose()[0];
        ready(if first == 0 {
            Err(CryptoError::Refused {
                name: key.name().map(str::to_owned),
            })
        } else {
            Ok(point(first))
        })
    }
}

/// What `agreement` answers for each method.
fn agreed(agreement: &impl KeyAgreement) -> ([u8; AGREED_LENGTH], AgreementPublicKey) {
    let key = AgreementPrivateKey::new(&Secret::named("ECDH", vec![3; 32])).unwrap();
    let public = testing::ready(agreement.agreement_public(&key)).unwrap();
    let secret = testing::ready(agreement.agree(&key, &point(5))).unwrap();
    (*secret.expose(), public)
}

#[test]
fn every_wrapper_of_the_agreement_port_answers_as_the_port_does() {
    let expected = agreed(&Echo);
    assert_eq!(expected, ([6; 32], point(3)));
    let boxed_agreement: Box<dyn DynKeyAgreement> = Box::new(Echo);
    assert_eq!(agreed(&boxed_agreement), expected);
    let object: &dyn DynKeyAgreement = &Echo;
    assert_eq!(agreed(&object), expected);
    let sent: Arc<dyn DynKeyAgreement + Send> = Arc::new(Echo);
    assert_eq!(agreed(&sent), expected);
    assert_eq!(agreed(&Box::new(Echo)), expected);
    assert_eq!(agreed(&&Echo), expected);
    let zero = AgreementPrivateKey::new(&Secret::named("ECDH", vec![0; 32])).unwrap();
    assert_eq!(
        testing::ready(Echo.agreement_public_boxed(&zero)).unwrap_err(),
        CryptoError::Refused {
            name: Some("ECDH".to_owned())
        }
    );
    let secret = testing::ready(Echo.agree_boxed(&zero, &point(9))).unwrap();
    assert_eq!(secret.expose(), &[9; 32]);
}

impl PushSealer for Echo {
    fn seal_push(
        &self,
        to: &Subscription,
        plain: &[u8],
        padding: usize,
    ) -> impl Future<Output = Result<Vec<u8>, CryptoError>> + Send {
        ready(Ok([
            to.auth().secret().expose().as_slice(),
            plain,
            &vec![0; padding],
        ]
        .concat()))
    }

    fn open_push(
        &self,
        key: &AgreementPrivateKey,
        auth: &AuthSecret,
        sealed: &[u8],
    ) -> impl Future<Output = Result<Secret<Vec<u8>>, CryptoError>> + Send {
        ready(
            sealed
                .strip_prefix(auth.secret().expose().as_slice())
                .map(|plain| Secret::new(plain.to_vec()))
                .ok_or(CryptoError::Unsealed {
                    name: key.name().map(str::to_owned),
                }),
        )
    }

    fn seal_coded(
        &self,
        key: &SharedKey,
        coding: Coding<'_>,
        plain: &[u8],
    ) -> impl Future<Output = Result<Vec<u8>, CryptoError>> + Send {
        ready(Ok([
            key.secret().expose().as_slice(),
            coding.key_id,
            &coding.record_size.to_be_bytes(),
            plain,
        ]
        .concat()))
    }

    fn open_coded(
        &self,
        key: &SharedKey,
        sealed: &[u8],
    ) -> impl Future<Output = Result<Secret<Vec<u8>>, CryptoError>> + Send {
        ready(
            sealed
                .strip_prefix(key.secret().expose().as_slice())
                .map(|rest| Secret::new(rest.to_vec()))
                .ok_or(CryptoError::Unsealed {
                    name: key.name().map(str::to_owned),
                }),
        )
    }
}

/// What `sealer` answers for each method.
fn pushed(sealer: &impl PushSealer) -> (Vec<u8>, Vec<u8>, Vec<u8>, Vec<u8>) {
    let auth = AuthSecret::new(&Secret::named("AUTH", vec![7; 16])).unwrap();
    let to = Subscription::new(point(3), auth.clone());
    let key = AgreementPrivateKey::new(&Secret::named("ECDH", vec![3; 32])).unwrap();
    let message = testing::ready(sealer.seal_push(&to, b"wake", 2)).unwrap();
    let woken = testing::ready(sealer.open_push(&key, &auth, &message)).unwrap();
    let shared = SharedKey::new(Secret::named("IKM", vec![1; 16])).unwrap();
    let coded = testing::ready(sealer.seal_coded(&shared, Coding::new(25, b"a1"), b"x")).unwrap();
    let decoded = testing::ready(sealer.open_coded(&shared, &coded)).unwrap();
    (
        message,
        woken.expose().clone(),
        coded,
        decoded.expose().clone(),
    )
}

#[test]
fn every_wrapper_of_the_push_port_answers_as_the_port_does() {
    let expected = pushed(&Echo);
    assert_eq!(expected.0, [[7; 16].as_slice(), b"wake", &[0, 0]].concat());
    assert_eq!(expected.1, [b"wake".as_slice(), &[0, 0]].concat());
    assert_eq!(
        expected.3,
        [b"a1".as_slice(), &[0, 0, 0, 25], b"x"].concat()
    );
    let boxed_sealer: Box<dyn DynPushSealer> = Box::new(Echo);
    assert_eq!(pushed(&boxed_sealer), expected);
    let object: &dyn DynPushSealer = &Echo;
    assert_eq!(pushed(&object), expected);
    let sent: Arc<dyn DynPushSealer + Send> = Arc::new(Echo);
    assert_eq!(pushed(&sent), expected);
    assert_eq!(pushed(&Box::new(Echo)), expected);
    assert_eq!(pushed(&&Echo), expected);
    let key = AgreementPrivateKey::new(&Secret::named("ECDH", vec![3; 32])).unwrap();
    let other = AuthSecret::new(&Secret::new(vec![8; 16])).unwrap();
    assert_eq!(
        testing::ready(Echo.open_push_boxed(&key, &other, &expected.0)).unwrap_err(),
        CryptoError::Unsealed {
            name: Some("ECDH".to_owned())
        }
    );
    let shared = SharedKey::new(Secret::named("IKM", vec![2; 16])).unwrap();
    assert_eq!(
        testing::ready(Echo.open_coded_boxed(&shared, &expected.2)).unwrap_err(),
        CryptoError::Unsealed {
            name: Some("IKM".to_owned())
        }
    );
    let to = Subscription::new(point(3), other.clone());
    let sealed = testing::ready(Echo.seal_push_boxed(&to, b"y", 0)).unwrap();
    let coded = testing::ready(Echo.seal_coded_boxed(&shared, Coding::new(18, b""), b"z")).unwrap();
    assert_eq!(sealed, [[8; 16].as_slice(), b"y"].concat());
    assert_eq!(coded, [[2; 16].as_slice(), &[0, 0, 0, 18], b"z"].concat());
}
