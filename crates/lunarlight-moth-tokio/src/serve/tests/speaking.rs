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
