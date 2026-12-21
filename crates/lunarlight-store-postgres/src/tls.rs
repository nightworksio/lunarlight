//! TLS for the connection, by rustls.

use std::future::Future;
use std::io;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};

use lunarlight_native::{Accepting, Roots, TlsError};
use lunarlight_store::StoreError;
use rustls::pki_types::{InvalidDnsNameError, ServerName};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio_postgres::tls::{ChannelBinding, MakeTlsConnect, TlsConnect, TlsStream};
use tokio_rustls::TlsConnector;

/// Makes the TLS of each connection.
#[derive(Clone)]
pub(crate) struct Tls(TlsConnector);

impl Tls {
    /// TLS to a server whose certificate Mozilla's authorities signed, or those in
    /// the PEM text `roots`, as `lunarlight-native` makes it for every native
    /// adapter.
    pub(crate) fn trusting(roots: Option<&str>) -> Result<Self, StoreError> {
        let accepting = Accepting {
            roots: roots.map(|pem| Roots {
                origin: "the options",
                pem,
            }),
            ..Accepting::PUBLIC
        };
        let config = lunarlight_native::client(&accepting).map_err(unmade)?;
        Ok(Self(TlsConnector::from(Arc::new(config))))
    }
}

/// Why no TLS could be made, as a store says it: the roots are the options'
/// own, so they are named as the options name them.
fn unmade(error: TlsError) -> StoreError {
    match error {
        TlsError::Roots { reason, .. } => StoreError::refused(format_args!(
            "the certificate authorities cannot be read: {reason}"
        )),
        other => StoreError::refused(other),
    }
}

impl<S: AsyncRead + AsyncWrite + Unpin + Send + 'static> MakeTlsConnect<S> for Tls {
    type Stream = Encrypted<S>;
    type TlsConnect = Handshake;
    type Error = InvalidDnsNameError;

    fn make_tls_connect(&mut self, host: &str) -> Result<Handshake, InvalidDnsNameError> {
        Ok(Handshake {
            connector: self.0.clone(),
            host: ServerName::try_from(host.to_owned())?,
        })
    }
}

/// The handshake with one host.
pub(crate) struct Handshake {
    connector: TlsConnector,
    host: ServerName<'static>,
}

impl<S: AsyncRead + AsyncWrite + Unpin + Send + 'static> TlsConnect<S> for Handshake {
    type Stream = Encrypted<S>;
    type Error = io::Error;
    type Future = Pin<Box<dyn Future<Output = io::Result<Encrypted<S>>> + Send>>;

    fn connect(self, stream: S) -> Self::Future {
        Box::pin(async move {
            let encrypted = self.connector.connect(self.host, stream).await;
            encrypted.map(Encrypted)
        })
    }
}

/// An encrypted connection. The driver asks one thing more of a stream than tokio's
/// TLS answers, so it is this one's own.
pub(crate) struct Encrypted<S>(tokio_rustls::client::TlsStream<S>);

/// The certificate is checked against its authority and its host, so a password is
/// already sent to nobody in between, and no binding to the channel is offered.
impl<S: AsyncRead + AsyncWrite + Unpin> TlsStream for Encrypted<S> {
    fn channel_binding(&self) -> ChannelBinding {
        ChannelBinding::none()
    }
}

impl<S: AsyncRead + AsyncWrite + Unpin> AsyncRead for Encrypted<S> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
        buffer: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        Pin::new(&mut self.0).poll_read(context, buffer)
    }
}

impl<S: AsyncRead + AsyncWrite + Unpin> AsyncWrite for Encrypted<S> {
    fn poll_write(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
        buffer: &[u8],
    ) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.0).poll_write(context, buffer)
    }

    fn poll_flush(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.0).poll_flush(context)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.0).poll_shutdown(context)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use lunarlight_store::FailedKind;
    use rustls::pki_types::PrivatePkcs8KeyDer;
    use rustls::{ClientConfig, RootCertStore, ServerConfig};
    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _, DuplexStream};
    use tokio_rustls::TlsAcceptor;

    use super::*;

    /// A connection beneath TLS that counts how often it is flushed and
    /// shut down.
    struct Counted {
        inner: DuplexStream,
        flushed: Arc<AtomicUsize>,
        shut: Arc<AtomicUsize>,
    }

    impl AsyncRead for Counted {
        fn poll_read(
            mut self: Pin<&mut Self>,
            context: &mut Context<'_>,
            buffer: &mut ReadBuf<'_>,
        ) -> Poll<io::Result<()>> {
            Pin::new(&mut self.inner).poll_read(context, buffer)
        }
    }

    impl AsyncWrite for Counted {
        fn poll_write(
            mut self: Pin<&mut Self>,
            context: &mut Context<'_>,
            buffer: &[u8],
        ) -> Poll<io::Result<usize>> {
            Pin::new(&mut self.inner).poll_write(context, buffer)
        }

        fn poll_flush(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<io::Result<()>> {
            self.flushed.fetch_add(1, Ordering::SeqCst);
            Pin::new(&mut self.inner).poll_flush(context)
        }

        fn poll_shutdown(
            mut self: Pin<&mut Self>,
            context: &mut Context<'_>,
        ) -> Poll<io::Result<()>> {
            self.shut.fetch_add(1, Ordering::SeqCst);
            Pin::new(&mut self.inner).poll_shutdown(context)
        }
    }

    #[tokio::test]
    async fn a_flush_and_a_shutdown_of_the_encrypted_connection_reach_the_one_beneath() {
        let made = rcgen::generate_simple_self_signed(vec!["localhost".to_owned()]).unwrap();
        let key = PrivatePkcs8KeyDer::from(made.signing_key.serialize_der());
        let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
        let served = ServerConfig::builder_with_provider(Arc::clone(&provider))
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(vec![made.cert.der().clone()], key.into())
            .unwrap();
        let mut roots = RootCertStore::empty();
        roots.add(made.cert.der().clone()).unwrap();
        let client = ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_root_certificates(roots)
            .with_no_client_auth();
        let handshake = Handshake {
            connector: TlsConnector::from(Arc::new(client)),
            host: ServerName::try_from("localhost").unwrap(),
        };
        let (near, far) = tokio::io::duplex(1 << 16);
        let flushed = Arc::new(AtomicUsize::new(0));
        let shut = Arc::new(AtomicUsize::new(0));
        let counted = Counted {
            inner: near,
            flushed: Arc::clone(&flushed),
            shut: Arc::clone(&shut),
        };
        let acceptor = TlsAcceptor::from(Arc::new(served));
        let (encrypted, accepted) = tokio::join!(handshake.connect(counted), acceptor.accept(far));
        let (mut encrypted, mut accepted) = (encrypted.unwrap(), accepted.unwrap());
        encrypted.write_all(b"hello").await.unwrap();
        let before = flushed.load(Ordering::SeqCst);
        encrypted.flush().await.unwrap();
        assert!(flushed.load(Ordering::SeqCst) > before);
        let mut heard = [0; 5];
        accepted.read_exact(&mut heard).await.unwrap();
        assert_eq!(&heard, b"hello");
        encrypted.shutdown().await.unwrap();
        assert!(shut.load(Ordering::SeqCst) > 0);
        let mut rest = Vec::new();
        accepted.read_to_end(&mut rest).await.unwrap();
        assert_eq!(rest, b"");
    }

    #[test]
    fn tls_that_cannot_be_made_is_refused_in_the_store_s_words() {
        let reason = "it is empty".to_owned();
        let roots = unmade(TlsError::Roots {
            origin: "the options".to_owned(),
            reason: reason.clone(),
        });
        assert_eq!(roots.failed(), FailedKind::Refused);
        assert_eq!(
            roots.reason(),
            "the certificate authorities cannot be read: it is empty"
        );
        let other = unmade(TlsError::Unmade { reason });
        assert_eq!(other.failed(), FailedKind::Refused);
        assert_eq!(other.reason(), "TLS could not be set up: it is empty");
    }
}
