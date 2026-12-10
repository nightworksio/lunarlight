//! The shared vectors of `vectors/webauthn/`, run through this crate.
//!
//! They hold how a relying party is configured, the options and the
//! ceremony a registration and an authentication begin with, how each is
//! checked, and the records and ceremonies a caller keeps, read back.
//!
//! # The shapes
//!
//! A configuration, a ceremony, a record and a response are each the JSON
//! text the crate reads or writes, held as a string, so that what is
//! written is compared byte for byte. `now` is a moment in seconds since
//! 1970. The case's directory says what is asked of its input:
//!
//! - `configuration/`: `{ "configuration" }`. `ok` is `true`.
//! - `registration-options/`: `{ "configuration", "drawn", "now", "user",
//!   "excluded" }`: `drawn` the bytes the challenge is drawn as, in hex;
//!   `user` `{ "id", "name", "display_name" }`, the handle in base64url;
//!   `excluded` a list of records. `ok` is `{ "options", "ceremony" }`, the
//!   options as a JSON value, compared as one.
//! - `authentication-options/`: `{ "configuration", "drawn", "now",
//!   "allowed" }`, `allowed` a list of records. `ok` as above.
//! - `registration/`: `{ "configuration", "ceremony", "response", "now" }`.
//!   `ok` is `{ "record", "user_verified", "extensions" }`, the extensions
//!   the authenticator answered with in hex, or `null`.
//! - `authentication/`: `{ "configuration", "ceremony", "response",
//!   "record", "now" }`. `ok` is `{ "record", "user_verified",
//!   "counter_regressed", "extensions" }`.
//! - `record/`: `{ "record" }`, and `ceremony/`: `{ "ceremony" }`. `ok` is
//!   the text written again.
//!
//! `expect` is `{ "ok": … }` or `{ "error": <kind> }`, the kinds of
//! `lunarlight_webauthn::Kind`, in the order a ceremony is checked in.
//!
//! # Sources
//!
//! - `registration/spec/` and `authentication/spec/` are Web
//!   Authentication Level 3's section 16.2 to 16.6, each under the
//!   configuration it holds under, and refused under the default where its
//!   flags, drawn at random, do not hold under it.
//! - Every other ceremony is one of those changed so that it fails one
//!   check, or holds where a rule allows what it changed; one whose data
//!   changed is signed again with the example's own private key.

#[cfg(test)]
mod runner {
    use jiff::Timestamp;
    use lunarlight_crypto_rustcrypto::RustCrypto;
    use lunarlight_testkit::vectors::{Vector, unhex};
    use lunarlight_testkit::{FakeRandom, answered};
    use lunarlight_webauthn::{
        AuthenticationResponse, Ceremony, CredentialRecord, Error, RegistrationResponse,
        RelyingParty, User,
    };
    use serde_json::{Value as Json, json};

    fn text(value: &Json) -> &str {
        value
            .as_str()
            .unwrap_or_else(|| panic!("{value} is no text"))
    }

    fn now(input: &Json) -> Timestamp {
        Timestamp::from_second(input["now"].as_i64().unwrap()).unwrap()
    }

    fn hex(bytes: Option<&[u8]>) -> Json {
        bytes.map_or(Json::Null, |bytes| {
            json!(base16ct::lower::encode_string(bytes))
        })
    }

    fn party(input: &Json) -> Result<RelyingParty, Error> {
        RelyingParty::from_json(text(&input["configuration"]).as_bytes())
    }

    fn records(value: &Json) -> Vec<CredentialRecord> {
        value
            .as_array()
            .unwrap()
            .iter()
            .map(|record| CredentialRecord::from_json(text(record).as_bytes()).unwrap())
            .collect()
    }

    fn begun(options: &str, ceremony: &Ceremony) -> Json {
        json!({
            "options": serde_json::from_str::<Json>(options).unwrap(),
            "ceremony": ceremony.to_json(),
        })
    }

    fn registration_options(input: &Json) -> Result<Json, Error> {
        let party = party(input)?;
        let random = FakeRandom::of(unhex(text(&input["drawn"])).unwrap());
        let user = &input["user"];
        let id = base64url(text(&user["id"]));
        let user = User::new(&id, text(&user["name"]), text(&user["display_name"]));
        let excluded = records(&input["excluded"]);
        let begun = party.begin_registration(&random, now(input), &user, &excluded)?;
        Ok(self::begun(begun.options(), begun.ceremony()))
    }

    fn authentication_options(input: &Json) -> Result<Json, Error> {
        let party = party(input)?;
        let random = FakeRandom::of(unhex(text(&input["drawn"])).unwrap());
        let allowed = records(&input["allowed"]);
        let begun = party.begin_authentication(&random, now(input), &allowed)?;
        Ok(self::begun(begun.options(), begun.ceremony()))
    }

    fn base64url(text: &str) -> Vec<u8> {
        use base64::Engine as _;
        base64::engine::general_purpose::URL_SAFE_NO_PAD
            .decode(text)
            .unwrap_or_default()
    }

    fn registration(input: &Json) -> Result<Json, Error> {
        let party = party(input)?;
        let ceremony = Ceremony::from_json(text(&input["ceremony"]).as_bytes())?;
        let response = RegistrationResponse::from_json(text(&input["response"]).as_bytes())?;
        let verifier = RustCrypto::verifying();
        let registered =
            answered(party.register(&verifier, &ceremony, &response, now(input))).unwrap()?;
        Ok(json!({
            "record": registered.record().to_json(),
            "user_verified": registered.user_verified(),
            "extensions": hex(registered.extensions()),
        }))
    }

    fn authentication(input: &Json) -> Result<Json, Error> {
        let party = party(input)?;
        let ceremony = Ceremony::from_json(text(&input["ceremony"]).as_bytes())?;
        let response = AuthenticationResponse::from_json(text(&input["response"]).as_bytes())?;
        let record = CredentialRecord::from_json(text(&input["record"]).as_bytes())?;
        let verifier = RustCrypto::verifying();
        let signed_in =
            answered(party.authenticate(&verifier, &ceremony, &response, &record, now(input)))
                .unwrap()?;
        Ok(json!({
            "record": signed_in.record().to_json(),
            "user_verified": signed_in.user_verified(),
            "counter_regressed": signed_in.counter_regressed(),
            "extensions": hex(signed_in.extensions()),
        }))
    }

    fn answer_case(case: &str, input: &Json) -> Json {
        let answer = match case.split('/').next() {
            Some("configuration") => party(input).map(|_| json!(true)),
            Some("registration-options") => registration_options(input),
            Some("authentication-options") => authentication_options(input),
            Some("registration") => registration(input),
            Some("authentication") => authentication(input),
            Some("record") => CredentialRecord::from_json(text(&input["record"]).as_bytes())
                .map(|record| json!(record.to_json())),
            Some("ceremony") => Ceremony::from_json(text(&input["ceremony"]).as_bytes())
                .map(|ceremony| json!(ceremony.to_json())),
            _ => panic!("a case the runner does not know: {case}"),
        };
        answer.map_or_else(
            |error| json!({ "error": error.kind() }),
            |ok| json!({ "ok": ok }),
        )
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/webauthn"),
            "webauthn",
            |vector: Vector| {
                let answer = answer_case(&vector.case, &vector.input);
                (vector.expect, answer)
            },
        )
        .unwrap();
    }
}
