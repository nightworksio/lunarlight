//! Each implementation answers the shared vectors of the ports it carries
//! out, `vectors/crypto/sign/`, `verify/`, `seal/` and `open/`, as
//! `lunarlight-crypto`'s runner describes them, through the ports alone,
//! so it answers what every other implementation answers. A signature that
//! draws, ECDSA's and PSS's, is checked by the key that made it and for no
//! other message; every other answer is compared. A check of RSA over SHA-1
//! is answered where the build turns on `sha1`.

#[cfg(test)]
#[cfg(any(feature = "aws-lc", feature = "ring"))]
mod runner {
    use base64::Engine as _;
    use base64::engine::general_purpose::STANDARD;
    use lunarlight_crypto::{
        Algorithm, Cipher, Jwk, PublicKey, Sealer, Sealing, SharedKey, Signer, SigningKey,
        Verifier, VerifyingKey,
    };
    use lunarlight_secret::Secret;
    use lunarlight_testkit::vectors::{Vector, answer_vectors_with, unhex};
    use lunarlight_testkit::{FakeRandom, answered};
    use serde_json::{Value, json};

    /// The kinds of case the ports answer, by how a case's name starts.
    const PORTS: [&str; 4] = ["sign/", "verify/", "seal/", "open/"];

    /// The text a vector holds at `value`.
    fn text(value: &Value) -> &str {
        value.as_str().unwrap()
    }

    /// The bytes the base64 at `value` writes.
    fn decoded(value: &Value) -> Vec<u8> {
        STANDARD.decode(text(value)).unwrap()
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
                    let nonce = unhex(text(&input["nonce"])).unwrap();
                    let crypto = (self.make)(FakeRandom::of(nonce));
                    answered(crypto.seal(&key, sealing, &decoded(&input["plain"])))
                        .unwrap()
                        .map(|sealed| json!(STANDARD.encode(sealed)))
                        .map_err(|error| error.kind())
                }
                _ => {
                    let (key, bound, cipher) = self.sealing_parts();
                    let sealing = Sealing::new(text(&input["purpose"]), &bound).with_cipher(cipher);
                    let crypto = (self.make)(FakeRandom::of(Vec::new()));
                    answered(crypto.open(&key, sealing, &decoded(&input["sealed"])))
                        .unwrap()
                        .map(|plain| json!(STANDARD.encode(plain.expose())))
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
                return Ok(json!(STANDARD.encode(signature)));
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

    #[cfg(feature = "ring")]
    #[test]
    fn ring_answers_every_vector_of_the_ports() {
        every_case_of_the_ports(lunarlight_crypto_native::Ring::new);
    }

    #[cfg(feature = "aws-lc")]
    #[test]
    fn aws_lc_answers_every_vector_of_the_ports() {
        every_case_of_the_ports(lunarlight_crypto_native::AwsLc::new);
    }
}
