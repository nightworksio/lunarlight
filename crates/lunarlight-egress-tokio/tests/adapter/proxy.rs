//! A proxy reached over TLS: its certificate checked as any host's is, who
//! asks told it only once it is secured, and the tunnel's own TLS inside.

use std::net::{IpAddr, Ipv4Addr};

use lunarlight_egress::{Policy, Proxy};
use lunarlight_egress_tokio::Native;
use lunarlight_http::UnansweredKind;
use lunarlight_secret::SecretText;
use lunarlight_socket::{Dial, Dialer as _, Stream as _};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;
use tokio_rustls::TlsAcceptor;

use crate::peer::{HOST, served};

/// What the host behind the proxy does once the tunnel is open.
#[derive(Clone, Copy)]
enum Host {
    /// TLS at once, then a greeting.
    Secured,
    /// A greeting in the clear, then TLS when it is begun, then a word over
    /// it.
    Upgraded,
    /// A greeting in the clear and, unasked, more after it.
    Ahead,
}

/// A proxy on loopback reached over TLS with `acceptor`'s certificate,
/// which answers one `CONNECT` and is then the host it tunnels to, as
/// `host` says. What it was asked, read over its TLS, is answered.
async fn secured_proxy(acceptor: TlsAcceptor, host: Host) -> (u16, JoinHandle<String>) {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let task = tokio::spawn(async move {
        let (socket, _) = listener.accept().await.unwrap();
        let Ok(mut outer) = acceptor.accept(socket).await else {
            return String::new();
        };
        let mut asked = Vec::new();
        while !asked.ends_with(b"\r\n\r\n") {
            asked.push(outer.read_u8().await.unwrap());
        }
        outer
            .write_all(b"HTTP/1.1 200 Connection established\r\n\r\n")
            .await
            .unwrap();
        outer.flush().await.unwrap();
        let mut rest = Vec::new();
        match host {
            Host::Secured => {
                let mut inner = acceptor.accept(outer).await.unwrap();
                inner.write_all(b"220 secured\r\n").await.unwrap();
                inner.flush().await.unwrap();
                let _ = inner.read_to_end(&mut rest).await;
            }
            Host::Upgraded => {
                outer.write_all(b"220 ready\r\n").await.unwrap();
                outer.flush().await.unwrap();
                let mut inner = acceptor.accept(outer).await.unwrap();
                inner.write_all(b"250 over tls\r\n").await.unwrap();
                inner.flush().await.unwrap();
                let _ = inner.read_to_end(&mut rest).await;
            }
            Host::Ahead => {
                outer.write_all(b"220 ready\r\nahead").await.unwrap();
                outer.flush().await.unwrap();
                let _ = outer.read_to_end(&mut rest).await;
            }
        }
        String::from_utf8(asked).unwrap()
    });
    (port, task)
}

/// The served policy, its proxy the one on `port`, which is told who asks.
fn through(policy: Policy, port: u16) -> Policy {
    let url = format!("https://mail%2Bbox:s%40cret@127.0.0.1:{port}");
    Policy {
        proxy: Proxy::At(SecretText::plain(url)),
        ..policy
    }
}

/// A dial to [`HOST`], held to an address on the internet the proxy is
/// asked for.
fn held(dial: Dial) -> Dial {
    let mut dial = dial;
    dial.addresses = Some(vec![IpAddr::V4(Ipv4Addr::new(192, 0, 2, 7))]);
    dial
}

async fn read_exactly(
    stream: &mut (dyn lunarlight_socket::DynStream + '_),
    count: usize,
) -> Vec<u8> {
    let mut read = vec![0; count];
    let mut done = 0;
    while done < count {
        let more = lunarlight_socket::Stream::read(stream, &mut read[done..])
            .await
            .unwrap();
        assert!(more > 0, "the connection ended early");
        done += more;
    }
    read
}

#[tokio::test]
async fn a_proxy_over_tls_is_told_who_asks_and_tunnels_tls_of_its_own() {
    let served = served();
    let (port, asked) = secured_proxy(served.acceptor.clone(), Host::Secured).await;
    let native = Native::new(&through(served.policy.clone(), port)).unwrap();
    let mut stream = native
        .dial(held(Dial::tls(HOST, 465).unwrap()))
        .await
        .unwrap();
    assert!(stream.secured());
    assert_eq!(read_exactly(&mut *stream, 13).await, b"220 secured\r\n");
    stream.close().await;
    assert_eq!(
        asked.await.unwrap(),
        "CONNECT 192.0.2.7:465 HTTP/1.1\r\nHost: 192.0.2.7:465\r\n\
         Proxy-Authorization: Basic bWFpbCtib3g6c0BjcmV0\r\n\r\n",
        "who asks is read over the proxy's TLS"
    );
}

#[tokio::test]
async fn a_stream_through_a_proxy_over_tls_turns_to_tls_in_place() {
    let served = served();
    let (port, _asked) = secured_proxy(served.acceptor.clone(), Host::Upgraded).await;
    let native = Native::new(&through(served.policy.clone(), port)).unwrap();
    let mut stream = native
        .dial(held(Dial::plain(HOST, 587).unwrap()))
        .await
        .unwrap();
    assert_eq!(read_exactly(&mut *stream, 11).await, b"220 ready\r\n");
    assert!(!stream.secured());
    stream.start_tls().await.unwrap();
    assert!(stream.secured());
    assert_eq!(read_exactly(&mut *stream, 14).await, b"250 over tls\r\n");
    stream.close().await;
}

#[tokio::test]
async fn bytes_sent_ahead_through_a_proxy_over_tls_stop_tls_from_beginning() {
    let served = served();
    let (port, _asked) = secured_proxy(served.acceptor.clone(), Host::Ahead).await;
    let native = Native::new(&through(served.policy.clone(), port)).unwrap();
    let mut stream = native
        .dial(held(Dial::plain(HOST, 587).unwrap()))
        .await
        .unwrap();
    assert_eq!(read_exactly(&mut *stream, 11).await, b"220 ready\r\n");
    // Let what was sent ahead arrive.
    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    let refused = stream.start_tls().await.err().unwrap();
    assert!(
        refused
            .to_string()
            .contains("more was received than was read"),
        "{refused}"
    );
}

#[tokio::test]
async fn a_proxy_whose_certificate_is_not_trusted_is_told_nothing() {
    let elsewhere = served();
    let (port, asked) = secured_proxy(elsewhere.acceptor.clone(), Host::Secured).await;
    let native = Native::new(&through(served().policy, port)).unwrap();
    let refused = native
        .dial(held(Dial::tls(HOST, 465).unwrap()))
        .await
        .err()
        .unwrap();
    assert_eq!(refused.unanswered(), UnansweredKind::Unconnected);
    assert!(
        refused.to_string().contains("TLS with the proxy"),
        "{refused}"
    );
    assert!(!refused.to_string().contains("cret"), "{refused}");
    assert_eq!(asked.await.unwrap(), "", "nothing was asked of it");
}
