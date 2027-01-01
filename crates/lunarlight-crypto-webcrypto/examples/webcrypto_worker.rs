//! The suites every implementation of the crypto ports passes, and every
//! case of crypto's vectors of the ports, as a module for a Worker, which
//! `workerd.rs` runs inside workerd. Each suite runs twice, the second time
//! over what the first drew. The vectors are read by the script that starts
//! workerd, which has the files, and handed over whole, so a vector added
//! since the last build is answered with the others.
//!
//! A case is answered through the ports alone, so it answers what every
//! other implementation answers. A signature that draws, ECDSA's and PSS's,
//! is checked by the key that made it and for no other message; every
//! other answer is compared. A check of RSA over SHA-1 is answered where
//! the build turns on `sha1`.

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
pub(crate) mod worker {
    use lunarlight_crypto::{
        AgreementPrivateKey, AgreementPublicKey, Algorithm, AuthSecret, Cipher, Coding,
        CryptoError, Curve, Jwk, KeyAgreement as _, PrivateKey, PublicKey, PushSealer as _,
        Sealer as _, Sealing, SharedKey, Signer as _, SigningKey, Subscription, Verifier as _,
        VerifyingKey,
    };
    use lunarlight_crypto_webcrypto::WebCrypto;
    use lunarlight_encoding::{decode_base64, encode_base64};
    use lunarlight_secret::Secret;
    use lunarlight_testkit::FakeRandom;
    use lunarlight_testkit::conformance::{
        key_agreement_conformance, push_sealer_conformance, sealer_conformance, signing_conformance,
    };
    use lunarlight_testkit::hosted::said;
    use lunarlight_testkit::vectors::{Vector, answer_every, unhex};
    use serde_json::{Value, json};
    use wasm_bindgen::prelude::*;

    /// The kinds of case the ports answer, by how a case's name starts.
    const PORTS: [&str; 11] = [
        "sign/",
        "verify/",
        "seal/",
        "open/",
        "agree/",
        "agreement-public/",
        "push-seal/",
        "push-open/",
        "coded-seal/",
        "coded-open/",
        "open-earlier/",
    ];

    /// What a case is answered where the vector cannot be read as its kind
    /// is written, which no vector expects.
    const UNREAD: &str = "the vector cannot be read";

    /// Runs the suites twice and answers every vector of the ports
    /// `vectors` holds, each a case and its text, and answers what failed.
    #[wasm_bindgen]
    pub async fn conformance(vectors: String) -> String {
        let crypto = WebCrypto::new(FakeRandom::seeded(7));
        let mut ran: Vec<Result<(), String>> = Vec::new();
        for _ in 0..2 {
            let signing = signing_conformance().run(&crypto).await;
            let sealing = sealer_conformance().run(&crypto).await;
            let agreeing = key_agreement_conformance().run(&crypto).await;
            let pushing = push_sealer_conformance().run(&crypto).await;
            for one in [signing, sealing, agreeing, pushing] {
                ran.push(one.map_err(|failed| failed.to_string()));
            }
        }
        ran.push(every_case_of_the_ports(&vectors).await);
        ran.push(a_key_signs_only_as_the_public_key_it_carries().await);
        said(ran)
    }

    /// The private key on P-256 whose scalar is `scalar` repeated, carrying
    /// the point of the scalar `carried` repeated.
    async fn ec_key(scalar: u8, carried: u8) -> Result<PrivateKey, String> {
        let crypto = WebCrypto::verifying();
        let point = |byte: u8| async move {
            let key = AgreementPrivateKey::new(&Secret::new(vec![byte; 32]))
                .map_err(|error| error.to_string())?;
            crypto
                .agreement_public(&key)
                .await
                .map_err(|error| error.to_string())
        };
        let carried = point(carried).await?;
        PrivateKey::from_ec(
            Curve::P256,
            &Secret::new(vec![scalar; 32]),
            carried.as_bytes(),
        )
        .map_err(|error| error.to_string())
    }

    /// The Ed25519 key of the seed `seed` repeated, carrying `carried` as
    /// RFC 5958's version 1 tags it, where it is given.
    fn ed25519_key(seed: u8, carried: Option<&[u8]>) -> Result<PrivateKey, String> {
        let version = u8::from(carried.is_some());
        let mut der = vec![
            0x02, 0x01, version, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x04, 0x22, 0x04, 0x20,
        ];
        der.extend([seed; 32]);
        if let Some(carried) = carried {
            der.extend([0x81, 0x21, 0x00]);
            der.extend(carried);
        }
        let length = u8::try_from(der.len()).map_err(|error| error.to_string())?;
        let mut whole = vec![0x30, length];
        whole.extend(der);
        PrivateKey::from_pkcs8(Secret::new(whole)).map_err(|error| error.to_string())
    }

    /// A key that carries its own public key signs, and that key is its
    /// public half; one that carries another's signs nothing and has none,
    /// whatever kind it is.
    async fn a_key_signs_only_as_the_public_key_it_carries() -> Result<(), String> {
        let crypto = WebCrypto::verifying();
        let unpaired = ed25519_key(3, None)?;
        let half = crypto
            .public(&unpaired)
            .await
            .map_err(|error| error.to_string())?;
        let lunarlight_crypto::Material::Ed25519(own) = half.material() else {
            return Err(format!("{half:?} is no Ed25519 key"));
        };
        let other = crypto
            .public(&ed25519_key(4, None)?)
            .await
            .map_err(|error| error.to_string())?;
        let lunarlight_crypto::Material::Ed25519(others) = other.material() else {
            return Err(format!("{other:?} is no Ed25519 key"));
        };
        let keys = [
            (
                Algorithm::EcdsaP256Sha256,
                ec_key(1, 1).await?,
                ec_key(1, 2).await?,
            ),
            (
                Algorithm::Ed25519,
                ed25519_key(3, Some(own.as_slice()))?,
                ed25519_key(3, Some(others.as_slice()))?,
            ),
        ];
        for (algorithm, paired, mispaired) in keys {
            let signature = crypto
                .sign(algorithm, SigningKey::Private(&paired), b"carried")
                .await
                .map_err(|error| format!("{algorithm:?} of its own: {error}"))?;
            let half = crypto
                .public(&paired)
                .await
                .map_err(|error| error.to_string())?;
            if Some(&half) != paired.carried().as_ref()
                || crypto
                    .verify(algorithm, (&half).into(), b"carried", &signature)
                    .await
                    != Ok(true)
            {
                return Err(format!(
                    "{algorithm:?}: {half:?} is not the half it carries"
                ));
            }
            let signed = crypto
                .sign(algorithm, SigningKey::Private(&mispaired), b"carried")
                .await;
            let public = crypto.public(&mispaired).await;
            if !matches!(signed, Err(CryptoError::Refused { .. }))
                || !matches!(public, Err(CryptoError::Refused { .. }))
            {
                return Err(format!(
                    "{algorithm:?} of another's key: {signed:?} and {public:?}"
                ));
            }
        }
        Ok(())
    }

    /// Answers every vector of the ports in `vectors`, and fails where
    /// there was none of a kind.
    async fn every_case_of_the_ports(vectors: &str) -> Result<(), String> {
        let cases: Vec<(String, String)> =
            serde_json::from_str(vectors).map_err(|error| error.to_string())?;
        let mut seen = [0_usize; PORTS.len()];
        let mut answers = Vec::new();
        for (case, text) in cases {
            let Some(at) = PORTS.iter().position(|kind| case.starts_with(kind)) else {
                continue;
            };
            // RSA over SHA-1 is checked only where a build turns on `sha1`;
            // a key of another kind is refused before that.
            let sha1 = case.starts_with("verify/")
                && text.contains("\"RsaPkcs1Sha1\"")
                && text.contains("\"RSA\"");
            if sha1 && !cfg!(feature = "sha1") {
                continue;
            }
            if let Some(count) = seen.get_mut(at) {
                *count = count.saturating_add(1);
            }
            let answered = match serde_json::from_str::<Vector>(&text) {
                Ok(vector) if vector.component == "crypto" && vector.case == case => {
                    let answer = match answer(at, &vector.input, &vector.expect).await {
                        Ok(answer) => json!({ "ok": answer }),
                        Err(kind) => json!({ "error": kind }),
                    };
                    (vector.expect, answer)
                }
                _ => (json!(case), json!(UNREAD)),
            };
            answers.push((case, answered));
        }
        answer_every(answers, |answered| answered).map_err(|failed| failed.to_string())?;
        if seen.contains(&0) {
            return Err(format!(
                "a kind of the ports had no case: {seen:?} of {PORTS:?}"
            ));
        }
        Ok(())
    }

    /// What the implementation answers the case of the kind at `at` in
    /// [`PORTS`], or the kind of its refusal.
    async fn answer(at: usize, input: &Value, expected: &Value) -> Result<Value, &'static str> {
        match at {
            0 => sign(input, expected).await,
            1 => verify(input).await,
            2 => seal(input).await,
            3 => open(input).await,
            4 => agree(input).await,
            5 => agreement_public(input).await,
            6 => push_seal(input).await,
            7 => push_open(input).await,
            8 => coded_seal(input).await,
            9 => coded_open(input).await,
            _ => open_earlier(input).await,
        }
    }

    /// What `input` holds at `name`.
    fn at<'a>(input: &'a Value, name: &str) -> Result<&'a Value, &'static str> {
        input.get(name).ok_or(UNREAD)
    }

    /// The text `input` holds at `name`.
    fn text<'a>(input: &'a Value, name: &str) -> Result<&'a str, &'static str> {
        at(input, name)?.as_str().ok_or(UNREAD)
    }

    /// The bytes the base64 `input` holds at `name` writes.
    fn bytes(input: &Value, name: &str) -> Result<Vec<u8>, &'static str> {
        decode_base64(text(input, name)?).ok_or(UNREAD)
    }

    /// The bytes the hex `input` holds at `name` writes, which a source of
    /// random bytes hands over.
    fn drawn(input: &Value, name: &str) -> Result<FakeRandom, &'static str> {
        unhex(text(input, name)?).map(FakeRandom::of).ok_or(UNREAD)
    }

    /// `bytes` in base64, as a vector writes what is answered.
    fn written(bytes: &[u8]) -> Value {
        json!(encode_base64(bytes))
    }

    /// The algorithm the case names: by its JWS name, or where JWS gives it
    /// none, by its name in the crate.
    fn algorithm(input: &Value) -> Result<Algorithm, &'static str> {
        let name = text(input, "algorithm")?;
        Algorithm::from_jws(name)
            .or_else(|| {
                Algorithm::ALL
                    .into_iter()
                    .find(|one| format!("{one:?}") == name)
            })
            .ok_or(UNREAD)
    }

    /// The message the case signs: its bytes, or its text as it is.
    fn message(input: &Value) -> Result<Vec<u8>, &'static str> {
        match input.get("text") {
            Some(_) => Ok(text(input, "text")?.as_bytes().to_vec()),
            None => bytes(input, "message"),
        }
    }

    /// The key a case names as a JWK.
    fn jwk(input: &Value) -> Result<Jwk, &'static str> {
        Jwk::read(at(input, "key")?.to_string().as_bytes()).map_err(|error| error.kind())
    }

    /// The signature of `sign/`, where the vector names it, and otherwise
    /// `null` once the signature made holds by the public half of the key
    /// that made it and for no other message.
    async fn sign(input: &Value, expected: &Value) -> Result<Value, &'static str> {
        let algorithm = algorithm(input)?;
        let key = jwk(input)?;
        let crypto = WebCrypto::new(FakeRandom::seeded(11));
        let signing = key.signing().ok_or(UNREAD)?;
        let message = message(input)?;
        let signature = crypto
            .sign(algorithm, signing, &message)
            .await
            .map_err(|error| error.kind())?;
        if expected != &json!({ "ok": null }) {
            return Ok(written(&signature));
        }
        let SigningKey::Private(private) = signing else {
            return Err("a shared key signs the same every time");
        };
        let half = crypto.public(private).await.map_err(|error| error.kind())?;
        let key = VerifyingKey::Public(&half);
        let holds = crypto.verify(algorithm, key, &message, &signature);
        let elsewhere = crypto.verify(algorithm, key, b"another message", &signature);
        match (holds.await, elsewhere.await) {
            (Ok(true), Ok(false)) => Ok(Value::Null),
            _ => Err("the signature made does not hold by its key alone"),
        }
    }

    /// Whether the signature of `verify/` holds.
    async fn verify(input: &Value) -> Result<Value, &'static str> {
        let algorithm = algorithm(input)?;
        let signature = bytes(input, "signature")?;
        let message = message(input)?;
        let crypto = WebCrypto::verifying();
        let held = if input.get("spki").is_some() {
            let key = PublicKey::from_spki(&bytes(input, "spki")?).map_err(|error| error.kind())?;
            crypto
                .verify(algorithm, (&key).into(), &message, &signature)
                .await
        } else {
            let key = jwk(input)?;
            crypto
                .verify(algorithm, key.verifying(), &message, &signature)
                .await
        };
        held.map(Value::Bool).map_err(|error| error.kind())
    }

    /// The key a case seals or opens under, and its bound data and cipher,
    /// AES-256-GCM where it names none.
    fn sealing_parts(input: &Value) -> Result<(SharedKey, Vec<u8>, Cipher), &'static str> {
        let key =
            SharedKey::new(Secret::new(bytes(input, "under")?)).map_err(|error| error.kind())?;
        let cipher = match input.get("cipher") {
            Some(_) => Cipher::named(text(input, "cipher")?).ok_or(UNREAD)?,
            None => Cipher::Aes256Gcm,
        };
        Ok((key, bytes(input, "bound")?, cipher))
    }

    /// The sealed value of `seal/`, under the salt and the nonce the case
    /// draws.
    async fn seal(input: &Value) -> Result<Value, &'static str> {
        let (key, bound, cipher) = sealing_parts(input)?;
        let sealing = Sealing::new(text(input, "purpose")?, &bound).with_cipher(cipher);
        let crypto = WebCrypto::new(drawn(input, "drawn")?);
        let plain = bytes(input, "plain")?;
        let sealed = crypto
            .seal(&key, sealing, &plain)
            .await
            .map_err(|error| error.kind())?;
        Ok(written(&sealed))
    }

    /// What the sealed value of `open/` holds.
    async fn open(input: &Value) -> Result<Value, &'static str> {
        let (key, bound, cipher) = sealing_parts(input)?;
        let sealing = Sealing::new(text(input, "purpose")?, &bound).with_cipher(cipher);
        let crypto = WebCrypto::new(FakeRandom::of(Vec::new()));
        let sealed = bytes(input, "sealed")?;
        let plain = crypto
            .open(&key, sealing, &sealed)
            .await
            .map_err(|error| error.kind())?;
        Ok(written(plain.expose()))
    }

    /// What the sealed value of `open-earlier/` holds.
    async fn open_earlier(input: &Value) -> Result<Value, &'static str> {
        let (key, bound, cipher) = sealing_parts(input)?;
        let sealing = Sealing::new(text(input, "purpose")?, &bound).with_cipher(cipher);
        let crypto = WebCrypto::new(FakeRandom::of(Vec::new()));
        let sealed = bytes(input, "sealed")?;
        let plain = crypto
            .open_earlier(&key, sealing, &sealed)
            .await
            .map_err(|error| error.kind())?;
        Ok(written(plain.expose()))
    }

    /// The private key on P-256 a case names.
    fn agreement_key(input: &Value) -> Result<AgreementPrivateKey, &'static str> {
        AgreementPrivateKey::new(&Secret::new(bytes(input, "private")?))
            .map_err(|error| error.kind())
    }

    /// The point on P-256 a case names.
    fn agreement_point(input: &Value) -> Result<AgreementPublicKey, &'static str> {
        AgreementPublicKey::new(&bytes(input, "public")?).map_err(|error| error.kind())
    }

    /// The `auth` secret a case names.
    fn auth(input: &Value) -> Result<AuthSecret, &'static str> {
        AuthSecret::new(&Secret::new(bytes(input, "auth")?)).map_err(|error| error.kind())
    }

    /// The secret of `agree/`.
    async fn agree(input: &Value) -> Result<Value, &'static str> {
        let (key, point) = (agreement_key(input)?, agreement_point(input)?);
        let secret = WebCrypto::verifying()
            .agree(&key, &point)
            .await
            .map_err(|error| error.kind())?;
        Ok(written(secret.expose()))
    }

    /// The public half of `agreement-public/`.
    async fn agreement_public(input: &Value) -> Result<Value, &'static str> {
        let key = agreement_key(input)?;
        let half = WebCrypto::verifying()
            .agreement_public(&key)
            .await
            .map_err(|error| error.kind())?;
        Ok(written(half.as_bytes()))
    }

    /// The push message of `push-seal/`, from the bytes the case draws.
    async fn push_seal(input: &Value) -> Result<Value, &'static str> {
        let to = Subscription::new(agreement_point(input)?, auth(input)?);
        let padding = at(input, "padding")?.as_u64().ok_or(UNREAD)?;
        let padding = usize::try_from(padding).map_err(|_| UNREAD)?;
        let crypto = WebCrypto::new(drawn(input, "drawn")?);
        let plain = bytes(input, "plain")?;
        let sealed = crypto
            .seal_push(&to, &plain, padding)
            .await
            .map_err(|error| error.kind())?;
        Ok(written(&sealed))
    }

    /// What the push message of `push-open/` holds.
    async fn push_open(input: &Value) -> Result<Value, &'static str> {
        let (key, auth) = (agreement_key(input)?, auth(input)?);
        let crypto = WebCrypto::new(FakeRandom::of(Vec::new()));
        let sealed = bytes(input, "sealed")?;
        let plain = crypto
            .open_push(&key, &auth, &sealed)
            .await
            .map_err(|error| error.kind())?;
        Ok(written(plain.expose()))
    }

    /// The coded body of `coded-seal/`, under the salt the case draws.
    async fn coded_seal(input: &Value) -> Result<Value, &'static str> {
        let record_size = at(input, "record_size")?.as_u64().ok_or(UNREAD)?;
        let record_size = u32::try_from(record_size).map_err(|_| UNREAD)?;
        let key_id = bytes(input, "key_id")?;
        let key =
            SharedKey::new(Secret::new(bytes(input, "under")?)).map_err(|error| error.kind())?;
        let crypto = WebCrypto::new(drawn(input, "drawn")?);
        let plain = bytes(input, "plain")?;
        let coding = Coding::new(record_size, &key_id);
        let sealed = crypto
            .seal_coded(&key, coding, &plain)
            .await
            .map_err(|error| error.kind())?;
        Ok(written(&sealed))
    }

    /// What the coded body of `coded-open/` holds.
    async fn coded_open(input: &Value) -> Result<Value, &'static str> {
        let key =
            SharedKey::new(Secret::new(bytes(input, "under")?)).map_err(|error| error.kind())?;
        let crypto = WebCrypto::new(FakeRandom::of(Vec::new()));
        let sealed = bytes(input, "sealed")?;
        let plain = crypto
            .open_coded(&key, &sealed)
            .await
            .map_err(|error| error.kind())?;
        Ok(written(plain.expose()))
    }
}
