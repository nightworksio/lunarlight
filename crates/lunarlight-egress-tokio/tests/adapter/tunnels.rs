//! The proxy that opens tunnels, over sockets on loopback: where a tunnel
//! leads, what a client that may not have one is told, and what bounds each.

use std::future::{Future, ready};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use lunarlight_egress::{
    Admits, Hosts, OPENED, OneLabel, Outward, Policy, Resolver, Timeout, Tunnels, Unresolved,
};
use lunarlight_egress_tokio::{
    BuildError, PerClient, TunnelBounds, TunnelHow, TunnelNote, TunnelProxy,
};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::oneshot;
use tokio::task::JoinHandle;

use crate::peer::in_time;

/// A resolver every name but `nowhere.out-there` and `unknown.out-there`
/// stands for loopback to, and how often it was asked.
#[derive(Clone, Default)]
struct Loopback(Arc<AtomicUsize>);

impl Resolver for Loopback {
    fn addresses(
        &self,
        host: &str,
    ) -> impl Future<Output = Result<Vec<IpAddr>, Unresolved>> + Send {
        self.0.fetch_add(1, Ordering::SeqCst);
        ready(match host {
            "nowhere.out-there" => Ok(Vec::new()),
            "unknown.out-there" => Err(Unresolved::new("the server 10.0.0.53 said no")),
            _ => Ok(vec![IpAddr::V4(Ipv4Addr::LOCALHOST)]),
        })
    }
}

/// A policy that names the host `db`, wherever it is.
fn named() -> Policy {
    Policy::STANDARD.one_label(OneLabel::new(["db"]).unwrap())
}

async fn bound() -> (TcpListener, u16) {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let port = listener.local_addr().unwrap().port();
    (listener, port)
}

/// A proxy that runs until it is told to stop.
struct Running {
    at: SocketAddr,
    stop: oneshot::Sender<()>,
    task: JoinHandle<()>,
    notes: Arc<Mutex<Vec<TunnelNote>>>,
}

impl Running {
    /// `policy` kept over tunnels to `port`, within `bounds`.
    async fn new(policy: Policy, port: u16, bounds: TunnelBounds) -> Self {
        Self::resolving(Loopback::default(), policy, port, bounds).await
    }

    async fn resolving(
        resolver: Loopback,
        policy: Policy,
        port: u16,
        bounds: TunnelBounds,
    ) -> Self {
        let proxy =
            TunnelProxy::resolving(resolver, policy, Tunnels::to([port], Admits::Anyone)).unwrap();
        let (listener, _) = bound().await;
        let at = listener.local_addr().unwrap();
        let (stop, stopped) = oneshot::channel();
        let notes = Arc::new(Mutex::new(Vec::new()));
        let kept = Arc::clone(&notes);
        let task = tokio::spawn(proxy.bounded(bounds).serve(
            listener,
            async { stopped.await.unwrap_or_default() },
            move |note| kept.lock().unwrap().push(note),
        ));
        Self {
            at,
            stop,
            task,
            notes,
        }
    }

    /// A connection that asked `head` of it.
    async fn asked(&self, head: &str) -> TcpStream {
        let mut client = TcpStream::connect(self.at).await.unwrap();
        client.write_all(head.as_bytes()).await.unwrap();
        client
    }

    /// All it answers `head` with, until it closes the connection.
    async fn answer(&self, head: &str) -> String {
        let mut client = self.asked(head).await;
        rest(&mut client).await
    }

    /// The notes it wrote until it stopped, as they are and as lines.
    async fn stopped(self) -> (Vec<TunnelNote>, Vec<String>) {
        self.stop.send(()).unwrap();
        in_time(self.task).await.unwrap();
        let notes = std::mem::take(&mut *self.notes.lock().unwrap());
        let lines = notes.iter().map(ToString::to_string).collect();
        (notes, lines)
    }
}

async fn rest(client: &mut TcpStream) -> String {
    let mut read = Vec::new();
    in_time(client.read_to_end(&mut read)).await.unwrap();
    String::from_utf8(read).unwrap()
}

/// The answer to a tunnel that is open, read from `client`.
async fn opened(client: &mut TcpStream) {
    let mut answer = vec![0; OPENED.len()];
    in_time(client.read_exact(&mut answer)).await.unwrap();
    assert_eq!(answer, OPENED);
}

fn connect(host: &str, port: u16) -> String {
    format!("CONNECT {host}:{port} HTTP/1.1\r\nHost: {host}\r\n\r\n")
}

fn how(note: &TunnelNote) -> &TunnelHow {
    match note {
        TunnelNote::Ended(end) => &end.how,
        other => panic!("{other}"),
    }
}

#[tokio::test]
async fn a_tunnel_carries_what_came_with_its_head_and_hears_each_side_out() {
    let (host, port) = bound().await;
    let resolver = Loopback::default();
    let asked = Arc::clone(&resolver.0);
    let proxy = Running::resolving(resolver, named(), port, TunnelBounds::STANDARD).await;
    let mut client = proxy.asked(&format!("{}hello", connect("db", port))).await;
    let (mut far, _) = in_time(host.accept()).await.unwrap();
    opened(&mut client).await;
    client.write_all(b", host").await.unwrap();
    client.shutdown().await.unwrap();
    // The host hears the client end, and still has its say.
    assert_eq!(rest(&mut far).await, "hello, host");
    far.write_all(b"goodbye").await.unwrap();
    drop(far);
    assert_eq!(rest(&mut client).await, "goodbye");
    assert_eq!(asked.load(Ordering::SeqCst), 1, "the name is asked once");
    let (_, lines) = proxy.stopped().await;
    let line = format!("tunnel from 127.0.0.1 to db port {port} closed: 11 bytes sent, 7 received");
    assert_eq!(lines, [line]);
}

#[tokio::test]
async fn no_tunnel_leads_back_to_this_machine_unless_the_policy_names_the_host() {
    let (host, port) = bound().await;
    let internal = || Policy::STANDARD.outward(Outward::InternalAllowed);
    for (policy, target, status, kind) in [
        (internal(), "front.out-there", 403, "own"),
        (internal(), "127.0.0.1", 403, "own"),
        (internal(), "localhost", 403, "own"),
        (Policy::STANDARD, "front.out-there", 403, "internal"),
        (named(), "cache", 403, "one_label"),
        (internal(), "nowhere.out-there", 502, "nowhere"),
        (internal(), "unknown.out-there", 502, "unresolved"),
        (
            internal().only(Hosts::new(["api.out-there"]).unwrap()),
            "front.out-there",
            403,
            "unlisted",
        ),
    ] {
        let proxy = Running::new(policy, port, TunnelBounds::STANDARD).await;
        let answer = proxy.answer(&connect(target, port)).await;
        assert!(
            answer.starts_with(&format!("HTTP/1.1 {status} ")),
            "{target}: {answer}"
        );
        assert!(!answer.contains("10.0.0.53"), "{answer}");
        let (_, lines) = proxy.stopped().await;
        let line = format!("tunnel from 127.0.0.1 to {target} port {port} refused: {kind}");
        assert_eq!(lines, [line]);
    }
    // Named, the same address is reached, and by the first connection the host
    // is ever made: none of those above was dialled.
    let policy = internal().one_label(OneLabel::new(["localhost"]).unwrap());
    let proxy = Running::new(policy, port, TunnelBounds::STANDARD).await;
    let mut client = proxy
        .asked(&format!("{}named", connect("localhost", port)))
        .await;
    opened(&mut client).await;
    client.shutdown().await.unwrap();
    let (mut far, _) = in_time(host.accept()).await.unwrap();
    assert_eq!(rest(&mut far).await, "named");
}

#[tokio::test]
async fn a_port_no_tunnel_goes_to_is_told_the_application_and_not_repeated() {
    let proxy = Running::new(named(), 443, TunnelBounds::STANDARD).await;
    let answer = proxy.answer(&connect("db", 25)).await;
    assert!(answer.starts_with("HTTP/1.1 403 "), "{answer}");
    assert!(!answer.contains("db"), "{answer}");
    let (_, lines) = proxy.stopped().await;
    let line = "tunnel from 127.0.0.1 to db port 25 refused: unlisted_port";
    assert_eq!(lines, [line]);
}

#[tokio::test]
async fn a_host_that_takes_no_connection_is_answered_as_unreached() {
    let (host, port) = bound().await;
    drop(host);
    let proxy = Running::new(named(), port, TunnelBounds::STANDARD).await;
    let answer = proxy.answer(&connect("db", port)).await;
    assert!(answer.starts_with("HTTP/1.1 502 "), "{answer}");
    let (notes, _) = proxy.stopped().await;
    assert!(
        matches!(how(&notes[0]), TunnelHow::Refused(why) if why.kind() == "unreached"),
        "{notes:?}"
    );
}

#[tokio::test]
async fn a_head_is_held_to_a_size_and_what_it_holds_is_told_nobody() {
    let (_host, port) = bound().await;
    let proxy = Running::new(named(), port, TunnelBounds::STANDARD).await;
    // More than a head may hold, and more after it that is never read as
    // one: the answer comes through all the same.
    let long = format!("CONNECT db:1 HTTP/1.1\r\nX: {}", "a".repeat(20_000));
    let long = proxy.answer(&long).await;
    assert!(long.starts_with("HTTP/1.1 431 "), "{long}");
    let login = "CONNECT mail:s3cret@db:1 HTTP/1.1\r\nHost: db\r\nProxy-Authorization: Basic aHVudGVyMg==\r\n\r\n";
    let login = proxy.answer(login).await;
    assert!(login.starts_with("HTTP/1.1 400 "), "{login}");
    let mut gone = proxy.asked("CONNECT db:1").await;
    gone.shutdown().await.unwrap();
    let cut = rest(&mut gone).await;
    assert!(cut.starts_with("HTTP/1.1 400 "), "{cut}");
    let (notes, lines) = proxy.stopped().await;
    assert_eq!(
        lines,
        ["too_long", "addressed", "cut"]
            .map(|kind| format!("tunnel from 127.0.0.1 refused: {kind}"))
    );
    let shown = format!("{notes:?}");
    assert!(
        !shown.contains("s3cret") && !shown.contains("aHVu"),
        "{shown}"
    );
}

#[tokio::test]
async fn a_client_with_no_place_waits_for_one() {
    let (host, port) = bound().await;
    let bounds = TunnelBounds {
        most: std::num::NonZeroU32::MIN,
        ..TunnelBounds::STANDARD
    };
    let resolver = Loopback::default();
    let asked = Arc::clone(&resolver.0);
    let proxy = Running::resolving(resolver, named(), port, bounds).await;
    let mut one = proxy.asked(&connect("db", port)).await;
    let (mut first, _) = in_time(host.accept()).await.unwrap();
    opened(&mut one).await;
    let mut two = proxy.asked(&connect("db", port)).await;
    // The proxy is on this test's one thread, so each byte the first tunnel
    // carries is a turn it had to accept the second in too, and is no time.
    for _ in 0..32 {
        one.write_all(b"a").await.unwrap();
        assert_eq!(in_time(first.read_u8()).await.unwrap(), b'a');
    }
    assert_eq!(asked.load(Ordering::SeqCst), 1, "there is one place");
    drop((one, first));
    let _second = in_time(host.accept()).await.unwrap();
    let ended = proxy.notes.lock().unwrap().len();
    assert_eq!(ended, 1, "the first has ended before the second is dialled");
    opened(&mut two).await;
}

#[tokio::test]
async fn a_client_that_holds_all_it_may_has_its_next_connection_closed() {
    let (host, port) = bound().await;
    let bounds = TunnelBounds {
        per_client: Some(PerClient::new(std::num::NonZeroU32::MIN)),
        ..TunnelBounds::STANDARD
    };
    let proxy = Running::new(named(), port, bounds).await;
    let head = connect("db", port);
    let mut one = proxy.asked(&head).await;
    let (first, _) = in_time(host.accept()).await.unwrap();
    opened(&mut one).await;
    for _ in 0..2 {
        // It sends nothing, and is closed long before a head is late.
        assert_eq!(proxy.answer("").await, "");
    }
    drop(first);
    assert_eq!(rest(&mut one).await, "");
    drop(one);
    // Its place is given back once the proxy has seen it end, so the client
    // asks until it is let in.
    let let_in = async {
        loop {
            let mut next = TcpStream::connect(proxy.at).await.unwrap();
            let mut answer = vec![0; OPENED.len()];
            // One that is closed fails the write, or the read after it.
            if next.write_all(head.as_bytes()).await.is_ok()
                && next.read_exact(&mut answer).await.is_ok()
            {
                assert_eq!(answer, OPENED);
                return next;
            }
        }
    };
    let next = in_time(let_in).await;
    let (far, _) = in_time(host.accept()).await.unwrap();
    drop((next, far));
    let (notes, lines) = proxy.stopped().await;
    assert!(matches!(notes[0], TunnelNote::Crowded(_)), "{lines:?}");
    assert_eq!(
        lines[0],
        "a client was refused a place: 1 since this was last said, the last 127.0.0.1/32: it holds as many as one client may (1)"
    );
    assert_eq!(how(&notes[1]), &TunnelHow::Closed, "{lines:?}");
}

#[tokio::test]
async fn a_tunnel_is_open_for_its_life_and_no_longer() {
    let (host, port) = bound().await;
    let bounds = TunnelBounds {
        life: Some(Timeout::new(Duration::from_millis(100)).unwrap()),
        ..TunnelBounds::STANDARD
    };
    let proxy = Running::new(named(), port, bounds).await;
    let mut client = proxy.asked(&connect("db", port)).await;
    let _far = in_time(host.accept()).await.unwrap();
    opened(&mut client).await;
    assert_eq!(rest(&mut client).await, "");
    let (notes, _) = proxy.stopped().await;
    assert_eq!(how(&notes[0]), &TunnelHow::Over);
}

#[tokio::test]
async fn a_proxy_told_to_stop_accepts_no_other_and_cuts_what_outlives_its_grace() {
    let (host, port) = bound().await;
    let bounds = TunnelBounds {
        grace: Duration::from_millis(100),
        ..TunnelBounds::STANDARD
    };
    let proxy = Running::new(named(), port, bounds).await;
    let at = proxy.at;
    let mut client = proxy.asked(&connect("db", port)).await;
    let _far = in_time(host.accept()).await.unwrap();
    opened(&mut client).await;
    let (_, lines) = proxy.stopped().await;
    assert_eq!(lines, Vec::<String>::new());
    assert!(TcpStream::connect(at).await.is_err(), "nobody listens");
    // It is cut: closed or reset, as the system has it.
    let mut read = Vec::new();
    in_time(client.read_to_end(&mut read))
        .await
        .unwrap_or_default();
    assert_eq!(read, b"");
}

#[tokio::test]
async fn a_proxy_with_no_place_left_stops_all_the_same() {
    let (host, port) = bound().await;
    let bounds = TunnelBounds {
        most: std::num::NonZeroU32::MIN,
        grace: Duration::from_millis(100),
        ..TunnelBounds::STANDARD
    };
    let proxy = Running::new(named(), port, bounds).await;
    let mut client = proxy.asked(&connect("db", port)).await;
    let _far = in_time(host.accept()).await.unwrap();
    opened(&mut client).await;
    let (_, lines) = proxy.stopped().await;
    assert_eq!(lines, Vec::<String>::new());
}

#[test]
fn a_policy_that_cannot_be_kept_makes_no_proxy() {
    let unchecked = Policy::STANDARD.outward(Outward::NamesUnchecked);
    let refused = TunnelProxy::new(unchecked, Tunnels::https(Admits::Anyone)).err();
    assert_eq!(refused, Some(BuildError::Unchecked));
    let proxy = TunnelProxy::new(Policy::STANDARD, Tunnels::https(Admits::Anyone)).unwrap();
    let shown = format!("{proxy:?}");
    assert!(
        shown.contains("TunnelBounds") && shown.contains("443"),
        "{shown}"
    );
}
