//! The shared vectors of `vectors/crypto/`, run through this crate and the
//! pure-Rust implementation of its ports.
//!
//! # The shape of a vector
//!
//! A vector's case says what it does. Bytes are base64 in a string unless
//! it says hex, and an error is its kind's name.
//!
//! - `key/public/…`: `input` is `{ "form", "written" }`: the key as it is
//!   written, and the form it is written in. The form is `pem`, with the
//!   key as its text; `spki` or `pkcs1`, with the key as the base64 of its
//!   DER; or `jwk`, with the key as an object. `expect` is `{ "ok":
//!   { "kind", "bits", "jwk", "spki" } }`: the kind is `rsa`, `ec_p256`,
//!   `ec_p384` or `ed25519`, `jwk` is the key written as the text RFC 7638
//!   hashes for its thumbprint, and `spki` its `SubjectPublicKeyInfo`. The
//!   errors are `armour`, `encoding`, `json`, `unsupported`, `invalid` and
//!   `too_large`.
//! - `key/private/…`: `input` is `{ "form", "written" }`. The form is `pkcs8`,
//!   `pkcs1` or `sec1`, with the key as the base64 of its DER; `jwk`, with
//!   the key as an object; or `pem`, with the key as `{ "label", "body" }`,
//!   the label of its armour and the base64 between it, because a private
//!   key written out in its armour is taken for a leaked one by every
//!   scanner of secrets. `expect` is `{ "ok": { "kind", "public" } }`, the
//!   public half as `jwk` above, which the implementation of the ports
//!   derives. The errors are those of a public key.
//! - `ecdsa/from-der/…`: `input` is `{ "curve", "der" }`, the curve as a JWK
//!   names it and the DER in hex. `expect` is `{ "ok": "<r and s at the
//!   length of the curve, in hex>" }`, or `{ "ok": null }` where the DER is
//!   no signature on the curve.
//! - `ecdsa/to-der/…`: `input` is `{ "curve", "fixed" }`, and `expect` is
//!   the DER in hex, or `null` where `fixed` is not as long as a signature
//!   on the curve.
//! - `sign/…`: `input` is `{ "algorithm", "key", "message" }`: the name JWS
//!   gives the algorithm, and the key as a JWK. A message that is text may
//!   be written as it is, as `text` in place of `message`. `expect` is `{ "ok": "<the
//!   signature>" }` where the algorithm makes the same signature every
//!   time. Where it does not, or an implementation need not, which is
//!   RSA-PSS and ECDSA, it is `{ "ok": null }`: the signature is made, and
//!   has to verify by the key's public half. The errors are `wrong_key`,
//!   `refused` and `unsupported`.
//! - `verify/…`: `input` is `{ "algorithm", "key", "message", "signature" }`,
//!   the key a public JWK or a shared one. `expect` is `{ "ok": true }`
//!   where the signature holds and `{ "ok": false }` where it does not, and
//!   the errors are those of `sign/`.
//! - `seal/…`: `input` is `{ "under", "purpose", "bound", "plain", "nonce" }`:
//!   the bytes of the key it is sealed under, and the nonce in hex, which
//!   is the twelve bytes the implementation draws. `expect`
//!   is `{ "ok": "<the sealed value>" }`.
//! - `open/…`: `input` is `{ "under", "purpose", "bound", "sealed" }`, and
//!   `expect` is `{ "ok": "<what was sealed>" }` or the error `unsealed`.
//!
//! No key here is a credential. Each is printed in an RFC to test against:
//! the keys of RFC 7515's appendices A.1 to A.3, of RFC 8037's appendix A,
//! of RFC 8410's section 10.3 and of RFC 6979's appendix A.2.6. The keys
//! that are refused were made for these vectors and are public halves
//! alone. The signatures the RFCs print are theirs; every other expected
//! value was made by OpenSSL, so no vector expects what the library under
//! test made itself. The Ed25519 keys and signatures a strict check
//! refuses were computed with the reference arithmetic of RFC 8032, each
//! so that a check that is not strict accepts it.

#[cfg(test)]
mod embedded {
    //! `vectors/crypto/`, as it was when the test was built.

    use include_dir::{Dir, DirEntry, include_dir};

    static DIRECTORY: Dir = include_dir!("$CARGO_MANIFEST_DIR/../../vectors/crypto");

    /// Every `.json` file under `directory`, as its case and its text.
    fn files(directory: &'static Dir) -> Vec<(String, &'static str)> {
        directory
            .entries()
            .iter()
            .flat_map(|entry| match entry {
                DirEntry::Dir(directory) => files(directory),
                DirEntry::File(file) if file.path().extension().is_some_and(|it| it == "json") => {
                    vec![(
                        file.path().with_extension("").display().to_string(),
                        file.contents_utf8().unwrap(),
                    )]
                }
                // A licence beside the vectors it covers is no vector.
                DirEntry::File(_) => Vec::new(),
            })
            .collect()
    }

    /// Every vector of `vectors/crypto/`.
    pub(crate) fn vectors() -> Vec<(String, &'static str)> {
        files(&DIRECTORY)
    }
}

#[cfg(test)]
mod runner {
    use std::fmt::Write as _;

    use base64::Engine as _;
    use base64::engine::general_purpose::STANDARD;
    use lunarlight_crypto::{
        Algorithm, CryptoError, Curve, Jwk, KeyError, KeyKind, PrivateKey, PublicKey, Reason,
        Sealing, SharedKey, SigningKey,
    };
    use lunarlight_crypto_rustcrypto::RustCrypto;
    use lunarlight_secret::Secret;
    use lunarlight_testkit::FakeRandom;
    use lunarlight_testkit::vectors::answer_every;
    use serde_json::{Value, json};

    use super::embedded;

    fn text(value: &Value) -> &str {
        value.as_str().unwrap()
    }

    fn bytes(value: &Value) -> Vec<u8> {
        STANDARD.decode(text(value)).unwrap()
    }

    fn unhex(value: &Value) -> Vec<u8> {
        let text = text(value);
        (0..text.len())
            .step_by(2)
            .map(|at| u8::from_str_radix(&text[at..at + 2], 16).unwrap())
            .collect()
    }

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().fold(String::new(), |mut hex, byte| {
            write!(hex, "{byte:02x}").unwrap();
            hex
        })
    }

    /// The implementation of the ports, drawing the bytes `drawn` and no
    /// more.
    fn pure(drawn: Vec<u8>) -> RustCrypto<FakeRandom> {
        RustCrypto::new(FakeRandom::of(drawn))
    }

    /// The implementation with bytes without end, for a signature that is
    /// salted or blinded.
    fn seeded() -> RustCrypto<FakeRandom> {
        RustCrypto::new(FakeRandom::seeded(7))
    }

    fn reason(error: &KeyError) -> &'static str {
        match error.reason() {
            Reason::Armour => "armour",
            Reason::Encoding => "encoding",
            Reason::Json => "json",
            Reason::Unsupported => "unsupported",
            Reason::Invalid => "invalid",
            Reason::TooLarge => "too_large",
            _ => panic!("{error} has a reason this runner does not know"),
        }
    }

    fn refusal(error: &CryptoError) -> &'static str {
        match error {
            CryptoError::WrongKey { .. } => "wrong_key",
            CryptoError::Refused { .. } => "refused",
            CryptoError::Unsupported { .. } => "unsupported",
            CryptoError::Unsealable { .. } => "unsealable",
            CryptoError::Unsealed { .. } => "unsealed",
            _ => panic!("{error} is an error this runner does not know"),
        }
    }

    fn kind(kind: KeyKind) -> &'static str {
        match kind {
            KeyKind::Shared => "shared",
            KeyKind::Rsa => "rsa",
            KeyKind::Ec(Curve::P256) => "ec_p256",
            KeyKind::Ec(Curve::P384) => "ec_p384",
            KeyKind::Ed25519 => "ed25519",
            _ => panic!("{kind} is a kind this runner does not know"),
        }
    }

    fn curve(name: &Value) -> Curve {
        match text(name) {
            "P-256" => Curve::P256,
            "P-384" => Curve::P384,
            other => panic!("{other} is no curve this runner knows"),
        }
    }

    fn algorithm(name: &Value) -> Algorithm {
        Algorithm::from_jws(text(name)).unwrap()
    }

    fn jwk(key: &Value) -> Result<Jwk, &'static str> {
        Jwk::read_secret(&Secret::new(key.to_string())).map_err(|error| reason(&error))
    }

    fn public(input: &Value) -> Result<Value, &'static str> {
        let written = &input["written"];
        let key = match text(&input["form"]) {
            "pem" => PublicKey::from_pem(text(written)),
            "spki" => PublicKey::from_spki(&bytes(written)),
            "pkcs1" => PublicKey::from_pkcs1(&bytes(written)),
            "jwk" => {
                Jwk::read(written.to_string().as_bytes()).map(|jwk| jwk.public().unwrap().clone())
            }
            other => panic!("{other} is no form of a public key"),
        }
        .map_err(|error| reason(&error))?;
        // A key that was read is the same key once it is written and read
        // again, in every form it is written in.
        assert_eq!(PublicKey::from_spki(&key.to_spki()).as_ref(), Ok(&key));
        assert_eq!(PublicKey::from_pem(&key.to_pem()).as_ref(), Ok(&key));
        let again = Jwk::read(key.to_jwk().as_bytes()).unwrap();
        assert_eq!(again.public(), Some(&key));
        if let Some(pkcs1) = key.to_pkcs1() {
            assert_eq!(PublicKey::from_pkcs1(&pkcs1).as_ref(), Ok(&key));
        }
        Ok(json!({
            "kind": kind(key.kind()),
            "bits": key.bits(),
            "jwk": key.to_jwk(),
            "spki": STANDARD.encode(key.to_spki()),
        }))
    }

    fn private(input: &Value) -> Result<Value, &'static str> {
        let written = &input["written"];
        let der = |written: &Value| Secret::new(bytes(written));
        let key = match text(&input["form"]) {
            "pkcs8" => PrivateKey::from_pkcs8(der(written)),
            "pkcs1" => PrivateKey::from_pkcs1(&der(written)),
            "sec1" => PrivateKey::from_sec1(&der(written)),
            "pem" => {
                let label = text(&written["label"]);
                let armoured = format!(
                    "-----BEGIN {label}-----\n{}\n-----END {label}-----\n",
                    text(&written["body"])
                );
                PrivateKey::from_pem(&Secret::new(armoured))
            }
            "jwk" => Jwk::read_secret(&Secret::new(written.to_string()))
                .map(|jwk| jwk.private().unwrap().clone()),
            other => panic!("{other} is no form of a private key"),
        }
        .map_err(|error| reason(&error))?;
        // The key is the same key once it is written in its armour and
        // read again.
        let again = PrivateKey::from_pem(&key.to_pem()).unwrap();
        assert_eq!(again.pkcs8_der(), key.pkcs8_der());
        let half = seeded().public_half(&key).unwrap();
        Ok(json!({ "kind": kind(key.kind()), "public": half.to_jwk() }))
    }

    fn sign(input: &Value, expected: &Value) -> Result<Value, &'static str> {
        let (algorithm, key) = (algorithm(&input["algorithm"]), jwk(&input["key"])?);
        let message = message(input);
        let pure = seeded();
        let signature = pure
            .signed(algorithm, key.signing().unwrap(), &message)
            .map_err(|error| refusal(&error))?;
        if expected != &json!({ "ok": null }) {
            return Ok(json!(STANDARD.encode(signature)));
        }
        // A signature no vector can name holds by the public half of the
        // key that made it, and by no other message.
        let verifying = match key.signing().unwrap() {
            SigningKey::Private(private) => pure.public_half(private).unwrap(),
            SigningKey::Shared(_) => panic!("a shared key signs the same every time"),
        };
        let holds =
            |message: &[u8]| pure.verified(algorithm, (&verifying).into(), message, &signature);
        assert_eq!(holds(&message), Ok(true));
        assert_eq!(holds(b"another message"), Ok(false));
        Ok(Value::Null)
    }

    fn verify(input: &Value) -> Result<Value, &'static str> {
        let (algorithm, key) = (algorithm(&input["algorithm"]), jwk(&input["key"])?);
        RustCrypto::verifying()
            .verified(
                algorithm,
                key.verifying(),
                &message(input),
                &bytes(&input["signature"]),
            )
            .map(Value::Bool)
            .map_err(|error| refusal(&error))
    }

    /// The message a vector signs: its bytes, or its text as it is.
    fn message(input: &Value) -> Vec<u8> {
        match input.get("text") {
            Some(written) => text(written).as_bytes().to_vec(),
            None => bytes(&input["message"]),
        }
    }

    fn shared(input: &Value) -> SharedKey {
        SharedKey::new(Secret::new(bytes(&input["under"]))).unwrap()
    }

    fn seal(input: &Value) -> Result<Value, &'static str> {
        let bound = bytes(&input["bound"]);
        let sealing = Sealing::new(text(&input["purpose"]), &bound);
        pure(unhex(&input["nonce"]))
            .sealed(&shared(input), sealing, &bytes(&input["plain"]))
            .map(|sealed| json!(STANDARD.encode(sealed)))
            .map_err(|error| refusal(&error))
    }

    fn open(input: &Value) -> Result<Value, &'static str> {
        let bound = bytes(&input["bound"]);
        let sealing = Sealing::new(text(&input["purpose"]), &bound);
        pure(Vec::new())
            .opened(&shared(input), sealing, &bytes(&input["sealed"]))
            .map(|plain| json!(STANDARD.encode(plain.expose())))
            .map_err(|error| refusal(&error))
    }

    /// What this crate answers to the vector `case`, as the vector writes
    /// an answer.
    fn answer(case: &str, input: &Value, expected: &Value) -> Value {
        let nothing_or = |hex: Option<String>| Ok(hex.map_or(Value::Null, Value::String));
        let answered = if case.starts_with("key/public/") {
            public(input)
        } else if case.starts_with("key/private/") {
            private(input)
        } else if case.starts_with("ecdsa/from-der/") {
            let fixed = curve(&input["curve"]).signature_from_der(&unhex(&input["der"]));
            nothing_or(fixed.map(|fixed| hex(&fixed)))
        } else if case.starts_with("ecdsa/to-der/") {
            let der = curve(&input["curve"]).signature_to_der(&unhex(&input["fixed"]));
            nothing_or(der.map(|der| hex(&der)))
        } else if case.starts_with("sign/") {
            sign(input, expected)
        } else if case.starts_with("verify/") {
            verify(input)
        } else if case.starts_with("seal/") {
            seal(input)
        } else if case.starts_with("open/") {
            open(input)
        } else {
            panic!("{case} is no kind of case this runner knows");
        };
        match answered {
            Ok(answer) => json!({ "ok": answer }),
            Err(kind) => json!({ "error": kind }),
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        let cases = embedded::vectors()
            .into_iter()
            .map(|(path, text)| (path.clone(), (path, text)));
        answer_every(cases, |(path, text)| {
            let vector: Value = serde_json::from_str(text).unwrap();
            assert_eq!(vector["component"], "crypto");
            assert_eq!(vector["case"], path.as_str());
            let expected = vector["expect"].clone();
            let answered = answer(&path, &vector["input"], &expected);
            (expected, answered)
        })
        .unwrap();
    }
}
