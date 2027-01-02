//! A proxy reached over TLS: its certificate checked against the policy's
//! roots and never the host's pins, shown none of the host's identity, who
//! asks told it only once it is secured, and the tunnel's own TLS inside.

use std::net::{IpAddr, Ipv4Addr};
use std::sync::Arc;

use lunarlight_egress::{Identity, Policy, Proxy, Roots};
use lunarlight_egress_tokio::TokioDialer;
use lunarlight_http::UnconnectedKind;
use lunarlight_secret::{Secret, SecretText};
use lunarlight_socket::{Dial, Dialer as _, Stream as _};
use rustls::RootCertStore;
use rustls::ServerConfig;
use rustls::pki_types::pem::PemObject as _;
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use rustls::server::WebPkiClientVerifier;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;
use tokio_rustls::TlsAcceptor;

use crate::peer::{HOST, pem, served};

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

/// What a proxy was told: what it was asked, read over its TLS, and
/// whether a certificate was shown to it.
struct Told {
    asked: String,
    shown: bool,
}

/// A proxy on loopback reached over TLS with `proxy`'s certificate, which
/// answers one `CONNECT` and is then the host it tunnels to, over TLS with
/// `acceptor`'s certificate, as `host` says. What it was told is answered.
async fn secured_proxy(
    proxy: TlsAcceptor,
    acceptor: TlsAcceptor,
    host: Host,
) -> (u16, JoinHandle<Told>) {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let task = tokio::spawn(async move {
        let (socket, _) = listener.accept().await.unwrap();
        let Ok(mut outer) = proxy.accept(socket).await else {
            return Told {
                asked: String::new(),
                shown: false,
            };
        };
        let shown = outer.get_ref().1.peer_certificates().is_some();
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
        Told {
            asked: String::from_utf8(asked).unwrap(),
            shown,
        }
    });
    (port, task)
}

/// The served policy, its proxy the one on `port`, which is told who asks
/// and whose certificate is the root in `pem`.
fn through(policy: Policy, port: u16, pem: &str) -> Policy {
    let url = format!("https://mail%2Bbox:s%40cret@127.0.0.1:{port}");
    Policy {
        proxy: Proxy::At(SecretText::plain(url)),
        roots: Some(Roots {
            origin: "proxy.pem".to_owned(),
            pem: pem.to_owned(),
        }),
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
    let (port, told) = secured_proxy(
        served.acceptor.clone(),
        served.acceptor.clone(),
        Host::Secured,
    )
    .await;
    let native = TokioDialer::new(&through(served.policy.clone(), port, &served.pem)).unwrap();
    let mut stream = native
        .dial(held(Dial::tls(HOST, 465).unwrap()))
        .await
        .unwrap();
    assert!(stream.secured());
    assert_eq!(read_exactly(&mut *stream, 13).await, b"220 secured\r\n");
    stream.close().await;
    assert_eq!(
        told.await.unwrap().asked,
        "CONNECT 192.0.2.7:465 HTTP/1.1\r\nHost: 192.0.2.7:465\r\n\
         Proxy-Authorization: Basic bWFpbCtib3g6c0BjcmV0\r\n\r\n",
        "who asks is read over the proxy's TLS"
    );
}

#[tokio::test]
async fn a_stream_through_a_proxy_over_tls_turns_to_tls_in_place() {
    let served = served();
    let (port, _told) = secured_proxy(
        served.acceptor.clone(),
        served.acceptor.clone(),
        Host::Upgraded,
    )
    .await;
    let native = TokioDialer::new(&through(served.policy.clone(), port, &served.pem)).unwrap();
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
    let (port, _told) = secured_proxy(
        served.acceptor.clone(),
        served.acceptor.clone(),
        Host::Ahead,
    )
    .await;
    let native = TokioDialer::new(&through(served.policy.clone(), port, &served.pem)).unwrap();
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
    let (port, told) = secured_proxy(
        elsewhere.acceptor.clone(),
        elsewhere.acceptor.clone(),
        Host::Secured,
    )
    .await;
    let host = served();
    let native = TokioDialer::new(&through(host.policy, port, &host.pem)).unwrap();
    let refused = native
        .dial(held(Dial::tls(HOST, 465).unwrap()))
        .await
        .err()
        .unwrap();
    assert_eq!(refused.unconnected(), Some(UnconnectedKind::Untrusted));
    assert!(
        refused.to_string().contains("TLS with the proxy"),
        "{refused}"
    );
    assert!(!refused.to_string().contains("cret"), "{refused}");
    assert_eq!(told.await.unwrap().asked, "", "nothing was asked of it");
}

/// A pin is the host's certificate, which no proxy shows: a proxy whose
/// certificate the roots trust is reached, and the host behind it is
/// still held to its pin.
#[tokio::test]
async fn a_proxy_is_checked_against_the_policy_s_roots_and_never_the_host_s_pins() {
    let host = served();
    let proxy = served();
    let (port, told) =
        secured_proxy(proxy.acceptor.clone(), host.acceptor.clone(), Host::Secured).await;
    let native = TokioDialer::new(&through(host.policy.clone(), port, &proxy.pem)).unwrap();
    let mut stream = native
        .dial(held(Dial::tls(HOST, 465).unwrap()))
        .await
        .unwrap();
    assert_eq!(read_exactly(&mut *stream, 13).await, b"220 secured\r\n");
    stream.close().await;
    assert!(
        told.await
            .unwrap()
            .asked
            .starts_with("CONNECT 192.0.2.7:465")
    );

    let elsewhere = served();
    let (port, _told) = secured_proxy(
        proxy.acceptor.clone(),
        elsewhere.acceptor.clone(),
        Host::Secured,
    )
    .await;
    let native = TokioDialer::new(&through(host.policy, port, &proxy.pem)).unwrap();
    let refused = native
        .dial(held(Dial::tls(HOST, 465).unwrap()))
        .await
        .err()
        .unwrap();
    assert_eq!(
        refused.unconnected(),
        Some(UnconnectedKind::Untrusted),
        "a host behind the proxy that is not pinned is refused"
    );
}

/// The identity says who connects to the host: a proxy that asks who
/// connects is shown none.
#[tokio::test]
async fn a_proxy_is_shown_none_of_the_host_s_identity() {
    let served = served();
    let client = rcgen::generate_simple_self_signed(["client.example".to_owned()]).unwrap();
    let chain = pem("CERTIFICATE", client.cert.der());
    let key = pem("PRIVATE KEY", &client.signing_key.serialize_der());
    let identity = Identity::new(chain.clone(), Secret::new(key));
    let (asks, root) = asking(&chain);
    let (port, told) = secured_proxy(asks, served.acceptor.clone(), Host::Secured).await;
    // Trusted by its roots and pinning nothing, so the host's TLS and
    // the proxy's would be the same but for the identity.
    let policy = Policy {
        identity: Some(identity),
        pins: None,
        ..through(
            served.policy.clone(),
            port,
            &format!("{root}{}", served.pem),
        )
    };
    let native = TokioDialer::new(&policy).unwrap();
    let mut stream = native
        .dial(held(Dial::tls(HOST, 465).unwrap()))
        .await
        .unwrap();
    assert_eq!(read_exactly(&mut *stream, 13).await, b"220 secured\r\n");
    stream.close().await;
    let told = told.await.unwrap();
    assert!(
        told.asked.starts_with("CONNECT 192.0.2.7:465"),
        "{}",
        told.asked
    );
    assert!(!told.shown, "the proxy was shown the host's identity");
}

/// A proxy's TLS, which asks who connects and takes the certificate in
/// `client` where it is shown, and no certificate where none is; and its
/// own certificate, in PEM, for a policy that trusts it as a root.
fn asking(client: &str) -> (TlsAcceptor, String) {
    let made = rcgen::generate_simple_self_signed(["127.0.0.1".to_owned()]).unwrap();
    let root = pem("CERTIFICATE", made.cert.der());
    let der: CertificateDer<'static> = made.cert.der().clone();
    let key: PrivateKeyDer<'static> =
        PrivatePkcs8KeyDer::from(made.signing_key.serialize_der()).into();
    let mut trusted = RootCertStore::empty();
    trusted
        .add(CertificateDer::from_pem_slice(client.as_bytes()).unwrap())
        .unwrap();
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let verifier = WebPkiClientVerifier::builder_with_provider(Arc::new(trusted), provider.clone())
        .allow_unauthenticated()
        .build()
        .unwrap();
    let config = ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_client_cert_verifier(verifier)
        .with_single_cert(vec![der], key)
        .unwrap();
    (TlsAcceptor::from(Arc::new(config)), root)
}
