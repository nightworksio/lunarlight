//! Every vector under `vectors/openid/`, answered by this crate.
//!
//! What a vector's `input` and `expect` hold is in
//! `vectors/openid/README.md`, for every implementation that reads them.
//! The whole directory is read when the test runs, so a vector added since
//! the last build is answered with the others, and none is left out of a
//! list.

#[cfg(test)]
mod runner {
    use std::time::Duration;

    use jiff::Timestamp;
    use lunarlight_crypto::{Algorithm, JwkSet};
    use lunarlight_crypto_rustcrypto::RustCrypto;
    use lunarlight_openid::{FEWEST_RSA_BITS, IdToken, Rules, TokenError};
    use lunarlight_secret::Secret;
    use lunarlight_testkit::vectors::{Vector, without_seams};
    use lunarlight_testkit::{StoppedClock, answered};
    use serde_json::{Value, json};

    /// The pure implementation of the ports, taking RSA keys from the size
    /// every implementation takes them. It answers at once.
    fn verifier() -> RustCrypto<()> {
        RustCrypto::verifying().taking_rsa_from(FEWEST_RSA_BITS)
    }

    fn list(value: &Value) -> impl Iterator<Item = &Value> {
        value.as_array().into_iter().flatten()
    }

    /// The rules an input states.
    fn rules(given: &Value) -> Rules {
        let texts = |name: &str| list(&given[name]).map(|text| text.as_str().unwrap());
        let (mut issuers, mut audiences) = (texts("issuers"), texts("audiences"));
        let (issuer, audience) = (issuers.next().unwrap(), audiences.next().unwrap());
        let mut rules = match given["profile"].as_str() {
            None | Some("id_token") => Rules::new(issuer, audience),
            Some("jwt") => Rules::jwt(issuer, audience),
            Some(other) => panic!("{other} is no profile"),
        };
        rules = issuers.fold(rules, Rules::with_issuer);
        rules = audiences.fold(rules, Rules::with_audience);
        if let Some(party) = given["party"].as_str() {
            rules = rules.party(party);
        }
        if let Some(nonce) = given["nonce"].as_str() {
            rules = rules.nonce(Secret::new(nonce.to_owned()));
        }
        if let Some(access_token) = given["access_token"].as_str() {
            rules = rules.access_token(Secret::new(access_token.to_owned()));
        }
        if let Some(code) = given["code"].as_str() {
            rules = rules.code(Secret::new(code.to_owned()));
        }
        if given["require_hashes"].as_bool() == Some(true) {
            rules = rules.require_hashes();
        }
        if given.get("algorithms").is_some() {
            let named: Vec<Algorithm> = texts("algorithms")
                .map(|name| Algorithm::from_jws(name).unwrap())
                .collect();
            rules = rules.algorithms(&named);
        }
        let seconds = |name: &str| given[name].as_u64().map(Duration::from_secs);
        if let Some(leeway) = seconds("leeway") {
            rules = rules.leeway(leeway);
        }
        if let Some(max_age) = seconds("max_age") {
            rules = rules.max_age(max_age);
        }
        if let Some(lifetime) = seconds("lifetime") {
            rules = rules.lifetime(lifetime);
        }
        if let Some(bits) = given["fewest_rsa_bits"].as_u64() {
            rules = rules.fewest_rsa_bits(usize::try_from(bits).unwrap());
        }
        given["claims"]
            .as_object()
            .into_iter()
            .flatten()
            .fold(rules, |rules, (name, pattern)| {
                rules.claim(name, pattern.as_str().unwrap())
            })
    }

    /// The token an input presents, checked at its `now`: where it says
    /// `screen`, screened first with no key, and refused by the screen
    /// where it would be. A token the screen passes is checked whole; one
    /// the check accepts, the screen always passes.
    fn checked(given: &Value) -> Result<IdToken, TokenError> {
        let now: Timestamp = given["now"].as_str().unwrap().parse().unwrap();
        let written = given["token"].as_str().unwrap();
        let (rules, verifier, clock) = (rules(given), verifier(), StoppedClock::at(now));
        let screen = rules.screen(written, &clock);
        if given["screen"].as_bool() == Some(true) {
            screen.as_ref().map_err(Clone::clone)?;
        }
        let Ok(keys) = JwkSet::read(given["jwks"].to_string().as_bytes()) else {
            return Err(TokenError::UnusableKey);
        };
        let accepted = answered(rules.check(&verifier, written, &keys, &clock)).unwrap()?;
        assert!(
            screen.is_ok(),
            "the screen refuses a token the check accepts"
        );
        Ok(accepted)
    }

    #[test]
    fn every_vector_is_answered() {
        lunarlight_testkit::vectors::answer_vectors_with(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/openid"),
            "openid",
            |_, text| Some(without_seams(&text)),
            |vector: Vector| {
                assert!(vector.case.starts_with("check/"), "{}", vector.case);
                let answer = match checked(&vector.input) {
                    Ok(token) => json!({ "ok": { "id": token.id() } }),
                    Err(TokenError::OutsideTolerance { timing }) => {
                        json!({ "error": "outside_tolerance", "timing": timing.name() })
                    }
                    Err(refused) => json!({ "error": refused.kind() }),
                };
                (vector.expect, answer)
            },
        )
        .unwrap();
    }
}
