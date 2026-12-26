//! How long a client is given.

use lunarlight_moth::Body;

use super::*;

/// The terms of a process whose clients speak `protocols`, each held to
/// what `told` sets.
fn terms(protocols: Protocols, told: impl FnOnce(&mut Connections)) -> Terms {
    let mut terms = within(SECOND);
    terms.connections.protocols = protocols;
    told(&mut terms.connections);
    terms
}

#[tokio::test(start_paused = true)]
async fn a_client_that_never_finishes_its_request_s_head_is_let_go_of_after_thirty_seconds() {
    let half = b"GET /hello HTTP/1.1\r\nHost: notes";
    for protocols in EACH {
        let terms = terms(protocols, |_| {});
        let (answered, waited, said) = closed(hello(), half, terms).await;
        assert_eq!(answered, "");
        assert_eq!(waited, Duration::from_secs(30));
        let ended = "debug a connection ended in an error: read header from client timeout";
        assert_eq!(said, [ended, "info stopped"]);
    }
}

#[tokio::test(start_paused = true)]
async fn a_connection_is_idle_for_as_long_as_a_head_may_take() {
    let idle = Duration::from_secs(7);
    for protocols in EACH {
        let terms = terms(protocols, |connections| connections.head = idle);
        let (answered, waited, _) = closed(hello(), KEEPING, terms).await;
        assert!(answered.ends_with("\r\n\r\nhello"), "{answered}");
        assert_eq!(waited, idle);
    }
}

#[tokio::test(start_paused = true)]
async fn a_time_no_instant_holds_is_one_that_never_comes() {
    for protocols in EACH {
        let terms = terms(protocols, |connections| {
            connections.head = Duration::MAX;
            connections.body = Duration::MAX;
        });
        let (answered, waited, _) = closed(hello(), HELLO, terms).await;
        assert!(answered.ends_with("\r\n\r\nhello"), "{answered}");
        assert_eq!(waited, Duration::ZERO);
    }
}

/// An application that echoes what it is sent.
fn echo() -> App<()> {
    App::new(())
        .post("/echo", |body: Body| async move { body.0 })
        .unwrap()
}

/// A request to `/echo` that announces a body of three bytes, without them.
const THREE: &[u8] = b"POST /echo HTTP/1.1\r\nHost: notes.example\r\nContent-Length: 3\r\n\r\n";

/// What a client is answered that sends `THREE` and then a byte of its body
/// each `pause`, the first at once, and when.
async fn trickled(pause: Duration) -> (String, Duration) {
    let (client, server) = connected(THREE).await;
    let listener = Given(VecDeque::from([Ok(server)]));
    let (mut reading, mut writing) = tokio::io::split(client);
    let sending = async {
        for byte in *b"abc" {
            // A server that let go of the client reads no more of it.
            writing.write_all(&[byte]).await.ok();
            tokio::time::sleep(pause).await;
        }
    };
    let began = tokio::time::Instant::now();
    let asking = async {
        let mut answered = vec![0; 12];
        reading.read_exact(&mut answered).await.unwrap();
        let waited = began.elapsed();
        (String::from_utf8(answered).unwrap(), waited)
    };
    let both = async { tokio::join!(asking, sending).0 };
    asked(echo(), listener, within(SECOND), both).await.0
}

#[tokio::test(start_paused = true)]
async fn a_body_has_thirty_seconds_in_all_however_it_is_sent() {
    let (answered, waited) = trickled(Duration::from_millis(14_999)).await;
    assert_eq!(answered, "HTTP/1.1 200");
    assert_eq!(waited, Duration::from_millis(29_998));
    let (answered, waited) = trickled(Duration::from_secs(29)).await;
    assert_eq!(answered, "HTTP/1.1 408");
    assert_eq!(waited, Duration::from_secs(30));
}

#[tokio::test(start_paused = true)]
async fn a_client_whose_body_is_late_is_told_so_and_let_go_of() {
    let late = [THREE, b"ab"].concat();
    let (answered, waited, _) = closed(echo(), &late, within(SECOND)).await;
    assert!(answered.starts_with("HTTP/1.1 408 "), "{answered}");
    assert!(answered.contains("connection: close\r\n"), "{answered}");
    assert!(answered.contains(r#""kind":"late""#), "{answered}");
    assert_eq!(waited, Duration::from_secs(30));
}

/// What a client reads that begins to read its answer once `pause` is over,
/// over a connection that holds less than the answer's head.
async fn read_after(pause: Duration, protocols: Protocols) -> String {
    let (mut client, server) = duplex(64);
    client.write_all(HELLO).await.unwrap();
    let listener = Given(VecDeque::from([Ok(server)]));
    let reading = async {
        tokio::time::sleep(pause).await;
        answer(client).await
    };
    let terms = terms(protocols, |_| {});
    asked(hello(), listener, terms, reading).await.0
}

#[tokio::test(start_paused = true)]
async fn a_client_that_reads_nothing_of_its_answer_is_let_go_of_after_thirty_seconds() {
    for protocols in EACH {
        let answered = read_after(Duration::from_secs(29), protocols).await;
        assert!(answered.ends_with("\r\n\r\nhello"), "{answered}");
        let cut = read_after(Duration::from_secs(31), protocols).await;
        assert_eq!(cut.len(), 64, "what the connection held: {cut}");
    }
}
