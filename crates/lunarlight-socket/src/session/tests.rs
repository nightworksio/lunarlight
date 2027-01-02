use lunarlight_rand::Undrawn;
use lunarlight_secret::Secret;
use lunarlight_testkit::FakeRandom;

use super::*;

/// The most bytes of a message the tests' sessions take.
const MOST: usize = 64;

fn place() -> SecretText {
    SecretText::plain("wss://chat.example/live?ticket=t-1")
}

/// What `session` has to write, taken whole.
fn taken(session: &mut Session) -> Vec<u8> {
    let mut taken = Vec::new();
    while let Some(rest) = session.unwritten() {
        let count = rest.len();
        taken.extend_from_slice(rest);
        session.written(count).unwrap();
    }
    session.flushed();
    taken
}

fn handed(session: &mut Session, bytes: &[u8]) {
    session.space()[..bytes.len()].copy_from_slice(bytes);
    session.filled(bytes.len());
}

#[test]
fn what_one_side_writes_the_other_receives() {
    let mut client = Session::client(MOST, place(), FakeRandom::seeded(7));
    let mut server = Session::server(MOST, SecretText::plain("/live"));
    let token = SecretText::plain("token ").and_secret(Secret::new("t-1"));
    client.send(&token).unwrap();
    handed(&mut server, &taken(&mut client));
    assert_eq!(
        server.step(),
        Step::Done(Ok(Received::Text("token t-1".to_owned())))
    );
    server.send_binary(vec![1, 2]).unwrap();
    handed(&mut client, &taken(&mut server));
    assert_eq!(client.step(), Step::Done(Ok(Received::Binary(vec![1, 2]))));
}

#[test]
fn each_frame_a_client_sends_has_a_key_of_its_own() {
    let keys = FakeRandom::of([1, 2, 3, 4, 5, 6, 7, 8]);
    let mut client = Session::client(MOST, place(), keys);
    client.ping().unwrap();
    client.ping().unwrap();
    assert_eq!(
        taken(&mut client),
        [0x89, 0x80, 1, 2, 3, 4, 0x89, 0x80, 5, 6, 7, 8]
    );
}

#[test]
fn a_client_that_draws_no_key_sends_nothing() {
    let mut client = Session::client(MOST, place(), Undrawn);
    let undrawn = client.ping().unwrap_err();
    assert_eq!(undrawn.unanswered(), UnansweredKind::Broken);
    assert_eq!(client.unwritten(), None);
    // A ping it cannot answer is received as why, and a close as a close.
    handed(&mut client, &[0x89, 0]);
    assert_eq!(client.step(), Step::Done(Err(undrawn)));
    handed(&mut client, &[0x88, 2, 0x03, 0xE8]);
    assert_eq!(client.step(), Step::Done(Ok(Received::Closed(Some(1000)))));
    let closed = client.ping().unwrap_err();
    assert_eq!(closed.reason(), "it is closed");
}

#[test]
fn a_connection_that_says_it_took_too_much_took_the_frame() {
    // A client, as a server sends nothing behind a frame it has not written.
    let keys = FakeRandom::of([1, 2, 3, 4, 5, 6, 7, 8]);
    let mut client = Session::client(MOST, place(), keys);
    client.ping().unwrap();
    client.send_binary(vec![9]).unwrap();
    client.written(50).unwrap();
    let next = [0x82, 0x81, 5, 6, 7, 8, 9 ^ 5];
    assert_eq!(client.unwritten(), Some(next.as_slice()));
}

#[test]
fn it_is_shown_without_what_it_holds() {
    let mut client = Session::client(MOST, place(), FakeRandom::seeded(1));
    client.send(&"hunter2".into()).unwrap();
    let shown = format!("{client:?}");
    assert!(shown.contains("client: true"), "{shown}");
    assert!(shown.contains("sending: Open"), "{shown}");
    assert!(shown.contains("owed: Message"), "{shown}");
    for held in ["hunter2", "t-1"] {
        assert!(!shown.contains(held), "{shown}");
    }
    let server = format!("{:?}", Session::server(MOST, place()));
    assert!(server.contains("client: false"), "{server}");
}
