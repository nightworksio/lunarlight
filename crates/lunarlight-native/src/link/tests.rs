use std::net::Ipv4Addr;
use std::sync::Arc;

use lunarlight_egress::{Policy, Proxy, Roots};
use lunarlight_secret::SecretText;
use rustls::ServerConfig;
use rustls::pki_types::PrivatePkcs8KeyDer;
use tokio::io::AsyncReadExt as _;
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinHandle;
use tokio_rustls::TlsAcceptor;

use super::*;
use crate::testing::{Made, made, pem};
use crate::{Accepting, Carrying, Proxies, client};

/// A proxy on loopback, reached over TLS with `shown`'s certificate where
/// there is one, which answers one `CONNECT` with `status` and is then the
/// host it tunnels to: it greets, as a mail server does, and says one byte
/// more. What it was asked is answered.
async fn proxy(status: &'static str, shown: Option<&Made>) -> (u16, JoinHandle<String>) {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let acceptor = shown.map(|shown| {
        let key = PrivatePkcs8KeyDer::from(shown.key.clone()).into();
        let config = ServerConfig::builder()
            .with_no_client_auth()
            .with_single_cert(vec![shown.der.clone()], key)
            .unwrap();
        TlsAcceptor::from(Arc::new(config))
    });
    let task = tokio::spawn(async move {
        let (socket, _) = listener.accept().await.unwrap();
        match acceptor {
            Some(acceptor) => match acceptor.accept(socket).await {
                Ok(secured) => answer(secured, status).await,
                Err(_) => String::new(),
            },
            None => answer(socket, status).await,
        }
    });
    (port, task)
}

async fn answer(
    mut socket: impl tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin,
    status: &str,
) -> String {
    let mut asked = Vec::new();
    while !asked.ends_with(b"\r\n\r\n") {
        asked.push(socket.read_u8().await.unwrap());
    }
    let answer = format!("HTTP/1.1 {status}\r\n\r\n220 tunnelled\r\nx");
    socket.write_all(answer.as_bytes()).await.unwrap();
    socket.flush().await.unwrap();
    // Held open until the other side is done, so its last read finds the
    // byte that waits and not the end.
    let _ = socket.read_u8().await;
    String::from_utf8(asked).unwrap()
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
        ..Policy::STANDARD.internal_allowed()
    };
    let proxies = Proxies::of(&policy, |_| None).unwrap();
    let via = proxies
        .through(Carrying::Https, "service.example", 465)
        .unwrap()
        .clone();
    let tls = client(&Accepting::proxy_of(&policy)).unwrap();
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
    let mut link = via.tunnel(&tls, "192.0.2.7:465").await.unwrap();
    assert!(format!("{link:?}").contains("secured_to_a_proxy: false"));
    assert_eq!(greeting(&mut link).await, b"220 tunnelled\r\n");
    assert!(link.waiting().await, "the byte that follows waits unread");
    let mut one = [0; 1];
    link.read_exact(&mut one).await.unwrap();
    assert_eq!(&one, b"x", "and stays where it was");
    link.write_all(b".").await.unwrap();
    link.shutdown().await.unwrap();
    assert_eq!(
        asked.await.unwrap(),
        "CONNECT 192.0.2.7:465 HTTP/1.1\r\nHost: 192.0.2.7:465\r\n\r\n"
    );
}

#[tokio::test]
async fn a_proxy_over_tls_is_told_who_asks_once_tls_is_up() {
    let shown = made("127.0.0.1");
    let (port, asked) = proxy("200 Connection established", Some(&shown)).await;
    let url = format!("https://ana:s3cret@127.0.0.1:{port}");
    let (via, tls) = reached(&url, Some(&shown));
    let mut link = via.tunnel(&tls, "[2001:db8::7]:465").await.unwrap();
    assert!(format!("{link:?}").contains("secured_to_a_proxy: true"));
    assert_eq!(greeting(&mut link).await, b"220 tunnelled\r\n");
    assert!(link.waiting().await, "the byte that follows is there");
    link.write_all(b".").await.unwrap();
    link.flush().await.unwrap();
    assert_eq!(
        asked.await.unwrap(),
        "CONNECT [2001:db8::7]:465 HTTP/1.1\r\nHost: [2001:db8::7]:465\r\n\
         Proxy-Authorization: Basic YW5hOnMzY3JldA==\r\n\r\n"
    );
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
    assert_eq!(asked.await.unwrap(), "");
}

#[tokio::test]
async fn a_tunnel_the_proxy_refuses_is_an_error_with_its_status() {
    let (port, _asked) = proxy("407 Proxy Authentication Required", None).await;
    let (via, tls) = reached(&format!("http://127.0.0.1:{port}"), None);
    let refused = via.tunnel(&tls, "192.0.2.7:465").await.unwrap_err();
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
