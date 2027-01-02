use lunarlight_http::Method;
use lunarlight_json::New;
use lunarlight_testkit::ScriptedHttp;

use super::*;
use crate::provider::tests::{
    ISSUER, TOKEN, answer, begun, coded, finished, granted, granting, id_token, provider,
};
use crate::provider::{Provider, SignedIn};
use crate::testing::Ports;

const USER_INFO: &str = "https://id.example/userinfo";

/// The endpoint's answer of `status` with the JSON object `members`.
fn said(status: u16, members: Vec<(&str, New<'_>)>) -> Response {
    answer(status, &New::Object(members).compact())
}

/// What the endpoint says of `person-1`: an address, which is verified, and
/// what no claim of an ID token is read as.
fn of_the_person() -> Response {
    let address = New::Object(vec![("country", New::String("NL"))]);
    said(
        200,
        vec![
            ("sub", New::String("person-1")),
            ("email", New::String("person@notes.example")),
            ("email_verified", New::Bool(true)),
            ("updated_at", New::from(1_700_000_000_u64)),
            ("address", address),
            ("iss", New::String("https://elsewhere.example")),
        ],
    )
}

/// The provider, asking its `UserInfo` endpoint for `claims`.
fn informing(claims: &[&str]) -> Provider {
    provider().user_info(USER_INFO, claims)
}

/// A sign-in at `provider` finished through `http`, which grants the ID
/// token of `person-1`.
fn finished_at(
    provider: &Provider,
    http: ScriptedHttp,
) -> (Result<SignedIn, SignInRefusal>, ScriptedHttp) {
    let ports = Ports::seeded(1);
    let begun = begun(&ports, provider);
    let token = id_token(begun.nonce.as_deref());
    let http = http.answering(Method::Post, TOKEN, granted(Some(&token)));
    let signed_in = finished(&ports, provider, &http, &coded(&begun));
    (signed_in, http)
}

#[test]
fn an_answer_of_the_id_token_s_subject_is_read_for_its_claims() {
    let info = read(&of_the_person(), "person-1").unwrap();
    assert_eq!(info.claim("email"), Some("person@notes.example"));
    assert_eq!(info.claim("email_verified"), Some("true"));
    assert_eq!(info.claim("updated_at"), Some("1700000000"));
    assert_eq!(info.claim("sub"), Some("person-1"));
    // An object is no claim read as text, and nor is one never said.
    assert_eq!(info.claim("address"), None);
    assert_eq!(info.claim("phone_number"), None);
}

#[test]
fn an_answer_of_another_subject_is_refused_whole() {
    assert_eq!(
        read(&of_the_person(), "person-2").unwrap_err(),
        SignInRefusal::UserInfoSubject
    );
}

#[test]
fn an_answer_that_names_no_subject_as_a_string_is_malformed() {
    let malformed = SignInRefusal::UserInfo {
        reason: oauth::Reason::Malformed,
    };
    let unnamed = said(200, vec![("email", New::String("person@notes.example"))]);
    let numbered = said(200, vec![("sub", New::from(1_u8))]);
    // A signed answer is a JWT, which is not read.
    let signed = answer(200, "eyJhbGciOiJFZERTQSJ9.e30.c2ln");
    let twice = answer(200, r#"{"sub":"person-1","sub":"person-2"}"#);
    let listed = answer(200, r#"["person-1"]"#);
    for unread in [unnamed, numbered, signed, twice, listed] {
        assert_eq!(read(&unread, "person-1").unwrap_err(), malformed);
    }
}

#[test]
fn an_answer_that_is_no_success_is_named_by_how_it_failed() {
    let unread = |reason| SignInRefusal::UserInfo { reason };
    let refused = said(401, vec![("error", New::String("invalid_token"))]);
    assert_eq!(
        read(&refused, "person-1").unwrap_err(),
        unread(oauth::Reason::Refused)
    );
    let moved = answer(302, "");
    assert_eq!(
        read(&moved, "person-1").unwrap_err(),
        unread(oauth::Reason::Refused)
    );
    for (status, reason) in [
        (429, oauth::Reason::RateLimited),
        (503, oauth::Reason::Busy),
        (199, oauth::Reason::Refused),
        (300, oauth::Reason::Refused),
    ] {
        let waiting = answer(status, "");
        assert_eq!(read(&waiting, "person-1").unwrap_err(), unread(reason));
    }
}

#[test]
fn an_answer_longer_than_oauth_reads_is_too_large() {
    let too_large = SignInRefusal::UserInfo {
        reason: oauth::Reason::TooLarge,
    };
    let dropped = Response {
        body: None,
        most: 16,
        ..answer(200, "")
    };
    assert_eq!(read(&dropped, "person-1").unwrap_err(), too_large);
    let padding = "a".repeat(oauth::MOST_ANSWER_BYTES);
    let long = said(
        200,
        vec![
            ("sub", New::String("person-1")),
            ("name", New::String(&padding)),
        ],
    );
    assert_eq!(read(&long, "person-1").unwrap_err(), too_large);
    // As many bytes as are read, and no more, are read.
    let filler = "a".repeat(oauth::MOST_ANSWER_BYTES - r#"{"sub":"person-1","name":""}"#.len());
    let whole = said(
        200,
        vec![
            ("sub", New::String("person-1")),
            ("name", New::String(&filler)),
        ],
    );
    assert_eq!(whole.body.as_ref().unwrap().len(), oauth::MOST_ANSWER_BYTES);
    assert!(read(&whole, "person-1").is_ok());
}

#[test]
fn the_endpoint_is_asked_with_the_access_token_as_a_bearer_token() {
    let token = Secret::new("access-1".to_owned());
    let request = request(USER_INFO, &token).unwrap();
    assert_eq!(request.method, Method::Get);
    assert_eq!(&*request.url.expose(), USER_INFO);
    let authorization = request.headers.get("Authorization").unwrap();
    assert_eq!(&*authorization.expose(), "Bearer access-1");
    assert_eq!(
        &*request.headers.get("Accept").unwrap().expose(),
        "application/json"
    );
    assert_eq!(request.most, Some(oauth::MOST_ANSWER_BYTES));
    assert_eq!(request.body, b"");
    assert!(!format!("{request:?}").contains("access-1"));
}

#[test]
fn no_access_token_is_sent_to_an_endpoint_of_plain_http_elsewhere() {
    let token = Secret::new("access-1".to_owned());
    for elsewhere in ["http://id.example/userinfo", "id.example/userinfo", ""] {
        assert_eq!(
            request(elsewhere, &token).unwrap_err(),
            SignInRefusal::Setting {
                what: "provider's UserInfo endpoint"
            },
            "{elsewhere}"
        );
    }
    assert!(request("http://localhost:8080/userinfo", &token).is_ok());
    let unwritten = Secret::new("access\n1".to_owned());
    assert_eq!(
        request(USER_INFO, &unwritten).unwrap_err(),
        SignInRefusal::UserInfo {
            reason: oauth::Reason::Malformed
        }
    );
}

#[test]
fn a_sign_in_whose_id_token_lacks_a_claim_asks_the_endpoint_for_it() {
    let http = ScriptedHttp::default().answering(Method::Get, USER_INFO, of_the_person());
    let (signed_in, http) = finished_at(&informing(&["email"]), http);
    let signed_in = signed_in.unwrap();
    assert_eq!(signed_in.subject(), Some("person-1"));
    assert_eq!(
        signed_in.claim("email").as_deref(),
        Some("person@notes.example")
    );
    // The signed ID token's claim comes before what the endpoint said.
    assert_eq!(signed_in.claim("iss").as_deref(), Some(ISSUER));
    assert_eq!(signed_in.claim("phone_number"), None);
    let info = signed_in.user_info().unwrap();
    assert_eq!(info.claim("email_verified"), Some("true"));
    let sent = http.sent();
    assert_eq!(sent.len(), 2);
    let authorization = sent[1].headers.get("Authorization").unwrap();
    assert_eq!(&*authorization.expose(), "Bearer access-1");
    http.finish().unwrap();
    let shown = format!("{signed_in:?}");
    assert!(!shown.contains("person@notes.example"), "{shown}");
}

#[test]
fn a_sign_in_whose_id_token_holds_every_claim_asks_nothing_more() {
    let (signed_in, http) = finished_at(&informing(&["iss", "aud"]), ScriptedHttp::default());
    let signed_in = signed_in.unwrap();
    assert_eq!(signed_in.user_info(), None);
    assert_eq!(http.sent().len(), 1);
    http.finish().unwrap();
    // Nor is it asked where the provider is told of no endpoint.
    let (signed_in, http) = signed_in_without_endpoint();
    assert_eq!(signed_in.user_info(), None);
    assert_eq!(signed_in.claim("email"), None);
    assert_eq!(http.sent().len(), 1);
}

/// A sign-in at the provider that names no `UserInfo` endpoint.
fn signed_in_without_endpoint() -> (SignedIn, ScriptedHttp) {
    let ports = Ports::seeded(1);
    let provider = provider();
    let begun = begun(&ports, &provider);
    let http = granting(&id_token(begun.nonce.as_deref()));
    let signed_in = finished(&ports, &provider, &http, &coded(&begun)).unwrap();
    (signed_in, http)
}

#[test]
fn a_sign_in_whose_endpoint_speaks_of_someone_else_is_refused() {
    let other = said(
        200,
        vec![
            ("sub", New::String("person-2")),
            ("email", New::String("other@notes.example")),
        ],
    );
    let http = ScriptedHttp::default().answering(Method::Get, USER_INFO, other);
    let (signed_in, http) = finished_at(&informing(&["email"]), http);
    assert_eq!(signed_in.unwrap_err(), SignInRefusal::UserInfoSubject);
    http.finish().unwrap();
}

#[test]
fn a_sign_in_whose_endpoint_does_not_answer_is_refused() {
    let http = ScriptedHttp::default().unreached(Method::Get, USER_INFO);
    let (signed_in, http) = finished_at(&informing(&["email"]), http);
    assert_eq!(signed_in.unwrap_err(), SignInRefusal::Unreachable);
    http.finish().unwrap();
    let refusing = ScriptedHttp::default().answering(Method::Get, USER_INFO, answer(401, ""));
    let (signed_in, refusing) = finished_at(&informing(&["email"]), refusing);
    assert_eq!(
        signed_in.unwrap_err(),
        SignInRefusal::UserInfo {
            reason: oauth::Reason::Refused
        }
    );
    refusing.finish().unwrap();
}

#[test]
fn a_provider_of_oauth_alone_is_never_asked() {
    let client = oauth::Client::basic("notes", Secret::new("client-secret".to_owned()));
    let plain = Provider::new(
        client,
        "https://id.example/authorize",
        TOKEN,
        "https://notes.example/signed-in",
    )
    .user_info(USER_INFO, &["email"]);
    let (signed_in, http) = finished_at(&plain, ScriptedHttp::default());
    let signed_in = signed_in.unwrap();
    assert_eq!(signed_in.user_info(), None);
    assert_eq!(signed_in.claim("email"), None);
    assert_eq!(http.sent().len(), 1);
    http.finish().unwrap();
}

#[test]
fn what_the_endpoint_said_is_never_shown() {
    let info = read(&of_the_person(), "person-1").unwrap();
    let shown = format!("{info:?}");
    assert_eq!(shown, "UserInfo { claims: 5, values: [REDACTED] }");
    assert!(!shown.contains("person"));
}
