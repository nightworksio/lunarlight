use std::time::Duration;

use lunarlight_http::{Headers, Response};

use super::*;

fn resend() -> Api {
    Api::resend(key()).unwrap()
}

const ID: &str = "4ef9a417-02e9-4d39-ad75-9611e0fcc33c";

/// What Resend's answer `body` with `200` reads as: the id between its
/// angle brackets, or the kind of the refusal.
fn read(api: &Api, body: &str) -> Result<Option<String>, Kind> {
    read_response(api, &json(200, body))
}

fn read_response(api: &Api, response: &Response) -> Result<Option<String>, Kind> {
    api.read_message_id(response)
        .map(|id| id.map(|id| id.as_str().to_owned()))
        .map_err(|error| {
            assert!(error.read_back(), "{error:?}");
            assert_eq!(error.provider(), api.provider());
            error.reason()
        })
}

#[test]
fn resend_is_asked_for_the_email_it_sent_by_its_id_with_no_body() {
    let request = resend().message_id_request(ID).unwrap();
    assert_eq!(request.method, Method::Get);
    assert_eq!(
        request.url.expose().as_str(),
        format!("https://api.resend.com/emails/{ID}")
    );
    let headers: Vec<(String, String)> = request
        .headers
        .iter()
        .map(|(name, value)| (name.to_owned(), value.expose().as_str().to_owned()))
        .collect();
    assert_eq!(
        headers,
        [
            ("Accept".to_owned(), "application/json".to_owned()),
            ("Authorization".to_owned(), "Bearer k3y-value".to_owned()),
        ]
    );
    assert_eq!(request.body, b"");
    assert!(!request.repeatable);
    assert!(request.repeats());
    assert_eq!(request.most, Some(MOST_RESEND_BYTES + MOST_ANSWER_BYTES));

    let elsewhere = resend()
        .at("https://resend.test.example/")
        .unwrap()
        .identified("releases/2.0")
        .most(10)
        .message_id_request("a/b?c#d%e")
        .unwrap();
    assert_eq!(
        elsewhere.url.expose().as_str(),
        "https://resend.test.example/emails/a%2Fb%3Fc%23d%25e"
    );
    assert_eq!(
        header(&elsewhere, "User-Agent").as_deref(),
        Some("releases/2.0")
    );
    assert_eq!(header(&elsewhere, "Content-Type"), None);
    assert_eq!(elsewhere.most, Some(10 + MOST_ANSWER_BYTES));
}

#[test]
fn an_id_resend_never_gives_is_refused_before_anything_is_sent() {
    let longest = "i".repeat(MOST_ID);
    assert!(resend().message_id_request(&longest).is_ok());
    let too_long = "i".repeat(MOST_ID + 1);
    for id in [
        "",
        ".",
        "..",
        "a b",
        "é",
        "a\nb",
        "a\u{7f}",
        too_long.as_str(),
    ] {
        let error = resend().message_id_request(id).unwrap_err();
        assert_eq!(
            (error.reason(), error.provider(), error.read_back()),
            (Kind::BadId, Provider::Resend, true),
            "{id:?}"
        );
    }
}

#[test]
fn no_provider_but_resend_is_asked_or_read_for_a_message_id() {
    let others = [
        Api::postmark(key()).unwrap(),
        Api::mailgun("mg.example.org", &key()).unwrap(),
        Api::graph_me(key()).unwrap(),
        Api::gmail_me(key()).unwrap(),
        Api::ses("https://email.us-east-1.amazonaws.com").unwrap(),
    ];
    for api in &others {
        let error = api.message_id_request(ID).unwrap_err();
        assert_eq!(
            (error.reason(), error.provider(), error.read_back()),
            (Kind::Unsupported, api.provider(), true)
        );
        let documented = format!(r#"{{"id":"{ID}","message_id":"<a@example.org>"}}"#);
        assert_eq!(read(api, &documented), Err(Kind::Unsupported));
    }
}

#[test]
fn resend_s_answer_names_the_message_id_it_wrote_or_none_yet() {
    let documented = r#"{
        "object": "email",
        "id": "4ef9a417-02e9-4d39-ad75-9611e0fcc33c",
        "message_id": "<111-222-333@email.example.com>",
        "to": ["delivered@resend.dev"],
        "from": "Acme <onboarding@resend.dev>",
        "created_at": "2026-04-03 22:13:42.674981+00",
        "subject": "Hello World",
        "html": "Congrats on sending your <strong>first email</strong>!",
        "text": null,
        "bcc": [],
        "cc": [],
        "reply_to": [],
        "last_event": "delivered",
        "scheduled_at": null,
        "tags": [{ "name": "category", "value": "confirm_email" }]
    }"#;
    assert_eq!(
        read(&resend(), documented),
        Ok(Some("111-222-333@email.example.com".to_owned()))
    );
    let id = resend()
        .read_message_id(&json(200, documented))
        .unwrap()
        .unwrap();
    assert_eq!(id.to_string(), "<111-222-333@email.example.com>");
    assert_eq!(
        read(&resend(), r#"{"message_id":"a.b@example.org"}"#),
        Ok(Some("a.b@example.org".to_owned()))
    );
    assert_eq!(read(&resend(), r#"{"id":"x","message_id":null}"#), Ok(None));
    assert_eq!(read(&resend(), r#"{"id":"x"}"#), Ok(None));
    assert_eq!(read_response(&resend(), &json(202, "{}")), Ok(None));
}

#[test]
fn a_success_that_names_no_message_id_resend_writes_is_refused() {
    for body in [
        "",
        "not json",
        "[]",
        r#"{"message_id":7}"#,
        r#"{"message_id":["<a@example.org>"]}"#,
        r#"{"message_id":"not an id"}"#,
        r#"{"message_id":"<a@[192.0.2.1]>"}"#,
        r#"{"message_id":" <a@example.org>"}"#,
        r#"{"message_id":"<a@example.org>","message_id":"<b@example.org>"}"#,
    ] {
        let error = resend().read_message_id(&json(200, body)).unwrap_err();
        assert_eq!(
            (
                error.reason(),
                error.status(),
                error.code(),
                error.read_back()
            ),
            (Kind::BadAnswer, Some(200), None, true),
            "{body}"
        );
    }
    let unread = Response {
        status: 200,
        headers: Headers::default(),
        body: None,
        most: Request::MOST,
    };
    assert_eq!(read_response(&resend(), &unread), Err(Kind::BadAnswer));
}

#[test]
fn an_answer_is_read_up_to_the_bytes_of_a_message_and_the_rest_beside_it() {
    let api = resend().most(10);
    let bound = 10 + MOST_ANSWER_BYTES;
    let bare = r#"{"message_id":"<a@example.org>","html":""}"#;
    let filled = |length: usize| {
        let pad = "p".repeat(length - bare.len());
        bare.replace(r#""html":"""#, &format!(r#""html":"{pad}""#))
    };
    assert_eq!(filled(bound).len(), bound);
    assert_eq!(
        read(&api, &filled(bound)),
        Ok(Some("a@example.org".to_owned()))
    );
    assert_eq!(read(&api, &filled(bound + 1)), Err(Kind::BadAnswer));
}

#[test]
fn a_refusal_of_the_message_id_is_read_as_a_refusal_of_a_message_is() {
    let refusal = |status, body: &str, headers: &[(&str, &str)]| {
        let mut all = vec![("Content-Type", "application/json")];
        all.extend_from_slice(headers);
        let response = Response::new(
            status,
            Headers::received(all.iter().copied()),
            body.as_bytes().to_vec(),
        );
        let error = resend().read_message_id(&response).unwrap_err();
        assert!(error.read_back());
        assert!(error.said().is_some());
        (
            error.reason(),
            error.status(),
            error.code().map(str::to_owned),
            error.retry_after(),
        )
    };
    assert_eq!(
        refusal(
            404,
            r#"{"statusCode":404,"name":"not_found","message":"Email not found"}"#,
            &[]
        ),
        (Kind::Refused, Some(404), Some("not_found".to_owned()), None)
    );
    assert_eq!(
        refusal(
            401,
            r#"{"statusCode":401,"name":"restricted_api_key","message":"This API key is restricted to only send emails"}"#,
            &[]
        ),
        (
            Kind::AuthFailed,
            Some(401),
            Some("restricted_api_key".to_owned()),
            None
        )
    );
    assert_eq!(
        refusal(
            429,
            r#"{"statusCode":429,"name":"rate_limit_exceeded","message":"Too many requests"}"#,
            &[("Retry-After", "2")]
        ),
        (
            Kind::RateLimited,
            Some(429),
            Some("rate_limit_exceeded".to_owned()),
            Some(Duration::from_secs(2))
        )
    );
}

#[test]
fn a_refusal_of_a_message_to_send_is_not_one_read_back() {
    let error = resend()
        .read(&json(500, r#"{"name":"application_error"}"#))
        .unwrap_err();
    assert!(!error.read_back());
    let error = Api::postmark(key())
        .unwrap()
        .request(&message(), &Extras::new().thread("t"))
        .unwrap_err();
    assert!(!error.read_back());
}
