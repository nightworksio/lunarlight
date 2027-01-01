//! Each implementation answers the shared vectors of the ports it carries
//! out, `vectors/crypto/sign/`, `verify/`, `seal/`, `open/` and
//! `open-earlier/`, as
//! `lunarlight-crypto`'s runner describes them, through the ports alone,
//! so it answers what every other implementation answers. A signature that
//! draws, ECDSA's and PSS's, is checked by the key that made it and for no
//! other message; every other answer is compared. A check of RSA over SHA-1
//! is answered where the build turns on `sha1`.
//!
//! Each answers `drawn/` too: a key on a curve or of Ed25519 from the bytes
//! the vector draws, as every implementation draws it, and with AWS-LC an
//! RSA key of the size the vector asks, held to its shape. ring draws no
//! RSA key.

#[cfg(test)]
#[cfg(any(
    all(feature = "aws-lc", not(target_family = "wasm")),
    all(feature = "ring", any(not(target_family = "wasm"), target_os = "wasi"))
))]
mod runner {
    use lunarlight_crypto::{
        Algorithm, Cipher, Jwk, PublicKey, Sealer, Sealing, SharedKey, Signer, SigningKey,
        Verifier, VerifyingKey,
    };
    use lunarlight_secret::Secret;
    use lunarlight_testkit::vectors::{Vector, answer_vectors_with, unhex};
    use lunarlight_testkit::{FakeRandom, answered};
    use serde_json::{Value, json};

    /// The kinds of case the ports answer, by how a case's name starts.
    const PORTS: [&str; 5] = ["sign/", "verify/", "seal/", "open/", "open-earlier/"];

    /// The text a vector holds at `value`.
    fn text(value: &Value) -> &str {
        value.as_str().unwrap()
    }

    /// The bytes the base64 at `value` writes.
    fn decoded(value: &Value) -> Vec<u8> {
        lunarlight_encoding::decode_base64(text(value)).unwrap()
    }

    /// One case, answered by an implementation `make` makes from the
    /// random bytes it is to draw.
    struct Case<'a, C> {
        make: fn(FakeRandom) -> C,
        input: &'a Value,
    }

    impl<C: Signer + Verifier + Sealer> Case<'_, C> {
        /// The algorithm the case names: by its JWS name, or where JWS
        /// gives it none, by its name in the crate.
        fn algorithm(&self) -> Algorithm {
            let name = text(&self.input["algorithm"]);
            Algorithm::from_jws(name)
                .or_else(|| {
                    Algorithm::ALL
                        .into_iter()
                        .find(|one| format!("{one:?}") == name)
                })
                .unwrap()
        }

        /// The message the case signs: its bytes, or its text as it is.
        fn message(&self) -> Vec<u8> {
            self.input.get("text").map_or_else(
                || decoded(&self.input["message"]),
                |written| text(written).as_bytes().to_vec(),
            )
        }

        /// What the case seals or opens with and under: its key, its
        /// bound data, and the cipher it names, AES-256-GCM where it names
        /// none.
        fn sealing_parts(&self) -> (SharedKey, Vec<u8>, Cipher) {
            let key = SharedKey::new(Secret::new(decoded(&self.input["under"]))).unwrap();
            let cipher = self
                .input
                .get("cipher")
                .map_or(Cipher::Aes256Gcm, |name| Cipher::named(text(name)).unwrap());
            (key, decoded(&self.input["bound"]), cipher)
        }

        /// What the implementation answers the case of `kind`, or the kind
        /// of its refusal.
        fn answer(&self, kind: &str, expected: &Value) -> Result<Value, &'static str> {
            let input = self.input;
            match kind {
                "sign/" => self.sign(expected),
                "verify/" => {
                    let algorithm = self.algorithm();
                    let signature = decoded(&input["signature"]);
                    let crypto = (self.make)(FakeRandom::of(Vec::new()));
                    let message = self.message();
                    let held = if let Some(written) = input.get("spki") {
                        let key = PublicKey::from_spki(&decoded(written))
                            .map_err(|error| error.kind())?;
                        answered(crypto.verify(algorithm, (&key).into(), &message, &signature))
                    } else {
                        let key = Jwk::read(input["key"].to_string().as_bytes())
                            .map_err(|error| error.kind())?;
                        answered(crypto.verify(algorithm, key.verifying(), &message, &signature))
                    };
                    held.unwrap().map(Value::Bool).map_err(|error| error.kind())
                }
                "seal/" => {
                    let (key, bound, cipher) = self.sealing_parts();
                    let sealing = Sealing::new(text(&input["purpose"]), &bound).with_cipher(cipher);
                    let drawn = unhex(text(&input["drawn"])).unwrap();
                    let crypto = (self.make)(FakeRandom::of(drawn));
                    answered(crypto.seal(&key, sealing, &decoded(&input["plain"])))
                        .unwrap()
                        .map(|sealed| json!(lunarlight_encoding::encode_base64(&sealed)))
                        .map_err(|error| error.kind())
                }
                _ => {
                    let (key, bound, cipher) = self.sealing_parts();
                    let sealing = Sealing::new(text(&input["purpose"]), &bound).with_cipher(cipher);
                    let crypto = (self.make)(FakeRandom::of(Vec::new()));
                    let sealed = decoded(&input["sealed"]);
                    let opened = if kind == "open-earlier/" {
                        answered(crypto.open_earlier(&key, sealing, &sealed))
                    } else {
                        answered(crypto.open(&key, sealing, &sealed))
                    };
                    opened
                        .unwrap()
                        .map(|plain| json!(lunarlight_encoding::encode_base64(plain.expose())))
                        .map_err(|error| error.kind())
                }
            }
        }

        /// The signature of `sign/`, where the vector names it, and
        /// otherwise `null` once the signature made holds by the public
        /// half of the key that made it and for no other message.
        fn sign(&self, expected: &Value) -> Result<Value, &'static str> {
            let algorithm = self.algorithm();
            let key = Jwk::read(self.input["key"].to_string().as_bytes())
                .map_err(|error| error.kind())?;
            let crypto = (self.make)(FakeRandom::seeded(11));
            let signing = key.signing().unwrap();
            let message = self.message();
            let signature = answered(crypto.sign(algorithm, signing, &message))
                .unwrap()
                .map_err(|error| error.kind())?;
            if expected != &json!({ "ok": null }) {
                return Ok(json!(lunarlight_encoding::encode_base64(&signature)));
            }
            let SigningKey::Private(private) = signing else {
                panic!("a shared key signs the same every time");
            };
            let half = answered(crypto.public(private)).unwrap().unwrap();
            let holds = |message: &[u8]| {
                let key = VerifyingKey::Public(&half);
                answered(crypto.verify(algorithm, key, message, &signature)).unwrap()
            };
            assert_eq!(holds(&message), Ok(true));
            assert_eq!(holds(b"another message"), Ok(false));
            Ok(Value::Null)
        }
    }

    /// Answers every vector of the ports with the implementation `make`
    /// makes, and asserts that there were some of each kind.
    fn every_case_of_the_ports<C: Signer + Verifier + Sealer>(make: fn(FakeRandom) -> C) {
        let mut seen = [0_usize; PORTS.len()];
        let answered_count = answer_vectors_with(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/crypto"),
            "crypto",
            |case, text| {
                // RSA over SHA-1 is checked only where a build turns on
                // `sha1`; a key of another kind is refused before that.
                let sha1 = case.starts_with("verify/")
                    && text.contains("\"RsaPkcs1Sha1\"")
                    && text.contains("\"RSA\"");
                let answered = PORTS.iter().any(|kind| case.starts_with(kind));
                (answered && (cfg!(feature = "sha1") || !sha1)).then_some(text)
            },
            |vector: Vector| {
                let (at, kind) = PORTS
                    .iter()
                    .enumerate()
                    .find(|(_, kind)| vector.case.starts_with(*kind))
                    .unwrap();
                seen[at] += 1;
                let case = Case {
                    make,
                    input: &vector.input,
                };
                let answer = match case.answer(kind, &vector.expect) {
                    Ok(answer) => json!({ "ok": answer }),
                    Err(kind) => json!({ "error": kind }),
                };
                (vector.expect, answer)
            },
        )
        .unwrap();
        assert!(seen.iter().all(|count| *count > 0), "{seen:?}");
        assert_eq!(seen.iter().sum::<usize>(), answered_count);
    }

    #[cfg(all(feature = "ring", any(not(target_family = "wasm"), target_os = "wasi")))]
    #[test]
    fn ring_answers_every_vector_of_the_ports() {
        every_case_of_the_ports(lunarlight_crypto_native::Ring::new);
    }

    #[cfg(all(feature = "aws-lc", not(target_family = "wasm")))]
    #[test]
    fn aws_lc_answers_every_vector_of_the_ports() {
        every_case_of_the_ports(lunarlight_crypto_native::AwsLc::new);
    }

    /// The kind of key `drawn/` names.
    fn kind_named(name: &str) -> lunarlight_crypto::KeyKind {
        use lunarlight_crypto::{Curve, KeyKind};
        [
            KeyKind::Shared,
            KeyKind::Rsa,
            KeyKind::Ec(Curve::P256),
            KeyKind::Ec(Curve::P384),
            KeyKind::Ed25519,
            KeyKind::MlDsa44,
            KeyKind::MlDsa65,
            KeyKind::MlDsa87,
        ]
        .into_iter()
        .find(|kind| kind.name() == name)
        .unwrap()
    }

    /// What `drawn/` answers for a key drawn by `drawn`, the key and its
    /// public half as the vectors write them, once the key has signed a
    /// message its half checks, and no other.
    fn drawn_answer<C: Signer + Verifier>(
        crypto: &C,
        key: &lunarlight_crypto::PrivateKey,
    ) -> Value {
        use lunarlight_crypto::{Curve, KeyKind, Material};
        let public = answered(crypto.public(key)).unwrap().unwrap();
        let algorithm = match key.kind() {
            KeyKind::Rsa => Algorithm::RsaPssSha256,
            KeyKind::Ec(Curve::P256) => Algorithm::EcdsaP256Sha256,
            KeyKind::Ec(_) => Algorithm::EcdsaP384Sha384,
            _ => Algorithm::Ed25519,
        };
        let message = b"a message a key drawn signs";
        let signature = answered(crypto.sign(algorithm, SigningKey::Private(key), message))
            .unwrap()
            .unwrap();
        let holds = |message: &[u8]| {
            answered(crypto.verify(
                algorithm,
                VerifyingKey::Public(&public),
                message,
                &signature,
            ))
            .unwrap()
            .unwrap()
        };
        assert!(holds(message));
        assert!(!holds(b"another message"));
        match public.material() {
            Material::Rsa { exponent, .. } => {
                json!({ "bits": public.bits(), "exponent": lunarlight_testkit::vectors::hex(exponent) })
            }
            _ => json!({
                "pkcs8": lunarlight_testkit::vectors::hex(key.pkcs8_der().expose()),
                "spki": lunarlight_testkit::vectors::hex(&public.to_spki()),
            }),
        }
    }

    /// Answers every vector of `drawn/` that `draw` answers, the others
    /// passed over where it answers nothing, and asserts that some ask for
    /// an RSA key by its size.
    fn every_case_drawn<C: Signer + Verifier>(
        make: fn(FakeRandom) -> C,
        draw: fn(&C, &Value) -> Option<Result<lunarlight_crypto::PrivateKey, &'static str>>,
    ) {
        let mut sized = 0;
        answer_vectors_with(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/crypto"),
            "crypto",
            |case, text| case.starts_with("drawn/").then_some(text),
            |vector: Vector| {
                let bytes = vector
                    .input
                    .get("drawn")
                    .map(|drawn| unhex(text(drawn)).unwrap());
                let crypto = make(bytes.map_or_else(|| FakeRandom::seeded(7), FakeRandom::of));
                sized += usize::from(vector.input.get("bits").is_some());
                let answer = match draw(&crypto, &vector.input) {
                    None => vector.expect.clone(),
                    Some(Ok(key)) => json!({ "ok": drawn_answer(&crypto, &key) }),
                    Some(Err(kind)) => json!({ "error": kind }),
                };
                (vector.expect, answer)
            },
        )
        .unwrap();
        assert!(sized > 0);
    }

    /// The size of the RSA key a vector asks for, where it asks for one.
    fn bits(input: &Value) -> Option<usize> {
        input
            .get("bits")
            .map(|bits| usize::try_from(bits.as_u64().unwrap()).unwrap())
    }

    #[cfg(all(feature = "ring", any(not(target_family = "wasm"), target_os = "wasi")))]
    #[test]
    fn ring_draws_every_key_but_rsa_as_the_vectors_have_it() {
        use lunarlight_crypto_native::Ring;
        every_case_drawn(Ring::new, |crypto: &Ring<FakeRandom>, input| {
            if bits(input).is_some() {
                return None;
            }
            let kind = kind_named(text(&input["kind"]));
            Some(crypto.drawn(kind).map_err(|error| error.kind()))
        });
    }

    #[cfg(all(feature = "aws-lc", not(target_family = "wasm")))]
    #[test]
    fn aws_lc_draws_every_key_as_the_vectors_have_it() {
        use lunarlight_crypto_native::AwsLc;
        every_case_drawn(AwsLc::new, |crypto: &AwsLc<FakeRandom>, input| {
            Some(match bits(input) {
                Some(bits) => crypto.drawn_rsa(bits).map_err(|error| error.kind()),
                None => crypto
                    .drawn(kind_named(text(&input["kind"])))
                    .map_err(|error| error.kind()),
            })
        });
    }
}
