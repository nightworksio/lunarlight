//! TLS a native process ends itself: the certificate it shows, read again as
//! it is renewed, and the one it asks its clients for.

use std::fmt;
use std::path::{Path, PathBuf};
use std::pin::pin;
use std::sync::Arc;
use std::time::Duration;

use http::StatusCode;
use http::request::Parts;
use lunarlight_encoding::encode_hex;
use lunarlight_log::Level;
use lunarlight_moth::{Extract, Incoming, Wiring};
use lunarlight_native::{Clients, Identity, PIN, Shown, TlsError, pin};
use lunarlight_port::{Raced, first};
use lunarlight_secret::Secret;
use tokio::fs::File;
use tokio::io::{AsyncRead, AsyncReadExt as _, AsyncWrite};
use tokio::sync::watch;
use tokio_rustls::rustls::ServerConfig;
use tokio_rustls::server::TlsStream;
use tokio_rustls::{TlsAcceptor, rustls};

use crate::connections::Protocols;
use crate::notes::Notes;
use crate::task::stopped;

/// How often the files of a certificate are read again. A certificate is
/// renewed weeks before it ends, so a minute is soon.
const AGAIN: Duration = Duration::from_mins(1);

/// How long files that changed are left before they are read once more, and
/// shown only where they are the same: whatever writes them may not be done.
const SETTLED: Duration = Duration::from_secs(1);

/// The most bytes read of a certificate's file or a key's: a chain of a few
/// certificates is some kilobytes.
const MOST_FILE_BYTES: u64 = 1_048_576;

/// The TLS a process ends itself, with rustls over aws-lc, as the kit's
/// clients speak it: what [`Server::tls`](crate::Server::tls), a native host's
/// own `tls` and [`Beside::tls`](crate::Beside::tls) take.
///
/// It is for a process clients reach with no proxy in front. One behind a proxy
/// leaves TLS to it, and the crate's `tls` feature off.
///
/// ```no_run
/// use std::net::SocketAddr;
///
/// use lunarlight_moth::App;
/// use lunarlight_moth_hyper::{Beside, Server, Tls, ToTls};
///
/// #[tokio::main(flavor = "current_thread")]
/// async fn main() -> Result<(), Box<dyn std::error::Error>> {
///     let tls = Tls::from_files("/etc/notes/chain.pem", "/etc/notes/key.pem").await?;
///     let plain: SocketAddr = "[::]:80".parse()?;
///     let app = App::new(()).get("/hello", || async { "hello" })?;
///     Server::new()
///         .tls(tls)
///         .beside(Beside::redirect(plain, ToTls::to("https://notes.example")?))
///         .serve(app, "[::]:443".parse()?)
///         .await?;
///     Ok(())
/// }
/// ```
///
/// TLS 1.2 and 1.3 are spoken, and HTTP/2 is offered only where
/// [`Protocols`] names it. A client has as long to finish its handshake as to
/// send a request's head, in the one place its connection takes, and rustls
/// reads no more than 64 kilobytes of a message of it. No data of a request is
/// taken before the handshake is done.
///
/// Its clones show one certificate, so a clone the application keeps shows
/// another with [`show`](Self::show).
#[derive(Clone)]
pub struct Tls {
    shown: Arc<Shown>,
    config: Arc<ServerConfig>,
    files: Option<Arc<Files>>,
}

/// Nothing of the certificate or its key.
impl fmt::Debug for Tls {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Tls").finish_non_exhaustive()
    }
}

impl Tls {
    /// TLS that shows the certificate of `identity`, wherever the application
    /// has it from.
    ///
    /// # Errors
    ///
    /// [`TlsError::Certificate`] where it or its key cannot be read, or the key
    /// is another certificate's.
    pub fn new(identity: Identity<'_>) -> Result<Self, TlsError> {
        let shown = Arc::new(Shown::new(identity)?);
        let config = lunarlight_native::server(Arc::clone(&shown), None)?;
        Ok(Self {
            shown,
            config: Arc::new(config),
            files: None,
        })
    }

    /// TLS that shows the certificate in the file `chain`, with those between it
    /// and its authority after it, whose key is in the file `key`, each in PEM.
    ///
    /// Both files are read again each minute while the process serves, and
    /// shown from the next handshake on where they changed: whatever renews a
    /// certificate writes them, and the process is not restarted. Files that
    /// changed are read twice, a second apart, and shown once they are the same
    /// both times, so that a chain is not shown half written. Where they
    /// cannot be read, or one of the two is not written yet, the certificate
    /// there is stays, and a line at `warning` says why.
    ///
    /// # Errors
    ///
    /// As [`new`](Self::new), and where a file cannot be read.
    pub async fn from_files(
        chain: impl Into<PathBuf>,
        key: impl Into<PathBuf>,
    ) -> Result<Self, TlsError> {
        let paths = Paths {
            chain: chain.into(),
            key: key.into(),
        };
        let held = paths.read().await?;
        let files = Files {
            paths,
            held: held.clone(),
        };
        Ok(Self {
            files: Some(Arc::new(files)),
            ..Self::new(held.identity())?
        })
    }

    /// The same, asking each client for a certificate as `clients` say, signed by
    /// authorities the application names. A handler takes the one a client
    /// showed as a [`ClientCertificate`].
    ///
    /// No list of certificates taken back is asked: the authority of an
    /// application's own clients gives them short lives, or the application
    /// refuses one by its [`pin`](ClientCertificate::pin).
    ///
    /// # Errors
    ///
    /// [`TlsError::Roots`] where the authorities cannot be read.
    pub fn clients(mut self, clients: Clients<'_>) -> Result<Self, TlsError> {
        let config = lunarlight_native::server(Arc::clone(&self.shown), Some(clients))?;
        self.config = Arc::new(config);
        Ok(self)
    }

    /// Shows the certificate of `identity` from the next handshake on, for
    /// this and each clone: for one that is kept in no file. A connection there
    /// is goes on.
    ///
    /// # Errors
    ///
    /// As [`new`](Self::new); the one shown before then stays.
    pub fn show(&self, identity: Identity<'_>) -> Result<(), TlsError> {
        self.shown.show(identity)
    }

    /// What makes a connection of it, one that offers `protocols`. A client
    /// that asks for none of them is refused in the handshake, and one that
    /// names none speaks HTTP/1.1, or HTTP/2 where that is among them.
    pub(crate) fn acceptor(&self, protocols: Protocols) -> TlsAcceptor {
        let mut config = ServerConfig::clone(&self.config);
        let offered: &[&[u8]] = match protocols {
            Protocols::One => &[b"http/1.1"],
            Protocols::OneAndTwo { .. } => &[b"h2", b"http/1.1"],
        };
        config.alpn_protocols = offered.iter().map(|name| name.to_vec()).collect();
        TlsAcceptor::from(Arc::new(config))
    }
}

/// Where a certificate and its key are kept.
struct Paths {
    chain: PathBuf,
    key: PathBuf,
}

/// The files of a certificate, and what they held as they were first read.
struct Files {
    paths: Paths,
    held: Held,
}

/// A certificate and its key in PEM.
#[derive(Clone, PartialEq, Eq)]
struct Held {
    chain: String,
    key: Secret<String>,
}

impl Held {
    fn identity(&self) -> Identity<'_> {
        Identity {
            chain: &self.chain,
            key: &self.key,
        }
    }
}

impl Paths {
    /// What the two files hold.
    async fn read(&self) -> Result<Held, TlsError> {
        Ok(Held {
            chain: text(&self.chain).await?,
            key: Secret::named("the key of the certificate", text(&self.key).await?),
        })
    }
}

/// The text of the file at `path`, of [`MOST_FILE_BYTES`] bytes at most: a longer one is
/// refused once as many are read.
async fn text(path: &Path) -> Result<String, TlsError> {
    let unread = |why: &dyn fmt::Display| TlsError::Certificate {
        reason: format!("{}: {why}", path.display()),
    };
    let file = File::open(path).await.map_err(|error| unread(&error))?;
    let mut text = String::new();
    let read = file
        .take(MOST_FILE_BYTES.saturating_add(1))
        .read_to_string(&mut text)
        .await
        .map_err(|error| unread(&error))?;
    if u64::try_from(read).is_ok_and(|read| read <= MOST_FILE_BYTES) {
        Ok(text)
    } else {
        Err(unread(&"it is longer than a certificate or a key is"))
    }
}

/// Reads the files of `tls` again as each [`AGAIN`] passes, and shows what they
/// hold where it is new, until `told` says the process stops. It is done at
/// once where the certificate is kept in no file.
pub(crate) async fn renewing(tls: Tls, told: watch::Receiver<bool>, notes: Notes) {
    let Some(files) = tls.files.clone() else {
        return;
    };
    let mut held = files.held.clone();
    let mut stop = pin!(stopped(told));
    while let Raced::Other(()) = first(stop.as_mut(), tokio::time::sleep(AGAIN)).await {
        let changed = match files.paths.read().await {
            Ok(read) if read == held => continue,
            read => read.ok(),
        };
        if let Raced::One(()) = first(stop.as_mut(), tokio::time::sleep(SETTLED)).await {
            return;
        }
        let shown = match files.paths.read().await {
            Ok(read) if changed.as_ref() == Some(&read) => {
                tls.show(read.identity()).map(|()| held = read)
            }
            Err(error) => Err(error),
            // They are being written, and are read as the next minute passes.
            Ok(_) => continue,
        };
        match shown {
            Ok(()) => notes.write(
                Level::Info,
                "the certificate changed, and is shown from the next connection on",
            ),
            Err(error) => notes.write(
                Level::Warning,
                &format!("the certificate was not read again, and the one there is stays: {error}"),
            ),
        }
    }
}

/// The certificate the client of a request showed as it connected, which
/// [`Tls::clients`] asked for: signed by one of the application's authorities,
/// within its time, its key the client's.
///
/// A handler that takes it is for clients that have one, and any other is
/// answered `403`. A guard and a middleware read it with
/// [`of`](Self::of), where showing one is a choice.
///
/// Which client it is, the application reads of it: by its [`pin`](Self::pin),
/// among those it gave out, or by what `lunarlight-crypto` reads of
/// [`der`](Self::der).
#[derive(Clone, PartialEq, Eq)]
pub struct ClientCertificate(Arc<[u8]>);

/// Its pin, by which a log tells one client of another.
impl fmt::Debug for ClientCertificate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ClientCertificate({})", encode_hex(&self.pin()))
    }
}

impl ClientCertificate {
    /// The one shown over `stream`, where one was.
    pub(crate) fn shown<S>(stream: &TlsStream<S>) -> Option<Self>
    where
        S: AsyncRead + AsyncWrite + Unpin,
    {
        let (_, connection): (_, &rustls::ServerConnection) = stream.get_ref();
        let certificate = connection.peer_certificates()?.first()?;
        Some(Self(Arc::from(certificate.as_ref())))
    }

    /// The one the client of `request` showed, where it did.
    #[must_use]
    pub fn of(request: &Parts) -> Option<&Self> {
        request.extensions.get()
    }

    /// The certificate, in DER.
    #[must_use]
    pub fn der(&self) -> &[u8] {
        &self.0
    }

    /// The SHA-256 of it, whole, which is its fingerprint.
    #[must_use]
    pub fn pin(&self) -> [u8; PIN] {
        pin(&self.0)
    }
}

impl<C> Extract<C> for ClientCertificate {
    type Refused = StatusCode;

    fn wiring() -> Wiring {
        Wiring::nothing()
    }

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, StatusCode> {
        let shown = incoming.extensions().get::<Self>();
        shown.cloned().ok_or(StatusCode::FORBIDDEN)
    }
}

#[cfg(test)]
mod tests;
