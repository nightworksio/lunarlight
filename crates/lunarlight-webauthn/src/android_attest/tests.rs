use lunarlight_crypto::Digest;
use lunarlight_encoding::encode_base64url;

use super::*;
use crate::testing::{root, run, verifier};

/// The SHA-256 of the made app's signing certificate, as its vectors hold
/// it.
const SIGNER: &str = "gTpcK3EMMRNeQNLkXRZKX44sFrKwoCQyVX4bG3ELMK0";

/// The input of the vector at `path` under `vectors/webauthn/android-attest/`.
fn input(path: &str) -> Value {
    let directory = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../vectors/webauthn/android-attest"
    );
    let vectors = lunarlight_testkit::vectors::read(directory).unwrap();
    let (_, json) = vectors.iter().find(|(case, _)| case == path).unwrap();
    serde_json::from_str::<Value>(json).unwrap()["input"].clone()
}

/// The bytes the base64url `written` holds.
fn bytes(written: &Value) -> Vec<u8> {
    decode_base64url(written.as_str().unwrap()).unwrap()
}

/// The app of the made vectors.
fn app() -> AndroidApp {
    let signer = <[u8; 32]>::try_from(decode_base64url(SIGNER).unwrap()).unwrap();
    AndroidApp::new("com.example.app", &[signer])
}

/// What the vector at `path` answers when it is checked by `check`.
fn attested(check: &AndroidAttest, path: &str) -> Result<AndroidAttested, Error> {
    let input = input(path);
    let chain: Vec<Vec<u8>> = input["chain"]
        .as_array()
        .unwrap()
        .iter()
        .map(bytes)
        .collect();
    let now = Timestamp::from_second(input["now"].as_i64().unwrap()).unwrap();
    run(check.attest(&verifier(), &chain, &bytes(&input["challenge"]), now))
}

/// The made vectors' root, read.
fn made_root() -> Certificate {
    let input = input("attestation/made/taken-with-the-root");
    let chain = input["chain"].as_array().unwrap();
    Certificate::read(&bytes(&chain[2])).unwrap()
}

#[test]
fn a_made_key_is_taken_and_answered() {
    let check = AndroidAttest::builder(app())
        .roots(&[made_root()])
        .build()
        .unwrap();
    let taken = attested(&check, "attestation/made/taken").unwrap();
    assert_eq!(
        (taken.package(), taken.version(), taken.security_level()),
        ("com.example.app", 42, SecurityLevel::TrustedEnvironment)
    );
    assert_eq!(taken.clone().into_key(), *taken.key());
    assert!(format!("{taken:?}").contains("com.example.app"));
}

#[test]
fn a_phone_unlocked_or_not_booted_verified_is_taken_only_where_the_check_says_so() {
    let check = |builder: AndroidAttestBuilder| builder.roots(&[made_root()]).build().unwrap();
    let strict = check(AndroidAttest::builder(app()));
    let trusting = check(AndroidAttest::builder(app()).trust_unlocked_or_unverified_devices());
    let software = check(AndroidAttest::builder(app()).security_level(SecurityLevel::Software));
    for path in [
        "attestation/made/unlocked",
        "attestation/made/booted-unverified",
        "attestation/made/no-root-of-trust",
    ] {
        let refused = attested(&strict, path).map_err(|error| error.reason());
        assert_eq!(refused.err(), Some(Kind::RootOfTrust), "{path}");
        assert!(attested(&trusting, path).is_ok(), "{path}");
        assert!(attested(&software, path).is_ok(), "{path}");
    }
}

#[test]
fn a_check_is_built_where_its_configuration_holds() {
    let check = AndroidAttest::builder(app()).build().unwrap();
    assert_eq!(check.apps(), [app()]);
    assert_eq!(check.security_level(), SecurityLevel::TrustedEnvironment);
    assert!(!check.trusts_unlocked_or_unverified_devices());
    let google: Vec<Certificate> = ANDROID_ATTESTATION_ROOTS
        .iter()
        .map(|written| root_of(written))
        .collect();
    assert_eq!(check.roots(), google);
    // The SHA-256 of each, as its documentation notes it.
    let prints: Vec<String> = google
        .iter()
        .map(|root| Digest::of(root.der()).to_string())
        .collect();
    assert_eq!(
        prints,
        [
            "cedb1cb6dc896ae5ec797348bce9286753c2b38ee71ce0fbe34a9a1248800dfc",
            "6d9db4ce6c5c0b293166d08986e05774a8776ceb525d9e4329520de12ba4bcc0",
            "186b2e7eeb8d5b6a644fb6cf26d03ffed25c803da1fb7791d798dac390c4ae28",
        ]
    );
    assert_eq!(check.status_list(), None);
    let json = format!(r#"{{"apps":[{{"package":"com.example.app","signatures":["{SIGNER}"]}}]}}"#);
    assert_eq!(AndroidAttest::from_json(json.as_bytes()), Ok(check));
    let listed = StatusList::read(br#"{"entries":{"2a5":{}}}"#).unwrap();
    let strict = AndroidAttest::builder(app())
        .security_level(SecurityLevel::StrongBox)
        .trust_unlocked_or_unverified_devices()
        .roots(&[root()])
        .status_list(listed.clone())
        .build()
        .unwrap();
    assert_eq!(strict.security_level(), SecurityLevel::StrongBox);
    assert!(strict.trusts_unlocked_or_unverified_devices());
    let trusting = format!(
        r#"{{"apps":[{{"package":"com.example.app","signatures":["{SIGNER}"]}}],"trust_unlocked_or_unverified_devices":true}}"#
    );
    let trusted = AndroidAttest::builder(app()).trust_unlocked_or_unverified_devices();
    assert_eq!(
        AndroidAttest::from_json(trusting.as_bytes()),
        trusted.build()
    );
    let unsure = trusting.replace("true", "1");
    assert_eq!(
        AndroidAttest::from_json(unsure.as_bytes()).map_err(|error| error.reason()),
        Err(Kind::Configuration)
    );
    let long = format!(
        r#"{{"apps":[{{"package":"{}","signatures":["{SIGNER}"]}}]}}"#,
        "a".repeat(MOST_CONFIGURATION_BYTES)
    );
    assert_eq!(
        AndroidAttest::from_json(long.as_bytes()).map_err(|error| error.reason()),
        Err(Kind::Configuration)
    );
    // A configuration of the most bytes is read, and one a byte longer is not.
    let longest = format!(
        "{json}{}",
        " ".repeat(MOST_CONFIGURATION_BYTES - json.len())
    );
    assert!(AndroidAttest::from_json(longest.as_bytes()).is_ok());
    assert_eq!(
        AndroidAttest::from_json(format!("{longest} ").as_bytes()).map_err(|error| error.reason()),
        Err(Kind::Configuration)
    );
    assert_eq!(strict.roots(), [root()]);
    assert_eq!(strict.status_list(), Some(&listed));
    let built = |builder: AndroidAttestBuilder| builder.build().map_err(|error| error.reason());
    assert_eq!(
        built(AndroidAttest::builder(app()).app(app())),
        Err(Kind::AndroidApps)
    );
    let unsigned = AndroidApp::new("com.example.other", &[]);
    assert_eq!(
        built(AndroidAttest::builder(app()).app(unsigned)),
        Err(Kind::AndroidApps)
    );
    assert_eq!(
        built(AndroidAttest::builder(app()).roots(&[])),
        Err(Kind::Roots)
    );
    assert_eq!(
        built(AndroidAttest::builder(app()).roots(&[root(), root()])),
        Err(Kind::Roots)
    );
}

/// The certificate `written` writes in base64.
fn root_of(written: &str) -> Certificate {
    crate::party::root(written).unwrap()
}

#[test]
fn an_app_is_a_package_name_and_its_signing_certificates() {
    let signer = [7; 32];
    for package in [
        "com.example.app",
        "a.b",
        "Com.Example9.App_1",
        "org.example_2.app",
    ] {
        assert!(AndroidApp::new(package, &[signer]).holds(), "{package}");
    }
    for package in [
        "",
        "android",
        "com.",
        ".com",
        "com..app",
        "com.2app",
        "com._app",
        "com.exa-mple",
        "com.exämple",
    ] {
        assert!(!AndroidApp::new(package, &[signer]).holds(), "{package}");
    }
    assert!(!AndroidApp::new("com.example", &[]).holds());
    assert!(!AndroidApp::new("com.example", &[signer, signer]).holds());
    assert!(AndroidApp::new("com.example", &[signer, [8; 32]]).holds());
    let app = app();
    assert_eq!(
        (app.package(), app.signatures().len()),
        ("com.example.app", 1)
    );
    assert_eq!(encode_base64url(&app.signatures()[0]), SIGNER);
}

#[test]
fn a_security_level_is_named_and_ordered() {
    assert_eq!(
        SecurityLevel::ALL.map(SecurityLevel::name),
        ["software", "trusted_environment", "strong_box"]
    );
    assert_eq!(SecurityLevel::default(), SecurityLevel::TrustedEnvironment);
    assert_eq!(
        [0, 1, 2, 3].map(SecurityLevel::numbered),
        [
            SecurityLevel::Software,
            SecurityLevel::TrustedEnvironment,
            SecurityLevel::StrongBox,
            SecurityLevel::StrongBox,
        ]
    );
    assert!(SecurityLevel::Software < SecurityLevel::TrustedEnvironment);
    assert!(SecurityLevel::TrustedEnvironment < SecurityLevel::StrongBox);
    assert_eq!(
        SecurityLevel::named("strong_box"),
        Some(SecurityLevel::StrongBox)
    );
}

#[test]
fn a_version_code_is_one_to_eight_bytes_in_two_s_complement() {
    assert_eq!(version_code(&[]), None);
    assert_eq!(version_code(&[0; 9]), None);
    assert_eq!(version_code(&[42]), Some(42));
    assert_eq!(version_code(&[0xff]), Some(-1));
    assert_eq!(version_code(&[0x00, 0x80]), Some(128));
    assert_eq!(
        version_code(&[0x80; 8]),
        Some(i64::from_be_bytes([0x80; 8]))
    );
    assert_eq!(
        version_code(&[0x7f, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff]),
        Some(i64::MAX)
    );
}

#[test]
fn an_app_named_by_a_key_is_read_whole() {
    // OCTET STRING { SEQUENCE { SET { SEQUENCE { "a.b", 3 } }, SET { h'01' } } }
    let written = hex("0413 3011 310a 3008 0403612e62 020103 3103 040101");
    let named = Application::read(&written);
    let named = named.unwrap();
    assert_eq!(named.packages, [(&b"a.b"[..], 3)]);
    assert_eq!(named.digests, [&[1][..]]);
    for refused in [
        // Not in an OCTET STRING, a SET in place of the SEQUENCE, a field
        // after the sets, a package with a field after its version, and a
        // digest that is a number.
        "3011 310a 3008 0403612e62 020103 3103 040101",
        "0413 3111 310a 3008 0403612e62 020103 3103 040101",
        "0416 3014 310a 3008 0403612e62 020103 3103 040101 020100",
        "0416 3014 310d 300b 0403612e62 020103 020100 3103 040101",
        "0413 3011 310a 3008 0403612e62 020103 3103 020101",
    ] {
        assert!(Application::read(&hex(refused)).is_none(), "{refused}");
    }
}

/// The bytes `written` writes in hex, spaces passed over.
fn hex(written: &str) -> Vec<u8> {
    crate::testing::hex(&written.replace(' ', ""))
}

#[test]
fn a_chain_of_the_most_certificates_is_checked_and_one_longer_is_not_read() {
    let check = |path: &str| {
        let input = input(path);
        AndroidAttest::from_json(input["configuration"].as_str().unwrap().as_bytes()).unwrap()
    };
    let most = "attestation/made/of-the-most-certificates";
    assert_eq!(
        attested(&check(most), most).map(|taken| taken.version()),
        Ok(42)
    );
    let past = "attestation/made/past-the-most-certificates";
    let refused = attested(&check(past), past).unwrap_err();
    assert_eq!(refused.chain_error(), Some(ChainError::TooLong));
    // The count comes before any certificate is read.
    let unread = "attestation/made/past-the-most-certificates-none-der";
    let refused = attested(&check(unread), unread).unwrap_err();
    assert_eq!(refused.chain_error(), Some(ChainError::TooLong));
    let read = "attestation/made/of-the-most-certificates-none-der";
    let refused = attested(&check(read), read).unwrap_err();
    assert_eq!(refused.reason(), Kind::Certificate);
}
