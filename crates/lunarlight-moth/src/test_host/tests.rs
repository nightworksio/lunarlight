use std::io;
use std::net::{IpAddr, Ipv6Addr};
use std::sync::{Arc, Mutex};

use http::Request;
use lunarlight_port::Boxed;
use lunarlight_testkit::answered;

use super::*;
use crate::{After, Body, Limits};

/// A request to `path` of `body`, sent to where every application with no
/// guard of its own answers.
fn request(path: &str, body: &[u8]) -> Request<Vec<u8>> {
    Request::post(path)
        .header("host", "localhost")
        .body(body.to_vec())
        .unwrap()
}

/// `app`, started by a test host.
fn hosted<C: Send + Sync + 'static>(app: App<C>) -> TestHost<C> {
    answered(TestHost::start(app)).unwrap().unwrap()
}

/// The text `host` answers `request` with.
fn said<C: Send + Sync + 'static>(host: &TestHost<C>, request: Request<Vec<u8>>) -> String {
    let answer = answered(host.answer(request)).unwrap();
    String::from_utf8(answer.into_body()).unwrap()
}

/// The client each request was put beside, as a handler reads it.
async fn client(peer: Option<Peer>) -> String {
    peer.map_or_else(|| "none".to_owned(), |peer| peer.address().to_string())
}

#[test]
fn each_request_comes_from_loopback_unless_the_test_names_another_client() {
    let host = hosted(App::new(()).post("/client", client).unwrap());
    assert_eq!(said(&host, request("/client", b"")), "127.0.0.1");
    let elsewhere = Peer::new(IpAddr::V6(Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 7)));
    let host = host.peer(Some(elsewhere));
    assert_eq!(said(&host, request("/client", b"")), "2001:db8::7");
    let host = host.peer(None);
    assert_eq!(said(&host, request("/client", b"")), "none");
}

#[test]
fn a_body_is_read_as_far_as_the_application_reads_one() {
    let echo = |Body(body): Body| async move { body };
    let app = App::new(()).post("/echo", echo).unwrap();
    let host = hosted(app.limits(Limits::new().body(4)));
    assert_eq!(said(&host, request("/echo", b"four")), "four");
    let over = answered(host.answer(request("/echo", b"fives"))).unwrap();
    assert_eq!(over.status(), 413);
    let announced = Request::post("/echo")
        .header("host", "localhost")
        .header("content-length", "5")
        .body(b"fives".to_vec())
        .unwrap();
    assert_eq!(answered(host.answer(announced)).unwrap().status(), 413);
}

#[test]
fn the_start_steps_run_before_the_first_request_and_a_failed_one_stops_it() {
    let ran = Arc::new(Mutex::new(false));
    let marked = Arc::clone(&ran);
    let app = App::new(()).starting("mark", async move {
        *marked.lock().unwrap() = true;
        Ok::<(), io::Error>(())
    });
    let host = hosted(app);
    assert!(*ran.lock().unwrap());
    assert_eq!(host.app().routes().count(), 0);
    let failing = App::new(()).starting("refused", async { Err::<(), _>(io::Error::other("no")) });
    let refused = answered(TestHost::start(failing)).unwrap().unwrap_err();
    assert_eq!(refused.step(), "refused");
}

/// Work after an answer that notes it was done, and when.
struct Noted(Arc<Mutex<Vec<Then>>>);

impl After for Noted {
    fn after(&self, then: Then) -> Option<Boxed<'static, ()>> {
        let done = Arc::clone(&self.0);
        Some(Box::pin(async move { done.lock().unwrap().push(then) }))
    }
}

#[test]
fn the_work_after_an_answer_is_done_before_the_answer_is_handed_back() {
    let done = Arc::new(Mutex::new(Vec::new()));
    let app = App::new(())
        .after(Noted(Arc::clone(&done)))
        .post("/client", client)
        .unwrap();
    let host = hosted(app);
    said(&host, request("/client", b""));
    assert_eq!(*done.lock().unwrap(), [Then::Stops]);
    let none = hosted(App::new(()).post("/client", client).unwrap());
    assert_eq!(said(&none, request("/client", b"")), "127.0.0.1");
}

#[test]
fn it_is_shown_as_its_application_and_its_client() {
    let host = hosted(App::new(()));
    let shown = format!("{host:?}");
    assert!(shown.starts_with("TestHost { app: App {"), "{shown}");
    assert!(shown.ends_with("peer: Some(Peer(127.0.0.1)) }"), "{shown}");
}
