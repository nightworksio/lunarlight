use std::future::Future;
use std::net::Ipv4Addr;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use lunarlight_egress::{Outward, Policy, Proxy, Roots};
use lunarlight_secret::SecretText;
use rustls::ServerConfig;
use rustls::crypto::aws_lc_rs::default_provider;
use rustls::pki_types::PrivatePkcs8KeyDer;
use tokio::io::AsyncReadExt as _;
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinHandle;
use tokio_rustls::TlsAcceptor;

use super::*;
use crate::testing::{Made, made, pem};
use crate::{Accepting, Carrying, Proxies, client};

/// What `work` comes to, failing the case where it takes five seconds: a
/// link that keeps back what it is given leaves the other side waiting.
async fn soon<T>(work: impl Future<Output = T>) -> T {
    tokio::time::timeout(Duration::from_secs(5), work)
        .await
        .expect("the other side was kept waiting")
}

/// TLS that shows `shown`'s certificate.
fn acceptor(shown: &Made) -> TlsAcceptor {
    let key = PrivatePkcs8KeyDer::from(shown.key.clone()).into();
    let config = ServerConfig::builder_with_provider(Arc::new(default_provider()))
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![shown.der.clone()], key)
        .unwrap();
    TlsAcceptor::from(Arc::new(config))
}

/// A proxy on loopback, reached over TLS with `shown`'s certificate where
/// there is one, which answers one `CONNECT` with `status` and is then the
/// host it tunnels to: it greets, as a mail server does, and says one byte
/// more. What it was asked is answered, and what it was sent after it
/// until the other side ended the link.
async fn proxy(status: &'static str, shown: Option<&Made>) -> (u16, JoinHandle<(String, Vec<u8>)>) {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let acceptor = shown.map(acceptor);
    let task = tokio::spawn(async move {
        let (socket, _) = listener.accept().await.unwrap();
        match acceptor {
            Some(acceptor) => match acceptor.accept(socket).await {
                Ok(secured) => answer(secured, status).await,
                Err(_) => (String::new(), Vec::new()),
            },
            None => answer(socket, status).await,
        }
    });
    (port, task)
}

/// The `CONNECT` the proxy is asked, up to the blank line that ends it.
async fn asked(socket: &mut (impl tokio::io::AsyncRead + Unpin)) -> String {
    let mut asked = Vec::new();
    while !asked.ends_with(b"\r\n\r\n") {
        asked.push(socket.read_u8().await.unwrap());
    }
    String::from_utf8(asked).unwrap()
}

async fn answer(
    mut socket: impl tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin,
    status: &str,
) -> (String, Vec<u8>) {
    let asked = asked(&mut socket).await;
    let answer = format!("HTTP/1.1 {status}\r\n\r\n220 tunnelled\r\nx");
    socket.write_all(answer.as_bytes()).await.unwrap();
    socket.flush().await.unwrap();
    // Held open until the other side ends it, so its reads find the byte
    // that waits and not the end; then ended in turn.
    let mut sent = Vec::new();
    let _ = socket.read_to_end(&mut sent).await;
    let _ = socket.shutdown().await;
    (asked, sent)
}

/// The proxy `url` names, as a connection that carries HTTPS to a host
/// reaches it, and the TLS it is reached over: one that trusts `trusted`.
fn reached(url: &str, trusted: Option<&Made>) -> (Proxied, TlsConnector) {
    let policy = Policy {
        proxy: Proxy::At(SecretText::plain(url)),
        roots: trusted.map(|trusted| Roots {
            origin: "proxy.pem".to_owned(),
            pem: pem(&trusted.der),
        }),
        ..Policy::STANDARD.outward(Outward::InternalAllowed)
    };
    reached_under(&policy)
}

/// The proxy `policy` names, as [`reached`] reaches it.
fn reached_under(policy: &Policy) -> (Proxied, TlsConnector) {
    let proxies = Proxies::of(policy, |_| None).unwrap();
    let via = proxies
        .through(Carrying::Https, "service.example", 465)
        .unwrap()
        .clone();
    let tls = client(&Accepting::proxy_of(policy)).unwrap();
    (via, TlsConnector::from(Arc::new(tls)))
}

async fn greeting(link: &mut Link) -> Vec<u8> {
    let mut read = vec![0; 15];
    link.read_exact(&mut read).await.unwrap();
    read
}

#[tokio::test]
async fn a_proxy_in_the_clear_is_asked_for_the_target_alone_and_nothing_past_its_answer_is_read() {
    let (port, asked) = proxy("200 Connection established", None).await;
    let (via, tls) = reached(&format!("http://127.0.0.1:{port}"), None);
    let mut link = soon(via.tunnel(&tls, "192.0.2.7:465")).await.unwrap();
    assert!(format!("{link:?}").contains("secured_to_a_proxy: false"));
    assert_eq!(greeting(&mut link).await, b"220 tunnelled\r\n");
    assert!(link.waiting().await, "the byte that follows waits unread");
    let mut one = [0; 1];
    link.read_exact(&mut one).await.unwrap();
    assert_eq!(&one, b"x", "and stays where it was");
    assert!(!link.waiting().await, "and nothing waits after it");
    link.write_all(b".").await.unwrap();
    link.shutdown().await.unwrap();
    let (asked, sent) = soon(asked).await.unwrap();
    assert_eq!(
        asked,
        "CONNECT 192.0.2.7:465 HTTP/1.1\r\nHost: 192.0.2.7:465\r\n\r\n"
    );
    assert_eq!(sent, b".", "and then the link ended");
}

#[tokio::test]
async fn a_proxy_over_tls_is_told_who_asks_once_tls_is_up() {
    let shown = made("127.0.0.1");
    let (port, asked) = proxy("200 Connection established", Some(&shown)).await;
    let url = format!("https://ana:s3cret@127.0.0.1:{port}");
    let (via, tls) = reached(&url, Some(&shown));
    let mut link = soon(via.tunnel(&tls, "[2001:db8::7]:465")).await.unwrap();
    assert!(format!("{link:?}").contains("secured_to_a_proxy: true"));
    assert_eq!(greeting(&mut link).await, b"220 tunnelled\r\n");
    assert!(link.waiting().await, "the byte that follows is there");
    assert!(!link.waiting().await, "and nothing after it");
    link.write_all(b".").await.unwrap();
    link.shutdown().await.unwrap();
    let (asked, sent) = soon(asked).await.unwrap();
    assert_eq!(
        asked,
        "CONNECT [2001:db8::7]:465 HTTP/1.1\r\nHost: [2001:db8::7]:465\r\n\
         Proxy-Authorization: Basic YW5hOnMzY3JldA==\r\n\r\n"
    );
    assert_eq!(sent, b".", "and then the link ended");
    // The proxy ended it too, and its end is nothing that waits.
    assert!(!link.waiting().await, "the end was read as a byte");
}

/// A proxy reached in the clear is told who asks only where the policy
/// sends it so: [`Proxies`] gives one a credential there and nowhere else.
#[tokio::test]
async fn a_proxy_in_the_clear_is_told_who_asks_where_the_policy_sends_it_so() {
    let (port, asked) = proxy("200 Connection established", None).await;
    let url = format!("http://ana:s3cret@127.0.0.1:{port}");
    let policy = Policy {
        proxy: Proxy::At(SecretText::plain(url)),
        ..Policy::STANDARD.outward(Outward::InternalAllowed)
    };
    let (via, tls) = reached_under(&policy.proxy_credentials_in_the_clear());
    let mut link = soon(via.tunnel(&tls, "192.0.2.7:465")).await.unwrap();
    assert!(format!("{link:?}").contains("secured_to_a_proxy: false"));
    assert_eq!(greeting(&mut link).await, b"220 tunnelled\r\n");
    link.shutdown().await.unwrap();
    let (asked, _) = soon(asked).await.unwrap();
    assert_eq!(
        asked,
        "CONNECT 192.0.2.7:465 HTTP/1.1\r\nHost: 192.0.2.7:465\r\n\
         Proxy-Authorization: Basic YW5hOnMzY3JldA==\r\n\r\n"
    );
}

#[tokio::test]
async fn what_waits_to_go_over_tls_goes_when_the_link_is_flushed() {
    let shown = made("127.0.0.1");
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let accepting = acceptor(&shown);
    // The proxy reads nothing past the `CONNECT` until it is told how much
    // was written, then reads that much and says so.
    let told = Arc::new(AtomicUsize::new(0));
    let telling = Arc::clone(&told);
    let task = tokio::spawn(async move {
        let (socket, _) = listener.accept().await.unwrap();
        let mut secured = accepting.accept(socket).await.unwrap();
        asked(&mut secured).await;
        secured.write_all(b"HTTP/1.1 200 OK\r\n\r\n").await.unwrap();
        secured.flush().await.unwrap();
        while telling.load(Ordering::SeqCst) == 0 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        let mut written = vec![0; telling.load(Ordering::SeqCst)];
        secured.read_exact(&mut written).await.unwrap();
        secured.write_all(b"y").await.unwrap();
        secured.flush().await.unwrap();
    });
    let (via, tls) = reached(&format!("https://127.0.0.1:{port}"), Some(&shown));
    let mut link = soon(via.tunnel(&tls, "192.0.2.7:465")).await.unwrap();
    // Written until the socket takes no more and TLS holds back what is
    // left of it, the proxy reading none of it meanwhile.
    let chunk = [b'.'; 16 * 1024];
    let mut written = 0;
    while let Poll::Ready(taken) =
        poll_fn(|context| Poll::Ready(Pin::new(&mut link).poll_write(context, &chunk))).await
    {
        written += taken.unwrap();
    }
    told.store(written, Ordering::SeqCst);
    soon(link.flush()).await.unwrap();
    let mut said = [0; 1];
    soon(link.read_exact(&mut said)).await.unwrap();
    assert_eq!(&said, b"y");
    task.await.unwrap();
}

#[tokio::test]
async fn a_proxy_whose_certificate_is_not_trusted_is_told_nothing() {
    let shown = made("127.0.0.1");
    let (port, asked) = proxy("200 Connection established", Some(&shown)).await;
    let url = format!("https://ana:s3cret@127.0.0.1:{port}");
    let (via, tls) = reached(&url, None);
    let refused = via.tunnel(&tls, "192.0.2.7:465").await.unwrap_err();
    assert!(
        refused
            .to_string()
            .starts_with("TLS with the proxy could not be agreed"),
        "{refused}"
    );
    assert_eq!(unconnected(&refused), UnconnectedKind::Untrusted);
    assert_eq!(asked.await.unwrap().0, "");
}

#[test]
fn a_connection_not_made_says_why_by_any_of_its_causes() {
    let refused = || rustls::Error::InvalidCertificate(rustls::CertificateError::UnknownIssuer);
    let late = || io::Error::from(io::ErrorKind::TimedOut);
    let wrapped = |error| io::Error::other(Unagreed(io::Error::other(Unagreed(error))));
    for (error, why) in [
        (io::Error::other(refused()), UnconnectedKind::Untrusted),
        (
            wrapped(io::Error::new(io::ErrorKind::InvalidData, refused())),
            UnconnectedKind::Untrusted,
        ),
        (late(), UnconnectedKind::TimedOut),
        (wrapped(late()), UnconnectedKind::TimedOut),
        (
            io::Error::from(io::ErrorKind::ConnectionRefused),
            UnconnectedKind::Other,
        ),
        (
            io::Error::other(rustls::Error::NoCertificatesPresented),
            UnconnectedKind::Other,
        ),
        (wrapped(io::Error::other("no")), UnconnectedKind::Other),
    ] {
        assert_eq!(unconnected(&error), why, "{error}");
    }
    assert_eq!(unconnected(&refused()), UnconnectedKind::Untrusted);
}

#[tokio::test]
async fn a_tunnel_the_proxy_refuses_is_an_error_with_its_status() {
    let (port, _asked) = proxy("407 Proxy Authentication Required", None).await;
    let (via, tls) = reached(&format!("http://127.0.0.1:{port}"), None);
    let refused = soon(via.tunnel(&tls, "192.0.2.7:465")).await.unwrap_err();
    assert_eq!(
        refused.to_string(),
        "the proxy answered the tunnel with 407"
    );
}

#[tokio::test]
async fn tls_is_asked_of_a_name_or_an_address_alone() {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let socket = TcpStream::connect((Ipv4Addr::LOCALHOST, port))
        .await
        .unwrap();
    let (_, tls) = reached("http://127.0.0.1:1", None);
    let refused = secure(&tls, "a b", Link::from(socket)).await.unwrap_err();
    assert_eq!(refused.kind(), io::ErrorKind::InvalidInput);
}
