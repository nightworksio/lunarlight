use std::future::poll_fn;
use std::net::Ipv4Addr;
use std::sync::Arc;
use std::time::Duration;

use rustls::pki_types::{PrivateKeyDer, PrivatePkcs8KeyDer};
use rustls::{ClientConfig, RootCertStore, ServerConfig};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::{TcpListener, TcpStream};
use tokio::time::timeout;
use tokio_rustls::{TlsAcceptor, TlsConnector};

use super::*;

/// How long the other end is waited for: a flush that is never done fails
/// the test within it rather than holding it for ever.
const WITHIN: Duration = Duration::from_secs(10);

/// A wire over TLS, and the server at its other end.
async fn secured() -> (Wire, tokio_rustls::server::TlsStream<TcpStream>) {
    let made = rcgen::generate_simple_self_signed(vec!["localhost".to_owned()]).unwrap();
    let key: PrivateKeyDer<'static> =
        PrivatePkcs8KeyDer::from(made.signing_key.serialize_der()).into();
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let served = ServerConfig::builder_with_provider(Arc::clone(&provider))
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![made.cert.der().clone()], key)
        .unwrap();
    let mut roots = RootCertStore::empty();
    roots.add(made.cert.der().clone()).unwrap();
    let asking = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_root_certificates(roots)
        .with_no_client_auth();
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let socket = TcpStream::connect(listener.local_addr().unwrap()).await;
    let (accepted, _) = listener.accept().await.unwrap();
    let connector = TlsConnector::from(Arc::new(asking));
    let acceptor = TlsAcceptor::from(Arc::new(served));
    let (near, far) = tokio::join!(
        lunarlight_native::secure(&connector, "localhost", Link::from(socket.unwrap())),
        acceptor.accept(accepted),
    );
    (Wire::Tls(Box::new(near.unwrap())), far.unwrap())
}

/// TLS takes bytes the socket under it has no room for and holds them, so a
/// write is done before they are sent. The flush is what waits for them:
/// one that did not would leave the end of what was written unsent.
#[tokio::test]
async fn a_flush_waits_until_what_tls_holds_is_sent() {
    let (mut wire, mut far) = secured().await;
    let chunk = [7; 4096];
    // Nothing is read at the other end, so the socket fills, then TLS's own
    // buffer, and then a write waits. The flush is asked for in the same
    // poll, so no room is made in between.
    let (written, flushed) = poll_fn(|context| {
        let mut written = 0_usize;
        while let Poll::Ready(taken) = Pin::new(&mut wire).poll_write(context, &chunk) {
            written = written.saturating_add(taken.unwrap());
        }
        let flushed = Pin::new(&mut wire).poll_flush(context);
        Poll::Ready((written, flushed.is_ready()))
    })
    .await;
    assert!(!flushed, "a flush was done with bytes still held");

    let mut heard = vec![0; written];
    let both = async { tokio::join!(wire.flush(), far.read_exact(&mut heard)) };
    let (flushed, read) = timeout(WITHIN, both).await.unwrap();
    flushed.unwrap();
    read.unwrap();
    assert!(heard.iter().all(|byte| *byte == 7));
}
