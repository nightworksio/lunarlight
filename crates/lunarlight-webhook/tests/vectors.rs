//! Every vector under `vectors/webhook/`, answered by this crate.
//!
//! What a vector's `input` and `expect` hold is in
//! `vectors/webhook/README.md`, for every implementation that reads them. The
//! whole directory is built into the test, because a component reads no file
//! and a list would leave one out.

#[cfg(test)]
mod runner {
    use std::time::Duration;

    use include_dir::{Dir, DirEntry, include_dir};
    use jiff::Timestamp;
    use lunarlight_http::Headers;
    use lunarlight_secret::Secret;
    use lunarlight_testkit::vectors::answer_every;
    use lunarlight_testkit::{FakeClock, FakeSeen, answered};
    use lunarlight_webhook::{
        Encoding, Hash, Key, Keys, Refused, Scheme, Seen, Sent, Verified, openid, vendors, verify,
        verify_sent,
    };
    use serde_json::{Value, json};

    static VECTORS: Dir = include_dir!("$CARGO_MANIFEST_DIR/../../vectors/webhook");

    /// Every vector under `directory`, as its path and its text.
    fn files(directory: &'static Dir) -> Vec<(String, &'static str)> {
        directory
            .entries()
            .iter()
            .flat_map(|entry| match entry {
                DirEntry::Dir(directory) => files(directory),
                DirEntry::File(file)
                    if file.path().extension().is_none_or(|kind| kind != "json") =>
                {
                    Vec::new()
                }
                DirEntry::File(file) => vec![(
                    file.path().display().to_string(),
                    file.contents_utf8().unwrap(),
                )],
            })
            .collect()
    }

    fn list(value: &Value) -> impl Iterator<Item = &Value> {
        value.as_array().into_iter().flatten()
    }

    fn scheme(input: &Value) -> Scheme<'_> {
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
            "stamped" => Scheme::stamped(text("header")),
            "token" => Scheme::token(text("header")),
            other => panic!("{other} is no scheme"),
        }
    }

    /// The rules an `id_token` input states.
    fn rules(given: &Value) -> openid::Rules {
        let texts = |name: &str| list(&given[name]).map(|text| text.as_str().unwrap());
        let (mut issuers, mut audiences) = (texts("issuers"), texts("audiences"));
        let mut rules = openid::Rules::new(issuers.next().unwrap(), audiences.next().unwrap());
        rules = issuers.fold(rules, openid::Rules::with_issuer);
        rules = audiences.fold(rules, openid::Rules::with_audience);
        if let Some(party) = given["party"].as_str() {
            rules = rules.party(party);
        }
        if let Some(nonce) = given["nonce"].as_str() {
            rules = rules.nonce(Secret::new(nonce.to_owned()));
        }
        if given.get("algorithms").is_some() {
            let named: Vec<openid::Algorithm> = texts("algorithms")
                .map(|name| openid::Algorithm::named(name).unwrap())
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
        given["claims"]
            .as_object()
            .into_iter()
            .flatten()
            .fold(rules, |rules, (name, pattern)| {
                rules.claim(name, pattern.as_str().unwrap())
            })
    }

    /// The ID token an `id_token` input presents, checked at `now`.
    fn id_token(given: &Value, now: Timestamp) -> Result<Verified, Refused> {
        let keys = openid::Jwks::read(given["jwks"].to_string().as_bytes())?;
        let written = given["token"].as_str().unwrap();
        let accepted = rules(given).check(written, &keys, &FakeClock::at(now))?;
        Ok(accepted.verified().clone())
    }

    fn answer(input: &Value) -> Result<Verified, Refused> {
        let text = |name: &str| input[name].as_str();
        let now: Timestamp = text("now").unwrap().parse().unwrap();
        let headers = Headers::received(
            list(&input["headers"])
                .map(|header| (header[0].as_str().unwrap(), header[1].as_str().unwrap())),
        );
        if let Some(given) = input.get("openid") {
            let keys = openid::Jwks::read(given["jwks"].to_string().as_bytes())?;
            let given = |name: &str| given[name].as_str().unwrap();
            let expected = openid::Expected::google(given("audience"), given("email"));
            return openid::verify(&headers, &keys, &expected, now);
        }
        if let Some(given) = input.get("id_token") {
            return once(input, id_token(given, now)?, now);
        }
        let decoded: Vec<u8>;
        let body = if let Some(body) = text("body") {
            body.as_bytes()
        } else {
            use base64::Engine as _;
            decoded = base64::engine::general_purpose::STANDARD
                .decode(text("body_base64").unwrap())
                .unwrap();
            &decoded
        };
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
        let verified = match text("method").zip(text("url")) {
            Some((method, url)) => {
                let sent = Sent::new(method, url);
                verify_sent(&scheme, sent, &headers, body, &keys, now)
            }
            None => verify(&scheme, &headers, body, &keys, now),
        }?;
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
        answer_every(files(&VECTORS), |text| {
            let mut vector: Value = serde_json::from_str(&text.replace("<>", "")).unwrap();
            let answer = match answer(&vector["input"]) {
                Ok(verified) => json!({ "ok": {
                    "proof": verified.proof().kind(),
                    "id": verified.id(),
                } }),
                Err(refused) => json!({ "error": refused.kind() }),
            };
            (vector["expect"].take(), answer)
        })
        .unwrap();
    }

    #[test]
    fn every_vendor_has_a_vector_it_accepts_and_one_it_refuses() {
        let vectors: Vec<Value> = files(&VECTORS)
            .into_iter()
            .map(|(_, text)| serde_json::from_str(&text.replace("<>", "")).unwrap())
            .collect();
        for vendor in vendors::ALL {
            for answer in ["ok", "error"] {
                let held = vectors.iter().any(|vector| {
                    vector["input"]["vendor"] == vendor.name()
                        && vector["expect"].get(answer).is_some()
                });
                assert!(held, "{} has no vector with {answer}", vendor.name());
            }
        }
    }
}
