//! A WebSocket's frames and handshake against a server that writes its
//! bytes by hand, so each rule is met by a server that breaks it.

use std::time::Duration;

use lunarlight_egress_tokio::Native;
use lunarlight_http::UnansweredKind;
use lunarlight_socket::{DynWebSocket, Handshake, Received, WebSocket as _, WebSockets as _};
use tokio::io::{AsyncRead, AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;
use tokio_tungstenite::tungstenite::handshake::derive_accept_key;

use crate::peer::{HOST, listening, served};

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
/// waits `pause`, sends `sends` as they are, and answers every frame the
/// client sent until the connection ends; and the sockets that trust it.
fn server(
    answer: impl FnOnce(&str) -> String + Send + 'static,
    pause: Duration,
    sends: Vec<u8>,
) -> (Handshake, JoinHandle<Vec<Heard>>, Native) {
    let served = served();
    let native = Native::new(&served.policy).unwrap();
    let (listener, dial) = listening(true);
    let mut handshake = Handshake::new(format!("wss://{HOST}:{}/gateway", dial.port()));
    handshake.addresses = dial.addresses;
    let task = tokio::spawn(async move {
        let listener = TcpListener::from_std(listener).unwrap();
        let (socket, _) = listener.accept().await.unwrap();
        let mut tls = served.acceptor.accept(socket).await.unwrap();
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
        tokio::time::sleep(pause).await;
        tls.write_all(&sends).await.unwrap();
        tls.flush().await.unwrap();
        let mut frames = Vec::new();
        while let Some(frame) = heard(&mut tls).await {
            let closes = frame.0 == 0x88;
            frames.push(frame);
            if closes {
                break;
            }
        }
        frames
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

async fn opened(native: &Native, handshake: Handshake) -> Box<dyn DynWebSocket> {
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
    assert_eq!(socket.receive().await.unwrap(), Received::Closed(None));
    assert_eq!(
        served.await.unwrap(),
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
        assert_eq!(socket.receive().await.unwrap(), Received::Closed(None));
        assert!(socket.send("after".into()).await.is_err());
        let code = code.to_be_bytes().to_vec();
        assert_eq!(served.await.unwrap(), [(0x88, code)]);
    }
}

#[tokio::test]
async fn an_acceptance_that_is_no_websocket_s_is_refused_with_why() {
    let wrong_key = |_: &str| accepting("another key", "");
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
    let cases: [(Answer, &str); 5] = [
        (Box::new(wrong_key), "did not answer the handshake's key"),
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
    socket.send("after".into()).await.unwrap();
    assert_eq!(socket.receive().await.unwrap(), Received::Closed(None));
    let heard = served.await.unwrap();
    assert_eq!(heard.len(), 3);
    assert_eq!(heard[0], (0x82, long));
    assert_eq!(heard[1], (0x81, b"after".to_vec()));
    assert_eq!(heard[2], (0x88, Vec::new()));
}
