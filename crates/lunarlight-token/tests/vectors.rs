//! The shared vectors of `vectors/token/`, run through this crate and the
//! pure-Rust implementation of `crypto`'s ports.
//!
//! What each kind of case holds and expects is written in
//! `vectors/token/README.md`, beside the form of a token. Every token and
//! hash a case expects was worked out by Python's `hmac` and `hashlib`, and
//! every Ed25519 signature by OpenSSL, so no case expects what this crate
//! made itself. The Ed25519 key is RFC 8037's appendix A.1, and the P-256
//! key a case refuses is RFC 7515's appendix A.3. Every code and kept code
//! was worked out by Python's `hmac` from the drawn bytes, and every TOTP
//! code by Python's `hmac` over SHA-1, RFC 6238's printed among them.

#[cfg(test)]
mod runner {
    use std::time::Duration;

    use jiff::Timestamp;
    use lunarlight_crypto::Jwk;
    use lunarlight_crypto_rustcrypto::RustCrypto;
    use lunarlight_secret::Secret;
    use lunarlight_testkit::vectors::{self, Vector};
    use lunarlight_testkit::{FakeRandom, StoppedClock, answered};
    use lunarlight_token::{
        Codes, Error, Expect, Hash, KeptCode, Keys, Mint, Signing, Token, Totp,
    };
    use serde_json::{Value, json};

    fn text(value: &Value) -> &str {
        value.as_str().unwrap()
    }

    fn whole(value: &Value) -> u64 {
        value.as_u64().unwrap()
    }

    fn unhex(value: &Value) -> Vec<u8> {
        vectors::unhex(text(value)).unwrap()
    }

    fn time(value: &Value) -> Timestamp {
        text(value).parse().unwrap()
    }

    /// An instant as a vector writes it: to the second, in UTC.
    fn written(at: Timestamp) -> String {
        at.strftime("%Y-%m-%dT%H:%M:%SZ").to_string()
    }

    fn crypto() -> RustCrypto<FakeRandom> {
        RustCrypto::new(FakeRandom::seeded(3))
    }

    fn jwk(value: &Value) -> Jwk {
        Jwk::read_secret(&Secret::new(value.to_string())).unwrap()
    }

    /// The key `entry` names, `{ "id", "jwk" }`, that signs.
    fn signing(entry: &Value) -> Result<Signing, Error> {
        let id = text(&entry["id"]);
        let key = jwk(&entry["jwk"]);
        match (key.shared(), key.private()) {
            (Some(shared), _) => Signing::hmac(id, shared.clone()),
            (_, Some(private)) => Signing::ed25519(id, private.clone()),
            _ => panic!("{id} is no key that signs"),
        }
    }

    /// The keys `entries` name, each `{ "id", "jwk" }`, that read.
    fn keys(entries: &Value) -> Result<Keys, Error> {
        entries
            .as_array()
            .unwrap()
            .iter()
            .try_fold(Keys::new(), |keys, entry| {
                let id = text(&entry["id"]);
                let key = jwk(&entry["jwk"]);
                match (key.shared(), key.public()) {
                    (Some(shared), _) => keys.hmac(id, shared.clone()),
                    (_, Some(public)) => keys.ed25519(id, public.clone()),
                    _ => panic!("{id} is no key that reads"),
                }
            })
    }

    fn mint(input: &Value) -> Result<Value, Error> {
        let signing = signing(&input["signing"])?;
        let lasts = Duration::from_secs(whole(&input["lasts"]));
        let mut asked = Mint::new(text(&input["purpose"]), lasts);
        if let Some(subject) = input.get("subject") {
            asked = asked.subject(text(subject));
        }
        if let Some(issuer) = input.get("issuer") {
            asked = asked.issuer(text(issuer));
        }
        if let Some(audience) = input.get("audience") {
            asked = asked.audience(text(audience));
        }
        let random = FakeRandom::of(unhex(&input["nonce"]));
        let clock = StoppedClock::at(time(&input["now"]));
        let minted = answered(signing.mint(&crypto(), &random, &clock, &asked)).unwrap()?;
        Ok(json!({
            "token": minted.token().expose(),
            "hash": minted.hash().to_string(),
            "issued": written(minted.issued()),
            "expires": written(minted.expires()),
        }))
    }

    fn read(input: &Value) -> Result<Value, Error> {
        let keys = keys(&input["keys"])?;
        let mut expect = Expect::new(text(&input["purpose"]));
        if let Some(leeway) = input.get("leeway") {
            expect = expect.leeway(Duration::from_secs(whole(leeway)));
        }
        if let Some(issuer) = input.get("issuer") {
            expect = expect.issuer(text(issuer));
        }
        if let Some(audience) = input.get("audience") {
            expect = expect.audience(text(audience));
        }
        let clock = StoppedClock::at(time(&input["now"]));
        let token = text(&input["token"]);
        let mut claims = answered(keys.read(&crypto(), &clock, token, &expect)).unwrap()?;
        if let Some(written) = input.get("written") {
            claims = claims.once(written.as_bool().unwrap())?;
        }
        Ok(json!({
            "key_id": claims.key_id(),
            "purpose": claims.purpose(),
            "issued": written(claims.issued()),
            "expires": written(claims.expires()),
            "subject": claims.subject(),
            "issuer": claims.issuer(),
            "hash": claims.hash().to_string(),
            "until": written(claims.spend().until()),
        }))
    }

    fn hash(path: &str, input: &Value) -> Result<Value, Error> {
        let token = text(&input["token"]);
        if path.starts_with("hash/of/") {
            let hash = Hash::of(token);
            assert_eq!(Hash::read(&hash.to_string()), Ok(hash));
            return Ok(json!(hash.to_string()));
        }
        let hash = if path.starts_with("hash/hex/") {
            Hash::read_hex(text(&input["hex"]))
        } else {
            Hash::read(text(&input["written"]))
        }?;
        Ok(json!(hash.holds(token)))
    }

    fn random(input: &Value) -> Result<Value, Error> {
        let token = Token::random(&FakeRandom::of(unhex(&input["drawn"])))?;
        Ok(json!({ "token": token.expose(), "hash": token.hash().to_string() }))
    }

    /// The codes `input` names: its key, `{ "kty": "oct", … }`, and its
    /// digits where it names them.
    fn codes(input: &Value) -> Result<Codes, Error> {
        let key = jwk(&input["key"]);
        let codes = Codes::new(key.shared().unwrap().clone())?;
        match input.get("digits") {
            Some(digits) => codes.digits(usize::try_from(whole(digits)).unwrap()),
            None => Ok(codes),
        }
    }

    fn code(path: &str, input: &Value) -> Result<Value, Error> {
        let codes = codes(input)?;
        let (purpose, subject) = (text(&input["purpose"]), text(&input["subject"]));
        if path.starts_with("code/mint/") {
            let random = FakeRandom::of(unhex(&input["drawn"]));
            let minted = codes.mint(&random, purpose, subject)?;
            assert_eq!(
                codes.kept(purpose, subject, minted.code().expose()),
                Ok(*minted.kept())
            );
            return Ok(json!({
                "code": minted.code().expose(),
                "kept": minted.kept().to_string(),
            }));
        }
        let kept = KeptCode::read(text(&input["kept"]))?;
        let holds = codes.holds(&kept, purpose, subject, text(&input["presented"]))?;
        Ok(json!(holds))
    }

    /// The TOTP secret `input` names in base32, of the digits it names.
    fn totp(input: &Value) -> Result<Totp, Error> {
        let totp = Totp::from_base32(text(&input["secret"]))?;
        match input.get("digits") {
            Some(digits) => totp.digits(usize::try_from(whole(digits)).unwrap()),
            None => Ok(totp),
        }
    }

    /// A step as a case writes it: a whole number, or none where it is
    /// another number or no number at all, which a host's reading of it
    /// refuses as the crate refuses a step past its last.
    fn step(value: &Value) -> Option<u64> {
        value.as_u64()
    }

    fn totp_case(path: &str, input: &Value) -> Result<Value, Error> {
        let totp = totp(input)?;
        if path.starts_with("totp/code/") {
            let Some(step) = step(&input["step"]) else {
                return Ok(json!({ "error": "bad_step" }));
            };
            return Ok(json!({ "ok": totp.code(step)?.expose() }));
        }
        if path.starts_with("totp/base32/") {
            let written = totp.base32();
            let again = Totp::from_base32(written.expose())?;
            assert_eq!(again.base32().expose(), written.expose());
            return Ok(json!({ "ok": written.expose() }));
        }
        if path.starts_with("totp/uri/") {
            let uri = totp.uri(text(&input["issuer"]), text(&input["account"]))?;
            return Ok(json!({ "ok": uri.expose() }));
        }
        let clock = StoppedClock::at(time(&input["now"]));
        let after = match input.get("after") {
            None => None,
            Some(after) => match step(after) {
                Some(after) => Some(after),
                None => return Ok(json!({ "error": "bad_step" })),
            },
        };
        Ok(json!({ "ok": totp.check(&clock, text(&input["presented"]), after)? }))
    }

    fn answer(path: &str, input: &Value) -> Value {
        let answer = match path.split('/').next().unwrap() {
            "mint" => mint(input),
            "read" | "once" => read(input),
            "hash" => hash(path, input),
            "random" => random(input),
            "code" => code(path, input),
            "totp" => {
                return totp_case(path, input)
                    .unwrap_or_else(|error| json!({ "error": error.kind() }));
            }
            other => panic!("{other} is no kind of case of token"),
        };
        match answer {
            Ok(answer) => json!({ "ok": answer }),
            Err(error) => json!({ "error": error.kind() }),
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/token"),
            "token",
            |vector: Vector| (vector.expect, answer(&vector.case, &vector.input)),
        )
        .unwrap();
    }
}
