use std::sync::{Arc, Mutex};
use std::task::Poll;

use http::Request;
use lunarlight_moth::{App, Connection, Upgrade};
use lunarlight_port::{Boxed, poll_once};
use lunarlight_socket::DynWebSocket;
use lunarlight_socket::frame::{Arrived, Frames, Opcode, unmasked};
use tokio::io::{DuplexStream, duplex};
use tokio::time::Instant;

use super::*;

/// The key the tests' client masks its frames with.
const KEY: [u8; 4] = [7, 1, 8, 2];

/// A WebSocket's handshake for `/socket`, as RFC 6455 §1.3 writes one.
pub(crate) const HANDSHAKE: &[u8] = b"GET /socket HTTP/1.1\r\nHost: notes.example\r\n\
    Upgrade: websocket\r\nConnection: Upgrade\r\n\
    Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n\r\n";

/// What the tests' work heard, each as its `Debug` shows it.
type Heard = Arc<Mutex<Vec<String>>>;

/// The socket a route upgraded to, reading at most `most` bytes of a
/// message, whose work is `work`.
fn accepted<F, Fut>(most: usize, work: F) -> Accepted
where
    F: FnOnce(Box<dyn DynWebSocket>) -> Fut + Clone + Send + Sync + 'static,
    Fut: Future<Output = ()> + Send + 'static,
{
    let app = App::new(())
        .any_origin()
        .socket("/socket", move |upgrade: Upgrade| {
            let work = work.clone();
            async move { upgrade.at_most(most).on(work) }
        })
        .unwrap();
    let request = Request::get("/socket")
        .header("upgrade", "websocket")
        .header("connection", "Upgrade")
        .header("sec-websocket-key", "dGhlIHNhbXBsZSBub25jZQ==")
        .header("sec-websocket-version", "13")
        .body(Vec::new())
        .unwrap();
    let Poll::Ready(mut response) = poll_once(app.answer(request)) else {
        panic!("a handler that answers at once answers when first polled");
    };
    match Connection::taken(&mut response) {
        Some(Connection::Socket(accepted)) => accepted,
        other => panic!("no socket: {other:?}"),
    }
}

/// Work that echoes each message it receives and notes everything else,
/// until a receive answers a close or fails.
fn echoing(
    heard: &Heard,
) -> impl FnOnce(Box<dyn DynWebSocket>) -> Boxed<'static, ()> + Clone + Send + Sync + 'static {
    let heard = Arc::clone(heard);
    move |mut socket: Box<dyn DynWebSocket>| {
        Box::pin(async move {
            loop {
                let received = socket.receive().await;
                heard.lock().unwrap().push(format!("{received:?}"));
                match received {
                    Ok(Received::Text(text)) => {
                        socket.send(SecretText::plain(text)).await.unwrap();
                    }
                    Ok(Received::Binary(bytes)) => socket.send_binary(bytes).await.unwrap(),
                    Ok(Received::Heard) => {}
                    _ => return,
                }
            }
        })
    }
}

/// How long the tests' messages may take to be written, where nothing says
/// otherwise.
fn message() -> Duration {
    crate::Connections::new().message
}

/// The client's side of a socket.
struct Client {
    io: DuplexStream,
    frames: Frames,
}

impl Client {
    /// Sends `payload` as a frame of `opcode`, masked as a client masks it.
    async fn send(&mut self, opcode: Opcode, payload: &[u8]) {
        let framed = lunarlight_socket::frame::frame(opcode, payload, KEY).unwrap();
        self.io.write_all(&framed).await.unwrap();
    }

    /// The next frame the server sent; nothing once its connection ended.
    async fn next(&mut self) -> Option<Arrived> {
        loop {
            if let Some(arrived) = self.frames.arrived() {
                return Some(arrived.unwrap());
            }
            let read = self.io.read(self.frames.space()).await.unwrap();
            if read == 0 {
                return None;
            }
            self.frames.filled(read);
        }
    }
}

/// A socket run over one end of a pipe whose other end is the client's,
/// and the sender that tells it the process stops.
fn opened(accepted: Accepted) -> (Client, watch::Sender<bool>, tokio::task::JoinHandle<()>) {
    let (server, client) = duplex(64 << 10);
    let (stopping, told) = watch::channel(false);
    let running = tokio::spawn(run(
        server,
        accepted,
        told,
        message(),
        SecretText::plain("/socket"),
    ));
    let client = Client {
        io: client,
        frames: Frames::new(1 << 20),
    };
    (client, stopping, running)
}

#[tokio::test]
async fn a_message_is_read_as_the_work_asks_and_a_close_is_answered_in_kind() {
    let heard = Heard::default();
    let (mut client, _stopping, running) = opened(accepted(64, echoing(&heard)));
    client.send(Opcode::Text, b"hello").await;
    assert_eq!(client.next().await, Some(Arrived::Text("hello".to_owned())));
    client.send(Opcode::Binary, &[1, 2, 3]).await;
    assert_eq!(client.next().await, Some(Arrived::Binary(vec![1, 2, 3])));
    client.send(Opcode::Close, &1000_u16.to_be_bytes()).await;
    assert_eq!(client.next().await, Some(Arrived::Close(Some(1000))));
    running.await.unwrap();
    assert_eq!(
        client.next().await,
        None,
        "the server let the connection go"
    );
    assert_eq!(
        *heard.lock().unwrap(),
        [
            "Ok(Text(5 bytes))",
            "Ok(Binary(3 bytes))",
            "Ok(Closed(1000))"
        ]
    );
}

#[tokio::test]
async fn a_ping_is_answered_with_a_pong_of_what_it_carried() {
    let heard = Heard::default();
    let (mut client, _stopping, _running) = opened(accepted(64, echoing(&heard)));
    client.send(Opcode::Ping, b"are you there").await;
    assert_eq!(client.next().await, Some(Arrived::Pong));
    client.send(Opcode::Text, b"yes").await;
    assert_eq!(client.next().await, Some(Arrived::Text("yes".to_owned())));
    assert_eq!(heard.lock().unwrap()[0], "Ok(Heard)");
}

#[tokio::test(start_paused = true)]
async fn a_silent_client_is_pinged_and_let_go_of_once_it_answers_none() {
    let heard = Heard::default();
    let (mut client, _stopping, running) = opened(accepted(64, echoing(&heard)));
    let began = Instant::now();
    assert!(matches!(client.next().await, Some(Arrived::Ping(_))));
    assert_eq!(began.elapsed(), PING);
    running.await.unwrap();
    assert!(began.elapsed() >= PING.saturating_mul(2));
    let heard = heard.lock().unwrap();
    assert!(heard[0].contains("answered no ping"), "{heard:?}");
}

#[tokio::test(start_paused = true)]
async fn a_client_that_answers_a_ping_is_kept() {
    let heard = Heard::default();
    let (mut client, _stopping, _running) = opened(accepted(64, echoing(&heard)));
    for _ in 0..3 {
        assert!(matches!(client.next().await, Some(Arrived::Ping(_))));
        client.send(Opcode::Pong, &[]).await;
    }
    client.send(Opcode::Text, b"still here").await;
    assert_eq!(
        client.next().await,
        Some(Arrived::Text("still here".to_owned()))
    );
    assert!(
        heard
            .lock()
            .unwrap()
            .iter()
            .all(|one| one.starts_with("Ok("))
    );
}

#[tokio::test(start_paused = true)]
async fn a_message_longer_than_the_route_takes_closes_the_socket_with_1009() {
    let heard = Heard::default();
    let (mut client, _stopping, running) = opened(accepted(8, echoing(&heard)));
    client.send(Opcode::Text, b"nine byte").await;
    assert_eq!(client.next().await, Some(Arrived::Close(Some(1009))));
    client.send(Opcode::Close, &1009_u16.to_be_bytes()).await;
    running.await.unwrap();
    assert_eq!(*heard.lock().unwrap(), ["Ok(Closed(1009))"]);
}

#[tokio::test(start_paused = true)]
async fn a_frame_a_client_did_not_mask_closes_the_socket_with_1002() {
    let heard = Heard::default();
    let (mut client, _stopping, running) = opened(accepted(64, echoing(&heard)));
    let bare = unmasked(Opcode::Text, b"bare").unwrap();
    client.io.write_all(&bare).await.unwrap();
    assert_eq!(client.next().await, Some(Arrived::Close(Some(1002))));
    client.send(Opcode::Close, &1002_u16.to_be_bytes()).await;
    running.await.unwrap();
    let heard = heard.lock().unwrap();
    assert!(heard[0].starts_with("Err("), "{heard:?}");
}

#[tokio::test]
async fn the_process_stopping_closes_the_socket_with_1001_as_the_work_waits() {
    let heard = Heard::default();
    let (mut client, stopping, running) = opened(accepted(64, echoing(&heard)));
    client.send(Opcode::Text, b"one").await;
    assert_eq!(client.next().await, Some(Arrived::Text("one".to_owned())));
    stopping.send_replace(true);
    assert_eq!(client.next().await, Some(Arrived::Close(Some(1001))));
    client.send(Opcode::Close, &1001_u16.to_be_bytes()).await;
    running.await.unwrap();
    assert_eq!(heard.lock().unwrap()[1], "Ok(Closed(1001))");
}

#[tokio::test]
async fn work_that_sends_as_the_process_stops_is_told_the_socket_closed() {
    let failed = Heard::default();
    let noted = Arc::clone(&failed);
    let (go_on, waiting) = tokio::sync::oneshot::channel::<()>();
    let waiting = Arc::new(Mutex::new(Some(waiting)));
    let work = move |mut socket: Box<dyn DynWebSocket>| {
        let (noted, waiting) = (Arc::clone(&noted), Arc::clone(&waiting));
        async move {
            socket.send(SecretText::plain("tick")).await.unwrap();
            let waited = waiting.lock().unwrap().take();
            if let Some(waited) = waited {
                waited.await.ok();
            }
            let sent = socket.send(SecretText::plain("tock")).await;
            noted.lock().unwrap().push(format!("{:?}", sent.is_err()));
        }
    };
    let (mut client, stopping, running) = opened(accepted(64, work));
    assert_eq!(client.next().await, Some(Arrived::Text("tick".to_owned())));
    stopping.send_replace(true);
    go_on.send(()).unwrap();
    assert_eq!(client.next().await, Some(Arrived::Close(Some(1001))));
    client.send(Opcode::Close, &1001_u16.to_be_bytes()).await;
    running.await.unwrap();
    assert_eq!(*failed.lock().unwrap(), ["true"]);
}

#[tokio::test]
async fn work_that_ends_closes_its_socket_with_1000_and_hears_the_client_close() {
    let work = |mut socket: Box<dyn DynWebSocket>| async move {
        socket.send(SecretText::plain("bye")).await.unwrap();
    };
    let (mut client, _stopping, running) = opened(accepted(64, work));
    assert_eq!(client.next().await, Some(Arrived::Text("bye".to_owned())));
    assert_eq!(client.next().await, Some(Arrived::Close(Some(1000))));
    client.send(Opcode::Close, &1000_u16.to_be_bytes()).await;
    running.await.unwrap();
    assert_eq!(client.next().await, None);
}

#[tokio::test(start_paused = true)]
async fn a_client_that_never_closes_in_turn_is_let_go_of_after_closing() {
    let work = |mut socket: Box<dyn DynWebSocket>| async move {
        socket.close(4000).await;
    };
    let (mut client, _stopping, running) = opened(accepted(64, work));
    let began = Instant::now();
    assert_eq!(client.next().await, Some(Arrived::Close(Some(4000))));
    running.await.unwrap();
    assert_eq!(began.elapsed(), CLOSING);
    assert_eq!(client.next().await, None);
}

#[tokio::test(start_paused = true)]
async fn a_client_that_reads_nothing_is_let_go_of_after_closing() {
    // With the four bytes of its head, all the pipe holds: the message is
    // sent, and the close after it finds no room.
    let work = |mut socket: Box<dyn DynWebSocket>| async move {
        let full = vec![0; (64 << 10) - 4];
        socket.send_binary(full).await.unwrap();
    };
    let (_client, _stopping, running) = opened(accepted(64, work));
    let began = Instant::now();
    running.await.unwrap();
    assert_eq!(began.elapsed(), CLOSING);
}

#[tokio::test]
async fn work_that_hands_its_socket_on_has_it_closed_once_it_is_let_go_of() {
    let (kept, keeping) = tokio::sync::oneshot::channel::<Box<dyn DynWebSocket>>();
    let kept = Arc::new(Mutex::new(Some(kept)));
    let work = move |socket: Box<dyn DynWebSocket>| {
        let kept = Arc::clone(&kept);
        async move {
            if let Some(kept) = kept.lock().unwrap().take() {
                kept.send(socket).ok();
            }
        }
    };
    let (mut client, _stopping, running) = opened(accepted(64, work));
    let mut socket = keeping.await.unwrap();
    socket.send(SecretText::plain("later")).await.unwrap();
    assert_eq!(client.next().await, Some(Arrived::Text("later".to_owned())));
    assert!(!running.is_finished());
    drop(socket);
    assert_eq!(client.next().await, Some(Arrived::Close(Some(1000))));
    client.send(Opcode::Close, &[]).await;
    running.await.unwrap();
}

/// Work that notes, as its `Debug` shows it, each answer `steps` gives over
/// its socket, in turn.
fn noting<F>(
    heard: &Heard,
    steps: F,
) -> impl FnOnce(Box<dyn DynWebSocket>) -> Boxed<'static, ()> + Clone + Send + Sync + 'static
where
    F: Fn(Box<dyn DynWebSocket>, Heard) -> Boxed<'static, ()> + Clone + Send + Sync + 'static,
{
    let heard = Arc::clone(heard);
    move |socket: Box<dyn DynWebSocket>| steps(socket, heard)
}

#[tokio::test]
async fn a_socket_whose_connection_is_never_handed_back_is_noted_and_runs_no_work() {
    let heard = Heard::default();
    let (notes, kept) = crate::testing::redacted();
    // A request that was never upgraded hands back no connection.
    let upgrade = hyper::upgrade::on(Request::new(()));
    let (_stopping, told) = watch::channel(false);
    served(
        upgrade,
        accepted(64, echoing(&heard)),
        told,
        message(),
        SecretText::plain("/socket"),
        notes,
    )
    .await;
    assert!(heard.lock().unwrap().is_empty(), "the work never ran");
    let said = crate::testing::said(&kept);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said[0].starts_with("debug a WebSocket was not handed its connection: "),
        "{said:?}"
    );
}

#[tokio::test]
async fn work_that_pings_sends_a_ping_and_is_refused_once_the_socket_closed() {
    let heard = Heard::default();
    let work = noting(&heard, |mut socket, heard| {
        Box::pin(async move {
            let pinged = socket.ping().await;
            heard.lock().unwrap().push(format!("{pinged:?}"));
            socket.close(1000).await;
            let again = socket.ping().await;
            heard.lock().unwrap().push(format!("{again:?}"));
        })
    });
    let (mut client, _stopping, running) = opened(accepted(64, work));
    assert!(matches!(client.next().await, Some(Arrived::Ping(payload)) if payload.is_empty()));
    assert_eq!(client.next().await, Some(Arrived::Close(Some(1000))));
    client.send(Opcode::Close, &1000_u16.to_be_bytes()).await;
    running.await.unwrap();
    let heard = heard.lock().unwrap();
    assert_eq!(heard[0], "Ok(true)");
    assert!(heard[1].contains("it is closed"), "{heard:?}");
}

#[tokio::test]
async fn a_socket_closed_answers_each_receive_after_with_its_code() {
    let heard = Heard::default();
    let work = noting(&heard, |mut socket, heard| {
        Box::pin(async move {
            for _ in 0..2 {
                let received = socket.receive().await;
                heard.lock().unwrap().push(format!("{received:?}"));
            }
        })
    });
    let (mut client, _stopping, running) = opened(accepted(64, work));
    client.send(Opcode::Close, &4001_u16.to_be_bytes()).await;
    assert_eq!(client.next().await, Some(Arrived::Close(Some(4001))));
    running.await.unwrap();
    assert_eq!(
        *heard.lock().unwrap(),
        ["Ok(Closed(4001))", "Ok(Closed(4001))"]
    );
}

#[tokio::test(start_paused = true)]
async fn a_message_sent_before_the_client_s_close_in_turn_is_passed_over() {
    let work = |_socket: Box<dyn DynWebSocket>| async {};
    let (mut client, _stopping, running) = opened(accepted(64, work));
    let began = Instant::now();
    assert_eq!(client.next().await, Some(Arrived::Close(Some(1000))));
    client.send(Opcode::Text, b"one more").await;
    client.send(Opcode::Close, &1000_u16.to_be_bytes()).await;
    running.await.unwrap();
    assert!(began.elapsed() < CLOSING, "the close was heard");
    assert_eq!(client.next().await, None);
}

#[tokio::test(start_paused = true)]
async fn a_ping_sent_before_the_client_s_close_in_turn_is_answered() {
    let work = |_socket: Box<dyn DynWebSocket>| async {};
    let (mut client, _stopping, running) = opened(accepted(64, work));
    assert_eq!(client.next().await, Some(Arrived::Close(Some(1000))));
    // The client's own frames end at a close, so the pong is read as it is
    // written.
    client.send(Opcode::Ping, b"p").await;
    let mut pong = [0; 3];
    client.io.read_exact(&mut pong).await.unwrap();
    assert_eq!(pong, [0x8A, 1, b'p']);
    client.send(Opcode::Close, &1000_u16.to_be_bytes()).await;
    running.await.unwrap();
}

#[tokio::test]
async fn a_client_that_ends_its_connection_without_a_close_breaks_the_socket_off() {
    let heard = Heard::default();
    let (client, _stopping, running) = opened(accepted(64, echoing(&heard)));
    drop(client);
    running.await.unwrap();
    let heard = heard.lock().unwrap();
    assert_eq!(heard.len(), 1, "{heard:?}");
    assert!(heard[0].contains("it ended without a close"), "{heard:?}");
}

#[tokio::test(start_paused = true)]
async fn a_client_that_goes_without_closing_in_turn_is_waited_for_no_longer() {
    let work = |_socket: Box<dyn DynWebSocket>| async {};
    let (mut client, _stopping, running) = opened(accepted(64, work));
    let began = Instant::now();
    assert_eq!(client.next().await, Some(Arrived::Close(Some(1000))));
    drop(client);
    running.await.unwrap();
    assert!(began.elapsed() < CLOSING, "its going was heard");
}

/// A connection whose every read fails, and which takes every write.
struct Reset;

impl AsyncRead for Reset {
    fn poll_read(
        self: std::pin::Pin<&mut Self>,
        _: &mut std::task::Context<'_>,
        _: &mut tokio::io::ReadBuf<'_>,
    ) -> Poll<std::io::Result<()>> {
        Poll::Ready(Err(std::io::Error::other("the connection was reset")))
    }
}

impl AsyncWrite for Reset {
    fn poll_write(
        self: std::pin::Pin<&mut Self>,
        _: &mut std::task::Context<'_>,
        written: &[u8],
    ) -> Poll<std::io::Result<usize>> {
        Poll::Ready(Ok(written.len()))
    }

    fn poll_flush(
        self: std::pin::Pin<&mut Self>,
        _: &mut std::task::Context<'_>,
    ) -> Poll<std::io::Result<()>> {
        Poll::Ready(Ok(()))
    }

    fn poll_shutdown(
        self: std::pin::Pin<&mut Self>,
        _: &mut std::task::Context<'_>,
    ) -> Poll<std::io::Result<()>> {
        Poll::Ready(Ok(()))
    }
}

#[tokio::test]
async fn a_connection_that_cannot_be_read_breaks_the_socket_off_with_its_error() {
    let heard = Heard::default();
    let (_stopping, told) = watch::channel(false);
    run(
        Reset,
        accepted(64, echoing(&heard)),
        told,
        message(),
        SecretText::plain("/socket"),
    )
    .await;
    let heard = heard.lock().unwrap();
    assert_eq!(heard.len(), 1, "{heard:?}");
    assert!(heard[0].contains("the connection was reset"), "{heard:?}");
}

#[tokio::test(start_paused = true)]
async fn a_frame_cut_off_as_it_was_sent_is_followed_by_nothing() {
    let heard = Heard::default();
    let work = noting(&heard, |mut socket, heard| {
        Box::pin(async move {
            // Longer than the pipe holds, to a client that reads nothing.
            let sending = socket.send_binary(vec![0; 1 << 20]);
            let cut = tokio::time::timeout(std::time::Duration::from_millis(1), sending).await;
            heard.lock().unwrap().push(format!("{:?}", cut.is_err()));
            let again = socket.send(SecretText::plain("more")).await;
            heard.lock().unwrap().push(format!("{again:?}"));
        })
    });
    let (_client, _stopping, running) = opened(accepted(64, work));
    let began = Instant::now();
    running.await.unwrap();
    assert!(began.elapsed() < CLOSING, "no close is waited for");
    let heard = heard.lock().unwrap();
    assert_eq!(heard[0], "true", "the send was given up on");
    assert!(
        heard[1].contains("a frame was cut off as it was sent"),
        "{heard:?}"
    );
}

/// Work that sends more than the pipe holds, and notes how that went.
fn sending_much(
    heard: &Heard,
) -> impl FnOnce(Box<dyn DynWebSocket>) -> Boxed<'static, ()> + Clone + Send + Sync + 'static {
    noting(heard, |mut socket, heard| {
        Box::pin(async move {
            let sent = socket.send_binary(vec![0; 1 << 17]).await;
            heard.lock().unwrap().push(format!("{sent:?}"));
        })
    })
}

#[tokio::test(start_paused = true)]
async fn a_client_that_reads_a_byte_now_and_then_is_let_go_of_in_time() {
    let heard = Heard::default();
    let (mut client, _stopping, running) = opened(accepted(64, sending_much(&heard)));
    let began = Instant::now();
    let reading = tokio::spawn(async move {
        while client.io.read_u8().await.is_ok() {
            tokio::time::sleep(Duration::from_secs(20)).await;
        }
    });
    running.await.unwrap();
    assert_eq!(began.elapsed(), message());
    reading.abort();
    let heard = heard.lock().unwrap();
    assert!(heard[0].contains(SLOW), "{heard:?}");
}

#[tokio::test(start_paused = true)]
async fn the_process_stopping_is_heard_as_a_client_reads_nothing() {
    let heard = Heard::default();
    let (_client, stopping, running) = opened(accepted(64, sending_much(&heard)));
    tokio::time::sleep(Duration::from_secs(1)).await;
    let began = Instant::now();
    stopping.send_replace(true);
    running.await.unwrap();
    assert_eq!(began.elapsed(), CLOSING);
    let heard = heard.lock().unwrap();
    assert!(heard[0].contains(STOPPED), "{heard:?}");
}

#[tokio::test(start_paused = true)]
async fn a_client_that_reads_on_as_the_process_stops_has_its_message_whole() {
    let heard = Heard::default();
    let (mut client, stopping, running) = opened(accepted(64, sending_much(&heard)));
    tokio::time::sleep(Duration::from_secs(1)).await;
    stopping.send_replace(true);
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert_eq!(client.next().await, Some(Arrived::Binary(vec![0; 1 << 17])));
    // The work was done once it was sent, so it closes as work that ends does.
    assert_eq!(client.next().await, Some(Arrived::Close(Some(1000))));
    client.send(Opcode::Close, &1000_u16.to_be_bytes()).await;
    running.await.unwrap();
    assert_eq!(*heard.lock().unwrap(), ["Ok(())"]);
}

/// Work that fills the pipe, so nothing more finds room, and then asks for what
/// it receives again and again, `patience` at a time, until it is told.
fn impatient(
    heard: &Heard,
    patience: Duration,
) -> impl FnOnce(Box<dyn DynWebSocket>) -> Boxed<'static, ()> + Clone + Send + Sync + 'static {
    noting(heard, move |mut socket, heard| {
        Box::pin(async move {
            socket.send_binary(vec![0; (64 << 10) - 4]).await.unwrap();
            loop {
                let waiting = tokio::time::timeout(patience, socket.receive());
                if let Ok(received) = waiting.await {
                    heard.lock().unwrap().push(format!("{received:?}"));
                    return;
                }
            }
        })
    })
}

#[tokio::test(start_paused = true)]
async fn an_answer_given_up_on_again_and_again_has_the_time_of_one() {
    let heard = Heard::default();
    let work = impatient(&heard, Duration::from_secs(50));
    let (mut client, _stopping, running) = opened(accepted(64, work));
    let began = Instant::now();
    client.send(Opcode::Ping, b"p").await;
    running.await.unwrap();
    assert_eq!(began.elapsed(), message());
    let heard = heard.lock().unwrap();
    assert!(heard[0].contains(SLOW), "{heard:?}");
}

#[tokio::test(start_paused = true)]
async fn the_process_stopping_is_heard_once_however_often_a_receive_is_given_up_on() {
    let heard = Heard::default();
    let work = impatient(&heard, Duration::from_secs(2));
    let (mut client, stopping, running) = opened(accepted(64, work));
    client.send(Opcode::Ping, b"p").await;
    tokio::time::sleep(Duration::from_secs(1)).await;
    let began = Instant::now();
    stopping.send_replace(true);
    running.await.unwrap();
    assert_eq!(began.elapsed(), CLOSING);
    let heard = heard.lock().unwrap();
    assert!(heard[0].contains(STOPPED), "{heard:?}");
}

#[tokio::test(start_paused = true)]
async fn the_process_stopping_gives_a_message_no_more_than_its_time() {
    let heard = Heard::default();
    let (_client, stopping, running) = opened(accepted(64, sending_much(&heard)));
    let began = Instant::now();
    let late = message().checked_sub(Duration::from_secs(2)).unwrap();
    tokio::time::sleep(late).await;
    stopping.send_replace(true);
    running.await.unwrap();
    assert_eq!(began.elapsed(), message());
    let heard = heard.lock().unwrap();
    assert!(heard[0].contains(SLOW), "{heard:?}");
}

#[tokio::test(start_paused = true)]
async fn a_silent_client_is_found_however_often_a_receive_is_given_up_on() {
    let heard = Heard::default();
    let work = impatient(&heard, Duration::from_secs(7));
    let (mut client, _stopping, running) = opened(accepted(64, work));
    let began = Instant::now();
    assert!(matches!(client.next().await, Some(Arrived::Binary(_))));
    assert!(matches!(client.next().await, Some(Arrived::Ping(_))));
    assert_eq!(began.elapsed(), PING);
    running.await.unwrap();
    assert_eq!(began.elapsed(), PING.saturating_mul(2));
    let heard = heard.lock().unwrap();
    assert!(heard[0].contains("answered no ping"), "{heard:?}");
}

#[tokio::test(start_paused = true)]
async fn what_came_while_the_work_was_away_is_heard_before_its_silence() {
    let heard = Heard::default();
    let work = noting(&heard, |mut socket, heard| {
        Box::pin(async move {
            tokio::time::sleep(PING.saturating_mul(3)).await;
            let received = socket.receive().await;
            heard.lock().unwrap().push(format!("{received:?}"));
        })
    });
    let (mut client, _stopping, running) = opened(accepted(64, work));
    client.send(Opcode::Text, b"here").await;
    assert_eq!(client.next().await, Some(Arrived::Close(Some(1000))));
    client.send(Opcode::Close, &1000_u16.to_be_bytes()).await;
    running.await.unwrap();
    assert_eq!(*heard.lock().unwrap(), ["Ok(Text(4 bytes))"]);
}

/// A connection that keeps whether it was shut down.
struct Watched {
    io: DuplexStream,
    shut: Arc<Mutex<bool>>,
}

impl AsyncRead for Watched {
    fn poll_read(
        mut self: std::pin::Pin<&mut Self>,
        context: &mut std::task::Context<'_>,
        buffer: &mut tokio::io::ReadBuf<'_>,
    ) -> Poll<std::io::Result<()>> {
        std::pin::Pin::new(&mut self.io).poll_read(context, buffer)
    }
}

impl AsyncWrite for Watched {
    fn poll_write(
        mut self: std::pin::Pin<&mut Self>,
        context: &mut std::task::Context<'_>,
        written: &[u8],
    ) -> Poll<std::io::Result<usize>> {
        std::pin::Pin::new(&mut self.io).poll_write(context, written)
    }

    fn poll_flush(
        mut self: std::pin::Pin<&mut Self>,
        context: &mut std::task::Context<'_>,
    ) -> Poll<std::io::Result<()>> {
        std::pin::Pin::new(&mut self.io).poll_flush(context)
    }

    fn poll_shutdown(
        mut self: std::pin::Pin<&mut Self>,
        context: &mut std::task::Context<'_>,
    ) -> Poll<std::io::Result<()>> {
        *self.shut.lock().unwrap() = true;
        std::pin::Pin::new(&mut self.io).poll_shutdown(context)
    }
}

/// Over TLS a connection that ends without being shut down reads as one cut
/// off, which one cut off in a frame is.
#[tokio::test(start_paused = true)]
async fn a_connection_is_shut_down_once_its_socket_closed_and_not_where_a_frame_was_cut_off() {
    let heard = Heard::default();
    let cut = noting(&heard, |mut socket, _| {
        Box::pin(async move {
            // Longer than the pipe holds, to a client that reads nothing.
            let sending = socket.send_binary(vec![0; 1 << 20]);
            let cut = tokio::time::timeout(Duration::from_millis(1), sending).await;
            assert!(cut.is_err(), "the send was given up on");
        })
    });
    let closed = noting(&heard, |_, _| Box::pin(async {}));
    for (accepted, closes) in [(accepted(64, closed), true), (accepted(64, cut), false)] {
        let (server, io) = duplex(64 << 10);
        let mut client = Client {
            io,
            frames: Frames::new(1 << 20),
        };
        client.send(Opcode::Close, &1000_u16.to_be_bytes()).await;
        let shut = Arc::new(Mutex::new(false));
        let watched = Watched {
            io: server,
            shut: Arc::clone(&shut),
        };
        let (_stopping, told) = watch::channel(false);
        let place = SecretText::plain("/socket");
        run(watched, accepted, told, message(), place).await;
        assert_eq!(*shut.lock().unwrap(), closes);
    }
}
