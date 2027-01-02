use std::sync::Mutex;

use http::{Request, StatusCode};
use jiff::Timestamp;
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_log::Line;
use lunarlight_moth::{App, Response, Runs, Text};
use lunarlight_secret::Secret;
use lunarlight_testkit::{FakeSeen, StoppedClock, answered};
use lunarlight_webhook::{ProofKind, SeenError, vendors};

use super::*;
use crate::AppWebhooks;

/// The delivery the tests send, and its signature by GitHub's scheme
/// under [`SECRET`]: a hex HMAC-SHA256 of the body.
const BODY: &str = r#"{"action":"opened","number":7}"#;
const SIGNATURE: &str = "sha256=db012ac7e0573f69502942aa39b03863ee7bd1cee544889ed0df828bef2eb4ea";
const SECRET: &str = "an invented signing secret";

/// A clock at a time of its own.
fn clock() -> StoppedClock {
    StoppedClock::at(Timestamp::from_second(1_800_000_000).unwrap())
}

/// GitHub's deliveries, signed under [`SECRET`].
fn github(clock: &StoppedClock) -> Webhook {
    let keys = Keys::from(Secret::new(SECRET));
    Webhook::new(
        vendors::GITHUB,
        keys,
        RustCrypto::verifying(),
        clock.clone(),
    )
}

/// What the handler of a delivery answers: what was proven, and the body
/// as it was received.
async fn delivered(Delivery(verified): Delivery, Text(text): Text) -> String {
    format!("{} {text}", verified.proof().name())
}

/// A `POST` of `body` to `uri`, signed with `signature` where there is one.
fn delivery(uri: &str, signature: Option<&str>, body: &str) -> Request<Vec<u8>> {
    let mut request = Request::builder().method(http::Method::POST).uri(uri);
    if let Some(signature) = signature {
        request = request.header("x-hub-signature-256", signature);
    }
    request.body(body.as_bytes().to_vec()).unwrap()
}

/// What `app` answers `request`, which it answers at once.
fn sent(app: &App<()>, request: Request<Vec<u8>>) -> Response {
    answered(app.answer(request)).unwrap()
}

/// Why `app` does not start, or nothing where it does.
fn unstarted(app: App<()>) -> Option<String> {
    let started = answered(app.start(Runs::everything())).unwrap();
    started.err().map(|refused| refused.to_string())
}

#[test]
fn a_delivery_its_vendor_signed_reaches_the_handler_with_what_was_proven() {
    let app = App::new(())
        .webhook("/hooks/github", github(&clock()), delivered)
        .unwrap();
    let signed = sent(&app, delivery("/hooks/github", Some(SIGNATURE), BODY));
    assert_eq!(signed.status(), StatusCode::OK);
    assert_eq!(signed.body(), format!("signed {BODY}").as_bytes());
    let routes: Vec<&str> = app.routes().map(|(method, _)| method.as_str()).collect();
    assert_eq!(routes, ["POST"]);
    assert_eq!(unstarted(app), None);
}

#[test]
fn a_delivery_that_fails_its_check_reaches_no_handler_and_says_not_why() {
    let lines = Arc::new(Mutex::new(Vec::<String>::new()));
    let written = Arc::clone(&lines);
    let app = App::new(())
        .log(move |line: &Line| written.lock().unwrap().push(line.text().to_owned()))
        .webhook("/hooks/github", github(&clock()), delivered)
        .unwrap();
    let forged = format!("sha256={}", "00".repeat(32));
    let deliveries = [
        (Some(forged.as_str()), BODY),
        (None, BODY),
        (Some(SIGNATURE), "{}"),
    ];
    for (signature, body) in deliveries {
        let refused = sent(&app, delivery("/hooks/github", signature, body));
        assert_eq!(refused.status(), StatusCode::FORBIDDEN);
        let document = String::from_utf8(refused.body().clone()).unwrap();
        assert!(document.contains(r#""kind":"unverified""#), "{document}");
        assert!(!document.contains("signature"), "{document}");
    }
    let lines = lines.lock().unwrap();
    let told = lines.iter().find(|line| line.contains("unverified"));
    assert_eq!(
        told.map(String::as_str),
        Some(
            "refused as unverified: the request is not a delivery the route's webhook verifies (wrong_signature: no key verifies the delivery)"
        )
    );
}

#[test]
fn a_delivery_verified_once_is_refused_the_second_time() {
    let clock = clock();
    let seen = FakeSeen::new(&clock);
    let hook = github(&clock).once(seen, Duration::from_secs(3_600));
    let app = App::new(())
        .webhook("/hooks/github", hook, delivered)
        .unwrap();
    let first = sent(&app, delivery("/hooks/github", Some(SIGNATURE), BODY));
    assert_eq!(first.status(), StatusCode::OK);
    let again = sent(&app, delivery("/hooks/github", Some(SIGNATURE), BODY));
    assert_eq!(again.status(), StatusCode::FORBIDDEN);
    // Once what was seen is forgotten, the delivery is new again.
    clock.advance(Duration::from_secs(3_601));
    let later = sent(&app, delivery("/hooks/github", Some(SIGNATURE), BODY));
    assert_eq!(later.status(), StatusCode::OK);
}

#[test]
fn a_store_of_deliveries_that_does_not_answer_has_the_vendor_send_it_again() {
    let clock = clock();
    let seen = FakeSeen::new(&clock);
    seen.fail_next(SeenError::new("the store is down"));
    let hook = github(&clock).once(seen, Duration::from_secs(60));
    let lines = Arc::new(Mutex::new(Vec::<String>::new()));
    let written = Arc::clone(&lines);
    let app = App::new(())
        .log(move |line: &Line| written.lock().unwrap().push(line.text().to_owned()))
        .webhook("/hooks/github", hook, delivered)
        .unwrap();
    let unkept = sent(&app, delivery("/hooks/github", Some(SIGNATURE), BODY));
    assert_eq!(unkept.status(), StatusCode::SERVICE_UNAVAILABLE);
    let document = String::from_utf8(unkept.body().clone()).unwrap();
    assert!(!document.contains("down"), "{document}");
    let lines = lines.lock().unwrap();
    assert!(
        lines.iter().any(|line| line.contains("the store is down")),
        "{lines:?}"
    );
    drop(lines);
    let kept = sent(&app, delivery("/hooks/github", Some(SIGNATURE), BODY));
    assert_eq!(kept.status(), StatusCode::OK);
}

#[test]
fn a_vendor_that_signs_its_address_is_verified_with_the_origin_it_was_given() {
    let keys = Keys::from(Secret::new("an invented auth token"));
    let twilio = |origin: &str| {
        Webhook::new(
            vendors::TWILIO,
            keys.clone(),
            RustCrypto::verifying(),
            clock(),
        )
        .sent_to(origin)
    };
    let posted = |app: &App<()>| {
        let request = Request::builder()
            .method(http::Method::POST)
            .uri("/twilio?x=1")
            .header("x-twilio-signature", "JssmzG85rA/gTZRl852lg31cZdg=")
            .body(b"From=x&Body=hi".to_vec())
            .unwrap();
        sent(app, request)
    };
    let given = App::new(())
        .webhook("/twilio", twilio("https://hooks.example/"), delivered)
        .unwrap();
    assert_eq!(posted(&given).body(), b"signed From=x&Body=hi");
    let other = App::new(())
        .webhook("/twilio", twilio("https://elsewhere.example"), delivered)
        .unwrap();
    assert_eq!(posted(&other).status(), StatusCode::FORBIDDEN);
}

#[test]
fn a_handler_of_another_route_that_asks_for_a_delivery_is_the_application_s_fault() {
    let app = App::new(()).post("/plain", delivered).unwrap();
    let unhooked = sent(&app, delivery("/plain", Some(SIGNATURE), BODY));
    assert_eq!(unhooked.status(), StatusCode::INTERNAL_SERVER_ERROR);
    let document = String::from_utf8(unhooked.body().clone()).unwrap();
    assert!(document.ends_with(r#","kind":"unwired"}"#), "{document}");
    assert_eq!(
        unstarted(app).as_deref(),
        Some(
            "the application lacks what its routes take: POST /plain takes \
             a webhook's verified delivery, which `AppWebhooks::webhook` gives"
        )
    );
}

#[test]
fn a_verified_delivery_put_beside_a_request_by_another_is_not_taken() {
    // Only this crate's own type carries what was proven: a host that put
    // a `Verified`, or a `Delivery`, beside a request has it ignored.
    let headers = lunarlight_http::Headers::received([("x-hub-signature-256", SIGNATURE)]);
    let keys = Keys::from(Secret::new(SECRET));
    let crypto = RustCrypto::verifying();
    let clock = clock();
    let checked = lunarlight_webhook::verify(
        &crypto,
        &vendors::GITHUB,
        &headers,
        BODY.as_bytes(),
        &keys,
        &clock,
    );
    let verified = answered(checked).unwrap().unwrap();
    assert_eq!(verified.proof(), ProofKind::Signed);
    let mut request = delivery("/plain", None, BODY);
    request.extensions_mut().insert(verified.clone());
    request.extensions_mut().insert(Delivery(verified));
    let app = App::new(()).post("/plain", delivered).unwrap();
    assert_eq!(
        sent(&app, request).status(),
        StatusCode::INTERNAL_SERVER_ERROR
    );
}

#[test]
fn a_webhook_shows_its_vendor_and_neither_its_keys_nor_its_ports() {
    let hook = github(&clock()).once(FakeSeen::default(), Duration::from_secs(5));
    let shown = format!("{hook:?}");
    assert_eq!(
        shown,
        r#"Webhook { scheme: "github", sent_to: false, once: Some(5s), .. }"#
    );
    assert!(!shown.contains(SECRET));
    let keys = Keys::from(Secret::new("an invented auth token"));
    let twilio = Webhook::new(vendors::TWILIO, keys, RustCrypto::verifying(), clock())
        .sent_to("https://hooks:hunter2@app.example");
    let shown = format!("{twilio:?}");
    assert!(shown.contains("sent_to: true"), "{shown}");
    assert!(!shown.contains("hunter2"), "{shown}");
}
