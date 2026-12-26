//! What a connection may speak.

use std::num::NonZeroU32;

use super::*;
use crate::connections::Protocols;

/// What a client that speaks HTTP/2 opens its connection with (RFC 9113
/// §3.4), before its settings.
const PREFACE: &[u8] = b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n";

#[tokio::test(start_paused = true)]
async fn a_client_of_http_2_is_let_go_of_where_it_is_not_named() {
    let (client, server) = connected(PREFACE).await;
    let listener = Given(VecDeque::from([Ok(server)]));
    let (answered, said) = asked(hello(), listener, within(SECOND), answer(client)).await;
    assert_eq!(answered, "");
    let ended = "debug a connection ended in an error: ";
    assert!(said.first().unwrap().starts_with(ended), "{said:?}");
}

#[tokio::test(start_paused = true)]
async fn a_client_of_http_2_is_told_how_many_requests_it_may_send_at_a_time() {
    let (mut client, server) = connected(PREFACE).await;
    let listener = Given(VecDeque::from([Ok(server)]));
    let mut terms = within(SECOND);
    terms.connections.protocols = Protocols::OneAndTwo {
        streams: NonZeroU32::new(7).unwrap(),
    };
    let asking = async move {
        // The head of the server's first frame, its settings (RFC 9113
        // §4.1): three bytes of length, its type, its flags and a stream.
        let mut head = [0; 9];
        client.read_exact(&mut head).await.unwrap();
        let length = u32::from_be_bytes([0, head[0], head[1], head[2]]);
        let mut settings = vec![0; usize::try_from(length).unwrap()];
        client.read_exact(&mut settings).await.unwrap();
        (head[3], settings)
    };
    let ((kind, settings), _) = asked(hello(), listener, terms, asking).await;
    assert_eq!(kind, 4, "the settings are the first frame");
    // SETTINGS_MAX_CONCURRENT_STREAMS, 3, and its value.
    let streams = [0, 3, 0, 0, 0, 7];
    assert!(
        settings.chunks(6).any(|setting| setting == streams),
        "{settings:?}"
    );
}

#[tokio::test(start_paused = true)]
async fn a_client_of_http_1_1_is_answered_where_http_2_is_named_too() {
    let (client, server) = connected(HELLO).await;
    let listener = Given(VecDeque::from([Ok(server)]));
    let mut terms = within(SECOND);
    terms.connections.protocols = Protocols::OneAndTwo {
        streams: NonZeroU32::MIN,
    };
    let (answered, _) = asked(hello(), listener, terms, answer(client)).await;
    assert!(answered.ends_with("\r\n\r\nhello"), "{answered}");
}

/// A request for `/hello` after which the connection is kept.
const KEEPING: &[u8] = b"GET /hello HTTP/1.1\r\nHost: notes.example\r\n\r\n";

/// Each protocol a connection may speak HTTP/1.1 in.
const EACH: [Protocols; 2] = [
    Protocols::One,
    Protocols::OneAndTwo {
        streams: NonZeroU32::MIN,
    },
];

/// The terms of a process whose clients speak `protocols`, each connection
/// kept for another request where `kept`.
fn speaking(protocols: Protocols, kept: bool) -> Terms {
    let mut terms = within(SECOND);
    terms.connections.protocols = protocols;
    terms.connections.kept = kept;
    terms
}

#[tokio::test(start_paused = true)]
async fn a_connection_carries_one_request_after_another_unless_it_is_not_kept() {
    let hello_then_close = [KEEPING, HELLO].concat();
    for protocols in EACH {
        for (kept, answers) in [(true, 2), (false, 1)] {
            let (client, server) = connected(&hello_then_close).await;
            let listener = Given(VecDeque::from([Ok(server)]));
            let terms = speaking(protocols, kept);
            let (answered, _) = asked(hello(), listener, terms, answer(client)).await;
            let count = answered.matches("HTTP/1.1 200 OK\r\n").count();
            assert_eq!(count, answers, "{protocols:?}, kept {kept}: {answered}");
            let closing = answered.matches("connection: close\r\n").count();
            assert_eq!(closing, 1, "the last answer says so: {answered}");
        }
    }
}

#[tokio::test(start_paused = true)]
async fn a_websocket_opens_over_a_connection_that_is_not_kept() {
    let (mut client, server) = connected(HANDSHAKE).await;
    let listener = Given(VecDeque::from([Ok(server)]));
    let terms = speaking(Protocols::One, false);
    let opening = async move { head(&mut client).await };
    let (opened, said) = asked(socketed(), listener, terms, opening).await;
    assert!(opened.starts_with("HTTP/1.1 101 "), "{opened}");
    assert!(!opened.contains("close"), "{opened}");
    assert_eq!(said, ["info stopped"]);
}
