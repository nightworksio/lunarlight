//! The client in Rust that a contract writes, sent through the client of an
//! application's own page: one transport, whose token, whose limits and whose
//! origin are that client's.

use lunarlight_client::ClientError;
use lunarlight_http::{Base, Credential, Headers, Http, Method, Plain, Response, media};
use lunarlight_secret::{Secret, SecretText};
use lunarlight_testkit::{ScriptedHttp, answered};

use self::contract::client::{self as rust, Answer, Request, Transport};

/// The client in Rust, as `tests/clients_written.rs` holds it to what the
/// generator writes.
#[rustfmt::skip]
#[path = "clients/rust/mod.rs"]
#[expect(dead_code, reason = "three of the client's operations are asked here")]
mod contract;

/// A page's client, as what a written client sends through. A page has no
/// credential to send: its session is in a cookie, which the browser sends.
struct Page<H>(lunarlight_client::Client<H>);

impl<H: Http> Transport for Page<H> {
    type Error = ClientError;

    async fn send(&self, request: Request) -> Result<Answer, ClientError> {
        let method = match request.method {
            "POST" => Method::Post,
            "PUT" => Method::Put,
            "PATCH" => Method::Patch,
            "DELETE" => Method::Delete,
            _ => Method::Get,
        };
        let url = self.0.url(&request.target)?;
        let mut asked = lunarlight_http::Request::new(method, url).accepting(request.accept);
        if let Some(body) = request.body {
            let json = SecretText::plain(media::JSON);
            asked = asked.replacing("content-type", json).body(body);
        }
        if let Some(key) = &request.idempotency_key {
            asked = asked.replacing("idempotency-key", SecretText::plain(key.as_str()));
        }
        let answer = self.0.send(asked).await?;
        let Some(body) = &answer.body else {
            return Err(ClientError::too_long(&answer));
        };
        let headers = answer.headers.iter();
        Ok(Answer {
            status: answer.status,
            headers: headers
                .map(|(name, value)| (name.to_ascii_lowercase(), value.expose().to_string()))
                .collect(),
            body: body.clone(),
        })
    }
}

#[test]
fn a_written_client_asks_through_the_client_of_a_page() {
    let archive = "https://notes.example/notes/a%2Fb/archive";
    let shape = "https://notes.example/shapes/a";
    let json = |status, media, body: &str| {
        Response::new(status, Headers::received([("Content-Type", media)]), body)
    };
    let http = ScriptedHttp::default()
        .answering(
            Method::Post,
            archive,
            json(409, "application/json", r#"{"text": "theirs"}"#),
        )
        .answering(
            Method::Post,
            archive,
            json(
                409,
                "application/problem+json",
                r#"{"code": "NOTE_SHIPPED"}"#,
            ),
        )
        .answering(
            Method::Post,
            "https://notes.example/notes/a/ship",
            Response::new(204, Headers::new(), ""),
        )
        .answering(
            Method::Get,
            shape,
            json(
                200,
                "application/json",
                r#"{"kind": "circle", "radius": 1}"#,
            ),
        );
    let base = Base::new("https://notes.example", Plain::Refused).unwrap();
    let token = Credential::new(Secret::new("s3cret".to_owned())).unwrap();
    let page = lunarlight_client::Client::new(&http, base).csrf(token.clone());
    let client = rust::Client {
        transport: Page(page),
        credential: None,
    };
    let declined = answered(client.archive_note("a/b")).unwrap().unwrap();
    assert!(
        matches!(&declined, rust::ArchiveNoteAnswer::Conflict(note) if note.text == "theirs"),
        "{declined:?}"
    );
    let refused = answered(client.archive_note("a/b")).unwrap();
    assert!(
        matches!(
            refused,
            Err(rust::Error::Refused(rust::Refusal::NoteShipped, _))
        ),
        "{refused:?}"
    );
    // A request that is named by a key is named so when it is sent.
    let key = rust::IdempotencyKey::new("k-1").unwrap();
    answered(client.ship_note("a", &key)).unwrap().unwrap();
    answered(client.show_shape("a")).unwrap().unwrap();
    let sent = http.sent();
    let carried: Vec<bool> = sent
        .iter()
        .map(|sent| sent.headers.get(lunarlight_client::CSRF_HEADER) == Some(&token.value()))
        .collect();
    assert_eq!(carried, [true, true, true, false]);
    let keys: Vec<Option<&SecretText>> = sent
        .iter()
        .map(|sent| sent.headers.get("idempotency-key"))
        .collect();
    let named = SecretText::plain("k-1");
    assert_eq!(keys, [None, None, Some(&named), None]);
    http.finish().unwrap();
}

#[test]
fn an_answer_that_is_too_long_is_told_as_that_and_not_as_an_empty_one() {
    let shape = "https://notes.example/shapes/a";
    let long = Response::new(200, Headers::new(), r#"{"kind": "circle", "radius": 1}"#);
    let http = ScriptedHttp::default().answering(Method::Get, shape, long.within(9));
    let base = Base::new("https://notes.example", Plain::Refused).unwrap();
    let client = rust::Client {
        transport: Page(lunarlight_client::Client::new(&http, base)),
        credential: None,
    };
    let failed = answered(client.show_shape("a")).unwrap();
    assert!(
        matches!(
            &failed,
            Err(rust::Error::Transport(error))
                if error.to_string().ends_with("it is longer than is read")
        ),
        "{failed:?}"
    );
    http.finish().unwrap();
}
