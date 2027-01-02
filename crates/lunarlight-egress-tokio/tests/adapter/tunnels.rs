//! The proxy that opens tunnels, over sockets on loopback: where a tunnel
//! leads, what a client that may not have one is told, and what bounds each.

use std::future::{Future, ready};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use lunarlight_egress::{
    Admits, Hosts, Login, OPENED, OneLabel, Outward, Policy, Proxy, Resolver, ResolverError,
    Timeout, TunnelError, Tunnels,
};
use lunarlight_egress_tokio::{
    BuildError, PerClient, TunnelBounds, TunnelHow, TunnelNote, TunnelProxy,
};
use lunarlight_secret::{Secret, SecretText};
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
    ) -> impl Future<Output = Result<Vec<IpAddr>, ResolverError>> + Send {
        self.0.fetch_add(1, Ordering::SeqCst);
        ready(match host {
            "nowhere.out-there" => Ok(Vec::new()),
            "unknown.out-there" => Err(ResolverError::new("the server 10.0.0.53 said no")),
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

    /// `policy` kept over tunnels to `port` for the login `mail`, within
    /// `bounds`, and how often a name is looked up.
    async fn asking(policy: Policy, port: u16, bounds: TunnelBounds) -> (Self, Arc<AtomicUsize>) {
        let secret = |text: &str| Secret::new(text.to_owned());
        let login = Login::new(secret("mail"), secret("open sesame")).unwrap();
        let tunnels = Tunnels::to([port], Admits::Logins(vec![login]));
        let resolver = Loopback::default();
        let asked = Arc::clone(&resolver.0);
        let proxy = TunnelProxy::resolving(resolver, policy, tunnels).unwrap();
        assert!(!format!("{proxy:?}").contains("open sesame"));
        (Self::serving(proxy.bounded(bounds)).await, asked)
    }

    async fn resolving(
        resolver: Loopback,
        policy: Policy,
        port: u16,
        bounds: TunnelBounds,
    ) -> Self {
        let tunnels = Tunnels::to([port], Admits::Anyone);
        let proxy = TunnelProxy::resolving(resolver, policy, tunnels).unwrap();
        Self::serving(proxy.bounded(bounds)).await
    }

    async fn serving(proxy: TunnelProxy<Loopback>) -> Self {
        let (listener, _) = bound().await;
        let at = listener.local_addr().unwrap();
        let (stop, stopped) = oneshot::channel();
        let notes = Arc::new(Mutex::new(Vec::new()));
        let kept = Arc::clone(&notes);
        let task = tokio::spawn(proxy.serve(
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

/// `mail` with its password as HTTP Basic writes it, and with another.
const RIGHT: &str = "bWFpbDpvcGVuIHNlc2FtZQ==";
const WRONG: &str = "bWFpbDpvcGVuIHNlc2FtZg==";

/// A request for a tunnel to `db`, which sends `login`.
fn sending(port: u16, login: &str) -> String {
    let asked = connect("db", port);
    let fields = asked.trim_end();
    format!("{fields}\r\nProxy-Authorization: Basic {login}\r\n\r\n")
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
    // What a host stands for is told the proxy's log alone: the client is
    // answered alike, and learns nothing of the network inside.
    let mut alike = Vec::new();
    for (policy, target, status, kind) in [
        (internal(), "front.out-there", 403, "own"),
        (internal(), "127.0.0.1", 403, "own"),
        (internal(), "localhost", 403, "own"),
        (Policy::STANDARD, "front.out-there", 403, "internal"),
        (named(), "cache", 403, "one_label"),
        (internal(), "nowhere.out-there", 403, "nowhere"),
        (internal(), "unknown.out-there", 403, "unresolved"),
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
        if ["own", "internal", "nowhere", "unresolved"].contains(&kind) {
            alike.push(answer);
        }
        let (_, lines) = proxy.stopped().await;
        let line = format!("tunnel from 127.0.0.1 to {target} port {port} refused: {kind}");
        assert_eq!(lines, [line]);
    }
    assert_eq!(alike.len(), 6);
    assert!(alike.iter().all(|answer| *answer == alike[0]), "{alike:?}");
    assert!(alike[0].ends_with("\r\n\r\nthe tunnel may not be opened to that host"));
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
async fn a_refused_client_hears_what_the_application_writes_and_nothing_else() {
    let (_host, port) = bound().await;
    let tunnels = Tunnels::to([port], Admits::Anyone);
    let proxy = TunnelProxy::resolving(Loopback::default(), named(), tunnels).unwrap();
    let proxy = proxy.answering(|refused| match refused {
        TunnelError::UnlistedPort { .. } => refused.answer_saying("ask for another port"),
        other => format!("HTTP/1.1 418 No\r\n\r\n{}", other.kind()).into_bytes(),
    });
    let proxy = Running::serving(proxy).await;
    let port_refused = proxy.answer(&connect("db", port.wrapping_add(1))).await;
    assert!(
        port_refused.starts_with("HTTP/1.1 403 Forbidden\r\n"),
        "{port_refused}"
    );
    assert!(
        port_refused.ends_with("\r\n\r\nask for another port"),
        "{port_refused}"
    );
    assert!(!port_refused.contains("db"), "{port_refused}");
    let hostless = format!("CONNECT db:{port} HTTP/1.1\r\n\r\n");
    let refused = proxy.answer(&hostless).await;
    assert_eq!(refused, "HTTP/1.1 418 No\r\n\r\nhost_header");
}

#[tokio::test]
async fn a_client_that_names_no_host_is_served_where_the_application_lets_it() {
    let (host, port) = bound().await;
    let tunnels = Tunnels::to([port], Admits::Anyone).without_host();
    let proxy = TunnelProxy::resolving(Loopback::default(), named(), tunnels).unwrap();
    let proxy = Running::serving(proxy).await;
    let head = format!("CONNECT db:{port} HTTP/1.1\r\n\r\nhello");
    let mut client = proxy.asked(&head).await;
    opened(&mut client).await;
    client.shutdown().await.unwrap();
    let (mut far, _) = in_time(host.accept()).await.unwrap();
    assert_eq!(rest(&mut far).await, "hello");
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

#[tokio::test]
async fn a_client_with_no_login_that_is_let_in_learns_that_alone() {
    let (_host, port) = bound().await;
    let (proxy, asked) = Running::asking(named(), port, TunnelBounds::STANDARD).await;
    let mut answers = Vec::new();
    // Where it asks to go makes no difference to what it hears: a host that
    // is there, one that is not, one inside the network, a port not allowed.
    for head in [
        connect("db", port),
        sending(port, WRONG),
        connect("nowhere.out-there", port),
        connect("10.0.0.7", port),
        connect("db", 25),
    ] {
        answers.push(proxy.answer(&head).await);
    }
    let first = answers[0].clone();
    assert!(first.starts_with("HTTP/1.1 407 "), "{first}");
    assert!(
        first.contains("\r\nProxy-Authenticate: Basic realm="),
        "{first}"
    );
    assert_eq!(answers, vec![first; 5]);
    assert_eq!(asked.load(Ordering::SeqCst), 0, "no name is looked up");
    let (notes, lines) = proxy.stopped().await;
    assert_eq!(lines, vec!["tunnel from 127.0.0.1 refused: login"; 5]);
    let shown = format!("{notes:?}");
    for held in ["mail", "sesam", RIGHT, WRONG] {
        assert!(!shown.contains(held), "{shown}");
    }
}

#[tokio::test]
async fn a_client_with_a_login_is_let_in_and_its_host_is_sent_none_of_it() {
    let (host, port) = bound().await;
    let (proxy, asked) = Running::asking(named(), port, TunnelBounds::STANDARD).await;
    let head = format!("{}hello", sending(port, RIGHT));
    let mut client = proxy.asked(&head).await;
    let (mut far, _) = in_time(host.accept()).await.unwrap();
    opened(&mut client).await;
    client.shutdown().await.unwrap();
    assert_eq!(rest(&mut far).await, "hello");
    drop(far);
    assert_eq!(rest(&mut client).await, "");
    assert_eq!(asked.load(Ordering::SeqCst), 1);
    let (_, lines) = proxy.stopped().await;
    let line = format!("tunnel from 127.0.0.1 to db port {port} closed: 5 bytes sent, 0 received");
    assert_eq!(lines, [line]);
}

#[tokio::test]
async fn a_client_s_login_is_not_sent_the_proxy_the_policy_goes_through() {
    let (next, at) = bound().await;
    let policy = Policy {
        proxy: Proxy::At(SecretText::plain(format!("http://127.0.0.1:{at}"))),
        ..named()
    };
    let (proxy, _) = Running::asking(policy, 443, TunnelBounds::STANDARD).await;
    let mut client = proxy.asked(&sending(443, RIGHT)).await;
    let (mut next, _) = in_time(next.accept()).await.unwrap();
    let mut asked = Vec::new();
    while !asked.ends_with(b"\r\n\r\n") {
        asked.push(in_time(next.read_u8()).await.unwrap());
    }
    let asked = String::from_utf8(asked).unwrap();
    assert!(asked.starts_with("CONNECT 127.0.0.1:443 "), "{asked}");
    let sent = asked.to_ascii_lowercase();
    assert!(!sent.contains("proxy-authorization"), "{asked}");
    next.write_all(OPENED).await.unwrap();
    opened(&mut client).await;
}

#[tokio::test]
async fn a_client_that_is_not_let_in_holds_its_place_until_it_was_told() {
    let (_host, port) = bound().await;
    let bounds = TunnelBounds {
        per_client: Some(PerClient::new(std::num::NonZeroU32::MIN)),
        ..TunnelBounds::STANDARD
    };
    let (proxy, _) = Running::asking(named(), port, bounds).await;
    let head = sending(port, WRONG);
    let (first, last) = head.split_at(head.len() - 2);
    let mut one = proxy.asked(first).await;
    assert_eq!(proxy.answer("").await, "", "it holds the one place");
    one.write_all(last.as_bytes()).await.unwrap();
    let answer = rest(&mut one).await;
    assert!(answer.starts_with("HTTP/1.1 407 "), "{answer}");
    drop(one);
    // Its place is given back once the proxy has seen it end, so the client
    // asks until it is heard again.
    let told = async {
        loop {
            let mut next = TcpStream::connect(proxy.at).await.unwrap();
            let mut answer = Vec::new();
            // One that is closed fails the write, or reads nothing.
            if next.write_all(head.as_bytes()).await.is_ok()
                && next.read_to_end(&mut answer).await.is_ok()
                && !answer.is_empty()
            {
                return String::from_utf8(answer).unwrap();
            }
        }
    };
    let answer = in_time(told).await;
    assert!(answer.starts_with("HTTP/1.1 407 "), "{answer}");
    let (notes, lines) = proxy.stopped().await;
    assert!(matches!(notes[0], TunnelNote::Crowded(_)), "{lines:?}");
    let refused = TunnelHow::Refused(TunnelError::Login);
    assert_eq!([how(&notes[1]), how(&notes[2])], [&refused, &refused]);
    assert_eq!(notes.len(), 3, "{lines:?}");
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
