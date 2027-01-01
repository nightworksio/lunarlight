use std::task::Poll;

use lunarlight_http::{Headers, ShownHeaders};
use lunarlight_port::poll_once;

use crate::app::App;
use crate::pipeline::Limits;
use crate::refusal::Refusal;
use crate::testing::incoming;
use crate::wiring::Need;

#[test]
fn what_is_put_beside_a_request_is_read_from_its_extensions_the_last_of_a_type() {
    let request = incoming(&[], b"body", Limits::new());
    assert_eq!(request.extensions().get::<u8>(), None);
    let request = request.beside(1_u8).beside("kept").beside(2_u8);
    assert_eq!(request.extensions().get::<u8>(), Some(&2));
    assert_eq!(request.extensions().get::<&str>(), Some(&"kept"));
    assert_eq!(request.body(), b"body");
}

#[test]
fn its_headers_are_received_as_the_application_shows_them() {
    let request = incoming(&["text/plain"], b"", Limits::new());
    assert_eq!(request.received().to_string(), "content-type: text/plain");
    let app = App::new(())
        .showing(ShownHeaders::NONE.with("x-served-by").unwrap())
        .get("/", |headers: Headers| async move { headers.to_string() })
        .unwrap();
    let asked = http::Request::get("/")
        .header("accept", "text/html")
        .header("x-served-by", "edge-3")
        .body(Vec::<u8>::new())
        .unwrap();
    let Poll::Ready(answer) = poll_once(app.answer(asked)) else {
        panic!("a handler that waits for nothing waited");
    };
    let shown = String::from_utf8(answer.into_body()).unwrap();
    assert_eq!(shown, "accept: [REDACTED]\nx-served-by: edge-3");
}

#[test]
fn what_is_given_is_taken_and_what_is_not_is_refused_by_the_need_of_it() {
    let need = || Need::given::<u8>("a number", "`App::numbered`");
    let request = incoming(&[], b"", Limits::new()).beside(7_u8);
    assert!(matches!(request.given::<u8>(need), Ok(7)));
    let refused = request.given::<u16>(need);
    assert!(matches!(refused, Err(Refusal::Unwired { need: named }) if named == need()));
}
