use std::io;
use std::net::{IpAddr, Ipv6Addr};
use std::sync::{Arc, Mutex};

use lunarlight_port::Boxed;
use lunarlight_testkit::answered;

use super::*;
use crate::{After, AnswerStream, Body, BodyStream, Limits};

/// `app`, started by a test host.
fn hosted<C: Send + Sync + 'static>(app: App<C>) -> TestHost<C> {
    answered(TestHost::start(app)).unwrap().unwrap()
}

/// The client each request was put beside, as a handler reads it.
async fn client(peer: Option<Peer>) -> String {
    peer.map_or_else(|| "none".to_owned(), |peer| peer.address().to_string())
}

#[test]
fn each_request_comes_from_loopback_unless_the_test_names_another_client() {
    let host = hosted(App::new(()).post("/client", client).unwrap());
    let asked = host.post("/client").answer().unwrap();
    asked.status(200).unwrap().text("127.0.0.1").unwrap();
    let elsewhere = Peer::new(IpAddr::V6(Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 7)));
    let host = host.peer(Some(elsewhere));
    let asked = host.post("/client").answer().unwrap();
    asked.text("2001:db8::7").unwrap();
    let host = host.peer(None);
    host.post("/client").answer().unwrap().text("none").unwrap();
}

#[test]
fn a_body_is_read_as_far_as_the_application_reads_one() {
    let echo = |body: Body| async move { body.into_vec() };
    let app = App::new(()).post("/echo", echo).unwrap();
    let host = hosted(app.limits(Limits::new().body(4)));
    let echo = |body: &str| host.post("/echo").body("text/plain", body);
    echo("four").answer().unwrap().text("four").unwrap();
    echo("fives").answer().unwrap().status(413).unwrap();
    let announced = echo("fives").header("content-length", "5");
    announced.answer().unwrap().status(413).unwrap();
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
    assert_eq!(refused.step(), Some("refused"));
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
    host.post("/client").answer().unwrap().status(200).unwrap();
    assert_eq!(*done.lock().unwrap(), [Then::Stops]);
    let none = hosted(App::new(()).post("/client", client).unwrap());
    none.post("/client")
        .answer()
        .unwrap()
        .text("127.0.0.1")
        .unwrap();
}

#[test]
fn it_is_shown_as_its_application_and_its_client() {
    let host = hosted(App::new(()));
    let shown = format!("{host:?}");
    assert!(shown.starts_with("TestHost { app: App {"), "{shown}");
    assert!(shown.ends_with("peer: Some(Peer(127.0.0.1)) }"), "{shown}");
}

#[test]
fn a_body_is_handed_over_in_pieces_and_an_answer_read_to_its_end() {
    let copied = |mut body: BodyStream, answer: AnswerStream| async move {
        answer.produced(1, |mut writer| async move {
            let mut pieces = 0_usize;
            while let Some(piece) = body.piece().await? {
                pieces = pieces.saturating_add(1);
                writer.send(piece).await?;
            }
            writer.send(format!("{pieces}")).await?;
            writer.end()
        })
    };
    let host = hosted(App::new(()).post("/copied", copied).unwrap());
    let sent = "a".repeat(2049);
    let answer = host.post("/copied").body("text/plain", sent.as_str());
    let answer = answer.answer().unwrap();
    answer
        .status(200)
        .unwrap()
        .text(&format!("{sent}3"))
        .unwrap();
    assert_eq!(answer.broke_off(), None);
}
