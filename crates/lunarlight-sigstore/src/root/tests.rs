use lunarlight_encoding::encode_base64;
use lunarlight_testkit::answered;
use serde_json::{Value, json};

use super::*;
use crate::testing::{ROOT, edited, verifier};

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

fn read(edit: impl FnOnce(&mut Value)) -> Result<TrustedRoot, Kind> {
    TrustedRoot::from_json(&edited(ROOT, edit)).map_err(|error| error.reason())
}

#[test]
fn the_published_root_is_read_whole() {
    let root = read(|_| {}).unwrap();
    let written: Value = serde_json::from_str(ROOT).unwrap();
    let listed = |key: &str| written[key].as_array().unwrap().len();
    assert_eq!(root.logs.len(), listed("tlogs"));
    assert_eq!(root.certificate_logs.len(), listed("ctlogs"));
    assert_eq!(root.authorities.len(), listed("certificateAuthorities"));
    assert_eq!(root.timestampers.len(), listed("timestampAuthorities"));
    assert_eq!(root.logs[0].name, "rekor.sigstore.dev");
    assert_eq!(
        format!("{root:?}"),
        format!(
            "TrustedRoot {{ logs: {}, certificate_logs: {}, authorities: {}, timestampers: {} }}",
            listed("tlogs"),
            listed("ctlogs"),
            listed("certificateAuthorities"),
            listed("timestampAuthorities"),
        )
    );
}

#[test]
fn each_media_type_of_a_root_is_read_and_no_other() {
    for media_type in [
        "application/vnd.dev.sigstore.trustedroot+json;version=0.1",
        "application/vnd.dev.sigstore.trustedroot.v0.1+json",
        "application/vnd.dev.sigstore.trustedroot.v0.2+json",
    ] {
        assert!(read(|root| root["mediaType"] = json!(media_type)).is_ok());
    }
    let other = read(|root| root["mediaType"] = json!("application/json"));
    assert_eq!(other, Err(Kind::TrustedRoot));
}

#[test]
fn a_root_that_lists_nothing_vouches_for_nothing() {
    let root = TrustedRoot::from_json(
        br#"{"mediaType":"application/vnd.dev.sigstore.trustedroot+json;version=0.1"}"#,
    )
    .unwrap();
    assert!(root.logs.is_empty() && root.authorities.is_empty());
}

#[test]
fn a_root_that_is_not_written_as_one_is_refused() {
    let edits: [fn(&mut Value); 8] = [
        |root| root["tlogs"] = json!({}),
        |root| root["tlogs"][0]["logId"]["keyId"] = json!("!"),
        |root| root["tlogs"][0]["publicKey"]["rawBytes"] = json!("!"),
        |root| root["tlogs"][0]["publicKey"]["validFor"] = json!({ "end": "2027-01-01T00:00:00Z" }),
        |root| root["certificateAuthorities"][0]["validFor"] = Value::Null,
        |root| root["certificateAuthorities"][0]["validFor"] = json!({}),
        |root| {
            root["certificateAuthorities"][0]["certChain"]["certificates"][0]["rawBytes"] =
                json!("!");
        },
        |root| root["timestampAuthorities"][0]["certChain"] = Value::Null,
    ];
    for (number, edit) in edits.into_iter().enumerate() {
        assert_eq!(read(edit), Err(Kind::TrustedRoot), "{number}");
    }
    let twice = ROOT.replacen('{', r#"{"mediaType":"a","#, 1);
    let refused = TrustedRoot::from_json(twice.as_bytes()).unwrap_err();
    assert_eq!(refused.reason(), Kind::TrustedRoot);
}

#[test]
fn a_log_or_an_authority_whose_key_is_not_read_is_passed_over() {
    let whole = read(|_| {}).unwrap();
    let root = read(|root| {
        root["tlogs"][0]["publicKey"]["keyDetails"] = json!("PKIX_ECDSA_P521_SHA_512");
        root["ctlogs"][0]["publicKey"]["keyDetails"] = Value::Null;
        root["certificateAuthorities"][0]["certChain"]["certificates"][0]["rawBytes"] =
            json!("MAA=");
    })
    .unwrap();
    assert!(root.logs == whole.logs[1..]);
    assert!(root.certificate_logs == whole.certificate_logs[1..]);
    assert!(root.authorities == whole.authorities[1..]);
}

#[test]
fn a_key_is_taken_only_for_what_the_root_says_it_is() {
    let p256 = read(|_| {}).unwrap().logs[0].key.to_spki();
    assert_eq!(
        key("PKIX_ECDSA_P256_SHA_256", &p256).map(|(hash, _)| hash),
        Some(Hash::Sha256)
    );
    for details in [
        "PKIX_ECDSA_P384_SHA_384",
        "PKIX_ED25519",
        "PKIX_RSA_PKCS1V5",
        "PKCS1_RSA_PKCS1V5",
        "PKIX_ED25519_PH",
    ] {
        assert_eq!(key(details, &p256), None, "{details}");
    }
}

#[test]
fn an_rsa_key_is_read_under_each_name_it_is_given() {
    let bundle = include_str!("../../tests/fixtures/message-rsa.sigstore.json");
    let bundle = crate::Bundle::from_json(bundle.as_bytes()).unwrap();
    let rsa = bundle.certificate.key();
    for details in [
        "PKIX_RSA_PKCS1V5",
        "PKIX_RSA_PKCS1V15_2048_SHA256",
        "PKIX_RSA_PKCS1V15_3072_SHA256",
        "PKIX_RSA_PKCS1V15_4096_SHA256",
    ] {
        let read = key(details, &rsa.to_spki());
        assert_eq!(read, Some((Hash::Sha256, rsa.clone())), "{details}");
    }
    assert_eq!(key("PKCS1_RSA_PKCS1V5", &rsa.to_spki()), None);
}

#[test]
fn no_more_of_a_kind_are_read_than_the_bound() {
    let filled = |count: usize| {
        read(|root| {
            let log = root["tlogs"][0].clone();
            let logs = (0..count).map(|at| {
                let mut log = log.clone();
                let id = u32::try_from(at).unwrap().to_be_bytes();
                log["logId"]["keyId"] = json!(encode_base64(&id));
                log
            });
            root["tlogs"] = logs.collect();
        })
    };
    assert_eq!(filled(MOST_TRUSTED).unwrap().logs.len(), MOST_TRUSTED);
    assert_eq!(filled(MOST_TRUSTED + 1), Err(Kind::TrustedRoot));
}

#[test]
fn two_logs_of_a_kind_are_never_named_by_one_id() {
    for kind in ["tlogs", "ctlogs"] {
        let id = |root: &Value| root[kind][0]["logId"].clone();
        let shared = read(|root| root[kind][1]["logId"] = id(root));
        assert_eq!(shared, Err(Kind::TrustedRoot), "{kind}");
        let by_checkpoint = read(|root| root[kind][1]["checkpointKeyId"] = id(root));
        assert_eq!(by_checkpoint, Err(Kind::TrustedRoot), "{kind}");
        // One whose key is not read has the id still.
        let unread = read(|root| {
            root[kind][1]["logId"] = id(root);
            root[kind][1]["publicKey"]["keyDetails"] = Value::Null;
        });
        assert_eq!(unread, Err(Kind::TrustedRoot), "{kind}");
        // One log may say its own id twice.
        let own = read(|root| root[kind][0]["checkpointKeyId"] = id(root));
        assert!(own.is_ok(), "{kind}");
    }
    // A log of the one kind may have the id of one of the other.
    let across = read(|root| root["ctlogs"][0]["logId"] = root["tlogs"][0]["logId"].clone());
    assert!(across.is_ok());
}

#[test]
fn a_root_past_its_bytes_is_not_read() {
    assert_eq!(MOST_ROOT_BYTES, 1_048_576);
    let padded = |length: usize| {
        let padding = length.saturating_sub(ROOT.len());
        let text = format!("{ROOT}{}", " ".repeat(padding));
        TrustedRoot::from_json(text.as_bytes())
    };
    assert!(padded(MOST_ROOT_BYTES).is_ok());
    assert!(padded(MOST_ROOT_BYTES + 1).is_err());
}

#[test]
fn a_log_is_named_by_its_address_without_scheme_and_last_slash() {
    let named = |address: &str| {
        let root = read(|root| root["tlogs"][0]["baseUrl"] = json!(address));
        root.unwrap().logs[0].name.clone()
    };
    assert_eq!(named("https://log.example/"), "log.example");
    assert_eq!(named("http://log.example/shard"), "log.example/shard");
    assert_eq!(named("log.example"), "log.example");
}

#[test]
fn a_log_whose_key_has_no_period_is_trusted_at_no_time() {
    let whole = read(|_| {}).unwrap();
    let now = at("2026-06-01T00:00:00Z");
    assert!(whole.logs[0].trusted_at(now));
    let root = read(|root| root["tlogs"][0]["publicKey"]["validFor"] = Value::Null);
    assert!(!root.unwrap().logs[0].trusted_at(now));
}

#[test]
fn an_authority_of_no_certificate_vouches_for_none() {
    let root = read(|root| {
        root["certificateAuthorities"][0]["certChain"] = json!({ "certificates": [] });
    })
    .unwrap();
    let certificate = &root.authorities[1].certificates[0];
    let now = [at("2026-06-01T00:00:00Z")];
    let vouched = answered(root.authorities[0].vouches(&verifier(), certificate, &now));
    assert_eq!(vouched.unwrap(), Err(ChainError::NoRoot));
}
