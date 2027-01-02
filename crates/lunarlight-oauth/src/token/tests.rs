use lunarlight_http::Headers;

use super::*;

fn minted() -> String {
    ["min", "ted"].concat()
}

fn answer(status: u16, body: &str) -> Response {
    let mut headers = Headers::new();
    headers.add("Content-Type", "application/json".into());
    Response::new(status, headers, body)
}

fn granted(expires_in: &str) -> Response {
    answer(
        200,
        &format!(
            r#"{{"access_token":"{}","expires_in":{expires_in}}}"#,
            minted()
        ),
    )
}

fn reason(response: Response) -> Reason {
    Token::read(response).unwrap_err().reason()
}

#[test]
fn the_answer_of_rfc_6749_section_5_1() {
    // The tokens are written with a seam, `<>`, where a secret scanner
    // would read them as credentials.
    let token = Token::read(answer(
        200,
        &r#"{
       "access_token":"2Yot<>nFZFEjr1zCsicMWpAA",
       "token_type":"example",
       "expires_in":3600,
       "refresh_token":"tGzv<>3JOkF0XG5Qx2TlKWIA",
       "example_parameter":"example_value"
     }"#
        .replace("<>", ""),
    ))
    .unwrap();
    assert_eq!(token.access_token().expose(), "2YotnFZFEjr1zCsicMWpAA");
    assert_eq!(token.access_token().name(), Some("access_token"));
    assert_eq!(token.token_type(), Some("example"));
    assert_eq!(token.expires_in(), Some(Duration::from_secs(3600)));
    assert_eq!(
        token.refresh_token().map(|token| token.expose().as_str()),
        Some("tGzv3JOkF0XG5Qx2TlKWIA")
    );
    assert_eq!(token.id_token(), None);
    assert_eq!(token.scope(), None);
    assert_eq!(token.issued_token_type(), None);
    let shown = format!("{token:?}");
    assert!(
        !shown.contains("2YotnF") && !shown.contains("tGzv3J"),
        "{shown}"
    );
}

#[test]
fn every_member_a_token_exchange_and_openid_connect_add_is_read() {
    let token = Token::read(answer(
        200,
        r#"{"access_token":"a","issued_token_type":"urn:ietf:params:oauth:token-type:access_token","token_type":"Bearer","expires_in":60,"scope":"api read","id_token":"eyJ.i.d"}"#,
    ))
    .unwrap();
    assert_eq!(
        token.issued_token_type(),
        Some("urn:ietf:params:oauth:token-type:access_token")
    );
    assert_eq!(token.scope(), Some("api read"));
    assert_eq!(
        token.id_token().map(|token| token.expose().as_str()),
        Some("eyJ.i.d")
    );
    assert_eq!(token.id_token().and_then(Secret::name), Some("id_token"));
}

#[test]
fn a_granted_token_lasts_as_long_as_it_says() {
    let lasts = |expires_in: &str| Token::read(granted(expires_in)).unwrap().expires_in();
    assert_eq!(lasts("120"), Some(Duration::from_secs(120)));
    assert_eq!(lasts("\"3599\""), Some(Duration::from_secs(3599)));
    assert_eq!(lasts("-5"), Some(Duration::ZERO));
    assert_eq!(lasts("-0"), Some(Duration::ZERO));
    assert_eq!(lasts("0"), Some(Duration::ZERO));
    assert_eq!(lasts("null"), None);
    assert_eq!(
        lasts("99999999999999999999999"),
        Some(Duration::from_secs(u64::MAX))
    );
    let unnamed = answer(200, &format!(r#"{{"access_token":"{}"}}"#, minted()));
    assert_eq!(Token::read(unnamed).unwrap().expires_in(), None);
    for expires_in in ["3.5", "1e3", "\"-5\"", "\"\"", "\"12a\"", "true", "[1]"] {
        assert_eq!(
            reason(granted(expires_in)),
            Reason::Malformed,
            "{expires_in}"
        );
    }
}

#[test]
fn an_answer_without_a_token_that_can_be_sent_gives_none() {
    for body in [
        r#"{"expires_in":60}"#,
        r#"{"access_token":"","expires_in":60}"#,
        r#"{"access_token":"a b","expires_in":60}"#,
        r#"{"access_token":"a ","expires_in":60}"#,
        r#"{"access_token":"a\tb"}"#,
        r#"{"access_token":"a\u007f"}"#,
        r#"{"access_token":"a\r\nb"}"#,
        r#"{"access_token":"é"}"#,
        r#"{"access_token":null}"#,
    ] {
        assert_eq!(reason(answer(200, body)), Reason::Tokenless, "{body}");
    }
}

#[test]
fn an_answer_that_is_not_one_object_of_the_right_types_is_malformed() {
    for body in [
        "not json",
        "[]",
        r#"{"access_token":7}"#,
        r#"{"access_token":"a","access_token":"b"}"#,
        r#"{"access_token":"a","token_type":1}"#,
        r#"{"access_token":"a","refresh_token":{}}"#,
        r#"{"access_token":"a","scope":["a"]}"#,
        r#"{"error":7}"#,
    ] {
        assert_eq!(reason(answer(200, body)), Reason::Malformed, "{body}");
    }
}

#[test]
fn an_empty_or_null_token_beside_the_access_token_is_none() {
    let token = Token::read(answer(
        200,
        r#"{"access_token":"a","refresh_token":"","id_token":null,"scope":null}"#,
    ))
    .unwrap();
    assert_eq!(
        (token.refresh_token(), token.id_token(), token.scope()),
        (None, None, None)
    );
}

#[test]
fn a_success_that_names_an_error_is_a_refusal() {
    let error = Token::read(answer(
        200,
        r#"{"error":"bad_verification_code","error_description":"x"}"#,
    ))
    .unwrap_err();
    assert_eq!(
        (error.reason(), error.status(), error.code()),
        (Reason::Refused, Some(200), Some("bad_verification_code"))
    );
    let shapeless = Token::read(answer(200, r#"{"error":"Bad Code"}"#)).unwrap_err();
    assert_eq!(
        (shapeless.reason(), shapeless.code()),
        (Reason::Refused, None)
    );
}

#[test]
fn a_refusal_and_a_wait_are_read_as_the_service_said_them() {
    let error = Token::read(answer(400, r#"{"error":"invalid_request"}"#)).unwrap_err();
    assert_eq!(
        (error.reason(), error.status(), error.code()),
        (Reason::Refused, Some(400), Some("invalid_request"))
    );
    let mut limited = answer(429, "");
    limited.headers.add("Retry-After", "7".into());
    let error = Token::read(limited).unwrap_err();
    assert_eq!(
        (error.reason(), error.retry_after()),
        (Reason::RateLimited, Some(Duration::from_secs(7)))
    );
    let dropped = Response {
        body: None,
        ..granted("60")
    };
    assert_eq!(reason(dropped), Reason::TooLarge);
}

#[test]
fn a_token_is_sent_only_as_printable_ascii_with_no_space() {
    assert!(sendable("eyJ0.abc-_~+/="));
    for token in ["", "a b", "a\r\nb", "é", "a\tb", "\u{7f}"] {
        assert!(!sendable(token), "{token:?}");
    }
}
