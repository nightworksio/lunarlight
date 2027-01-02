use std::pin::pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use lunarlight_port::poll_once;
use lunarlight_testkit::answered;

use super::*;
use crate::{App, Held, TestHost, Upgrade};

/// What a route's work received, in words.
type Heard = Arc<Mutex<Vec<String>>>;

/// A host whose `/echo` sends back each message of four bytes at most, writes
/// down what it receives, and closes with `4000` where it is told `bye`.
fn host(heard: &Heard) -> TestHost<(), Held> {
    let heard = Arc::clone(heard);
    let echo = move |upgrade: Upgrade| {
        let heard = Arc::clone(&heard);
        async move {
            upgrade.at_most(4).on(move |mut socket| async move {
                loop {
                    let received = socket.receive().await;
                    let said = match &received {
                        Ok(Received::Text(text)) => text.clone(),
                        Ok(other) => format!("{other:?}"),
                        Err(error) => error.to_string(),
                    };
                    heard.lock().unwrap().push(said);
                    let sent = match received {
                        Ok(Received::Text(text)) if text == "bye" => {
                            socket.close(4000).await;
                            return;
                        }
                        Ok(Received::Text(text)) if text == "ping" => socket.ping().await.map(drop),
                        Ok(Received::Text(text)) => socket.send(SecretText::plain(text)).await,
                        Ok(Received::Binary(bytes)) => socket.send_binary(bytes).await,
                        Ok(Received::Heard) => Ok(()),
                        _ => return,
                    };
                    sent.unwrap();
                }
            })
        }
    };
    let app = App::new(()).any_origin().socket("/echo", echo).unwrap();
    answered(TestHost::start(app)).unwrap().unwrap()
}

/// A socket to `/echo` of `host`.
fn opened(host: &TestHost<(), Held>) -> TestSocket {
    let answer = host.get("/echo").upgrading().answer().unwrap();
    answer.status(101).unwrap();
    answer.socket().unwrap()
}

/// What `socket` receives next, at once.
fn next(socket: &mut TestSocket) -> Received {
    answered(socket.receive()).unwrap().unwrap()
}

#[test]
fn a_test_and_a_route_s_work_say_each_kind_of_message_to_one_another() {
    let heard = Heard::default();
    let mut socket = opened(&host(&heard));
    answered(socket.send(SecretText::plain("hi")))
        .unwrap()
        .unwrap();
    assert_eq!(
        *heard.lock().unwrap(),
        ["hi"],
        "the work ran as it was sent"
    );
    assert_eq!(next(&mut socket), Received::Text("hi".to_owned()));
    answered(socket.send_binary(vec![1, 2])).unwrap().unwrap();
    assert_eq!(next(&mut socket), Received::Binary(vec![1, 2]));
    assert_eq!(answered(socket.ping()).unwrap(), Ok(true));
    answered(socket.send(SecretText::plain("ping")))
        .unwrap()
        .unwrap();
    assert_eq!(next(&mut socket), Received::Heard);
    // Nothing waits to be received, so a receive waits.
    assert!(poll_once(socket.receive()).is_pending());
    assert_eq!(
        *heard.lock().unwrap(),
        ["hi", "Binary(2 bytes)", "Heard", "ping"]
    );
}

#[test]
fn a_close_of_either_end_is_received_by_the_other_and_nothing_is_sent_after_it() {
    let heard = Heard::default();
    let host = host(&heard);
    let mut socket = opened(&host);
    answered(socket.send(SecretText::plain("bye")))
        .unwrap()
        .unwrap();
    assert_eq!(next(&mut socket), Received::Closed(Some(4000)));
    assert_eq!(next(&mut socket), Received::Closed(Some(4000)));
    let late = answered(socket.send(SecretText::plain("hi"))).unwrap();
    assert!(
        late.unwrap_err()
            .to_string()
            .contains("the socket is closed")
    );
    assert_eq!(format!("{socket:?}"), "TestSocket { done: true, .. }");

    let mut socket = opened(&host);
    assert_eq!(format!("{socket:?}"), "TestSocket { done: false, .. }");
    answered(socket.close(4001)).unwrap();
    assert_eq!(*heard.lock().unwrap(), ["bye", "Closed(4001)"]);
    assert_eq!(next(&mut socket), Received::Closed(Some(4001)));
}

#[test]
fn a_message_longer_than_the_route_takes_closes_the_socket() {
    let heard = Heard::default();
    let host = host(&heard);
    let mut socket = opened(&host);
    answered(socket.send(SecretText::plain("four")))
        .unwrap()
        .unwrap();
    assert_eq!(next(&mut socket), Received::Text("four".to_owned()));
    answered(socket.send(SecretText::plain("fives")))
        .unwrap()
        .unwrap();
    assert_eq!(next(&mut socket), Received::Closed(Some(1009)));
    let mut socket = opened(&host);
    answered(socket.send_binary(vec![0; 5])).unwrap().unwrap();
    assert_eq!(next(&mut socket), Received::Closed(Some(1009)));
    assert_eq!(
        *heard.lock().unwrap(),
        ["four", "Closed(1009)", "Closed(1009)"]
    );
}

#[test]
fn work_is_told_that_its_client_is_done_or_is_gone() {
    let heard = Heard::default();
    let host = host(&heard);
    answered(opened(&host).finished()).unwrap();
    assert_eq!(*heard.lock().unwrap(), ["Closed(1000)"]);

    let TestSocket { end, work } = opened(&host);
    drop(end);
    answered(work.unwrap()).unwrap();
    let said = heard.lock().unwrap().pop().unwrap();
    assert!(
        said.contains("the other end went without a close"),
        "{said}"
    );
}

#[test]
fn a_socket_is_finished_only_once_work_that_goes_on_after_its_close_is_done() {
    let saved = Arc::new(AtomicBool::new(false));
    let saving = Arc::clone(&saved);
    let slow = move |upgrade: Upgrade| {
        let saving = Arc::clone(&saving);
        async move {
            upgrade.on(move |mut socket| async move {
                assert_eq!(socket.receive().await, Ok(Received::Closed(Some(1000))));
                poll_fn(|_| {
                    if saving.load(Ordering::Relaxed) {
                        Poll::Ready(())
                    } else {
                        Poll::Pending
                    }
                })
                .await;
            })
        }
    };
    let app = App::new(()).any_origin().socket("/slow", slow).unwrap();
    let host = answered(TestHost::start(app)).unwrap().unwrap();
    let answer = host.get("/slow").upgrading().answer().unwrap();
    let mut finished = pin!(answer.socket().unwrap().finished());
    assert!(poll_once(finished.as_mut()).is_pending());
    saved.store(true, Ordering::Relaxed);
    assert!(poll_once(finished.as_mut()).is_ready());
}

#[test]
fn work_that_ends_without_a_close_has_the_socket_closed_as_done() {
    let silent = |upgrade: Upgrade| async move { upgrade.on(|socket| async move { drop(socket) }) };
    let app = App::new(()).any_origin().socket("/silent", silent).unwrap();
    let host = answered(TestHost::start(app)).unwrap().unwrap();
    let answer = host.get("/silent").upgrading().answer().unwrap();
    let mut socket = answer.socket().unwrap();
    assert_eq!(next(&mut socket), Received::Closed(Some(1000)));
}

#[test]
fn an_answer_that_opened_no_socket_says_what_it_is() {
    let host = host(&Heard::default());
    let answer = host.get("/echo").answer().unwrap();
    let unmet = answer.socket().unwrap_err();
    assert_eq!(unmet.expected(), "expected a socket");
    assert!(unmet.answer().starts_with("426 "), "{unmet}");
}
