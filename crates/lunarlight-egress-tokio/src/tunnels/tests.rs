use std::collections::VecDeque;
use std::future::ready;
use std::sync::Mutex;

use lunarlight_egress::{Admits, OneLabel, ResolverError};

use super::*;

/// This machine's address on the network it reaches others by, where it
/// has one.
fn outside() -> Option<IpAddr> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    socket
        .connect((Ipv4Addr::new(192, 0, 2, 1), DISCARD))
        .ok()?;
    Some(socket.local_addr().ok()?.ip())
}

#[test]
fn an_address_is_here_where_a_connection_to_it_ends_here() {
    for address in [
        "127.0.0.1",
        "127.9.9.9",
        "0.0.0.0",
        "::1",
        "::",
        "::ffff:127.0.0.1",
        "64:ff9b::7f00:1",
    ] {
        assert!(here(address.parse().unwrap()), "{address}");
    }
    for address in ["192.0.2.7", "2001:db8::7", "::ffff:192.0.2.7"] {
        assert!(!here(address.parse().unwrap()), "{address}");
    }
    if let Some(outside) = outside() {
        assert!(here(outside), "{outside}");
    }
}

#[test]
fn a_loopback_address_and_none_are_here_whatever_the_system_says() {
    for (address, held, expected) in [
        ("127.0.0.1", false, true),
        ("::1", false, true),
        ("0.0.0.0", false, true),
        ("::", false, true),
        ("192.0.2.7", false, false),
        ("192.0.2.7", true, true),
    ] {
        let told = here_or(address.parse().unwrap(), |_| held);
        assert_eq!(told, expected, "{address}, held: {held}");
    }
}

#[test]
fn an_address_an_interface_has_is_told_by_taking_it() {
    // One no interface has, whatever a socket is let take.
    for nobody_s in ["192.0.2.7", "2001:db8::7"] {
        assert!(!held(nobody_s.parse().unwrap()), "{nobody_s}");
        assert!(!leaves_from(nobody_s.parse().unwrap()), "{nobody_s}");
    }
    assert!(held(IpAddr::V4(Ipv4Addr::LOCALHOST)));
    assert!(leaves_from(IpAddr::V4(Ipv4Addr::LOCALHOST)));
    // Linux has all of 127.0.0.0/8 and connects to each from the first, as it
    // does to the second address of any other interface.
    if cfg!(target_os = "linux") {
        let second = IpAddr::from([127, 9, 9, 9]);
        assert!(!leaves_from(second) && held(second));
    }
}

#[test]
fn an_address_is_taken_for_this_machine_s_where_nothing_can_be_asked() {
    assert!(unsaid(io::ErrorKind::Other, false));
    assert!(!unsaid(io::ErrorKind::Other, true), "no such family");
    assert!(!unsaid(io::ErrorKind::AddrNotAvailable, false));
    assert!(!unsaid(io::ErrorKind::AddrNotAvailable, true));
}

#[test]
fn the_bounds_nobody_set_are_those_that_are_written() {
    let bounds = TunnelBounds::default();
    assert_eq!(bounds.most.get(), 512);
    assert_eq!(bounds.head.get(), Duration::from_secs(10));
    assert_eq!(bounds.quiet.get(), Duration::from_mins(5));
    assert_eq!(bounds.life, None);
    assert_eq!(bounds.grace, Duration::from_secs(10));
}

#[tokio::test(start_paused = true)]
async fn a_head_that_does_not_come_in_time_is_answered_as_late() {
    let proxy = TunnelProxy::new(Policy::STANDARD, Tunnels::https(Admits::Anyone)).unwrap();
    let (mut client, near) = tokio::io::duplex(1024);
    let from = SocketAddr::from(([192, 0, 2, 9], 40_000));
    let began = tokio::time::Instant::now();
    let asking = async {
        client
            .write_all(b"CONNECT db:1 HTTP/1.1\r\n")
            .await
            .unwrap();
        let mut answer = String::new();
        client.read_to_string(&mut answer).await.unwrap();
        (answer, began.elapsed())
    };
    let (end, (answer, after)) = tokio::join!(proxy.carried(near, from), asking);
    assert!(answer.starts_with("HTTP/1.1 408 "), "{answer}");
    assert_eq!(after, TunnelBounds::STANDARD.head.get());
    assert_eq!(end.to_string(), "tunnel from 192.0.2.9 refused: late");
}

#[tokio::test(start_paused = true)]
async fn a_client_that_is_refused_is_heard_out_so_that_it_hears_why() {
    let proxy = TunnelProxy::new(Policy::STANDARD, Tunnels::https(Admits::Anyone)).unwrap();
    let (client, near) = tokio::io::duplex(64);
    let from = SocketAddr::from(([192, 0, 2, 9], 40_000));
    let (mut hears, mut says) = tokio::io::split(client);
    let saying = async {
        let head = b"CONNECT mail:s3cret@db:1 HTTP/1.1\r\n\r\n";
        says.write_all(head).await.unwrap();
        // Its connection is open until all of this is taken.
        says.write_all(&vec![b'a'; 3 * PASSED]).await.unwrap();
        says.shutdown().await.unwrap();
    };
    let hearing = async {
        let mut answer = String::new();
        hears.read_to_string(&mut answer).await.unwrap();
        answer
    };
    let (end, (), answer) = tokio::join!(proxy.carried(near, from), saying, hearing);
    assert!(answer.starts_with("HTTP/1.1 400 "), "{answer}");
    assert_eq!(end.to_string(), "tunnel from 192.0.2.9 refused: addressed");
}

#[test]
fn a_note_says_where_a_tunnel_went_and_how_it_ended() {
    let end = TunnelEnd {
        client: IpAddr::from([192, 0, 2, 9]),
        to: Some(("api.out-there".to_owned(), 443)),
        how: TunnelHow::Closed,
        sent: 5,
        received: 3,
    };
    assert_eq!(
        TunnelNote::Ended(end.clone()).to_string(),
        "tunnel from 192.0.2.9 to api.out-there port 443 closed: 5 bytes sent, 3 received"
    );
    for (how, said) in [
        (TunnelHow::Quiet, "quiet"),
        (TunnelHow::Over, "over"),
        (TunnelHow::Broken, "broken"),
    ] {
        let end = TunnelEnd { how, ..end.clone() };
        let line = format!(
            "tunnel from 192.0.2.9 to api.out-there port 443 {said}: 5 bytes sent, 3 received"
        );
        assert_eq!(end.to_string(), line);
    }
    let own = TunnelError::Inward(InwardError::Own(IpAddr::from([192, 0, 2, 1])));
    let refused = TunnelEnd {
        to: None,
        how: TunnelHow::Refused(own),
        ..end
    };
    assert_eq!(refused.how.kind(), "refused");
    assert_eq!(refused.to_string(), "tunnel from 192.0.2.9 refused: own");
    assert_eq!(
        TunnelNote::Unaccepted("no file handle is left".to_owned()).to_string(),
        "a connection could not be accepted: no file handle is left"
    );
}

/// A listener whose accepts fail as a test says, in order, and that has none
/// after those.
struct Failing(VecDeque<io::ErrorKind>);

impl Accepts for Failing {
    fn poll_accept(&mut self, _: &mut Context<'_>) -> Poll<io::Result<(TcpStream, SocketAddr)>> {
        let failed = self.0.pop_front();
        failed.map_or(Poll::Pending, |kind| Poll::Ready(Err(kind.into())))
    }
}

#[tokio::test(start_paused = true)]
async fn an_accept_that_fails_is_told_of_and_rested_after_but_for_a_client_that_gave_up() {
    let proxy = TunnelProxy::new(Policy::STANDARD, Tunnels::https(Admits::Anyone)).unwrap();
    let (gone, full) = (io::ErrorKind::ConnectionAborted, io::ErrorKind::Other);
    let listener = Failing(VecDeque::from([gone, full, gone, full, full]));
    let (began, told) = (
        tokio::time::Instant::now(),
        Arc::new(Mutex::new(Vec::new())),
    );
    let kept = Arc::clone(&told);
    let note = move |note: TunnelNote| {
        let line = (began.elapsed().as_millis(), note.to_string());
        kept.lock().unwrap().push(line);
    };
    // It is told to stop as it rests, and rests no longer.
    let stop = tokio::time::sleep(Duration::from_millis(250));
    Box::pin(proxy.serving(listener, stop, note)).await;
    assert_eq!(began.elapsed(), Duration::from_millis(250));
    let line = "a connection could not be accepted: other error".to_owned();
    let lines = [0, 100, 200].map(|at| (at, line.clone()));
    assert_eq!(*told.lock().unwrap(), lines);
}

/// A resolver that every name stands for this machine to.
struct Here;

impl Resolver for Here {
    fn addresses(
        &self,
        _: &str,
    ) -> impl Future<Output = Result<Vec<IpAddr>, ResolverError>> + Send {
        ready(Ok(vec![IpAddr::V4(Ipv4Addr::LOCALHOST)]))
    }
}

/// How a tunnel to a host of this machine ends within `bounds`: once it is
/// open, `having` is handed the client and the host, and what it answers is
/// held until then.
async fn ended<T>(
    bounds: TunnelBounds,
    having: impl AsyncFnOnce(tokio::io::DuplexStream, TcpListener) -> T,
) -> TunnelEnd {
    let host = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let port = host.local_addr().unwrap().port();
    let policy = Policy::STANDARD.one_label(OneLabel::new(["db"]).unwrap());
    let proxy = TunnelProxy::resolving(Here, policy, Tunnels::to([port], Admits::Anyone)).unwrap();
    let proxy = proxy.bounded(bounds);
    let (mut client, near) = tokio::io::duplex(1024);
    let head = format!("CONNECT db:{port} HTTP/1.1\r\nHost: db\r\n\r\n");
    client.write_all(head.as_bytes()).await.unwrap();
    let from = SocketAddr::from(([192, 0, 2, 9], 40_000));
    let (end, _held) = tokio::join!(Box::pin(proxy.carried(near, from)), having(client, host));
    assert_eq!(end.to, Some(("db".to_owned(), port)));
    end
}

/// The host's side of the tunnel `client` asked for, once it is open.
async fn far(client: &mut tokio::io::DuplexStream, host: &TcpListener) -> TcpStream {
    let (far, _) = host.accept().await.unwrap();
    client.read_exact(&mut vec![0; OPENED.len()]).await.unwrap();
    far
}

#[tokio::test]
async fn a_tunnel_says_whether_it_went_quiet_or_was_broken_off() {
    let quiet = TunnelBounds {
        quiet: Timeout::new(Duration::from_millis(50)).unwrap(),
        ..TunnelBounds::STANDARD
    };
    let end = ended(quiet, async |mut client, host| {
        let far = far(&mut client, &host).await;
        (client, far)
    });
    assert_eq!(end.await.how, TunnelHow::Quiet);
    let end = ended(TunnelBounds::STANDARD, async |mut client, host| {
        let mut far = far(&mut client, &host).await;
        drop(client);
        far.write_all(b"are you there?").await.unwrap();
        far
    });
    let end = end.await;
    assert_eq!((end.how, end.received), (TunnelHow::Broken, 0));
    // One that is gone before it hears that its tunnel is open.
    let end = ended(TunnelBounds::STANDARD, async |client, host| {
        drop(client);
        host
    });
    assert_eq!(end.await.how, TunnelHow::Broken);
}
