use serde_json::json;

use super::*;

#[test]
fn the_claims_are_written_in_the_order_they_are_added() {
    let claims = Claims::new()
        .number("iat", 1_300_819_380)
        .text("iss", "joe")
        .number("exp", -1)
        .text("aud", "");
    assert_eq!(
        claims.written().as_deref(),
        Some(r#"{"iat":1300819380,"iss":"joe","exp":-1,"aud":""}"#)
    );
    assert_eq!(Claims::new().written().as_deref(), Some("{}"));
    assert_eq!(Claims::default(), Claims::new());
}

#[test]
fn a_claim_named_twice_is_not_written() {
    for twice in [
        Claims::new().text("a", "1").text("a", "1"),
        Claims::new().text("a", "1").number("b", 2).number("a", 3),
        Claims::new().text("", "1").text("", "2"),
    ] {
        assert_eq!(twice.written(), None, "{twice:?}");
    }
}

#[test]
fn a_text_is_escaped_as_json_stringify_escapes_it() {
    let claims = Claims::new().text(
        "s\"\u{1}",
        "a\"b\\c/d\u{8}\t\n\u{c}\r\u{1}\u{1f} é😀\u{7f}\u{2028}",
    );
    assert_eq!(
        claims.written().as_deref(),
        Some("{\"s\\\"\\u0001\":\"a\\\"b\\\\c/d\\b\\t\\n\\f\\r\\u0001\\u001f é😀\u{7f}\u{2028}\"}")
    );
}

#[test]
fn the_header_names_the_algorithm_the_type_and_the_key() {
    assert_eq!(
        jwt_header(Algorithm::RsaPkcs1Sha256, None).as_deref(),
        Some(r#"{"alg":"RS256","typ":"JWT"}"#)
    );
    assert_eq!(
        jwt_header(Algorithm::Ed25519, Some("2026-01\"")).as_deref(),
        Some(r#"{"alg":"EdDSA","typ":"JWT","kid":"2026-01\""}"#)
    );
    assert_eq!(jwt_header(Algorithm::MlDsa44, None), None);
}

#[test]
fn a_header_names_a_type_of_its_own() {
    assert_eq!(
        typed_jwt_header(Algorithm::HmacSha256, "invite+jwt", Some("k1")).as_deref(),
        Some(r#"{"alg":"HS256","typ":"invite+jwt","kid":"k1"}"#)
    );
    assert_eq!(
        typed_jwt_header(Algorithm::Ed25519, "a\"b", None).as_deref(),
        Some(r#"{"alg":"EdDSA","typ":"a\"b"}"#)
    );
    assert_eq!(typed_jwt_header(Algorithm::MlDsa44, "a", None), None);
}

#[test]
fn claims_show_their_names_and_nothing_they_say() {
    let shown = format!("{:?}", Claims::new().text("sub", "joe@example.com"));
    assert!(shown.contains("sub"), "{shown}");
    assert!(!shown.contains("joe"), "{shown}");
}

#[test]
fn a_number_a_claim_says_is_read_by_its_value_where_every_language_reads_it() {
    for (value, whole, instant) in [
        (json!(0), Some(0), Some(0)),
        (json!(1.0), Some(1), Some(1)),
        (json!(1e9), Some(1_000_000_000), Some(1_000_000_000)),
        (json!(-0.0), Some(0), Some(0)),
        (json!(-1), Some(-1), None),
        (json!(1.5), None, None),
        (
            json!(9_007_199_254_740_991_i64),
            Some(9_007_199_254_740_991),
            Some(9_007_199_254_740_991),
        ),
        (
            json!(-9_007_199_254_740_991_i64),
            Some(-9_007_199_254_740_991),
            None,
        ),
        (json!(9_007_199_254_740_992_i64), None, None),
        (json!(-9_007_199_254_740_992_i64), None, None),
        (json!(1e300), None, None),
        (json!("1"), None, None),
        (json!(null), None, None),
    ] {
        assert_eq!(claimed_whole(&value), whole, "{value}");
        assert_eq!(claimed_instant(&value), instant, "{value}");
    }
}
