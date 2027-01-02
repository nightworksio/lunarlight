use serde_json::{Value, json};

use super::*;
use crate::testing::instant;

const NOW: &str = "2026-01-01T00:00:00Z";

/// The PEM of RFC 8032's first key, as PKCS#8, from crypto's fixtures.
const PEM: &str = concat!(
    "-----BEGIN PRIVATE KEY-----\n",
    include_str!("../../../../../crates/lunarlight-crypto/fixtures/rfc8037-a-pkcs8.b64"),
    "-----END PRIVATE KEY-----\n",
);

/// The headers that sign `body` as `fields` ask, whose key is written as
/// text there and lent as a handle, as a binding hands it over.
fn signed(fields: &Value, body: &[u8]) -> Result<String, Failure> {
    let mut request = json!({ "key": { "secret": "key" }, "at": instant(NOW) });
    for (name, value) in fields.as_object().unwrap() {
        request[name] = value.clone();
    }
    let mut secrets = Vec::new();
    for form in ["secret", "pem"] {
        if let Some(value) = request["key"].get(form).and_then(Value::as_str) {
            secrets.push(Secret::new(value.as_bytes(), None));
            request["key"][form] = json!(0);
        }
    }
    sign(
        &request.to_string(),
        body,
        &secrets.iter().collect::<Vec<_>>(),
    )
}

#[test]
fn a_delivery_is_signed_as_its_vendor_signs_it_and_verified_back() {
    let written = signed(&json!({ "vendor": "stripe" }), b"a").unwrap();
    let headers: Value = serde_json::from_str(&written).unwrap();
    // HMAC-SHA256 of "1767225600.a" under "key", as the verifier's test
    // reads it.
    assert_eq!(
        headers,
        json!([[
            "stripe-signature",
            "t=1767225600,v1=0f196ff4496e4f8c3fced4a087407b5905f8c44d70ad356ea5b3ec690318f14f"
        ]])
    );
    let labelled = json!({ "scheme": { "kind": "stamped", "header": "x-sig", "label": "sha256" } });
    let written = signed(&labelled, b"a").unwrap();
    assert!(written.contains("t=1767225600,sha256="), "{written}");
    let twilio = json!({
        "vendor": "twilio",
        "key": { "secret": "key", "id": "k1" },
        "method": "POST",
        "url": "https://hooks.example/a",
    });
    let written = signed(&twilio, b"a=1").unwrap();
    assert!(
        written.contains("key=k1,algorithm=HMAC_SHA256"),
        "{written}"
    );
    let standard =
        json!({ "vendor": "standard_webhooks", "key": { "secret": "whsec_a2V5" }, "id": "msg_1" });
    let written = signed(&standard, b"a").unwrap();
    assert!(written.contains(r#"["webhook-id","msg_1"]"#), "{written}");
}

#[test]
fn a_private_key_is_read_from_its_pem() {
    let discord = json!({ "vendor": "discord", "key": { "pem": PEM } });
    let written: Value = serde_json::from_str(&signed(&discord, b"a").unwrap()).unwrap();
    assert_eq!(written[1], json!(["x-signature-timestamp", "1767225600"]));
    let unreadable =
        json!({ "vendor": "discord", "key": { "pem": "-----BEGIN PRIVATE KEY-----" } });
    let failure = signed(&unreadable, b"a").unwrap_err();
    assert_eq!(failure.kind, "unusable_key");
    assert!(!failure.message.contains("PRIVATE"));
    let asymmetric = json!({
        "vendor": "standard_webhooks_asymmetric",
        "key": { "pem": PEM, "id": "ep_1" },
        "id": "msg_1",
    });
    assert!(signed(&asymmetric, b"a").is_ok());
}

#[test]
fn a_private_key_is_checked_as_signing_reads_it() {
    assert_eq!(
        check_private_key(&Secret::new(PEM.as_bytes(), None)),
        Ok(())
    );
    let unreadable = check_private_key(&Secret::new(b"-----BEGIN PRIVATE KEY-----", None));
    let failure = unreadable.unwrap_err();
    assert_eq!(failure.kind, "unusable_key");
    assert!(!failure.message.contains("PRIVATE"));
    let unwritten = check_private_key(&Secret::new(&[0xff], None)).unwrap_err();
    assert_eq!(unwritten.kind, "request");
}

#[test]
fn a_refusal_to_sign_has_the_kind_of_the_engine() {
    let kind = |fields: &Value| signed(fields, b"a").unwrap_err().kind;
    assert_eq!(kind(&json!({ "vendor": "gitlab_token" })), "presented");
    assert_eq!(kind(&json!({ "vendor": "twilio" })), "unaddressed");
    assert_eq!(kind(&json!({ "vendor": "standard_webhooks" })), "no_id");
    assert_eq!(kind(&json!({ "vendor": "discord" })), "wrong_key");
    assert_eq!(
        kind(&json!({ "vendor": "github", "key": { "pem": PEM } })),
        "wrong_key"
    );
    assert_eq!(
        kind(&json!({ "vendor": "github", "key": { "secret": "" } })),
        "unusable_key"
    );
    assert_eq!(
        kind(&json!({ "vendor": "stripe", "at": instant("1969-12-31T23:59:59Z") })),
        "time"
    );
    let label = json!({ "scheme": { "kind": "stamped", "header": "x", "label": "t" } });
    assert_eq!(kind(&label), "label");
    assert_eq!(kind(&json!({ "vendor": "acme" })), "request");
    assert_eq!(kind(&json!({})), "request");
    assert_eq!(
        kind(&json!({ "vendor": "github", "key": { "other": "k" } })),
        "request"
    );
    let both = json!({ "vendor": "github", "scheme": { "kind": "token", "header": "x" } });
    assert_eq!(kind(&both), "request");
    // A key is a handle the call is handed, and never text.
    let written = json!({ "vendor": "github", "key": { "secret": "k" }, "at": instant(NOW) });
    assert_eq!(
        sign(&written.to_string(), b"a", &[]).unwrap_err().kind,
        "request"
    );
    let unhanded = json!({ "vendor": "github", "key": { "pem": 0 }, "at": instant(NOW) });
    assert_eq!(
        sign(&unhanded.to_string(), b"a", &[]).unwrap_err().kind,
        "request"
    );
}

#[test]
fn a_refusal_to_sign_a_host_makes_is_the_one_the_engine_tells() {
    let every = [
        ("presented", SignError::Presented),
        ("wrong_key", SignError::WrongKey),
        ("unusable_key", SignError::UnusableKey),
        ("unaddressed", SignError::Unaddressed),
        ("no_id", SignError::NoId),
        ("no_key_id", SignError::NoKeyId),
        ("time", SignError::Time),
        ("encoding", SignError::Encoding),
        ("label", SignError::Label),
        ("unwritable", SignError::Unwritable),
    ];
    for (kind, engine) in every {
        let made = refused_to_sign(kind).unwrap();
        assert_eq!(made, unsigned(engine), "{kind}");
        assert_eq!(made.kind, kind);
    }
    assert_eq!(refused_to_sign("acme").unwrap_err().kind, "request");
}

#[test]
fn a_delivery_is_signed_at_an_instant_and_at_no_bare_count() {
    crate::testing::instants_alone(|at| signed(&json!({ "vendor": "github", "at": at }), b"a"));
}
