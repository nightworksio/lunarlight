//! The other end of every connection a suite makes: a server on loopback
//! that keeps the case's script, over TLS whose certificate is pinned.

use std::net::{IpAddr, Ipv4Addr};
use std::sync::Arc;
use std::time::Duration;

use base64::Engine as _;
use futures_util::{SinkExt as _, StreamExt as _};
use lunarlight_egress::{Pin, Policy, Timeout};
use lunarlight_egress_tokio::Native;
use lunarlight_socket::Boxed;
use lunarlight_socket::{Dial, Handshake, Received};
use lunarlight_testkit::conformance::{
    Acts, Failure, Said, SocketPeer, StreamPeer, stream_conformance, websocket_conformance,
};
use rustls::ServerConfig;
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use tokio::io::{AsyncRead, AsyncReadExt as _, AsyncWrite, AsyncWriteExt as _};
use tokio::net::{TcpListener, TcpStream};
use tokio_rustls::TlsAcceptor;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::handshake::server::{ErrorResponse, Request, Response};
use tokio_tungstenite::tungstenite::http::StatusCode;
use tokio_tungstenite::tungstenite::protocol::CloseFrame;

/// A name no resolver answers for: every dial is held to loopback.
pub(crate) const HOST: &str = "service.invalid";

/// How long a pause is: long enough for a read begun before it to wait.
const PAUSE: Duration = Duration::from_millis(100);

/// How long a step of a test waits for the other end. A frame or a close
/// that is never sent fails the test within it rather than holding it for
/// ever.
const WITHIN: Duration = Duration::from_secs(10);

/// What `step` comes to, where it comes to it within [`WITHIN`].
pub(crate) async fn in_time<T>(step: impl Future<Output = T>) -> T {
    tokio::time::timeout(WITHIN, step)
        .await
        .expect("it did not end in time")
}

/// A certificate for [`HOST`], its key, and the policy that pins it.
pub(crate) struct Served {
    pub(crate) acceptor: TlsAcceptor,
    pub(crate) policy: Policy,
    /// The certificate, in PEM, for a policy that trusts it as a root.
    pub(crate) pem: String,
}

pub(crate) fn served() -> Served {
    // A proxy on loopback is reached by its address, and shows the same
    // certificate.
    let made =
        rcgen::generate_simple_self_signed([HOST.to_owned(), "127.0.0.1".to_owned()]).unwrap();
    let pem = pem("CERTIFICATE", made.cert.der());
    let der: CertificateDer<'static> = made.cert.der().clone();
    let key: PrivateKeyDer<'static> =
        PrivatePkcs8KeyDer::from(made.signing_key.serialize_der()).into();
    let pin = Pin::new(lunarlight_native::pin(&der));
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let config = ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![der], key)
        .unwrap();
    Served {
        pem,
        acceptor: TlsAcceptor::from(Arc::new(config)),
        policy: Policy {
            pins: Some(vec![pin]),
            connect: Timeout::new(Duration::from_secs(5)).unwrap(),
            ..Policy::STANDARD
        },
    }
}

/// `der` in PEM, under `label`, in one line of base64, which every reader
/// of PEM takes.
pub(crate) fn pem(label: &str, der: &[u8]) -> String {
    let encoded = base64::engine::general_purpose::STANDARD.encode(der);
    format!("-----BEGIN {label}-----\n{encoded}\n-----END {label}-----\n")
}

/// A listener on loopback, and a dial to it held there.
pub(crate) fn listening(tls: bool) -> (std::net::TcpListener, Dial) {
    let listener = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    listener.set_nonblocking(true).unwrap();
    let port = listener.local_addr().unwrap().port();
    let dial = if tls {
        Dial::tls(HOST, port)
    } else {
        Dial::plain(HOST, port)
    };
    let mut dial = dial.unwrap();
    dial.addresses = Some(vec![IpAddr::V4(Ipv4Addr::LOCALHOST)]);
    (listener, dial)
}

/// What the server's task answered.
fn told(task: tokio::task::JoinHandle<Result<(), String>>) -> Boxed<'static, Result<(), Failure>> {
    Box::pin(async move {
        match task.await {
            Ok(Ok(())) => Ok(()),
            Ok(Err(why)) => Err(Failure::new(format!("the other end: {why}"))),
            Err(error) => Err(Failure::new(error)),
        }
    })
}

pub(crate) struct Peer {
    served: Served,
    native: Native,
}

impl Peer {
    pub(crate) fn new() -> Self {
        let served = served();
        let native = Native::new(&served.policy).unwrap();
        Self { served, native }
    }
}

/// The server's end of a stream.
enum End {
    Plain(TcpStream),
    Tls(Box<tokio_rustls::server::TlsStream<TcpStream>>),
}

impl End {
    fn bytes(&mut self) -> &mut (dyn Bytes + '_) {
        match self {
            Self::Plain(plain) => plain,
            Self::Tls(tls) => tls,
        }
    }
}

trait Bytes: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> Bytes for T {}

fn said(error: impl std::fmt::Display) -> String {
    error.to_string()
}

async fn kept(
    acceptor: TlsAcceptor,
    socket: TcpStream,
    script: Vec<Said>,
    tls: bool,
) -> Result<(), String> {
    let mut end = if tls {
        End::Tls(Box::new(acceptor.accept(socket).await.map_err(said)?))
    } else {
        End::Plain(socket)
    };
    for step in script {
        match step {
            Said::Sends(bytes) => end.bytes().write_all(&bytes).await.map_err(said)?,
            Said::Hears(expected) => {
                let mut heard = vec![0; expected.len()];
                end.bytes().read_exact(&mut heard).await.map_err(said)?;
                if heard != expected {
                    return Err(format!(
                        "{:?} was expected, and {:?} heard",
                        String::from_utf8_lossy(&expected),
                        String::from_utf8_lossy(&heard)
                    ));
                }
            }
            Said::Tls => {
                let End::Plain(plain) = end else {
                    return Err("TLS was begun twice".to_owned());
                };
                end = End::Tls(Box::new(acceptor.accept(plain).await.map_err(said)?));
            }
            Said::Pauses => tokio::time::sleep(PAUSE).await,
            Said::Closes => {
                let _ = end.bytes().shutdown().await;
                return Ok(());
            }
        }
    }
    Ok(())
}

impl StreamPeer for Peer {
    type Dialer = Native;

    fn dialer(&self) -> &Native {
        &self.native
    }

    fn serve(&self, script: Vec<Said>, tls: bool) -> (Dial, Boxed<'static, Result<(), Failure>>) {
        let (listener, dial) = listening(tls);
        let acceptor = self.served.acceptor.clone();
        let task = tokio::spawn(async move {
            let listener = TcpListener::from_std(listener).map_err(|error| error.to_string())?;
            let (socket, _) = listener.accept().await.map_err(|error| error.to_string())?;
            kept(acceptor, socket, script, tls).await
        });
        (dial, told(task))
    }
}
/// The answer to a handshake `script` asks for, where it is not the
/// acceptance.
fn answering(script: &[Acts], request: &Request) -> Option<ErrorResponse> {
    let refusal = |status: u16| {
        let mut answer = ErrorResponse::new(None);
        *answer.status_mut() = StatusCode::from_u16(status).unwrap();
        answer
    };
    script.iter().find_map(|act| match act {
        Acts::Answers(status) => Some(refusal(*status)),
        Acts::Checks(name, value) => {
            let carried = request
                .headers()
                .get(name.as_str())
                .and_then(|got| got.to_str().ok());
            (carried != Some(value.as_str())).then(|| refusal(400))
        }
        _ => None,
    })
}

/// A message as a [`Received`], as the server reads it.
fn as_received(message: Message) -> Received {
    match message {
        Message::Text(text) => Received::Text(text.as_str().to_owned()),
        Message::Binary(bytes) => Received::Binary(bytes.to_vec()),
        Message::Close(frame) => Received::Closed(frame.map(|frame| u16::from(frame.code))),
        Message::Ping(_) | Message::Pong(_) | Message::Frame(_) => Received::Heard,
    }
}

async fn acted(acceptor: TlsAcceptor, socket: TcpStream, script: Vec<Acts>) -> Result<(), String> {
    let tls = acceptor.accept(socket).await.map_err(said)?;
    let check = script.clone();
    let callback = move |request: &Request, response: Response| match answering(&check, request) {
        Some(refusal) => Err(refusal),
        None => Ok(response),
    };
    let Ok(mut socket) = tokio_tungstenite::accept_hdr_async(tls, callback).await else {
        // A handshake the script refused ends here, as it was to.
        return Ok(());
    };
    for act in script {
        match act {
            Acts::Answers(_) | Acts::Checks(..) => {}
            Acts::Sends(Received::Text(text)) => {
                socket.send(Message::text(text)).await.map_err(said)?;
            }
            Acts::Sends(Received::Binary(bytes)) => {
                socket.send(Message::binary(bytes)).await.map_err(said)?;
            }
            Acts::Sends(other) => return Err(format!("{other:?} is sent by no script")),
            Acts::Pings => socket
                .send(Message::Ping(Vec::new().into()))
                .await
                .map_err(said)?,
            Acts::Hears(expected) => {
                let heard = socket
                    .next()
                    .await
                    .ok_or("the socket ended")?
                    .map_err(said)?;
                let heard = as_received(heard);
                if heard != expected {
                    return Err(format!("{expected:?} was expected, and {heard:?} heard"));
                }
            }
            Acts::Pauses => tokio::time::sleep(PAUSE).await,
            Acts::Closes(code) => {
                let frame = CloseFrame {
                    code: code.into(),
                    reason: "".into(),
                };
                socket.close(Some(frame)).await.map_err(said)?;
                while socket.next().await.is_some() {}
                return Ok(());
            }
        }
    }
    Ok(())
}

impl SocketPeer for Peer {
    type Sockets = Native;

    fn sockets(&self) -> &Native {
        &self.native
    }

    fn serve(&self, script: Vec<Acts>) -> (Handshake, Boxed<'static, Result<(), Failure>>) {
        let (listener, dial) = listening(true);
        let url = format!("wss://{HOST}:{}/gateway?v=10", dial.port());
        let mut handshake = Handshake::new(url);
        handshake.addresses = dial.addresses;
        let acceptor = self.served.acceptor.clone();
        let task = tokio::spawn(async move {
            let listener = TcpListener::from_std(listener).map_err(said)?;
            let (socket, _) = listener.accept().await.map_err(said)?;
            acted(acceptor, socket, script).await
        });
        (handshake, told(task))
    }
}

#[tokio::test]
async fn every_stream_keeps_the_promises_of_the_port() {
    stream_conformance().run(&Peer::new()).await.unwrap();
}

#[tokio::test]
async fn every_websocket_keeps_the_promises_of_the_port() {
    websocket_conformance().run(&Peer::new()).await.unwrap();
}
