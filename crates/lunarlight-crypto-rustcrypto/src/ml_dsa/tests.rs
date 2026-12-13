use lunarlight_testkit::vectors::unhex;
use serde_json::Value;

use super::*;

/// Signatures of FIPS 204's own vectors (NIST's ACVP, the external, pure
/// interface), and OpenSSL's with an empty context.
const CASES: &str = include_str!("../../fixtures/ml-dsa.json");

fn kind(set: &str) -> KeyKind {
    match set {
        "ML-DSA-44" => KeyKind::MlDsa44,
        "ML-DSA-65" => KeyKind::MlDsa65,
        "ML-DSA-87" => KeyKind::MlDsa87,
        other => panic!("{other} is no parameter set"),
    }
}

fn cases() -> Vec<Value> {
    serde_json::from_str::<Value>(CASES)
        .unwrap()
        .as_array()
        .unwrap()
        .clone()
}

fn bytes(case: &Value, name: &str) -> Vec<u8> {
    unhex(case[name].as_str().unwrap()).unwrap()
}

#[test]
fn every_signature_of_fips_204_s_vectors_holds_where_they_say_it_does() {
    let cases = cases();
    assert_eq!(cases.len(), 22);
    for case in &cases {
        let kind = kind(case["set"].as_str().unwrap());
        let holds = holds_in(
            kind,
            &bytes(case, "key"),
            &bytes(case, "context"),
            &bytes(case, "message"),
            &bytes(case, "signature"),
        );
        assert_eq!(Some(holds), case["holds"].as_bool(), "{}", case["from"]);
    }
}

#[test]
fn a_signature_is_checked_with_an_empty_context() {
    let cases = cases();
    let empty: Vec<&Value> = cases.iter().filter(|case| case["context"] == "").collect();
    assert!(empty.iter().any(|case| case["holds"] == true));
    assert!(empty.iter().any(|case| case["holds"] == false));
    for case in empty {
        let kind = kind(case["set"].as_str().unwrap());
        let (key, message) = (bytes(case, "key"), bytes(case, "message"));
        let signature = bytes(case, "signature");
        assert_eq!(
            Some(holds(kind, &key, &message, &signature)),
            case["holds"].as_bool(),
            "{}",
            case["from"]
        );
        // In any other context, it is another message.
        assert!(!holds_in(kind, &key, b"x", &message, &signature));
    }
}

#[test]
fn a_key_or_a_signature_of_another_parameter_set_signed_nothing() {
    let cases = cases();
    let made: Vec<&Value> = cases
        .iter()
        .filter(|case| case["from"] == "openssl")
        .collect();
    let [ml44, ml65, _] = made[..] else {
        panic!("one signature of each parameter set");
    };
    let message = bytes(ml44, "message");
    let (key, signature) = (bytes(ml44, "key"), bytes(ml44, "signature"));
    assert!(holds(KeyKind::MlDsa44, &key, &message, &signature));
    assert!(!holds(KeyKind::MlDsa65, &key, &message, &signature));
    assert!(!holds(
        KeyKind::MlDsa44,
        &bytes(ml65, "key"),
        &message,
        &signature
    ));
    assert!(!holds(
        KeyKind::MlDsa44,
        &key,
        &message,
        &signature[..signature.len() - 1]
    ));
    assert!(!holds(
        KeyKind::MlDsa44,
        &key,
        &message,
        &[signature.as_slice(), &[0]].concat()
    ));
    assert!(!holds(KeyKind::MlDsa44, &key[1..], &message, &signature));
    assert!(!holds(KeyKind::Ed25519, &key, &message, &signature));
    // The hint's last bytes count where each polynomial's hints end, and
    // only up: these do not, so they are no signature.
    let mut unpacked = signature.clone();
    let last = unpacked.len() - 1;
    unpacked[last] = 0xff;
    assert!(!holds(KeyKind::MlDsa44, &key, &message, &unpacked));
}
