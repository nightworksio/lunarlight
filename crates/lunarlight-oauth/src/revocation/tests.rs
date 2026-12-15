use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use lunarlight_http::{Headers, Method};
use lunarlight_testkit::exchange::header;

use super::*;
use crate::{MOST_ANSWER_BYTES, Reason};

const ENDPOINT: &str = "https://server.example.com/revoke";

fn secret(text: &str) -> Secret<String> {
    Secret::new(text.to_owned())
}

fn body(request: &Request) -> String {
    String::from_utf8_lossy(&request.body).into_owned()
}

fn answer(status: u16, body: &str) -> Response {
    Response::new(status, Headers::new(), body)
}

/// RFC 6749's example client, with its secret.
fn rfc_client() -> Client {
    Client::basic("s6BhdRkqt3", secret("gX1fBat3bV"))
}

#[test]
fn the_revocation_request_of_rfc_7009_section_2_1() {
    let request = Revocation::new(secret("45ghiukldjahdnhzdauz"))
        .token_type_hint("refresh_token")
        .request(ENDPOINT, &rfc_client())
        .unwrap();
    assert_eq!(request.method, Method::Post);
    assert_eq!(request.url.expose().as_str(), ENDPOINT);
    assert_eq!(
        body(&request),
        "token=45ghiukldjahdnhzdauz&token_type_hint=refresh_token"
    );
    assert_eq!(
        header(&request, "Authorization").as_deref(),
        Some("Basic czZCaGRSa3F0MzpnWDFmQmF0M2JW")
    );
    assert_eq!(
        header(&request, "Content-Type").as_deref(),
        Some("application/x-www-form-urlencoded")
    );
    assert_eq!(
        header(&request, "Accept").as_deref(),
        Some("application/json")
    );
    assert_eq!(request.most, Some(MOST_ANSWER_BYTES));
    assert!(request.sealed);
    let shown = format!("{request:?}");
    assert!(!shown.contains("45ghiukldjahdnhzdauz"), "{shown}");
}

#[test]
fn a_public_client_names_itself_after_the_token_and_what_else_it_sends() {
    let request = Revocation::new(secret("t"))
        .with("realm", "example")
        .token_type_hint("access_token")
        .request(ENDPOINT, &Client::public("app"))
        .unwrap();
    assert_eq!(
        body(&request),
        "token=t&realm=example&token_type_hint=access_token&client_id=app"
    );
    let unhinted = Revocation::new(secret("t"))
        .request(ENDPOINT, &Client::post("app", secret("s")))
        .unwrap();
    assert_eq!(body(&unhinted), "token=t&client_id=app&client_secret=s");
}

#[test]
fn a_revocation_takes_a_grant_s_settings() {
    let request = Revocation::new(secret("a b"))
        .token_type_hint("refresh_token")
        .order(&["token_type_hint", "client_id"])
        .encoding(Encoding::Unreserved)
        .within(512)
        .identified("app/2")
        .request(ENDPOINT, &Client::basic("a:b", secret("c d")))
        .unwrap();
    assert_eq!(body(&request), "token_type_hint=refresh_token&token=a%20b");
    assert_eq!(request.most, Some(512));
    assert_eq!(header(&request, "User-Agent").as_deref(), Some("app/2"));
    assert_eq!(
        header(&request, "Authorization"),
        Some(format!("Basic {}", STANDARD.encode("a%3Ab:c%20d")))
    );
    let plain = "http://oauth.internal/revoke";
    let revocation = Revocation::new(secret("t"));
    assert_eq!(
        revocation
            .request(plain, &Client::public("app"))
            .unwrap_err()
            .reason(),
        Reason::Url
    );
    assert!(
        revocation
            .allowing_http()
            .request(plain, &Client::public("app"))
            .is_ok()
    );
}

#[test]
fn a_revocation_that_cannot_be_sent_is_refused() {
    let client = Client::public("app");
    for refused in [
        Revocation::new(secret("")),
        Revocation::new(secret("t")).token_type_hint(""),
        Revocation::new(secret("t"))
            .token_type_hint("access_token")
            .token_type_hint("refresh_token"),
        Revocation::new(secret("t")).with("token", "u"),
        Revocation::new(secret("t")).with("client_id", "u"),
        Revocation::new(secret("t")).order(&["token", "token"]),
        Revocation::new(secret("t")).identified("é"),
    ] {
        assert_eq!(
            refused.request(ENDPOINT, &client).unwrap_err().reason(),
            Reason::Setting,
            "{refused:?}"
        );
    }
    assert_eq!(
        Revocation::new(secret("t"))
            .request(ENDPOINT, &Client::basic("app", secret("")))
            .unwrap_err()
            .reason(),
        Reason::Setting
    );
}

#[test]
fn a_revocation_is_previewed_with_its_token_and_the_client_s_secret_left_empty() {
    let preview = Revocation::new(secret("45ghiukldjahdnhzdauz"))
        .token_type_hint("refresh_token")
        .preview(ENDPOINT, &rfc_client())
        .unwrap();
    assert_eq!(preview.method(), Method::Post);
    assert_eq!(preview.url(), ENDPOINT);
    assert_eq!(preview.body(), "token=&token_type_hint=refresh_token");
    assert_eq!(
        preview.headers().last(),
        Some(&(
            "Authorization".to_owned(),
            format!("Basic {}", STANDARD.encode("s6BhdRkqt3:"))
        ))
    );
    let empty = Revocation::new(secret(""))
        .preview(ENDPOINT, &Client::public("app"))
        .unwrap();
    assert_eq!(empty.body(), "token=&client_id=app");
    assert_eq!(
        Revocation::new(secret(""))
            .token_type_hint("")
            .preview(ENDPOINT, &Client::public("app"))
            .unwrap_err()
            .reason(),
        Reason::Setting
    );
}

#[test]
fn any_success_revokes_and_its_body_is_not_read() {
    for (status, body) in [
        (200, ""),
        (200, "not json"),
        (200, r#"{"error":"invalid_token"}"#),
        (204, ""),
    ] {
        assert_eq!(
            Revocation::read(answer(status, body)),
            Ok(()),
            "{status} {body}"
        );
    }
    let dropped = Response {
        body: None,
        ..answer(200, "")
    };
    assert_eq!(Revocation::read(dropped), Ok(()));
}

#[test]
fn a_refusal_and_a_wait_are_read_as_the_service_said_them() {
    let error = Revocation::read(answer(
        400,
        r#"{"error":"unsupported_token_type","error_description":"t"}"#,
    ))
    .unwrap_err();
    assert_eq!(
        (error.reason(), error.status(), error.code()),
        (Reason::Refused, Some(400), Some("unsupported_token_type"))
    );
    let error = Revocation::read(answer(401, r#"{"error":"invalid_client"}"#)).unwrap_err();
    assert_eq!(error.code(), Some("invalid_client"));
    let mut busy = answer(503, "");
    busy.headers.add("Retry-After", "120".into());
    let error = Revocation::read(busy).unwrap_err();
    assert_eq!(
        (error.reason(), error.status(), error.retry_after()),
        (Reason::Busy, Some(503), Some(Duration::from_secs(120)))
    );
    let error = Revocation::read(answer(302, "")).unwrap_err();
    assert_eq!((error.reason(), error.code()), (Reason::Refused, None));
    let error = Revocation::read(answer(199, "")).unwrap_err();
    assert_eq!(error.reason(), Reason::Refused);
    assert_eq!(Revocation::read(answer(299, "")), Ok(()));
}
