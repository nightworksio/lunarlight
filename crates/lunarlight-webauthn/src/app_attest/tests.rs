use lunarlight_encoding::decode_base64url;

use super::*;
use crate::testing::{hex, root, run, verifier};

/// The vector of Apple's sample attestation.
const SAMPLE: &str = "attestation/apple-sample";

/// The vector of the first assertion the vectors' key made.
const ASSERTED: &str = "assertion/first";

/// The App ID of Apple's sample.
const APP: &str = "1234567890.com.example.myapp";

/// The member `name` of a vector's input, in base64url, read.
fn bytes(input: &Value, name: &str) -> Vec<u8> {
    decode_base64url(input[name].as_str().unwrap()).unwrap()
}

/// The input of the vector at `path` under `vectors/webauthn/app-attest/`,
/// read as the test runs, as the vectors' runner reads it.
fn input(path: &str) -> Value {
    let directory = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../vectors/webauthn/app-attest"
    );
    let vectors = lunarlight_testkit::vectors::read(directory).unwrap();
    let (_, json) = vectors.iter().find(|(case, _)| case == path).unwrap();
    serde_json::from_str::<Value>(json).unwrap()["input"].clone()
}

/// A moment in seconds.
fn at(second: i64) -> Timestamp {
    Timestamp::from_second(second).unwrap()
}

/// Apple's sample checked by `check` with `key_id` and `hash` at `now`.
fn sample(check: &AppAttest, key_id: &[u8], hash: &[u8], now: i64) -> Result<AppAttested, Error> {
    let input = input(SAMPLE);
    run(check.attest(
        &verifier(),
        Some(key_id),
        &bytes(&input, "attestation"),
        hash,
        at(now),
    ))
}

/// The kind Apple's sample is refused with by `check`, with `key_id` and
/// `hash`, at `now`.
fn refused(check: &AppAttest, key_id: &[u8], hash: &[u8], now: i64) -> Kind {
    sample(check, key_id, hash, now).unwrap_err().reason()
}

/// The key id of Apple's sample.
fn sample_key_id() -> Vec<u8> {
    bytes(&input(SAMPLE), "key_id")
}

#[test]
fn apple_s_sample_is_taken_and_answers_its_key() {
    let check = AppAttest::builder(APP).build().unwrap();
    let attested = sample(
        &check,
        &sample_key_id(),
        b"example_server_challenge",
        1_776_800_000,
    )
    .unwrap();
    assert_eq!(attested.key().key_id()[..], sample_key_id()[..]);
    assert_eq!(attested.key().app_id(), APP);
    assert_eq!(attested.key().environment(), Environment::Production);
    assert_eq!(attested.key().counter(), 0);
    assert_eq!(attested.receipt().len(), 3977);
    assert_eq!(attested.validation_category(), Some(1));
    assert_eq!(attested.bundle_version(), Some("1"));
    // A receipt is shown by its length alone.
    let shown = format!("{attested:?}");
    assert!(shown.contains("receipt: 3977"), "{shown}");
    let key = attested.clone().into_key();
    assert_eq!(&key, attested.key());
    assert_eq!(AppKey::from_json(key.to_json().as_bytes()), Ok(key));
}

#[test]
fn a_key_nobody_named_is_the_one_its_certificate_is_for() {
    let check = AppAttest::builder(APP).build().unwrap();
    let object = bytes(&input(SAMPLE), "attestation");
    let attest = |key_id: Option<&[u8]>, hash: &[u8]| {
        run(check.attest(&verifier(), key_id, &object, hash, at(1_776_800_000)))
    };
    let hash = b"example_server_challenge";
    let unnamed = attest(None, hash).unwrap();
    assert_eq!(unnamed.key().key_id()[..], sample_key_id()[..]);
    assert_eq!(attest(Some(&sample_key_id()), hash), Ok(unnamed));
    // Every other check is made all the same.
    let another = attest(None, b"another").unwrap_err();
    assert_eq!(another.reason(), Kind::Nonce);
}

#[test]
fn apple_s_sample_is_refused_by_the_first_check_it_fails() {
    let check = AppAttest::builder(APP).build().unwrap();
    let id = sample_key_id();
    let hash: &[u8] = b"example_server_challenge";
    assert_eq!(refused(&check, &id, hash, 1_777_000_000), Kind::Chain);
    let elsewhere = AppAttest::builder(APP).roots(&[root()]).build().unwrap();
    assert_eq!(refused(&elsewhere, &id, hash, 1_776_800_000), Kind::NoRoot);
    assert_eq!(refused(&check, &id, b"another", 1_776_800_000), Kind::Nonce);
    assert_eq!(refused(&check, &id[..31], hash, 1_776_800_000), Kind::KeyId);
    let other = AppAttest::builder("ABCDE12345.org.example.other")
        .build()
        .unwrap();
    assert_eq!(refused(&other, &id, hash, 1_776_800_000), Kind::RpIdHash);
    let developing = AppAttest::builder(APP)
        .environments(&[Environment::Development])
        .build()
        .unwrap();
    assert_eq!(
        refused(&developing, &id, hash, 1_776_800_000),
        Kind::Environment
    );
    let either = AppAttest::builder("ABCDE12345.org.example.other")
        .app_id(APP)
        .environments(&[Environment::Development, Environment::Production])
        .build()
        .unwrap();
    let taken = sample(&either, &id, hash, 1_776_800_000).unwrap();
    assert_eq!(taken.key().app_id(), APP);
}

#[test]
fn an_attestation_is_an_app_attest_object_with_a_chain_and_a_receipt() {
    let check = AppAttest::builder(APP).build().unwrap();
    let attest = |object: Vec<u8>| {
        run(check.attest(&verifier(), Some(&[0; 32]), &object, b"", at(1_776_800_000)))
            .unwrap_err()
            .reason()
    };
    assert_eq!(attest(hex("80")), Kind::AttestationObject);
    // {"fmt": "packed", "attStmt": {}, "authData": h''}
    let packed = "a363666d74667061636b65646761747453746d74a068617574684461746140";
    assert_eq!(attest(hex(packed)), Kind::UnsupportedFormat);
    // {"fmt": "apple-appattest", "attStmt": <statement>, "authData": h''}
    let object = |statement: &str| {
        hex(&format!(
            "a363666d746f6170706c652d6170706174746573746761747453746d74{statement}\
             68617574684461746140"
        ))
    };
    assert_eq!(attest(object("a0")), Kind::AttestationStatement);
    // {"x5c": [h'00'], "receipt": h''}: read whole, then the data is short.
    let chain = "a263783563814100677265636569707440";
    assert_eq!(attest(object(chain)), Kind::AuthenticatorData);
    // {"x5c": [h'00'], "receipt": h'ff'}
    assert_eq!(
        read_statement(&hex("a263783563814100677265636569707441ff")),
        Ok((vec![vec![0]], vec![0xff]))
    );
    for refused in [
        // No x5c, no receipt, an empty chain, a receipt of text, a
        // certificate of text, a member besides them, and a list.
        "a1677265636569707440",
        "a163783563814100",
        "a26378356380677265636569707440",
        "a26378356381410067726563656970746161",
        "a263783563816161677265636569707440",
        "a3637369674063783563814100677265636569707440",
        "80",
    ] {
        assert_eq!(
            read_statement(&hex(refused)),
            Err(Kind::AttestationStatement),
            "{refused}"
        );
    }
}

/// The certificates and the receipt the statement `written` holds, or the
/// kind it is refused with.
fn read_statement(written: &[u8]) -> Result<(Vec<Vec<u8>>, Vec<u8>), Kind> {
    let document =
        Document::read(written, Limits::new()).map_err(|_| Kind::AttestationStatement)?;
    let (x5c, receipt) = statement(&document.root()).map_err(|error| error.reason())?;
    let chain = std::iter::once(x5c.own).chain(x5c.above);
    Ok((chain.map(<[u8]>::to_vec).collect(), receipt.to_vec()))
}

#[test]
fn an_assertion_is_a_map_of_its_signature_and_its_data_alone() {
    // {"signature": h'01', "authenticatorData": h'02'}
    let both = "a2697369676e617475726541017161757468656e74696361746f72446174614102";
    assert_eq!(read_assertion(&hex(both)), Ok((vec![1], vec![2])));
    for refused in [
        // A signature alone, the data alone, a signature of text, a member
        // besides them, a list, and nothing.
        "a1697369676e61747572654101",
        "a17161757468656e74696361746f72446174614102",
        "a2697369676e617475726561017161757468656e74696361746f72446174614102",
        "a3617840697369676e617475726541017161757468656e74696361746f72446174614102",
        "8241014102",
        "",
    ] {
        assert_eq!(
            read_assertion(&hex(refused)).map_err(|error| error.reason()),
            Err(Kind::Assertion),
            "{refused}"
        );
    }
}

#[test]
fn an_assertion_counts_up_and_holds_to_the_key_s_app_and_environment() {
    let input = input(ASSERTED);
    let configuration = input["configuration"].as_str().unwrap();
    let check = AppAttest::from_json(configuration.as_bytes()).unwrap();
    let key = AppKey::from_json(input["key"].as_str().unwrap().as_bytes()).unwrap();
    let assertion = bytes(&input, "assertion");
    let hash = bytes(&input, "client_data_hash");
    let asserted = run(check.assert(&verifier(), &key, &assertion, &hash)).unwrap();
    assert_eq!(asserted.key().counter(), 1);
    assert_eq!(
        (asserted.validation_category(), asserted.bundle_version()),
        (None, None)
    );
    assert_eq!(asserted.clone().into_key(), *asserted.key());
    // The key as the assertion left it takes it no more.
    let again = run(check.assert(&verifier(), asserted.key(), &assertion, &hash));
    assert_eq!(again.unwrap_err().reason(), Kind::Counter);
    let refused = run(check.assert(&verifier(), &key, &assertion, b"another request"));
    assert_eq!(refused.unwrap_err().reason(), Kind::Signature);
    let other = AppAttest::builder("ABCDE12345.org.example.other")
        .roots(check.roots())
        .build()
        .unwrap();
    let refused = run(other.assert(&verifier(), &key, &assertion, &hash));
    assert_eq!(refused.unwrap_err().reason(), Kind::RpIdHash);
    let developing = AppAttest::builder(key.app_id())
        .environments(&[Environment::Development])
        .build()
        .unwrap();
    let refused = run(developing.assert(&verifier(), &key, &assertion, &hash));
    assert_eq!(refused.unwrap_err().reason(), Kind::Environment);
}

#[test]
fn an_assertion_whose_data_attests_a_key_is_refused() {
    let input = input(ASSERTED);
    let configuration = input["configuration"].as_str().unwrap();
    let check = AppAttest::from_json(configuration.as_bytes()).unwrap();
    let key = AppKey::from_json(input["key"].as_str().unwrap().as_bytes()).unwrap();
    // The data of Apple's sample attestation, which attests its key, as an
    // assertion's: {"signature": h'01', "authenticatorData": h'…'}.
    let attested = AttestationObject::read(&bytes(&self::input(SAMPLE), "attestation"))
        .unwrap()
        .auth_data;
    let length = u8::try_from(attested.len()).unwrap();
    let mut assertion = hex("a2697369676e617475726541017161757468656e74696361746f7244617461");
    assertion.extend([0x58, length]);
    assertion.extend(attested);
    let hash = bytes(&input, "client_data_hash");
    let refused = run(check.assert(&verifier(), &key, &assertion, &hash));
    assert_eq!(refused.unwrap_err().reason(), Kind::AuthenticatorData);
}

#[test]
fn the_extensions_say_how_the_app_was_launched_where_they_say() {
    assert_eq!(Launched::read(None), Ok(Launched::default()));
    // {"apple_bundle_version_01": "2.1", "apple_validation_category_01": h'04000000'}
    let both = "a2776170706c655f62756e646c655f76657273696f6e5f303163322e31\
                781c6170706c655f76616c69646174696f6e5f63617465676f72795f30314404000000";
    let launched = Launched::read(Some(hex(both).as_slice())).unwrap();
    assert_eq!(launched.category, Some(4));
    assert_eq!(launched.version.as_deref(), Some("2.1"));
    // {"other": 1}: passed over.
    assert_eq!(
        Launched::read(Some(hex("a1656f7468657201").as_slice())),
        Ok(Launched::default())
    );
    for refused in [
        // The category a number, of three bytes, and the version bytes.
        "a1781c6170706c655f76616c69646174696f6e5f63617465676f72795f303104",
        "a1781c6170706c655f76616c69646174696f6e5f63617465676f72795f303143040000",
        "a1776170706c655f62756e646c655f76657273696f6e5f30314131",
        "80",
        "a1",
    ] {
        assert_eq!(
            Launched::read(Some(hex(refused).as_slice())).map_err(|error| error.reason()),
            Err(Kind::AuthenticatorData),
            "{refused}"
        );
    }
}

#[test]
fn a_check_is_built_where_its_configuration_holds() {
    let check = AppAttest::builder(APP).build().unwrap();
    assert_eq!(check.app_ids(), [APP]);
    assert_eq!(check.environments(), [Environment::Production]);
    assert_eq!(check.roots(), [root_of(APP_ATTESTATION_ROOT)]);
    let read = AppAttest::from_json(br#"{"app_ids":["1234567890.com.example.myapp"]}"#);
    assert_eq!(read, Ok(check));
    let built = |builder: AppAttestBuilder| builder.build().map_err(|error| error.reason());
    assert_eq!(built(AppAttest::builder(APP).app_id(APP)), Err(Kind::AppId));
    assert_eq!(built(AppAttest::builder("app")), Err(Kind::AppId));
    assert_eq!(
        built(AppAttest::builder(APP).environments(&[])),
        Err(Kind::Configuration)
    );
    let twice = [Environment::Development, Environment::Development];
    assert_eq!(
        built(AppAttest::builder(APP).environments(&twice)),
        Err(Kind::Configuration)
    );
    assert_eq!(built(AppAttest::builder(APP).roots(&[])), Err(Kind::Roots));
    assert_eq!(
        built(AppAttest::builder(APP).roots(&[root(), root()])),
        Err(Kind::Roots)
    );
    let mine = AppAttest::builder(APP).roots(&[root()]).build().unwrap();
    assert_eq!(mine.roots(), [root()]);
    let long = format!(
        r#"{{"app_ids":["{}"]}}"#,
        "a".repeat(MOST_CONFIGURATION_BYTES)
    );
    assert_eq!(
        AppAttest::from_json(long.as_bytes()).map_err(|error| error.reason()),
        Err(Kind::Configuration)
    );
    // A configuration of the most bytes is read, and one a byte longer is not.
    let json = r#"{"app_ids":["1234567890.com.example.myapp"]}"#;
    let longest = format!(
        "{json}{}",
        " ".repeat(MOST_CONFIGURATION_BYTES - json.len())
    );
    assert!(AppAttest::from_json(longest.as_bytes()).is_ok());
    assert_eq!(
        AppAttest::from_json(format!("{longest} ").as_bytes()).map_err(|error| error.reason()),
        Err(Kind::Configuration)
    );
    let both = AppAttest::from_json(
        br#"{"app_ids":["1234567890.com.example.myapp"],"environments":["development","production"]}"#,
    )
    .unwrap();
    assert_eq!(
        both.environments(),
        [Environment::Development, Environment::Production]
    );
}

/// The certificate `written` writes in base64.
fn root_of(written: &str) -> Certificate {
    root_or(written).unwrap()
}

/// The certificate `written` writes in base64, as a root is read.
fn root_or(written: &str) -> Result<Certificate, Error> {
    crate::party::root(written)
}

#[test]
fn a_root_is_a_certificate_in_base64_with_its_padding() {
    assert_eq!(
        root_or("AAAA").map_err(|error| error.reason()),
        Err(Kind::Roots)
    );
    assert_eq!(
        root_or("A").map_err(|error| error.reason()),
        Err(Kind::Roots)
    );
    assert!(root_or(APP_ATTESTATION_ROOT).is_ok());
}

#[test]
fn an_app_id_is_a_team_id_a_dot_and_a_bundle_id() {
    for app_id in [
        APP,
        "ABCDE12345.a",
        "ABCDE12345.com.example.app-test",
        "0123456789.A-b.9",
    ] {
        assert!(is_app_id(app_id), "{app_id}");
    }
    let most = format!("ABCDE12345.{}", "a".repeat(MOST_APP_ID_BYTES - 11));
    assert!(is_app_id(&most));
    let past = format!("ABCDE12345.{}", "a".repeat(MOST_APP_ID_BYTES - 10));
    for app_id in [
        "",
        "ABCDE12345",
        "ABCDE12345.",
        "ABCDE1234.com.example",
        "ABCDE123456.com.example",
        "abcde12345.com.example",
        "ABCDE-2345.com.example",
        "ABCDE12345.com..example",
        "ABCDE12345..com",
        "ABCDE12345.com.",
        "ABCDE12345.com.exa_mple",
        "ABCDE12345.com.exa mple",
        "ABCDE12345.com.éxample",
        past.as_str(),
    ] {
        assert!(!is_app_id(app_id), "{app_id}");
    }
}

#[test]
fn an_environment_is_named_and_named_by_its_aaguid() {
    assert_eq!(Environment::default(), Environment::Production);
    assert_eq!(
        Environment::ALL.map(Environment::name),
        ["production", "development"]
    );
    assert_eq!(
        Environment::named("development"),
        Some(Environment::Development)
    );
    assert_eq!(Environment::Production.aaguid(), b"appattest\0\0\0\0\0\0\0");
    assert_eq!(Environment::Development.aaguid(), b"appattestdevelop");
}

#[test]
fn a_key_is_written_and_read_back_as_itself() {
    let input = input(ASSERTED);
    let written = input["key"].as_str().unwrap();
    let key = AppKey::from_json(written.as_bytes()).unwrap();
    assert_eq!(key.to_json(), written);
    assert_eq!(key.counted(7).counter(), 7);
    assert_eq!(key.counted(7).key_id(), key.key_id());
    assert_eq!(
        *key.key_id(),
        *Digest::of(bytes_of(written, "key")).as_bytes()
    );
    let long = format!(
        r#"{{"note":"{}",{}"#,
        "a".repeat(crate::MOST_RECORD_BYTES),
        &written[1..]
    );
    assert_eq!(
        AppKey::from_json(long.as_bytes()).map_err(|error| error.reason()),
        Err(Kind::AppKey)
    );
}

/// The bytes the member `name` of the key `written` writes in base64url.
fn bytes_of(written: &str, name: &str) -> Vec<u8> {
    let value: Value = serde_json::from_str(written).unwrap();
    decode_base64url(value[name].as_str().unwrap()).unwrap()
}
