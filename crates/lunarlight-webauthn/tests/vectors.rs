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
//! - `models/`: `{ "models" }`, a list of authenticator models as it is
//!   kept. `ok` is the text written again.
//! - `metadata/`: `{ "signer", "roots", "metadata", "lists", "held", "now",
//!   "anchor", "overdue" }`: the name the metadata service signs under and
//!   its roots, the metadata as it is served, the revocation lists of its
//!   certificates, or `null` where they are not asked of, and the number of
//!   the metadata held, or `null`; each root and list DER in base64 with
//!   padding. `anchor` is there, as `name_and_key`, where a root is trusted
//!   for those alone, and `overdue`, as `allowed`, where overdue metadata is
//!   taken. `ok` is the models it lists, as they are kept.
//! - `app-attest/configuration/`: `{ "configuration" }`, App Attest's. `ok`
//!   is `true`.
//! - `app-attest/attestation/`: `{ "configuration", "key_id",
//!   "attestation", "client_data_hash", "now" }`, the bytes in base64url,
//!   and the key id `null` where the app named none.
//!   `ok` is `{ "key", "receipt", "validation_category", "bundle_version" }`:
//!   the key as the text it is written as, the receipt in base64url, and
//!   the category and the version, or `null` where the data names none.
//! - `app-attest/assertion/`: `{ "configuration", "key", "assertion",
//!   "client_data_hash" }`. `ok` is `{ "key", "validation_category",
//!   "bundle_version" }`.
//! - `app-attest/key/`: `{ "key" }`. `ok` is the text written again.
//! - `android-attest/configuration/`: `{ "configuration" }`, Android's key
//!   attestation's. `ok` is `true`.
//! - `android-attest/attestation/`: `{ "configuration", "chain",
//!   "challenge", "now" }`, the chain a list of certificates' DER and the
//!   challenge bytes, each in base64url. `ok` is `{ "key", "package",
//!   "version", "security_level", "factory_expired" }`: the key's DER `SubjectPublicKeyInfo`
//!   in base64url, the app's package name, its version code as a decimal
//!   text, since a code of 64 bits is past what a double holds exactly,
//!   the name of the security level, and whether a factory's certificate
//!   past its end was taken.
//! - `android-attest/description/`: `{ "chain" }`, as above, whose key's
//!   description is read and nothing of it checked. `ok` is `{ "challenge",
//!   "attestation_level", "key_level", "hardware_origin",
//!   "software_origin", "for_all_applications", "booted_verified",
//!   "packages", "signers" }`: the challenge and each signer in base64url,
//!   an origin by its name or `null`, and each package `{ "name",
//!   "version" }`, its version code as a decimal text.
//!
//! `expect` is `{ "ok": … }` or `{ "error": <kind> }`, the kinds of
//! `lunarlight_webauthn::Kind`, in the order a ceremony is checked in, and
//! under `metadata/` those of `lunarlight_webauthn::MetadataKind`.
//!
//! # Sources
//!
//! - `registration/spec/` and `authentication/spec/` are Web
//!   Authentication Level 3's section 16.2 to 16.16, each under the
//!   configuration it holds under, and refused under the default where its
//!   flags, drawn at random, do not hold under it. Each attestation's chain
//!   is checked to section 16.1's root, which the configuration gives as
//!   the format's root, base64 with padding, as every other root.
//! - `registration/real/py_webauthn/`,
//!   `registration/real/simplewebauthn/` and
//!   `authentication/real/simplewebauthn/` are ceremonies real
//!   authenticators answered, as the tests of
//!   [py_webauthn](https://github.com/duo-labs/py_webauthn/tree/e2c5c26a61c2dbf9fb526c8a84596768826c0aee/tests)
//!   (BSD-3-Clause, `tests/test_verify_registration_response_*.py`) and of
//!   [SimpleWebAuthn](https://github.com/MasterKale/SimpleWebAuthn/tree/b1aa6ebe43917a012887de021b3488cf5af8fdf4/packages/server/src)
//!   (MIT, `registration/verifications/**/*.test.ts`,
//!   `registration/verifyRegistrationResponse.test.ts` and
//!   `authentication/verifyAuthenticationResponse.test.ts`) keep them,
//!   each under the licence beside its cases, `LICENSE.txt`. The
//!   authenticator's bytes are as the source keeps them, written in
//!   base64url, and each is answered at a moment its certificates hold; an
//!   assertion's record is written for it, as the source gives only its
//!   key, and one is answered without the user handle the source keeps,
//!   which nothing signs, as well as with it. Apple's root and Google's
//!   are as `py_webauthn`'s `webauthn/helpers/known_root_certs.py` keeps
//!   them; a sample whose root neither keeps is answered with a chain that
//!   reaches none taken.
//! - `metadata/` is made for these vectors, as FIDO's own may not be handed
//!   on: a service under a root of its own, whose metadata lists models
//!   made up for them, with section 16.1's root for the roots of each.
//!   `registration/model/` is the examples of section 16 checked by the
//!   models their authenticators are said to be of.
//! - A configuration's `status_list` is written as Google serves it, at
//!   `https://android.googleapis.com/attestation/status`; the entries a
//!   case does not name for itself are three of that list's as it was
//!   served on 2026-12-12.
//! - `app-attest/attestation/apple-sample*` is the sample attestation of
//!   Apple's "Attestation object validation guide"
//!   (<https://developer.apple.com/documentation/devicecheck/attestation-object-validation-guide>),
//!   with its key id, and with the challenge its app handed over as the
//!   client data's hash, answered at a moment its credential certificate
//!   holds, and changed in what it is checked with. Its other cases are it
//!   changed so that it fails one check as it is read.
//! - `android-attest/attestation/google/` are the sample chains of
//!   Google's key attestation library, under the Apache License 2.0
//!   (<https://github.com/google/android-key-attestation>, its test
//!   resources): a key on P-256 and one of RSA in the trusted environment,
//!   chained to Google's root, and one of RSA in `StrongBox` under a root
//!   of its own, each made with the challenge `abc` for the system's apps,
//!   answered at a moment their authorities hold, or past their ends where
//!   the case says so, and changed in what they
//!   are checked with; its sample of a key on P-256 in `StrongBox` names an
//!   issuer that is not the certificate after it. Each sample is of a phone
//!   whose bootloader is unlocked and whose boot is unverified, so each is
//!   checked trusting such a phone, and one is checked without and
//!   refused. `android-attest/attestation/made/` are chains made for these
//!   vectors under a root of their own, each with the key's description,
//!   and in it the root of trust, a case needs; those of the most
//!   certificates and one past it are under a second root of their own,
//!   through as many authorities as each needs, and those of a factory's
//!   key under roots that bear the name of Google's and a key of their own.
//!   `android-attest/description/` are the chains of both, and some of them
//!   with a byte or more of the key's certificate changed, which leaves it
//!   with a signature that is nobody's.
//! - `app-attest/attestation/made/` and `app-attest/assertion/` are made
//!   for these vectors: a chain under a root of their own, which each
//!   configuration gives, and a key that signs each assertion.
//! - Every other ceremony is one of those changed so that it fails one
//!   check, or holds where a rule allows what it changed; one whose data
//!   changed is signed again with the example's own private key. A
//!   certificate a refusal needs is built for these vectors and signed by
//!   section 16.1's key, or by a key made for them alone.

#[cfg(test)]
mod runner {
    use jiff::Timestamp;
    use lunarlight_crypto::x509::{Certificate, RevocationList};
    use lunarlight_crypto_rustcrypto::RustCrypto;
    use lunarlight_secret::SecretText;
    use lunarlight_testkit::vectors::{self, Vector, unhex};
    use lunarlight_testkit::{FakeRandom, answered};
    use lunarlight_webauthn::{
        Anchor, AndroidAttest, AndroidPackage, AppAttest, AppKey, AuthenticationResponse, Ceremony,
        CredentialRecord, Error, KeyDescription, KeyOrigin, MetadataError, MetadataService, Models,
        Overdue, RegistrationResponse, RelyingParty, Revocation, User,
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
        bytes.map_or(Json::Null, |bytes| json!(vectors::hex(bytes)))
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
        lunarlight_encoding::decode_base64url(text).unwrap_or_default()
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

    fn bytes(input: &Json, name: &str) -> Vec<u8> {
        lunarlight_encoding::decode_base64url(text(&input[name])).unwrap()
    }

    fn app_attest(input: &Json) -> Result<AppAttest, Error> {
        AppAttest::from_json(text(&input["configuration"]).as_bytes())
    }

    fn attestation(input: &Json) -> Result<Json, Error> {
        let check = app_attest(input)?;
        let verifier = RustCrypto::verifying();
        let key_id = (!input["key_id"].is_null()).then(|| bytes(input, "key_id"));
        let attested = answered(check.attest(
            &verifier,
            key_id.as_deref(),
            &bytes(input, "attestation"),
            &bytes(input, "client_data_hash"),
            now(input),
        ))
        .unwrap()?;
        Ok(json!({
            "key": attested.key().to_json(),
            "receipt": lunarlight_encoding::encode_base64url(attested.receipt()),
            "validation_category": attested.validation_category(),
            "bundle_version": attested.bundle_version(),
        }))
    }

    fn assertion(input: &Json) -> Result<Json, Error> {
        let check = app_attest(input)?;
        let key = AppKey::from_json(text(&input["key"]).as_bytes())?;
        let verifier = RustCrypto::verifying();
        let asserted = answered(check.assert(
            &verifier,
            &key,
            &bytes(input, "assertion"),
            &bytes(input, "client_data_hash"),
        ))
        .unwrap()?;
        Ok(json!({
            "key": asserted.key().to_json(),
            "validation_category": asserted.validation_category(),
            "bundle_version": asserted.bundle_version(),
        }))
    }

    fn android_attestation(input: &Json) -> Result<Json, Error> {
        let check = AndroidAttest::from_json(text(&input["configuration"]).as_bytes())?;
        let chain: Vec<Vec<u8>> = input["chain"]
            .as_array()
            .unwrap()
            .iter()
            .map(|certificate| lunarlight_encoding::decode_base64url(text(certificate)).unwrap())
            .collect();
        let verifier = RustCrypto::verifying();
        let attested =
            answered(check.attest(&verifier, &chain, &bytes(input, "challenge"), now(input)))
                .unwrap()?;
        Ok(json!({
            "key": lunarlight_encoding::encode_base64url(&attested.key().to_spki()),
            "package": attested.package(),
            "version": attested.version().to_string(),
            "security_level": attested.security_level().name(),
            "factory_expired": attested.factory_expired(),
        }))
    }

    fn android_description(input: &Json) -> Result<Json, Error> {
        let chain: Vec<Certificate> = input["chain"]
            .as_array()
            .unwrap()
            .iter()
            .map(|der| {
                let der = lunarlight_encoding::decode_base64url(text(der)).unwrap();
                Certificate::read(&der).unwrap()
            })
            .collect();
        let described = KeyDescription::unverified(&chain)?;
        let package = |package: &AndroidPackage| json!({ "name": package.name(), "version": package.version().to_string() });
        assert_eq!(
            described.security_level(),
            described.attestation_level().min(described.key_level())
        );
        Ok(json!({
            "challenge": lunarlight_encoding::encode_base64url(described.challenge()),
            "attestation_level": described.attestation_level().name(),
            "key_level": described.key_level().name(),
            "hardware_origin": described.hardware_origin().map(KeyOrigin::name),
            "software_origin": described.software_origin().map(KeyOrigin::name),
            "for_all_applications": described.for_all_applications(),
            "booted_verified": described.booted_verified(),
            "packages": described.packages().iter().map(package).collect::<Vec<_>>(),
            "signers": described
                .signers()
                .iter()
                .map(|signer| lunarlight_encoding::encode_base64url(signer))
                .collect::<Vec<_>>(),
        }))
    }

    fn android_attest_case(case: &str, input: &Json) -> Result<Json, Error> {
        match case.split('/').nth(1) {
            Some("configuration") => {
                AndroidAttest::from_json(text(&input["configuration"]).as_bytes())
                    .map(|_| json!(true))
            }
            Some("attestation") => android_attestation(input),
            Some("description") => android_description(input),
            _ => panic!("a case the runner does not know: {case}"),
        }
    }

    fn app_attest_case(case: &str, input: &Json) -> Result<Json, Error> {
        match case.split('/').nth(1) {
            Some("configuration") => app_attest(input).map(|_| json!(true)),
            Some("attestation") => attestation(input),
            Some("assertion") => assertion(input),
            Some("key") => {
                AppKey::from_json(text(&input["key"]).as_bytes()).map(|key| json!(key.to_json()))
            }
            _ => panic!("a case the runner does not know: {case}"),
        }
    }

    fn ders(value: &Json) -> Vec<Vec<u8>> {
        value
            .as_array()
            .unwrap()
            .iter()
            .map(|der| lunarlight_encoding::decode_base64(text(der)).unwrap())
            .collect()
    }

    fn metadata(input: &Json) -> Result<Json, MetadataError> {
        let roots: Vec<Certificate> = ders(&input["roots"])
            .iter()
            .map(|der| Certificate::read(der).unwrap())
            .collect();
        let lists: Option<Vec<RevocationList>> = input["lists"].is_array().then(|| {
            ders(&input["lists"])
                .iter()
                .map(|der| RevocationList::read(der).unwrap())
                .collect()
        });
        let revocation = lists
            .as_deref()
            .map_or(Revocation::Unchecked, Revocation::Lists);
        let held = input["held"].as_u64().map(|held| held.try_into().unwrap());
        let url = SecretText::plain("https://mds.example/");
        let mut service = MetadataService::new(url, text(&input["signer"]), &roots).unwrap();
        if let Some(anchor) = input["anchor"].as_str() {
            assert_eq!(anchor, "name_and_key");
            service = service.anchored_at(Anchor::NameAndKey);
        }
        if let Some(overdue) = input["overdue"].as_str() {
            service = service.overdue(Overdue::named(overdue).unwrap());
        }
        let verifier = RustCrypto::verifying();
        let checked = service.check(
            &verifier,
            text(&input["metadata"]).as_bytes(),
            revocation,
            held,
            now(input),
        );
        Ok(json!(answered(checked).unwrap()?.to_json()))
    }

    fn answer_case(case: &str, input: &Json) -> Json {
        if case.starts_with("metadata/") {
            return metadata(input).map_or_else(
                |error| json!({ "error": error.kind() }),
                |ok| json!({ "ok": ok }),
            );
        }
        let answer = match case.split('/').next() {
            Some("app-attest") => app_attest_case(case, input),
            Some("android-attest") => android_attest_case(case, input),
            Some("configuration") => party(input).map(|_| json!(true)),
            Some("registration-options") => registration_options(input),
            Some("authentication-options") => authentication_options(input),
            Some("registration") => registration(input),
            Some("authentication") => authentication(input),
            Some("models") => Models::from_json(text(&input["models"]).as_bytes())
                .map(|models| json!(models.to_json())),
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
