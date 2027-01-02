//! A WebSocket's frames and handshake against a server that writes its
//! bytes by hand, so each rule is met by a server that breaks it.

use std::time::Duration;

use lunarlight_egress::{Outward, Policy, Timeout};
use lunarlight_egress_tokio::TokioDialer;
use lunarlight_http::{UnansweredKind, UnconnectedKind};
use lunarlight_socket::{DynWebSocket, Handshake, Received, WebSocket as _, WebSockets as _};
use lunarlight_testkit::FakeRandom;
use tokio::io::{AsyncRead, AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinHandle;
use tokio_rustls::server::TlsStream;
use tokio_tungstenite::tungstenite::handshake::derive_accept_key;

use crate::peer::{HOST, in_time, listening, served};

/// What a server answers a handshake with, from its key.
type Answer = Box<dyn FnOnce(&str) -> String + Send>;

/// A frame the client sent, its mask taken off: its first byte and its
/// payload.
type Heard = (u8, Vec<u8>);

/// Reads one frame a client sent, which is masked, or nothing where the
/// connection ended.
async fn heard(from: &mut (impl AsyncRead + Unpin)) -> Option<Heard> {
    let first = from.read_u8().await.ok()?;
    let second = from.read_u8().await.ok()?;
    assert_eq!(second & 0x80, 0x80, "a client's frame is masked");
    let length = match second & 0x7F {
        126 => usize::from(from.read_u16().await.ok()?),
        127 => usize::try_from(from.read_u64().await.ok()?).unwrap(),
        short => usize::from(short),
    };
    let mut key = [0; 4];
    from.read_exact(&mut key).await.ok()?;
    let mut payload = vec![0; length];
    from.read_exact(&mut payload).await.ok()?;
    for (byte, mask) in payload.iter_mut().zip(key.iter().cycle()) {
        *byte ^= mask;
    }
    Some((first, payload))
}

/// A server that accepts one handshake with what `answer` makes of its key,
/// sends `sends` as they are, waits `pause`, and answers every frame the
/// client sent until the connection ends; and the sockets that trust it.
fn server(
    answer: impl FnOnce(&str) -> String + Send + 'static,
    pause: Duration,
    sends: Vec<u8>,
) -> (Handshake, JoinHandle<Vec<Heard>>, TokioDialer) {
    serving(
        answer,
        |policy| policy,
        move |mut tls| async move {
            tls.write_all(&sends).await.unwrap();
            tls.flush().await.unwrap();
            tokio::time::sleep(pause).await;
            frames(&mut tls).await
        },
    )
}

/// Every frame a client sent, up to its close or the connection's end.
async fn frames(from: &mut (impl AsyncRead + Unpin)) -> Vec<Heard> {
    let mut frames = Vec::new();
    while let Some(frame) = heard(from).await {
        let closes = frame.0 == 0x88;
        frames.push(frame);
        if closes {
            break;
        }
    }
    frames
}

/// A server that accepts one handshake with what `answer` makes of its key,
/// and then does what `then` does with the connection; and the sockets,
/// held to what `policy` makes of the policy that trusts it.
fn serving<T, F>(
    answer: impl FnOnce(&str) -> String + Send + 'static,
    policy: impl FnOnce(Policy) -> Policy,
    then: impl FnOnce(TlsStream<TcpStream>) -> F + Send + 'static,
) -> (Handshake, JoinHandle<T>, TokioDialer)
where
    T: Send + 'static,
    F: Future<Output = T> + Send,
{
    let served = served();
    let native = TokioDialer::new(&policy(served.policy)).unwrap();
    let (listener, dial) = listening(true);
    let mut handshake = Handshake::new(format!("wss://{HOST}:{}/gateway", dial.port()));
    handshake.addresses = dial.addresses;
    let acceptor = served.acceptor;
    let task = tokio::spawn(async move {
        let listener = TcpListener::from_std(listener).unwrap();
        let (socket, _) = listener.accept().await.unwrap();
        let mut tls = acceptor.accept(socket).await.unwrap();
        let mut asked = Vec::new();
        while !asked.ends_with(b"\r\n\r\n") {
            asked.push(tls.read_u8().await.unwrap());
        }
        let asked = String::from_utf8(asked).unwrap();
        let key = asked
            .split("\r\n")
            .find_map(|line| line.strip_prefix("Sec-WebSocket-Key: "))
            .unwrap()
            .to_owned();
        tls.write_all(answer(&key).as_bytes()).await.unwrap();
        then(tls).await
    });
    (handshake, task, native)
}

/// The acceptance of a handshake whose key is `key`, with `more` headers.
fn accepting(key: &str, more: &str) -> String {
    let accept = derive_accept_key(key.as_bytes());
    format!(
        "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\
         Sec-WebSocket-Accept: {accept}\r\n{more}\r\n"
    )
}

async fn opened(native: &TokioDialer, handshake: Handshake) -> Box<dyn DynWebSocket> {
    native.open(handshake).await.unwrap()
}

#[tokio::test]
async fn fragments_are_read_whole_and_a_ping_between_them_answered_with_its_payload() {
    let mut sends = vec![0x01, 3, b'H', b'e', b'l', 0x89, 3, b'a', b'b', b'c'];
    sends.extend([0x80, 2, b'l', b'o', 0x88, 2, 0x03, 0xE8]);
    let (handshake, served, native) = server(|key| accepting(key, ""), Duration::ZERO, sends);
    let mut socket = opened(&native, handshake).await;
    assert_eq!(socket.receive().await.unwrap(), Received::Heard);
    assert_eq!(
        socket.receive().await.unwrap(),
        Received::Text("Hello".to_owned())
    );
    assert_eq!(
        socket.receive().await.unwrap(),
        Received::Closed(Some(1000))
    );
    assert_eq!(
        socket.receive().await.unwrap(),
        Received::Closed(Some(1000)),
        "it is over, with the code it closed with"
    );
    // A close after the close that was echoed sends nothing more.
    socket.close(1001).await;
    assert_eq!(
        in_time(served).await.unwrap(),
        [(0x8A, b"abc".to_vec()), (0x88, vec![0x03, 0xE8])],
        "the pong carries the ping's payload, and the close is echoed"
    );
}

#[tokio::test]
async fn a_frame_the_server_may_not_send_closes_with_its_code_and_says_why() {
    for (sends, code, why) in [
        (vec![0x81, 2, 0xC3, 0x28], 1007_u16, "not UTF-8"),
        (vec![0x81, 0x81, 1, 2, 3, 4, b'x'], 1002, "is masked"),
        (vec![0xC1, 0], 1002, "no extension agreed on"),
    ] {
        let (handshake, served, native) = server(|key| accepting(key, ""), Duration::ZERO, sends);
        let mut socket = opened(&native, handshake).await;
        let broke = socket.receive().await.err().unwrap();
        assert_eq!(broke.unanswered(), UnansweredKind::Broken);
        assert!(broke.to_string().contains(why), "{broke}");
        assert_eq!(
            socket.receive().await.unwrap(),
            Received::Closed(Some(code))
        );
        assert!(socket.send("after".into()).await.is_err());
        let code = code.to_be_bytes().to_vec();
        assert_eq!(in_time(served).await.unwrap(), [(0x88, code)]);
    }
}

#[tokio::test]
async fn an_acceptance_that_is_no_websocket_s_is_refused_with_why() {
    let wrong_key = |_: &str| accepting("another key", "");
    let accepted_twice = |key: &str| {
        let other = derive_accept_key(b"another key");
        accepting(key, &format!("Sec-WebSocket-Accept: {other}\r\n"))
    };
    let unoffered = |key: &str| accepting(key, "Sec-WebSocket-Protocol: v3.chat\r\n");
    let none_chosen = |key: &str| accepting(key, "");
    let extended = |key: &str| {
        accepting(
            key,
            "Sec-WebSocket-Protocol: v1.chat\r\nSec-WebSocket-Extensions: permessage-deflate\r\n",
        )
    };
    let not_upgraded = |key: &str| {
        let accept = derive_accept_key(key.as_bytes());
        format!(
            "HTTP/1.1 101 Switching Protocols\r\nUpgrade: h2c\r\nConnection: Upgrade\r\n\
             Sec-WebSocket-Accept: {accept}\r\n\r\n"
        )
    };
    let cases: [(Answer, &str); 6] = [
        (Box::new(wrong_key), "did not answer the handshake's key"),
        (
            Box::new(accepted_twice),
            "did not answer the handshake's key",
        ),
        (
            Box::new(unoffered),
            "chose a sub-protocol that was not offered",
        ),
        (
            Box::new(none_chosen),
            "chose none of the sub-protocols offered",
        ),
        (Box::new(extended), "agreed an extension none was offered"),
        (Box::new(not_upgraded), "did not upgrade the connection"),
    ];
    for (answer, why) in cases {
        let (handshake, _served, native) = server(answer, Duration::ZERO, Vec::new());
        let refused = native
            .open(handshake.protocol("v1.chat").protocol("v2.chat"))
            .await
            .err()
            .unwrap();
        assert_eq!(refused.unanswered(), UnansweredKind::Broken);
        assert!(refused.to_string().contains(why), "{refused}");
    }
}

#[tokio::test]
async fn a_sub_protocol_offered_is_taken_and_the_first_frame_after_the_answer_read() {
    let chosen = |key: &str| accepting(key, "Sec-WebSocket-Protocol: v2.chat\r\n");
    // The first frame follows the answer at once.
    let first = vec![0x81, 2, b'h', b'i'];
    let (handshake, _served, native) = server(chosen, Duration::ZERO, first);
    let mut socket = opened(&native, handshake.protocol("v1.chat").protocol("v2.chat")).await;
    assert_eq!(
        socket.receive().await.unwrap(),
        Received::Text("hi".to_owned())
    );
}

#[tokio::test]
async fn a_send_given_up_on_halfway_is_finished_before_the_next_frame() {
    // The server reads nothing for a while, so a long message fills what
    // the connection holds and its send is given up on halfway.
    let (handshake, served, native) = server(
        |key| accepting(key, ""),
        Duration::from_millis(300),
        vec![0x88, 0],
    );
    let mut socket = opened(&native, handshake).await;
    let long = vec![7; 8 << 20];
    let given_up =
        tokio::time::timeout(Duration::from_millis(50), socket.send_binary(long.clone())).await;
    assert!(given_up.is_err(), "the send was not given up on");
    in_time(socket.send("after".into())).await.unwrap();
    assert_eq!(
        in_time(socket.receive()).await.unwrap(),
        Received::Closed(None)
    );
    let heard = in_time(served).await.unwrap();
    assert_eq!(heard.len(), 3);
    assert_eq!(heard[0], (0x82, long));
    assert_eq!(heard[1], (0x81, b"after".to_vec()));
    assert_eq!(heard[2], (0x88, Vec::new()));
}

#[tokio::test]
async fn sends_given_up_on_one_after_another_leave_the_first_alone_to_wait() {
    let (read, reading) = tokio::sync::oneshot::channel();
    let (handshake, served, native) = serving(
        |key| accepting(key, ""),
        |policy| policy,
        |mut tls| async move {
            reading.await.unwrap();
            frames(&mut tls).await
        },
    );
    let mut socket = opened(&native, handshake).await;
    let long = vec![7; 8 << 20];
    for bytes in [long.clone(), vec![8], vec![9]] {
        let sending = socket.send_binary(bytes);
        let given_up = tokio::time::timeout(Duration::from_millis(50), sending).await;
        assert!(given_up.is_err(), "the send was not given up on");
    }
    read.send(()).unwrap();
    in_time(socket.send("after".into())).await.unwrap();
    socket.close(1000).await;
    let heard = in_time(served).await.unwrap();
    assert_eq!(heard.len(), 3);
    assert_eq!(heard[0], (0x82, long));
    assert_eq!(
        heard[1..],
        [(0x81, b"after".to_vec()), (0x88, vec![0x03, 0xE8])]
    );
}

#[tokio::test]
async fn a_receive_given_up_on_as_it_answers_a_ping_answers_at_the_next() {
    // The ping comes at once, and the server reads nothing until it is
    // told to, so the pong waits behind a long message given up on
    // halfway.
    let (read, reading) = tokio::sync::oneshot::channel();
    let (handshake, served, native) = serving(
        |key| accepting(key, ""),
        |policy| policy,
        |mut tls| async move {
            tls.write_all(&[0x89, 1, b'p']).await.unwrap();
            tls.flush().await.unwrap();
            reading.await.unwrap();
            frames(&mut tls).await
        },
    );
    let mut socket = opened(&native, handshake).await;
    let long = vec![7; 8 << 20];
    let given_up =
        tokio::time::timeout(Duration::from_millis(50), socket.send_binary(long.clone())).await;
    assert!(given_up.is_err(), "the send was not given up on");
    let given_up = tokio::time::timeout(Duration::from_millis(50), socket.receive()).await;
    assert!(given_up.is_err(), "the receive was not given up on");
    read.send(()).unwrap();
    assert_eq!(in_time(socket.receive()).await.unwrap(), Received::Heard);
    socket.close(1000).await;
    let heard = in_time(served).await.unwrap();
    assert_eq!(heard.len(), 3);
    assert_eq!(heard[0], (0x82, long));
    assert_eq!(
        heard[1..],
        [(0x8A, b"p".to_vec()), (0x88, vec![0x03, 0xE8])]
    );
}

#[tokio::test]
async fn a_ping_goes_out_and_a_pong_is_something_heard() {
    let (handshake, served, native) =
        server(|key| accepting(key, ""), Duration::ZERO, vec![0x8A, 0]);
    let mut socket = opened(&native, handshake).await;
    assert!(socket.ping().await.unwrap());
    assert_eq!(socket.receive().await.unwrap(), Received::Heard);
    socket.close(1000).await;
    assert_eq!(
        in_time(served).await.unwrap(),
        [(0x89, Vec::new()), (0x88, vec![0x03, 0xE8])]
    );
}

#[tokio::test]
async fn a_connection_that_ends_without_a_close_is_a_socket_that_broke() {
    let (handshake, served, native) = serving(
        |key| accepting(key, ""),
        |policy| policy,
        |mut tls| async move { tls.shutdown().await.unwrap() },
    );
    let mut socket = opened(&native, handshake).await;
    let ended = socket.receive().await.err().unwrap();
    assert_eq!(ended.unanswered(), UnansweredKind::Broken);
    assert!(
        ended.to_string().contains("it ended without a close"),
        "{ended}"
    );
    assert_eq!(socket.receive().await.unwrap(), Received::Closed(None));
    assert!(socket.send("after".into()).await.is_err());
    in_time(served).await.unwrap();
}

#[tokio::test]
async fn an_answer_that_is_neither_an_upgrade_nor_a_redirect_is_refused() {
    let answer = |_: &str| "HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n".to_owned();
    let (handshake, _served, native) = server(answer, Duration::ZERO, Vec::new());
    let refused = native.open(handshake).await.err().unwrap();
    assert_eq!(refused.unanswered(), UnansweredKind::Refused);
    assert!(
        refused
            .to_string()
            .contains("it answered the handshake with 200"),
        "{refused}"
    );
}

#[tokio::test]
async fn a_url_whose_place_cannot_be_dialed_is_refused_before_anything_is_sent() {
    // A URL may name port 0, and nothing can be dialed there.
    let native = TokioDialer::new(&Policy::STANDARD.outward(Outward::InternalAllowed)).unwrap();
    let refused = native
        .open(Handshake::new("ws://localhost:0/"))
        .await
        .err()
        .unwrap();
    assert_eq!(refused.unanswered(), UnansweredKind::Refused);
    assert!(refused.to_string().contains("port"), "{refused}");
}

#[tokio::test]
async fn a_handshake_not_answered_in_time_is_given_up_on() {
    let (handshake, held, native) = serving(
        |_| String::new(),
        |policy| Policy {
            connect: Timeout::new(Duration::from_millis(200)).unwrap(),
            ..policy
        },
        |tls| async move {
            tokio::time::sleep(Duration::from_secs(5)).await;
            drop(tls);
        },
    );
    let late = native.open(handshake).await.err().unwrap();
    assert_eq!(late.unanswered(), UnansweredKind::TimedOut);
    assert!(
        late.to_string().contains("it did not open in time"),
        "{late}"
    );
    held.abort();
}

#[tokio::test]
async fn a_socket_whose_connection_never_opened_is_unconnected() {
    // Accepted by the system, and never spoken to: TLS waits for an answer.
    let (listener, _) = listening(true);
    let port = listener.local_addr().unwrap().port();
    let native = TokioDialer::new(&Policy {
        connect: Timeout::new(Duration::from_millis(200)).unwrap(),
        ..Policy::STANDARD.outward(Outward::InternalAllowed)
    })
    .unwrap();
    let late = native
        .open(Handshake::new(format!("wss://127.0.0.1:{port}/")))
        .await
        .err()
        .unwrap();
    assert_eq!(late.unconnected(), Some(UnconnectedKind::TimedOut));
    drop(listener);
}

#[tokio::test]
async fn a_socket_s_keys_are_drawn_from_the_source_it_is_told_to_draw_from() {
    // Sixteen bytes of sevens are the handshake's nonce, and none is left
    // for the mask of a frame.
    let answer = |key: &str| {
        assert_eq!(key, "BwcHBwcHBwcHBwcHBwcHBw==");
        accepting(key, "")
    };
    let (handshake, served, native) = server(answer, Duration::ZERO, Vec::new());
    let drawing = native.drawing(FakeRandom::of([7; 16]));
    let mut socket = opened(&drawing, handshake).await;
    let undrawn = socket.send("masked".into()).await.err().unwrap();
    assert_eq!(undrawn.unanswered(), UnansweredKind::Broken);
    drop(socket);
    assert_eq!(in_time(served).await.unwrap(), []);
}
