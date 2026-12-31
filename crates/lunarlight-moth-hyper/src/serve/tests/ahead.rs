//! What takes a platform's own calls before the application: the calls it
//! takes, read as the application reads a request, and every other request
//! the application's.

use http::{Method, Request, Response};
use lunarlight_moth::Limits;

use super::*;
use crate::ahead::Ahead;
use crate::doors::Opening;

/// What takes `POST /fired`, and answers it with how long its body is.
struct Counting;

impl Ahead for Counting {
    fn takes(&self, method: &Method, path: &str) -> bool {
        method == Method::POST && path == "/fired"
    }

    fn answer(&self, request: Request<Vec<u8>>) -> Boxed<'_, Response<Vec<u8>>> {
        let said = format!("{} bytes", request.body().len());
        Box::pin(async move { Response::new(said.into_bytes()) })
    }
}

/// What `request` is answered by `app`, behind [`Counting`].
async fn ahead_of(app: App<()>, request: &[u8]) -> String {
    let (client, server) = connected(request).await;
    let listener = Given(VecDeque::from([Ok(server)]));
    let through = Through::Ahead(Arc::new(Counting));
    let doors = vec![Door { listener, through }];
    let (notes, _said) = sent();
    let (stop, stopped) = oneshot::channel::<()>();
    let stop_told = async {
        stopped.await.ok();
    };
    let app = Arc::new(app);
    let serving = super::super::serve(app, doors, stop_told, idle(), within(SECOND), &notes);
    let asking = async {
        let answered = answer(client).await;
        stop.send(()).ok();
        answered
    };
    let ((), answered) = tokio::join!(serving, asking);
    answered
}

#[tokio::test]
async fn a_platform_s_own_call_is_taken_before_the_application_and_the_rest_are_its() {
    let fired = b"POST /fired HTTP/1.1\r\nHost: notes.example\r\nContent-Length: 5\r\nConnection: close\r\n\r\nabcde";
    let answered = ahead_of(hello(), fired).await;
    assert!(answered.starts_with("HTTP/1.1 200 OK\r\n"), "{answered}");
    assert!(answered.ends_with("\r\n\r\n5 bytes"), "{answered}");
    let greeted = ahead_of(hello(), HELLO).await;
    assert!(greeted.ends_with("\r\n\r\nhello"), "{greeted}");
    // The same path asked otherwise is the application's, which has no
    // route of it.
    let asked = b"GET /fired HTTP/1.1\r\nHost: notes.example\r\nConnection: close\r\n\r\n";
    let other = ahead_of(hello(), asked).await;
    assert!(other.starts_with("HTTP/1.1 404 "), "{other}");
}

#[tokio::test]
async fn a_call_whose_body_is_past_the_application_s_limit_is_refused_as_it_refuses_one() {
    let fired = b"POST /fired HTTP/1.1\r\nHost: notes.example\r\nContent-Length: 1073741824\r\nConnection: close\r\n\r\n";
    let answered = ahead_of(hello(), fired).await;
    // The application's refusal, and nothing of what takes the call.
    assert!(answered.starts_with("HTTP/1.1 413 "), "{answered}");
    assert!(answered.contains(r#""kind":"too_large""#), "{answered}");
    assert!(!answered.ends_with(" bytes"), "{answered}");
    // So is one that announces no length, and is longer all the same.
    let small = || hello().limits(Limits::new().body(4));
    let sent = |body: &str| {
        let head = "POST /fired HTTP/1.1\r\nHost: notes.example\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n";
        format!("{head}{:x}\r\n{body}\r\n0\r\n\r\n", body.len())
    };
    let over = ahead_of(small(), sent("abcde").as_bytes()).await;
    assert!(over.starts_with("HTTP/1.1 413 "), "{over}");
    assert!(!over.ends_with(" bytes"), "{over}");
    let within = ahead_of(small(), sent("abcd").as_bytes()).await;
    assert!(within.ends_with("\r\n\r\n4 bytes"), "{within}");
}

#[tokio::test]
async fn an_opening_serves_the_application_with_what_takes_the_platform_s_calls_ahead_of_it() {
    let mut opening = Opening::new();
    opening.ahead(Arc::new(Counting));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let doors = opening.opened(listener, Protocols::One).await.unwrap();
    let [door] = doors.as_slice() else {
        panic!("one door");
    };
    assert!(matches!(door.through, Through::Ahead(_)));
    assert!(door.said().unwrap().starts_with("listening on 127.0.0.1:"));
}

#[tokio::test]
async fn an_opening_by_default_serves_the_application_alone() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let doors = Opening::default()
        .opened(listener, Protocols::One)
        .await
        .unwrap();
    let [door] = doors.as_slice() else {
        panic!("one door");
    };
    assert!(matches!(door.through, Through::App));
}
