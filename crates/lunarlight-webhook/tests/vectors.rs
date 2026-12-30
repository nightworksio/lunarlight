//! Every vector under `vectors/webhook/`, answered by this crate.
//!
//! What a vector's `input` and `expect` hold is in
//! `vectors/webhook/README.md`, for every implementation that reads them. The
//! whole directory is read when the test runs, so a vector added since the
//! last build is answered with the others, and none is left out of a list.
//!
//! The sending side is held by the same vectors: every delivery a vector
//! accepts as signed is signed again, with each of its keys, at the time
//! it carries, and the headers that come out are verified as the vector's
//! own were, to the same answer. For the two schemes signed with Ed25519,
//! whose vectors hold public keys alone, it is signed with the key of the
//! first example of RFC 8032, and verified with its public half. The
//! vectors under `sign/` sign a delivery and answer its headers, or why it
//! is not signed; without the `sign` feature they are passed over.

#[cfg(test)]
mod runner {
    use jiff::{SignedDuration, Timestamp};
    use lunarlight_crypto::JwkSet;
    use lunarlight_crypto_rustcrypto::RustCrypto;
    use lunarlight_http::Headers;
    use lunarlight_secret::Secret;
    use lunarlight_testkit::vectors::{Vector, described, without_seams};
    use lunarlight_testkit::{FakeSeen, StoppedClock, answered};
    use lunarlight_webhook::{
        Encoding, Hash, Key, Keys, MOST_SIGNATURES, Refused, Scheme, Seen, Sent, Verified, openid,
        vendors, verify, verify_sent,
    };
    use serde_json::{Value, json};

    /// The pure implementation of the ports, taking RSA keys from the size
    /// every implementation takes them. It answers at once.
    fn verifier() -> RustCrypto<()> {
        RustCrypto::verifying().taking_rsa_from(openid::FEWEST_RSA_BITS)
    }

    /// Where the vectors of `webhook` are.
    const VECTORS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/webhook");

    /// Every vector under `vectors/webhook/`, without its seams, read when
    /// the test runs, for the tests that look over them all at once.
    fn vectors() -> Vec<Vector> {
        lunarlight_testkit::vectors::read(VECTORS)
            .unwrap()
            .into_iter()
            .map(|(_, text)| serde_json::from_str(&without_seams(&text)).unwrap())
            .collect()
    }

    fn list(value: &Value) -> impl Iterator<Item = &Value> {
        value.as_array().into_iter().flatten()
    }

    /// The scheme an input names or describes, with the tolerance and the
    /// bound on its signatures the input sets: each a number, taken whole
    /// with its fraction dropped, and as the nearer end of its bounds
    /// where it is outside them, however far, as the README says.
    fn scheme(input: &Value) -> Scheme<'_> {
        let mut scheme = described_scheme(input);
        if let Some(seconds) = input["tolerance"].as_f64() {
            let longest = if seconds < 0.0 {
                SignedDuration::MIN
            } else {
                SignedDuration::MAX
            };
            let tolerance = SignedDuration::try_from_secs_f64(seconds).unwrap_or(longest);
            scheme = scheme.tolerance(tolerance);
        }
        if let Some(most) = input["most_signatures"].as_f64() {
            let whole = (1..=MOST_SIGNATURES)
                .rev()
                .find(|&count| most >= f64::from(u32::try_from(count).unwrap()))
                .unwrap_or(0);
            scheme = scheme.most_signatures(whole);
        }
        scheme
    }

    fn described_scheme(input: &Value) -> Scheme<'_> {
        if let Some(vendor) = input["vendor"].as_str() {
            return vendors::named(vendor).unwrap_or_else(|| panic!("{vendor} is no vendor"));
        }
        let own = &input["scheme"];
        let text = |name: &str| own[name].as_str().unwrap();
        match text("kind") {
            "body" => Scheme::body(
                text("header"),
                text("prefix"),
                match text("hash") {
                    "sha1" => Hash::Sha1,
                    "sha256" => Hash::Sha256,
                    other => panic!("{other} is no hash"),
                },
                match text("encoding") {
                    "hex" => Encoding::Hex,
                    "base64" => Encoding::Base64,
                    other => panic!("{other} is no encoding"),
                },
            ),
            "stamped" => match own["label"].as_str() {
                None => Scheme::stamped(text("header")),
                Some(label) => Scheme::stamped_labelled(text("header"), label),
            },
            "token" => Scheme::token(text("header")),
            other => panic!("{other} is no scheme"),
        }
    }

    /// The vectors of an ID token, which the `id-token` feature answers.
    #[cfg(feature = "id-token")]
    mod id_token {
        use std::time::Duration;

        use jiff::Timestamp;
        use lunarlight_crypto::{Algorithm, JwkSet};
        use lunarlight_http::Headers;
        use lunarlight_secret::Secret;
        use lunarlight_testkit::{StoppedClock, answered};
        use lunarlight_webhook::{Refused, Verified, openid};
        use serde_json::{Value, json};

        use super::{list, verifier};

        /// The rules an `id_token` input states.
        fn rules(given: &Value) -> openid::Rules {
            let texts = |name: &str| list(&given[name]).map(|text| text.as_str().unwrap());
            let (mut issuers, mut audiences) = (texts("issuers"), texts("audiences"));
            let (issuer, audience) = (issuers.next().unwrap(), audiences.next().unwrap());
            let mut rules = match given["profile"].as_str() {
                None | Some("id_token") => openid::Rules::new(issuer, audience),
                Some("jwt") => openid::Rules::jwt(issuer, audience),
                Some(other) => panic!("{other} is no profile"),
            };
            rules = issuers.fold(rules, openid::Rules::with_issuer);
            rules = audiences.fold(rules, openid::Rules::with_audience);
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

        /// The ID token an `id_token` input presents, checked at `now`: where
        /// it says `screen`, screened first with no key, and refused by the
        /// screen where it would be. A token the screen passes is checked whole;
        /// one the check accepts, the screen always passes.
        pub(super) fn id_token(given: &Value, now: Timestamp) -> Result<Verified, Refused> {
            let written = given["token"].as_str().unwrap();
            let (rules, verifier, clock) = (rules(given), verifier(), StoppedClock::at(now));
            let screened = given["screen"].as_bool() == Some(true);
            let screen = rules.screen(written, &clock);
            if screened {
                screen.as_ref().map_err(Clone::clone)?;
            }
            let keys = JwkSet::read(given["jwks"].to_string().as_bytes())?;
            let accepted = answered(rules.check(&verifier, written, &keys, &clock)).unwrap()?;
            assert!(
                screen.is_ok(),
                "the screen refuses a token the check accepts"
            );
            Ok(accepted.verified().clone())
        }

        /// The Bot Framework's token a `bot_framework` input's delivery
        /// carries, checked at `now` with the keys of its set endorsed for
        /// its channel.
        pub(super) fn bot_framework(
            given: &Value,
            headers: &Headers,
            now: Timestamp,
        ) -> Result<Verified, Refused> {
            let text = |name: &str| given[name].as_str().unwrap();
            let cloud = given["cloud"]
                .as_str()
                .map_or(openid::BotFramework::Public, |name| {
                    openid::BotFramework::named(name).unwrap()
                });
            let set = given["jwks"].to_string();
            let keys = openid::BotFramework::endorsed(set.as_bytes(), text("channel"))?;
            let clock = StoppedClock::at(now);
            let crypto = verifier();
            let checked = cloud.verify(&crypto, headers, text("app_id"), &keys, &clock);
            Ok(answered(checked).unwrap()?.verified().clone())
        }

        /// The answer to an `endorsement` input: the ids of the keys of its
        /// set endorsed for its channel, as they were read, and of those
        /// passed over.
        pub(super) fn endorsement(given: &Value) -> Value {
            let set = given["jwks"].to_string();
            let channel = given["channel"].as_str().unwrap();
            match openid::BotFramework::endorsement(set.as_bytes(), channel) {
                Ok(endorsement) => json!({ "ok": {
                    "endorsed": endorsement.keys().iter().map(|key| key.id()).collect::<Vec<_>>(),
                    "passed_over": endorsement.passed_over(),
                } }),
                Err(refused) => json!({ "error": refused.kind() }),
            }
        }
    }

    fn answer(input: &Value) -> Result<Verified, Refused> {
        let text = |name: &str| input[name].as_str();
        let now: Timestamp = text("now").unwrap().parse().unwrap();
        let headers = Headers::received(
            list(&input["headers"])
                .map(|header| (header[0].as_str().unwrap(), header[1].as_str().unwrap())),
        );
        if let Some(given) = input.get("openid") {
            let keys = JwkSet::read(given["jwks"].to_string().as_bytes())?;
            let given = |name: &str| given[name].as_str().unwrap();
            let expected = openid::Expected::google(given("audience"), given("email"));
            let clock = StoppedClock::at(now);
            return answered(openid::verify(
                &verifier(),
                &headers,
                &keys,
                &expected,
                &clock,
            ))
            .unwrap();
        }
        #[cfg(feature = "id-token")]
        if let Some(given) = input.get("id_token") {
            return once(input, id_token::id_token(given, now)?, now);
        }
        #[cfg(feature = "id-token")]
        if let Some(given) = input.get("bot_framework") {
            return once(input, id_token::bot_framework(given, &headers, now)?, now);
        }
        let body = &described::bytes(input, "body").unwrap();
        let keys: Keys = list(&input["keys"])
            .map(|key| {
                let secret = Key::new(Secret::new(key["secret"].as_str().unwrap()));
                match key["id"].as_str() {
                    Some(id) => secret.with_id(id),
                    None => secret,
                }
            })
            .collect();
        let scheme = scheme(input);
        let (crypto, clock) = (verifier(), StoppedClock::at(now));
        let verified = match text("method").zip(text("url")) {
            Some((method, url)) => {
                let sent = Sent::new(method, url);
                answered(verify_sent(
                    &crypto, &scheme, sent, &headers, body, &keys, &clock,
                ))
            }
            None => answered(verify(&crypto, &scheme, &headers, body, &keys, &clock)),
        }
        .unwrap()?;
        once(input, verified, now)
    }

    /// The delivery, asked to be new where the input lists what was seen.
    fn once(input: &Value, verified: Verified, now: Timestamp) -> Result<Verified, Refused> {
        match input.get("seen") {
            Some(listed) => {
                let seen = FakeSeen::default();
                for id in list(listed).filter_map(Value::as_str) {
                    answered(seen.insert(id, Timestamp::MAX)).unwrap().unwrap();
                }
                answered(verified.once(&seen, now)).unwrap()
            }
            None => Ok(verified),
        }
    }

    #[test]
    fn every_vector_is_answered() {
        lunarlight_testkit::vectors::answer_vectors_with(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/webhook"),
            "webhook",
            // Without the `id-token` feature, the vectors of an ID token and
            // of the Bot Framework's are passed over: nothing here checks
            // one. Without `sign`, nor are those of signing.
            |case, text| {
                let token = case.starts_with("id-token/") || case.starts_with("bot-framework/");
                let held = (cfg!(feature = "id-token") || !token)
                    && (cfg!(feature = "sign") || !case.starts_with("sign/"));
                held.then(|| without_seams(&text))
            },
            |vector: Vector| {
                #[cfg(feature = "id-token")]
                if let Some(given) = vector.input.get("endorsement") {
                    return (vector.expect, id_token::endorsement(given));
                }
                #[cfg(feature = "sign")]
                if let Some(given) = vector.input.get("sign") {
                    let answer = match signed::signing(given) {
                        Ok(written) => json!({ "ok": written.headers() }),
                        Err(unsigned) => json!({ "error": unsigned.kind() }),
                    };
                    return (vector.expect, answer);
                }
                let answer = match answer(&vector.input) {
                    Ok(verified) => json!({ "ok": {
                        "proof": verified.proof().name(),
                        "id": verified.id(),
                        "key": verified.key(),
                        "digest": verified.digest(),
                    } }),
                    Err(Refused::OutsideTolerance { timing }) => {
                        json!({ "error": "outside_tolerance", "timing": timing.name() })
                    }
                    Err(refused) => json!({ "error": refused.kind() }),
                };
                (vector.expect, answer)
            },
        )
        .unwrap();
    }

    #[test]
    fn every_vendor_has_a_vector_it_accepts_and_one_it_refuses() {
        let vectors = vectors();
        for vendor in vendors::ALL {
            for answer in ["ok", "error"] {
                let held = vectors.iter().any(|vector| {
                    vector.input["vendor"] == vendor.name() && vector.expect.get(answer).is_some()
                });
                assert!(held, "{} has no vector with {answer}", vendor.name());
            }
        }
    }

    /// The sending side, held by the vectors that verify.
    #[cfg(feature = "sign")]
    mod signed {
        use std::collections::BTreeMap;

        use lunarlight_crypto::PrivateKey;
        use lunarlight_testkit::FakeRandom;
        use lunarlight_testkit::vectors::unhex;
        use lunarlight_webhook::{Outgoing, SendingKey, SignedHeaders, Unsigned};

        use super::*;

        /// The secret key and the public key of RFC 8032's first example.
        const SEED: &str = "9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60";
        const PUBLIC: &str = "d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a";

        /// The schemes signed with Ed25519, whose vectors hold public keys.
        const ED25519: [&str; 2] = ["discord", "standard_webhooks_asymmetric"];

        /// The headers that sign `outgoing` under `scheme` with `key`, through
        /// the pure implementation of the ports, which answers at once. An
        /// Ed25519 signature draws nothing from its source of random bytes.
        fn sign(
            scheme: &Scheme<'_>,
            key: SendingKey<'_>,
            outgoing: &Outgoing<'_>,
        ) -> Result<SignedHeaders, Unsigned> {
            let signer = RustCrypto::new(FakeRandom::seeded(7));
            answered(lunarlight_webhook::sign(&signer, scheme, key, outgoing)).unwrap()
        }

        /// RFC 8032's first key, made from its seed.
        fn private() -> PrivateKey {
            PrivateKey::from_ed25519(&Secret::new(unhex(SEED).unwrap())).unwrap()
        }

        /// The time a delivery's headers carry, as Unix seconds or, where
        /// it is too large to be seconds, milliseconds: in a header of its
        /// own, as a `t=` entry, or before a `;`.
        fn signed_at(headers: &[(String, String)]) -> Option<Timestamp> {
            let digits = |text: &str| -> Option<i64> {
                (!text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit()))
                    .then(|| text.parse().ok())
                    .flatten()
            };
            let found = headers.iter().find_map(|(name, value)| {
                if name.to_ascii_lowercase().contains("timestamp") {
                    return digits(value);
                }
                value
                    .split(',')
                    .find_map(|entry| entry.trim().strip_prefix("t=").and_then(digits))
                    .or_else(|| value.split_once(';').and_then(|(time, _)| digits(time)))
            })?;
            if found > 100_000_000_000 {
                Timestamp::from_millisecond(found).ok()
            } else {
                Timestamp::from_second(found).ok()
            }
        }

        fn headers(input: &Value) -> Vec<(String, String)> {
            list(&input["headers"])
                .map(|pair| {
                    let text = |at: usize| pair[at].as_str().unwrap().to_owned();
                    (text(0), text(1))
                })
                .collect()
        }

        /// The keys of a vector's input.
        fn keys(input: &Value) -> Vec<Key> {
            list(&input["keys"])
                .map(|key| {
                    let secret = Key::new(Secret::new(key["secret"].as_str().unwrap()));
                    match key["id"].as_str() {
                        Some(id) => secret.with_id(id),
                        None => secret,
                    }
                })
                .collect()
        }

        /// The headers that sign the delivery a vector of `sign/` describes.
        pub(super) fn signing(given: &Value) -> Result<SignedHeaders, Unsigned> {
            let body = described::bytes(given, "body").unwrap();
            let at: Timestamp = given["at"].as_str().unwrap().parse().unwrap();
            let mut outgoing = Outgoing::new(&body, at);
            if let Some(id) = given["id"].as_str() {
                outgoing = outgoing.id(id);
            }
            if let Some((method, url)) = given["method"].as_str().zip(given["url"].as_str()) {
                outgoing = outgoing.sent(Sent::new(method, url));
            }
            let held = &given["key"];
            let key = Key::new(Secret::new(held["secret"].as_str().unwrap()));
            let key = match held["id"].as_str() {
                Some(id) => key.with_id(id),
                None => key,
            };
            sign(&scheme(given), SendingKey::Shared(&key), &outgoing)
        }

        /// The delivery of `input` signed again, each time with the keys it
        /// is to be verified with.
        fn signed_again(case: &str, input: &Value) -> Vec<(SignedHeaders, Value)> {
            let scheme = scheme(input);
            let carried = headers(input);
            let now: Timestamp = input["now"].as_str().unwrap().parse().unwrap();
            let body = described::bytes(input, "body").unwrap();
            let id = carried
                .iter()
                .find(|(name, _)| name.eq_ignore_ascii_case("webhook-id"))
                .map(|(_, id)| id.as_str());
            let mut outgoing = Outgoing::new(&body, signed_at(&carried).unwrap_or(now));
            if let Some(id) = id {
                outgoing = outgoing.id(id);
            }
            if let Some((method, url)) = input["method"].as_str().zip(input["url"].as_str()) {
                outgoing = outgoing.sent(Sent::new(method, url));
            }
            if ED25519.contains(&scheme.name()) {
                let id = list(&input["keys"]).find_map(|key| key["id"].as_str());
                let public = if scheme.name() == "discord" {
                    PUBLIC.to_owned()
                } else {
                    format!(
                        "whpk_{}",
                        lunarlight_encoding::encode_base64(&unhex(PUBLIC).unwrap())
                    )
                };
                let private = private();
                let written = sign(&scheme, SendingKey::Private(&private, id), &outgoing).unwrap();
                return vec![(written, json!([{ "secret": public, "id": id }]))];
            }
            keys(input)
                .iter()
                .filter_map(
                    |key| match sign(&scheme, SendingKey::Shared(key), &outgoing) {
                        Ok(written) => Some((written, input["keys"].clone())),
                        Err(Unsigned::UnusableKey) => None,
                        Err(unsigned) => panic!("{case}: {unsigned}"),
                    },
                )
                .collect()
        }

        #[test]
        fn every_signed_delivery_is_signed_again_to_the_same_answer() {
            let mut signed: BTreeMap<String, usize> = BTreeMap::new();
            let mut reproduced: BTreeMap<String, usize> = BTreeMap::new();
            for vector in vectors() {
                let (case, input) = (&vector.case, &vector.input);
                let by_key = input.get("openid").is_none() && input.get("id_token").is_none();
                if vector.expect["ok"]["proof"] != "signed" || !by_key {
                    continue;
                }
                let name = scheme(input).name().to_owned();
                let carried = headers(input);
                let again = signed_again(case, input);
                assert!(!again.is_empty(), "{case}: no key signs it");
                for (written, keys) in again {
                    let mut sent = input.clone();
                    sent["headers"] = json!(written.headers());
                    sent["keys"] = keys;
                    let verified =
                        answer(&sent).unwrap_or_else(|refused| panic!("{case}: {refused}"));
                    // The keys it is signed again with are this test's own, so
                    // the key that held is not the vector's to say.
                    let answered = json!({ "ok": {
                        "proof": verified.proof().name(),
                        "id": verified.id(),
                        "digest": verified.digest(),
                    } });
                    let mut expected = vector.expect.clone();
                    expected["ok"].as_object_mut().unwrap().remove("key");
                    assert_eq!(answered, expected, "{case}");
                    *signed.entry(name.clone()).or_default() += 1;
                    let same = written.headers().iter().all(|(name, value)| {
                        carried
                            .iter()
                            .any(|(own, its)| own.eq_ignore_ascii_case(name) && its == value)
                    });
                    if same {
                        *reproduced.entry(name.clone()).or_default() += 1;
                    }
                }
            }
            for vendor in vendors::ALL {
                let key = Key::new(Secret::new("x"));
                let outgoing = Outgoing::new(b"", Timestamp::UNIX_EPOCH);
                if sign(vendor, SendingKey::Shared(&key), &outgoing) == Err(Unsigned::Presented) {
                    continue;
                }
                let name = vendor.name();
                assert!(signed.contains_key(name), "{name} is signed by no vector");
                let exact = ED25519.contains(&name) || reproduced.contains_key(name);
                assert!(exact, "{name} is signed as no vector carries it");
            }
        }
    }
}
