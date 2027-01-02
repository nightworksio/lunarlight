use lunarlight_crypto::jws::{compact, signing_input};
use lunarlight_encoding::encode_base64url;
use serde_json::json;

use super::*;

/// The claims of an invite for a day.
fn invite() -> Value {
    json!({ "exp": 1_800_086_400, "iat": 1_800_000_000, "jti": "AAECAwQFBgcICQoLDA0ODw" })
}

/// What a token claims that claims what [`invite`] does and `more`, each of
/// which stands in place of its own of the same name, or takes it out where
/// it is `null`.
fn with(more: &Value) -> Result<Said, Kind> {
    let mut claims = invite();
    let held = claims.as_object_mut().unwrap();
    for (name, value) in more.as_object().unwrap() {
        held.insert(name.clone(), value.clone());
    }
    held.retain(|_, value| !value.is_null());
    said(held)
}

#[test]
fn the_claims_of_a_token_are_read() {
    let bare = Said {
        issuer: None,
        subject: None,
        audiences: None,
        issued: 1_800_000_000,
        expires: 1_800_086_400,
        begins: 1_800_000_000,
    };
    assert_eq!(with(&json!({})), Ok(bare.clone()));
    let more =
        json!({ "iss": "i", "sub": "project-🐙", "aud": "a", "nbf": 1_800_000_001, "x": [] });
    assert_eq!(
        with(&more),
        Ok(Said {
            issuer: Some("i".to_owned()),
            subject: Some("project-🐙".to_owned()),
            audiences: Some(vec!["a".to_owned()]),
            begins: 1_800_000_001,
            ..bare
        })
    );
    // One valid from before it was issued is valid from then.
    let early = with(&json!({ "nbf": 1_799_999_999 })).unwrap();
    assert_eq!(early.begins, 1_800_000_000);
}

#[test]
fn a_token_says_when_it_was_issued_when_it_expires_and_which_it_is() {
    for name in ["iat", "exp", "jti"] {
        assert_eq!(with(&json!({ name: null })), Err(Kind::Malformed), "{name}");
    }
}

#[test]
fn a_time_is_a_whole_number_of_seconds_however_it_is_written() {
    for (iat, second) in [
        (json!(1_800_000_000), 1_800_000_000),
        (json!(1.8e9), 1_800_000_000),
        (json!(1_800_086_399), 1_800_086_399),
    ] {
        assert_eq!(with(&json!({ "iat": iat })).unwrap().issued, second);
    }
    let first = with(&json!({ "iat": -0.0, "exp": 1 })).unwrap();
    assert_eq!((first.issued, first.expires), (0, 1));
    let latest = with(&json!({ "iat": MOST_SECOND - 1, "exp": MOST_SECOND })).unwrap();
    assert_eq!(latest.expires, MOST_SECOND);
    for name in ["iat", "exp", "nbf"] {
        for time in [
            json!(1_800_000_000.5),
            json!(-1),
            json!(1e300),
            json!("1800000001"),
            json!([1_800_000_001]),
            json!(true),
        ] {
            let more = json!({ name: time });
            assert_eq!(with(&more), Err(Kind::Malformed), "{more}");
        }
    }
    let past = json!({ "iat": MOST_SECOND, "exp": MOST_SECOND + 1 });
    assert_eq!(with(&past), Err(Kind::Malformed));
    let past = json!({ "nbf": MOST_SECOND + 1 });
    assert_eq!(with(&past), Err(Kind::Malformed));
}

#[test]
fn a_token_expires_after_it_is_issued_and_within_its_longest_life() {
    let until = |exp: i64| with(&json!({ "exp": exp })).map(|said| said.expires);
    assert_eq!(until(1_799_999_999), Err(Kind::Malformed));
    assert_eq!(until(1_800_000_000), Err(Kind::Malformed));
    assert_eq!(until(1_800_000_001), Ok(1_800_000_001));
    let longest = 1_800_000_000 + MOST_LIFE_SECONDS;
    assert_eq!(until(longest), Ok(longest));
    assert_eq!(until(longest + 1), Err(Kind::Malformed));
    assert_eq!(MOST_LIFE.as_secs(), 400 * 86_400);
}

#[test]
fn each_text_is_one_to_128_bytes() {
    let longest = "é".repeat(MOST_SUBJECT_BYTES / 2);
    for name in ["iss", "sub", "aud", "jti"] {
        for text in ["a", longest.as_str()] {
            assert!(with(&json!({ name: text })).is_ok(), "{name}: {text}");
        }
        for value in [
            json!(""),
            json!(format!("{longest}a")),
            json!(7),
            json!({ "a": "b" }),
            json!(false),
        ] {
            let more = json!({ name: value });
            assert_eq!(with(&more), Err(Kind::Malformed), "{more}");
        }
    }
    for name in ["iss", "sub", "jti"] {
        assert_eq!(with(&json!({ name: ["a"] })), Err(Kind::Malformed));
    }
    for listed in [json!(["a", 7]), json!(["a", ""]), json!([["a"]])] {
        assert_eq!(with(&json!({ "aud": listed })), Err(Kind::Malformed));
    }
}

#[test]
fn a_token_is_for_whom_it_names_and_nobody_else() {
    let of = |aud: Value| with(&json!({ "aud": aud })).unwrap();
    let nobody = of(Value::Null);
    assert!(nobody.is_for(None));
    assert!(!nobody.is_for(Some("a")));
    let one = of(json!("a"));
    assert!(one.is_for(Some("a")));
    assert!(!one.is_for(Some("A")));
    assert!(!one.is_for(None));
    let two = of(json!(["a", "b"]));
    assert!(two.is_for(Some("a")) && two.is_for(Some("b")));
    assert!(!two.is_for(Some("c")) && !two.is_for(None));
    let none = of(json!([]));
    assert!(!none.is_for(Some("a")) && !none.is_for(None));
}

#[test]
fn a_name_is_told_by_its_bytes() {
    for text in ["a", "abc-DEF_123", &"n".repeat(MOST_NAME_BYTES)] {
        assert!(name(text), "{text}");
    }
    for text in [
        "",
        "a+b",
        "a b",
        "é",
        "a.b",
        &"n".repeat(MOST_NAME_BYTES + 1),
    ] {
        assert!(!name(text), "{text}");
    }
    assert_eq!(typ("invite"), "invite+jwt");
}

/// What another reader of the key's tokens takes for a type of a standard,
/// in either case, is no purpose; what only holds one is.
#[test]
fn a_purpose_is_a_name_and_no_type_of_a_standard() {
    for text in STANDARD_TYPES {
        assert!(name(text), "{text}");
        assert!(!purposed(text), "{text}");
        assert!(!purposed(&text.to_ascii_uppercase()), "{text}");
        assert!(purposed(&format!("{text}s")), "{text}");
    }
    assert!(purposed("invite"));
    assert!(!purposed("in vite"));
}

/// The bound a token is read within has room for the longest there is: every
/// text as long as it may be, and each byte of it escaped as JSON escapes a
/// control.
#[test]
fn the_longest_token_is_within_the_bound() {
    let name = "n".repeat(MOST_NAME_BYTES);
    let text = "\u{1}".repeat(MOST_SUBJECT_BYTES);
    let id = encode_base64url(&[0; JTI_BYTES]);
    let header = json!({ "alg": "EdDSA", "typ": typ(&name), "kid": name });
    let claims = json!({
        "iss": text, "sub": text, "aud": text,
        "exp": MOST_SECOND, "iat": MOST_SECOND - 1, "jti": id,
    });
    let input = signing_input(header.to_string().as_bytes(), claims.to_string().as_bytes());
    let longest = compact(&input, &[0; ED25519_BYTES]);
    assert_eq!(longest.len(), 3507);
    assert!(longest.len() <= MOST_TOKEN_BYTES);
}
