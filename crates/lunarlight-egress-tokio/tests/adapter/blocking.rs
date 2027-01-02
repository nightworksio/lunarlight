//! A socket each of whose calls blocks, made where no runtime runs: its
//! messages both ways, and the times it is held to, its opening above all,
//! with a name looked up slowly.

use std::net::{IpAddr, Ipv4Addr};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use futures_util::{SinkExt as _, StreamExt as _};
use lunarlight_egress::{Egress, Outward, Policy, Proxy, Resolver, ResolverError, Timeout, Timer};
use lunarlight_egress_tokio::{Blocking, TokioDialer, client};
use lunarlight_http::UnansweredKind;
use lunarlight_secret::{Secret, SecretText};
use lunarlight_socket::{DynWebSocket, Handshake, Received, SocketError, WebSockets};
use tokio::net::TcpListener;

/// How the server at a test's other end acts once the handshake is done.
#[derive(Clone, Copy)]
enum Acts {
    /// It sends back every message, and answers a close.
    Echoes,
    /// It reads nothing more, for as long as the test runs.
    Silent,
}

/// A WebSocket server on loopback on a thread of its own, which accepts
/// one handshake and then acts as `acts` says; and its port.
fn server(acts: Acts) -> (u16, JoinHandle<()>) {
    let listener = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    listener.set_nonblocking(true).unwrap();
    let port = listener.local_addr().unwrap().port();
    let served = std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(async move {
            let listener = TcpListener::from_std(listener).unwrap();
            let (tcp, _) = listener.accept().await.unwrap();
            let mut socket = tokio_tungstenite::accept_async(tcp).await.unwrap();
            match acts {
                Acts::Echoes => {
                    while let Some(Ok(message)) = socket.next().await {
                        if message.is_text() || message.is_binary() {
                            socket.send(message).await.unwrap();
                        }
                    }
                }
                Acts::Silent => tokio::time::sleep(Duration::from_secs(60)).await,
            }
        });
    });
    (port, served)
}

/// A policy that lets a test reach loopback, with `connect` and `idle`
/// in milliseconds.
fn policy(connect: u64, idle: u64) -> Policy {
    Policy {
        connect: Timeout::new(Duration::from_millis(connect)).unwrap(),
        idle: Timeout::new(Duration::from_millis(idle)).unwrap(),
        ..Policy::STANDARD.outward(Outward::InternalAllowed)
    }
}

/// A resolver that answers a global address for every name, after `waits`
/// on the runtime's clock, or on a blocking thread where `blocks`, as a
/// system's lookup does.
struct Slow {
    waits: Duration,
    blocks: bool,
}

/// Waits on tokio's clock, as the system resolver does.
impl Timer for Slow {
    async fn sleep(&self, duration: Duration) {
        tokio::time::sleep(duration).await;
    }
}

impl Resolver for Slow {
    async fn addresses(&self, _host: &str) -> Result<Vec<IpAddr>, ResolverError> {
        let waits = self.waits;
        if self.blocks {
            let slept = tokio::task::spawn_blocking(move || std::thread::sleep(waits)).await;
            slept.map_err(ResolverError::new)?;
        } else {
            tokio::time::sleep(waits).await;
        }
        // Never connected to: only the proxy is asked for it.
        Ok(vec![IpAddr::V4(Ipv4Addr::new(1, 1, 1, 1))])
    }
}

/// The standard policy, which looks each name up, with `connect` in
/// milliseconds and a proxy on loopback that accepts a connection and
/// never answers; and that proxy.
fn unanswered(connect: u64) -> (Policy, std::net::TcpListener) {
    let proxy = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let url = format!("http://{}", proxy.local_addr().unwrap());
    let policy = Policy {
        connect: Timeout::new(Duration::from_millis(connect)).unwrap(),
        proxy: Proxy::At(SecretText::plain(url)),
        ..Policy::STANDARD
    };
    // A name under `example` (RFC 6761 §6.5), which `Slow` answers.
    (policy.special_use_looked_up(), proxy)
}

/// Sockets held to `policy` whose names `slow` looks up.
fn looked_up_by(slow: Slow, policy: &Policy) -> Egress<TokioDialer, Slow> {
    Egress::new(TokioDialer::new(policy).unwrap(), slow, policy.clone())
}

#[test]
fn messages_go_both_ways_and_a_close_ends_it() {
    let (port, served) = server(Acts::Echoes);
    let held = policy(5_000, 5_000);
    let handshake = Handshake::new(format!("ws://127.0.0.1:{port}/live"));
    let mut socket = Blocking::open(&client(held.clone()).unwrap(), handshake, &held).unwrap();
    assert_eq!(socket.idle(), Duration::from_secs(5));
    assert_eq!(
        *socket.url().expose(),
        format!("ws://127.0.0.1:{port}/live")
    );
    socket.send(SecretText::plain("hello")).unwrap();
    socket.send_binary(vec![1, 2, 3]).unwrap();
    assert!(socket.ping().unwrap());
    let wait = Duration::from_secs(5);
    assert_eq!(
        socket.receive(wait).unwrap(),
        Some(Received::Text("hello".to_owned()))
    );
    assert_eq!(
        socket.receive(wait).unwrap(),
        Some(Received::Binary(vec![1, 2, 3]))
    );
    assert_eq!(socket.receive(wait).unwrap(), Some(Received::Heard));
    assert_eq!(
        socket.receive(Duration::from_millis(50)).unwrap(),
        None,
        "nothing more came"
    );
    socket.close(1000);
    assert_eq!(
        socket
            .send(SecretText::plain("late"))
            .err()
            .unwrap()
            .unanswered(),
        UnansweredKind::Broken,
        "a closed socket sends nothing"
    );
    drop(socket);
    served.join().unwrap();
}

#[test]
fn it_shows_neither_its_url_nor_a_secret_in_it() {
    let (port, _served) = server(Acts::Echoes);
    let held = policy(5_000, 5_000);
    let url = SecretText::from(Secret::new(format!("ws://127.0.0.1:{port}/?token=hunter2")));
    let handshake = Handshake::new(url).cleartext_allowed();
    let socket = Blocking::open(&client(held.clone()).unwrap(), handshake, &held).unwrap();
    assert_eq!(
        format!("{socket:?}"),
        "Blocking { url: [REDACTED], idle: 5s, .. }"
    );
}

#[test]
fn a_send_the_other_side_takes_nothing_of_runs_out_of_idle() {
    let (port, _served) = server(Acts::Silent);
    let held = policy(5_000, 300);
    let handshake = Handshake::new(format!("ws://127.0.0.1:{port}/")).at_most(64 << 20);
    let mut socket = Blocking::open(&client(held.clone()).unwrap(), handshake, &held).unwrap();
    // More than the system holds for a socket nobody reads.
    let passed = socket.send_binary(vec![0; 32 << 20]).err().unwrap();
    assert_eq!(passed.unanswered(), UnansweredKind::TimedOut, "{passed}");
    assert!(passed.to_string().contains(Policy::IDLE_PASSED), "{passed}");
}

#[test]
fn one_wait_holds_the_lookup_and_the_opening_together() {
    let (held, proxy) = unanswered(1_200);
    let slow = Slow {
        waits: Duration::from_millis(1_000),
        blocks: false,
    };
    let handshake = Handshake::new("ws://slow.example/");
    let began = Instant::now();
    let late = Blocking::open(&looked_up_by(slow, &held), handshake, &held).unwrap_err();
    let took = began.elapsed();
    assert_eq!(late.unanswered(), UnansweredKind::TimedOut, "{late}");
    assert!(late.to_string().contains(Policy::CONNECT_PASSED), "{late}");
    // The lookup and the opening each given the whole wait take 2.2 s.
    assert!(took < Duration::from_millis(1_700), "it took {took:?}");
    drop(proxy);
}

#[test]
fn a_lookup_given_up_on_holds_nobody_up() {
    let (held, _proxy) = unanswered(200);
    let slow = Slow {
        waits: Duration::from_secs(3),
        blocks: true,
    };
    let handshake = Handshake::new("ws://slow.example/");
    let began = Instant::now();
    let late = Blocking::open(&looked_up_by(slow, &held), handshake, &held).unwrap_err();
    // Its runtime let go of, which waited for the lookup to end.
    let took = began.elapsed();
    assert_eq!(late.unanswered(), UnansweredKind::TimedOut, "{late}");
    assert!(took < Duration::from_millis(1_500), "it took {took:?}");
}

#[test]
fn a_call_on_a_thread_a_runtime_runs_is_refused_and_nothing_panics() {
    let (port, served) = server(Acts::Echoes);
    let held = policy(5_000, 5_000);
    let url = format!("ws://127.0.0.1:{port}/");
    let sockets = client(held.clone()).unwrap();
    let mut socket = Blocking::open(&sockets, Handshake::new(url.clone()), &held).unwrap();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let inside = |refused: SocketError| {
        assert_eq!(refused.unanswered(), UnansweredKind::Unconnected);
        assert!(refused.reason().contains("async runtime"), "{refused}");
    };
    runtime.block_on(async {
        inside(Blocking::open(&sockets, Handshake::new(url.clone()), &held).unwrap_err());
        inside(socket.send(SecretText::plain("hello")).unwrap_err());
        inside(socket.send_binary(vec![1]).unwrap_err());
        inside(socket.ping().unwrap_err());
        inside(socket.receive(Duration::from_millis(10)).unwrap_err());
        socket.close(1000);
    });
    // Nothing was sent or closed there, so it carries on outside.
    socket.send(SecretText::plain("hello")).unwrap();
    assert_eq!(
        socket.receive(Duration::from_secs(5)).unwrap(),
        Some(Received::Text("hello".to_owned()))
    );
    // Let go of there, its runtime is shut down without blocking that one.
    runtime.block_on(async move { drop(socket) });
    served.join().unwrap();
}

/// Opens a socket to `port` with `held`, sends and hears back one
/// message, and closes it: every kind of call a `Blocking` takes.
fn round_trip(port: u16, held: &Policy) {
    let handshake = Handshake::new(format!("ws://127.0.0.1:{port}/"));
    let mut socket = Blocking::open(&client(held.clone()).unwrap(), handshake, held).unwrap();
    socket.send(SecretText::plain("hello")).unwrap();
    assert!(socket.ping().unwrap());
    assert_eq!(
        socket.receive(Duration::from_secs(5)).unwrap(),
        Some(Received::Text("hello".to_owned()))
    );
    socket.close(1000);
}

#[test]
fn a_call_inside_spawn_blocking_is_made() {
    let (port, served) = server(Acts::Echoes);
    let held = policy(5_000, 5_000);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime
        .block_on(runtime.spawn_blocking(move || round_trip(port, &held)))
        .unwrap();
    served.join().unwrap();
}

#[test]
fn a_call_under_an_entered_handle_is_made() {
    let (port, served) = server(Acts::Echoes);
    let held = policy(5_000, 5_000);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let entered = runtime.enter();
    round_trip(port, &held);
    drop(entered);
    served.join().unwrap();
}

#[test]
fn a_call_in_what_a_multi_threaded_block_on_drives_is_made() {
    let (port, served) = server(Acts::Echoes);
    let held = policy(5_000, 5_000);
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .unwrap();
    // That thread drives no task of the runtime's, its workers do.
    runtime.block_on(async { round_trip(port, &held) });
    served.join().unwrap();
}

#[test]
fn a_call_in_place_on_a_worker_of_a_multi_threaded_runtime_is_made() {
    let (port, served) = server(Acts::Echoes);
    let held = policy(5_000, 5_000);
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .unwrap();
    // The worker hands its tasks on for as long as the call blocks it.
    let in_place = async move { tokio::task::block_in_place(|| round_trip(port, &held)) };
    runtime.block_on(runtime.spawn(in_place)).unwrap();
    served.join().unwrap();
}

#[test]
fn a_call_on_a_worker_of_either_runtime_is_refused() {
    let held = policy(5_000, 5_000);
    let refused = |held: Policy| {
        let sockets = client(held.clone()).unwrap();
        let handshake = Handshake::new("ws://127.0.0.1:9/");
        let refused = Blocking::open(&sockets, handshake, &held).unwrap_err();
        assert_eq!(refused.unanswered(), UnansweredKind::Unconnected);
        assert!(refused.reason().contains("async runtime"), "{refused}");
    };
    let current = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    current
        .block_on(current.spawn({
            let held = held.clone();
            async move { refused(held) }
        }))
        .unwrap();
    let multi = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .unwrap();
    multi
        .block_on(multi.spawn(async move { refused(held) }))
        .unwrap();
}

/// Sockets whose opening panics.
struct Panics;

impl WebSockets for Panics {
    async fn open(&self, _handshake: Handshake) -> Result<Box<dyn DynWebSocket>, SocketError> {
        panic!("the opening broke");
    }
}

#[test]
fn a_panic_of_a_call_made_on_its_own_thread_is_the_callers() {
    let held = policy(5_000, 5_000);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let entered = runtime.enter();
    let opened = std::panic::catch_unwind(|| {
        Blocking::open(&Panics, Handshake::new("ws://127.0.0.1:9/"), &held)
    });
    drop(entered);
    let panicked = opened.unwrap_err();
    assert_eq!(panicked.downcast_ref::<&str>(), Some(&"the opening broke"));
}
