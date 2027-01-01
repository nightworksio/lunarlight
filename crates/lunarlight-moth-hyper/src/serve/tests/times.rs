//! How long a client is given.

use std::sync::Mutex;

use lunarlight_moth::{AnswerStream, Body, EventStream, Limits, Publisher, StreamBounds};
use lunarlight_sse::Frame;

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
        .post("/echo", |body: Body| async move { body.into_vec() })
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

/// How long the connections of the tests below are kept, each given
/// [`SECOND`] of grace after.
const LIFE: Duration = Duration::from_secs(5);

/// The terms of a process whose connections are kept for [`LIFE`].
fn living(protocols: Protocols) -> Terms {
    terms(protocols, |connections| connections.life = LIFE)
}

/// An application that greets after `pause`.
fn slow(pause: Duration) -> App<()> {
    App::new(())
        .get("/hello", move || async move {
            tokio::time::sleep(pause).await;
            "hello"
        })
        .unwrap()
}

#[tokio::test(start_paused = true)]
async fn a_connection_s_life_ends_once_the_request_under_way_is_answered() {
    for protocols in EACH {
        for (pause, ends) in [
            (Duration::ZERO, LIFE),
            (Duration::from_millis(5_500), Duration::from_millis(5_500)),
        ] {
            let (answered, waited, said) = closed(slow(pause), KEEPING, living(protocols)).await;
            assert!(answered.ends_with("\r\n\r\nhello"), "{answered}");
            assert_eq!(waited, ends);
            assert_eq!(said, ["info stopped"]);
        }
    }
}

#[tokio::test(start_paused = true)]
async fn a_request_still_under_way_once_the_grace_is_over_too_is_cut() {
    for protocols in EACH {
        let app = slow(Duration::from_secs(7));
        let (answered, waited, said) = closed(app, KEEPING, living(protocols)).await;
        assert_eq!(answered, "");
        assert_eq!(waited, Duration::from_secs(6));
        let cut = "debug a connection was cut 1000 ms after its life was over";
        assert_eq!(said, [cut, "info stopped"]);
    }
}

#[tokio::test(start_paused = true)]
async fn an_answer_in_pieces_its_client_reads_nothing_of_is_cut_once_its_time_is_over() {
    for protocols in EACH {
        let large = |answer: AnswerStream| {
            let pieces = answer.produced(1, |mut writer| async move {
                for _ in 0..8 {
                    writer.send(vec![b'a'; 65_536]).await?;
                }
                writer.end()
            });
            std::future::ready(pieces)
        };
        let bounds = StreamBounds::new(1 << 20, LIFE);
        let app = App::new(()).limits(Limits::new().writing(bounds));
        let app = app.get("/hello", large).unwrap();
        let (mut client, server) = connected(KEEPING).await;
        let listener = Given(VecDeque::from([Ok(server)]));
        let reading = async {
            // The connection stands until the answer's time is over, and is gone
            // a moment after, though its client read nothing yet.
            tokio::time::sleep(LIFE).await;
            let stands = client.write_all(b"G").await.is_ok();
            tokio::time::sleep(Duration::from_millis(1_100)).await;
            let gone = client.write_all(b"E").await.is_err();
            (stands, gone, answer(client).await)
        };
        let ((stands, gone, answered), said) =
            asked(app, listener, terms(protocols, |_| {}), reading).await;
        assert!(stands && gone, "{stands} {gone}");
        assert!(!answered.ends_with("0\r\n\r\n"), "it is not whole");
        let cut = "warning the answer broke off: its client did not take it in time";
        assert_eq!(said, [cut, "info stopped"]);
    }
}

/// An application whose `/events` streams, once `pause` is over, what is
/// published to the publisher it leaves in `kept`.
fn streaming(pause: Duration, kept: &Arc<Mutex<Option<Publisher>>>) -> App<(), Held> {
    let kept = Arc::clone(kept);
    App::new(())
        .any_origin()
        .events("/events", move |stream: EventStream| {
            let (publisher, events) = stream.channel(4);
            *kept.lock().unwrap() = Some(publisher);
            async move {
                tokio::time::sleep(pause).await;
                events
            }
        })
        .unwrap()
}

#[tokio::test(start_paused = true)]
async fn a_stream_outlives_its_connection_s_life_which_ends_with_it() {
    let asking = b"GET /events HTTP/1.1\r\nHost: notes.example\r\n\r\n";
    let twenty = Duration::from_secs(20);
    for protocols in EACH {
        // A stream opened before the life is over, and one opened after it,
        // within the grace.
        for pause in [Duration::ZERO, Duration::from_millis(5_500)] {
            let kept = Arc::default();
            let app = streaming(pause, &kept);
            let (client, server) = connected(asking).await;
            let listener = Given(VecDeque::from([Ok(server)]));
            let reading = async {
                let began = tokio::time::Instant::now();
                tokio::time::sleep(twenty).await;
                let publisher = kept.lock().unwrap().take().unwrap();
                publisher.send(&Frame::message("late")).await.unwrap();
                drop(publisher);
                (answer(client).await, began.elapsed())
            };
            let ((answered, waited), _) = asked(app, listener, living(protocols), reading).await;
            assert!(answered.contains("data: late\n\n"), "{answered}");
            assert!(answered.ends_with("0\r\n\r\n"), "{answered}");
            assert_eq!(waited, twenty);
        }
    }
}

#[tokio::test(start_paused = true)]
async fn a_websocket_outlives_its_connection_s_life() {
    for protocols in EACH {
        let (mut client, server) = connected(HANDSHAKE).await;
        let listener = Given(VecDeque::from([Ok(server)]));
        let reading = async move {
            let opened = head(&mut client).await;
            let more = tokio::time::timeout(LIFE * 2, client.read_u8()).await;
            (opened, more.is_err())
        };
        let terms = living(protocols);
        let ((opened, open), _) = asked(socketed(), listener, terms, reading).await;
        assert!(opened.starts_with("HTTP/1.1 101 "), "{opened}");
        assert!(open, "the server sent nothing, and closed nothing");
    }
}
