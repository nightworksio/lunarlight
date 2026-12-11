//! A server on loopback that answers each connection with the next scripted
//! answer, over TCP or TLS, and keeps each request it read. Nothing here
//! leaves the machine.

use std::sync::Arc;

use lunarlight_http::{Method, Request};
use lunarlight_secret::{Secret, SecretText};
use rustls::crypto::aws_lc_rs;
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use rustls::server::{ClientHello, ResolvesServerCert, WebPkiClientVerifier};
use rustls::sign::CertifiedKey;
use rustls::{RootCertStore, ServerConfig, SupportedProtocolVersion};
use tokio::io::{AsyncRead, AsyncReadExt as _, AsyncWrite, AsyncWriteExt as _};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;
use tokio_rustls::TlsAcceptor;

pub(crate) fn get(url: &str) -> Request {
    Request::new(Method::Get, SecretText::plain(url))
}

/// An answer whose length is said, over a connection that ends with it.
pub(crate) fn answer(status: &str, headers: &str, body: &str) -> String {
    let length = body.len();
    format!(
        "HTTP/1.1 {status}\r\nConnection: close\r\nContent-Length: {length}\r\n{headers}\r\n{body}"
    )
}

/// Reads one request from `stream` and gives `answer`. A client that hangs up
/// first, as one refusing a long body does, ends this connection alone.
pub(crate) async fn served(
    mut stream: impl AsyncRead + AsyncWrite + Unpin,
    answer: &str,
) -> String {
    let mut seen = Vec::new();
    while !whole(&seen) {
        let read = stream.read_buf(&mut seen).await.unwrap();
        assert_ne!(read, 0, "a client sends a whole request");
    }
    let _ = stream.write_all(answer.as_bytes()).await;
    let _ = stream.shutdown().await;
    String::from_utf8(seen).unwrap()
}

/// Whether `seen` holds the head of a request and as much body as it says.
fn whole(seen: &[u8]) -> bool {
    let text = String::from_utf8_lossy(seen);
    text.split_once("\r\n\r\n").is_some_and(|(head, body)| {
        let length = head
            .lines()
            .find_map(|line| line.strip_prefix("content-length: "))
            .map_or(0, |length| length.parse().unwrap());
        body.len() >= length
    })
}

/// The port of a server giving `answers`, and what it was asked.
pub(crate) async fn serve(answers: Vec<String>) -> (u16, JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = tokio::spawn(async move {
        let mut asked = Vec::new();
        for answer in answers {
            let (stream, _) = listener.accept().await.unwrap();
            asked.push(served(stream, &answer).await);
        }
        asked
    });
    (port, server)
}

/// A certificate for `service.example` made for one test, and its key.
pub(crate) struct Made {
    pub(crate) der: CertificateDer<'static>,
    key: PrivateKeyDer<'static>,
}

pub(crate) fn certificate() -> Made {
    certificate_for("service.example")
}

/// A certificate for `name`, an address or a name, and its key.
pub(crate) fn certificate_for(name: &str) -> Made {
    let made = rcgen::generate_simple_self_signed([name.to_owned()]).unwrap();
    Made {
        der: made.cert.der().clone(),
        key: PrivatePkcs8KeyDer::from(made.signing_key.serialize_der()).into(),
    }
}

impl Made {
    /// The certificate in PEM, for a policy's roots or its identity.
    pub(crate) fn pem(&self) -> String {
        lunarlight_crypto::pem::armour("CERTIFICATE", &self.der).unwrap()
    }

    /// The key in PEM, for a policy's identity.
    pub(crate) fn key_pem(&self) -> Secret<String> {
        let der = Secret::new(self.key.secret_der().to_vec());
        lunarlight_crypto::PrivateKey::from_pkcs8(der)
            .unwrap()
            .to_pem()
    }

    /// TLS that presents this certificate and, where `asking` says so,
    /// asks who connects, taking `asking`'s certificate or none.
    pub(crate) fn acceptor(&self, asking: Option<&Self>) -> TlsAcceptor {
        let provider = Arc::new(aws_lc_rs::default_provider());
        let builder = ServerConfig::builder_with_provider(Arc::clone(&provider))
            .with_safe_default_protocol_versions()
            .unwrap();
        let builder = match asking {
            Some(asking) => {
                let mut trusted = RootCertStore::empty();
                trusted.add(asking.der.clone()).unwrap();
                let verifier =
                    WebPkiClientVerifier::builder_with_provider(Arc::new(trusted), provider)
                        .allow_unauthenticated()
                        .build()
                        .unwrap();
                builder.with_client_cert_verifier(verifier)
            }
            None => builder.with_no_client_auth(),
        };
        let config = builder
            .with_single_cert(vec![self.der.clone()], self.key.clone_key())
            .unwrap();
        TlsAcceptor::from(Arc::new(config))
    }
}

/// A server's certificate, presented with whatever key it was given.
#[derive(Debug)]
struct Presented(Arc<CertifiedKey>);

impl ResolvesServerCert for Presented {
    fn resolve(&self, _: ClientHello<'_>) -> Option<Arc<CertifiedKey>> {
        Some(Arc::clone(&self.0))
    }
}

/// The port of a server that presents the certificate of `shown`, signs with
/// the key of `signing`, speaks `version` and answers every request it is
/// able to read.
pub(crate) async fn serve_tls(
    shown: &Made,
    signing: &Made,
    version: &'static SupportedProtocolVersion,
) -> u16 {
    let provider = aws_lc_rs::default_provider();
    let key = provider
        .key_provider
        .load_private_key(signing.key.clone_key());
    let presented = CertifiedKey::new(vec![shown.der.clone()], key.unwrap());
    let config = ServerConfig::builder_with_provider(Arc::new(provider))
        .with_protocol_versions(&[version])
        .unwrap()
        .with_no_client_auth()
        .with_cert_resolver(Arc::new(Presented(Arc::new(presented))));
    let acceptor = TlsAcceptor::from(Arc::new(config));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        loop {
            let (stream, _) = listener.accept().await.unwrap();
            if let Ok(stream) = acceptor.accept(stream).await {
                served(stream, &answer("200 OK", "", "over tls")).await;
            }
        }
    });
    port
}
