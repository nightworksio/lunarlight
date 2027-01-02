use serde_json::Value;

use super::*;
use crate::testing::{shown, text};

const SHARED: &str = r#"{"kty":"oct","k":"g_Y7VUjF6ChSH7cpdhuVh0WvxisesKpNQpyVXS5d_C8"}"#;

fn answered(written: &str) -> Value {
    serde_json::from_str(written).unwrap()
}

#[test]
fn a_token_minted_is_read_back_and_its_hash_holds_it() {
    let key = Secret::new(SHARED.as_bytes(), None);
    let request = r#"{ "signing": { "id": "k1", "jwk": { "secret": 0 } }, "purpose": "invite", "lasts": 60, "subject": "ada", "now": { "milliseconds": 1800000000500 } }"#;
    let answer = mint(request, &[7; 16], &[&key]).unwrap();
    assert_eq!(
        answered(answer.json())["token"],
        serde_json::json!({ "secret": 0 })
    );
    assert_eq!(answer.secrets().len(), 1);
    let minted = shown(&answer);
    assert_eq!(minted["issued"]["milliseconds"], 1_800_000_000_000_i64);
    assert_eq!(minted["expires"]["milliseconds"], 1_800_000_060_000_i64);
    let token = Secret::new(minted["token"].as_str().unwrap().as_bytes(), None);
    let request = r#"{ "keys": [{ "id": "k1", "jwk": { "secret": 0 } }], "purpose": "invite", "now": { "milliseconds": 1800000001000 }, "token": { "secret": 1 } }"#;
    let claims = answered(&read_token(request, &[&key, &token]).unwrap());
    assert_eq!(claims["subject"], "ada");
    assert_eq!(claims["hash"], minted["hash"]);
    for at in ["issued", "expires"] {
        assert_eq!(claims[at], minted[at]);
    }
    // Its hash is kept for the leeway past its expiry, a minute.
    let until = serde_json::json!({ "milliseconds": 1_800_000_120_000_i64 });
    assert_eq!(claims["until"], until);
    let holds = format!(
        r#"{{ "token": {{ "secret": 0 }}, "written": {} }}"#,
        minted["hash"]
    );
    assert_eq!(answered(&hash(&holds, &[&token]).unwrap()), true);
    assert_eq!(mint(request, &[], &[&key]).unwrap_err().kind, "request");
}

#[test]
fn a_kept_hash_is_named_one_way() {
    let token = Secret::new(b"store-reader", None);
    let written = answered(&hash(r#"{ "token": { "secret": 0 } }"#, &[&token]).unwrap());
    let written = written.as_str().unwrap();
    let hex = written.strip_prefix("sha256:").unwrap();
    let asked = |named: &str| {
        let request = format!(r#"{{ "token": {{ "secret": 0 }}, {named} }}"#);
        hash(&request, &[&token]).map_err(|failure| failure.kind)
    };
    assert_eq!(asked(&format!(r#""hex": "{hex}""#)).unwrap(), "true");
    let both = format!(r#""hex": "{hex}", "written": "{written}""#);
    assert_eq!(asked(&both).unwrap_err(), "request");
}

#[test]
fn a_token_is_read_by_whom_it_is_for_as_made_by_its_issuer() {
    let key = Secret::new(SHARED.as_bytes(), None);
    let request = r#"{ "signing": { "id": "k1", "jwk": { "secret": 0 } }, "purpose": "invite", "lasts": 60, "issuer": "id", "audience": "notes", "now": { "milliseconds": 1800000000000 } }"#;
    let minted = shown(&mint(request, &[7; 16], &[&key]).unwrap());
    let token = Secret::new(minted["token"].as_str().unwrap().as_bytes(), None);
    let reading = |named: &str| {
        let request = format!(
            r#"{{ "keys": [{{ "id": "k1", "jwk": {{ "secret": 0 }} }}], "purpose": "invite", {named} "now": {{ "milliseconds": 1800000000000 }}, "token": {{ "secret": 1 }} }}"#
        );
        read_token(&request, &[&key, &token]).map_err(|failure| failure.kind)
    };
    let claims = reading(r#""issuer": "id", "audience": "notes","#).unwrap();
    assert_eq!(answered(&claims)["issuer"], "id");
    let other = reading(r#""issuer": "other", "audience": "notes","#);
    assert_eq!(other.unwrap_err(), "wrong_issuer");
    assert_eq!(reading("").unwrap_err(), "wrong_audience");
}

#[test]
fn a_random_token_leaves_as_a_handle_beside_its_hash() {
    let answer = random(&[0; 32]).unwrap();
    let written = answered(answer.json());
    assert_eq!(written["token"], serde_json::json!({ "secret": 0 }));
    assert_eq!(answer.secrets().len(), 1);
    let drawn = shown(&answer);
    let token = Secret::new(drawn["token"].as_str().unwrap().as_bytes(), None);
    let holds = format!(
        r#"{{ "token": {{ "secret": 0 }}, "written": {} }}"#,
        written["hash"]
    );
    assert_eq!(answered(&hash(&holds, &[&token]).unwrap()), true);
    assert_eq!(random(&[0; 31]).unwrap_err().kind, "unrandom");
}

#[test]
fn a_key_of_another_kind_or_no_jwk_is_the_callers_mistake() {
    let not = Secret::new(b"not json", None);
    let request = r#"{ "signing": { "id": "k1", "jwk": { "secret": 0 } }, "purpose": "invite", "lasts": 60, "now": { "milliseconds": 0 } }"#;
    assert_eq!(
        mint(request, &[0; 16], &[&not]).unwrap_err().kind,
        "request"
    );
    assert_eq!(mint(request, &[0; 16], &[]).unwrap_err().kind, "request");
    let far = r#"{ "signing": { "id": "k1", "jwk": { "secret": 0 } }, "purpose": "invite", "lasts": 60, "now": { "milliseconds": 9223372036854775807 } }"#;
    let key = Secret::new(SHARED.as_bytes(), None);
    assert_eq!(mint(far, &[0; 16], &[&key]).unwrap_err().kind, "request");
    let codes = r#"{ "key": { "secret": 0 }, "purpose": "sign-in", "subject": "ada" }"#;
    assert_eq!(code_kept(codes, &[&key]).unwrap_err().kind, "request");
    assert_eq!(code_holds(codes, &[&key]).unwrap_err().kind, "request");
}

#[test]
fn a_code_minted_holds_for_its_purpose_and_subject() {
    let key = Secret::new(SHARED.as_bytes(), None);
    let request = r#"{ "key": { "secret": 0 }, "purpose": "sign-in", "subject": "ada" }"#;
    let answer = code_mint(request, &[0, 0, 0, 0, 0, 0, 0, 42], &[&key]).unwrap();
    assert_eq!(
        answered(answer.json())["code"],
        serde_json::json!({ "secret": 0 })
    );
    let minted = shown(&answer);
    assert_eq!(minted["code"], "000042");
    let code = Secret::new(b"000042", None);
    let holds = format!(
        r#"{{ "key": {{ "secret": 0 }}, "purpose": "sign-in", "subject": "ada", "kept": {}, "presented": {{ "secret": 1 }} }}"#,
        minted["kept"]
    );
    assert_eq!(answered(&code_holds(&holds, &[&key, &code]).unwrap()), true);
    assert_eq!(
        code_mint(request, &[], &[&key]).unwrap_err().kind,
        "unrandom"
    );
}

/// The PEM of RFC 8032's first key, as PKCS#8, from crypto's fixtures.
const PEM: &str = concat!(
    "-----BEGIN PRIVATE KEY-----\n",
    include_str!("../../../../crates/lunarlight-crypto/fixtures/rfc8037-a-pkcs8.b64"),
    "-----END PRIVATE KEY-----\n",
);

/// Its public half, as RFC 8037 writes it.
const PUBLIC: &str =
    r#"{"kty":"OKP","crv":"Ed25519","x":"11qYAYKxCrfVS_7TyWQHOg7hcvPapiMlrwIaaPcHURo"}"#;

#[test]
fn a_token_signed_under_the_pem_of_a_private_key_is_read_under_its_public_half() {
    let pem = Secret::new(PEM.as_bytes(), None);
    let request = r#"{ "signing": { "id": "e1", "pem": { "secret": 0 } }, "purpose": "invite", "lasts": 60, "now": { "milliseconds": 1800000000000 } }"#;
    let minted = shown(&mint(request, &[1; 16], &[&pem]).unwrap());
    let public = Secret::new(PUBLIC.as_bytes(), None);
    let token = Secret::new(minted["token"].as_str().unwrap().as_bytes(), None);
    let request = r#"{ "keys": [{ "id": "e1", "jwk": { "secret": 0 } }], "purpose": "invite", "now": { "milliseconds": 1800000000000 }, "token": { "secret": 1 } }"#;
    let claims = answered(&read_token(request, &[&public, &token]).unwrap());
    assert_eq!(claims["key_id"], "e1");
    let not = Secret::new(b"no PEM", None);
    let signing = r#"{ "signing": { "id": "e1", "pem": { "secret": 0 } }, "purpose": "invite", "lasts": 60, "now": { "milliseconds": 0 } }"#;
    assert_eq!(
        mint(signing, &[1; 16], &[&not]).unwrap_err().kind,
        "request"
    );
    let nothing = r#"{ "signing": { "id": "e1" }, "purpose": "invite", "lasts": 60, "now": { "milliseconds": 0 } }"#;
    assert_eq!(mint(nothing, &[1; 16], &[]).unwrap_err().kind, "request");
    let unread = r#"{ "keys": [{ "id": "e1", "pem": { "secret": 0 } }], "purpose": "invite", "now": { "milliseconds": 0 }, "token": { "secret": 1 } }"#;
    assert_eq!(
        read_token(unread, &[&pem, &token]).unwrap_err().kind,
        "request"
    );
    let public_signs = r#"{ "signing": { "id": "e1", "jwk": { "secret": 0 } }, "purpose": "invite", "lasts": 60, "now": { "milliseconds": 0 } }"#;
    assert_eq!(
        mint(public_signs, &[1; 16], &[&public]).unwrap_err().kind,
        "request"
    );
}

#[test]
fn a_totp_code_holds_at_its_step_once() {
    let secret = Secret::new(b"GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ", None);
    let request = r#"{ "secret": { "secret": 0 }, "digits": 8, "step": 1 }"#;
    assert_eq!(text(&totp_code(request, &[&secret]).unwrap()), "94287082");
    let code = Secret::new(b"94287082", None);
    let check = r#"{ "secret": { "secret": 0 }, "digits": 8, "now": { "milliseconds": 59000 }, "presented": { "secret": 1 } }"#;
    assert_eq!(answered(&totp_check(check, &[&secret, &code]).unwrap()), 1);
    let taken = r#"{ "secret": { "secret": 0 }, "digits": 8, "now": { "milliseconds": 59000 }, "presented": { "secret": 1 }, "after": 1 }"#;
    assert_eq!(
        answered(&totp_check(taken, &[&secret, &code]).unwrap()),
        Value::Null
    );
    let bad = Secret::new(b"not base32!", None);
    assert_eq!(totp_code(request, &[&bad]).unwrap_err().kind, "bad_secret");
    let stepless = r#"{ "secret": { "secret": 0 } }"#;
    assert_eq!(totp_code(stepless, &[&secret]).unwrap_err().kind, "request");
    assert_eq!(
        totp_check(stepless, &[&secret]).unwrap_err().kind,
        "request"
    );
    let unpresented = r#"{ "secret": { "secret": 0 }, "now": { "milliseconds": 0 } }"#;
    assert_eq!(
        totp_check(unpresented, &[&secret]).unwrap_err().kind,
        "request"
    );
    // A step taken that is no whole number up to 2^53 - 1 is refused, never
    // read as none: `null` would otherwise take the code again.
    for after in [
        "-1",
        "1.5",
        "null",
        r#""1""#,
        "9007199254740992",
        "18446744073709551615",
        "[]",
    ] {
        let odd = format!(
            r#"{{ "secret": {{ "secret": 0 }}, "digits": 8, "now": {{ "milliseconds": 59000 }}, "presented": {{ "secret": 1 }}, "after": {after} }}"#
        );
        assert_eq!(
            totp_check(&odd, &[&secret, &code]).unwrap_err().kind,
            "bad_step",
            "{after}"
        );
        let stepped = format!(r#"{{ "secret": {{ "secret": 0 }}, "step": {after} }}"#);
        assert_eq!(
            totp_code(&stepped, &[&secret]).unwrap_err().kind,
            "bad_step",
            "{after}"
        );
    }
    let far = r#"{ "secret": { "secret": 0 }, "now": { "milliseconds": 9223372036854775807 }, "presented": { "secret": 1 } }"#;
    assert_eq!(
        totp_check(far, &[&secret, &code]).unwrap_err().kind,
        "request"
    );
}

#[test]
fn a_token_and_a_code_are_held_to_instants_and_to_no_bare_count() {
    let key = Secret::new(SHARED.as_bytes(), None);
    let minting = |now: &Value| {
        let request = serde_json::json!({
            "signing": { "id": "k1", "jwk": { "secret": 0 } },
            "purpose": "invite", "lasts": 60, "now": now,
        });
        mint(&request.to_string(), &[7; 16], &[&key])
    };
    crate::testing::instants_alone(minting);
    let reading = |now: &Value| {
        let request = serde_json::json!({
            "keys": [{ "id": "k1", "jwk": { "secret": 0 } }],
            "purpose": "invite", "now": now, "token": { "secret": 0 },
        });
        read_token(&request.to_string(), &[&key])
    };
    crate::testing::instants_alone(reading);
    let (secret, code) = (Secret::new(b"GEZDGNBV", None), Secret::new(b"000000", None));
    let checking = |now: &Value| {
        let request = serde_json::json!({
            "secret": { "secret": 0 }, "now": now, "presented": { "secret": 1 },
        });
        totp_check(&request.to_string(), &[&secret, &code])
    };
    crate::testing::instants_alone(checking);
}
