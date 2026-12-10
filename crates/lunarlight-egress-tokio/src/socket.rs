//! One WebSocket, over a connection of this crate's own.

use futures_util::{SinkExt as _, StreamExt as _};
use lunarlight_http::{HttpError, UnansweredKind};
use lunarlight_secret::SecretText;
use lunarlight_socket::{Dial, Handshake, Received, WebSocket};
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::client::IntoClientRequest as _;
use tokio_tungstenite::tungstenite::http::{HeaderName, HeaderValue, Uri};
use tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode;
use tokio_tungstenite::tungstenite::protocol::{CloseFrame, WebSocketConfig};
use tokio_tungstenite::tungstenite::{Error, Message};

use crate::native::Native;
use crate::wire::Wire;

/// RFC 6455's code for a message too big to take.
const TOO_BIG: u16 = 1009;

/// A WebSocket over tokio.
pub(crate) struct NativeSocket {
    socket: WebSocketStream<Wire>,
    place: SecretText,
    closed: bool,
}

/// The socket `handshake` asks for, over a connection dialed as a stream is
/// and held to the same addresses.
pub(crate) async fn open(
    native: &Native,
    handshake: &Handshake,
) -> Result<NativeSocket, HttpError> {
    let place = &handshake.url;
    let refused = |why: String| HttpError::new(UnansweredKind::Refused, place, why);
    let exposed = handshake.url.expose();
    let uri: Uri = exposed
        .parse()
        .map_err(|_| refused("it is no WebSocket URL".to_owned()))?;
    let secured = handshake.secured();
    let host = uri.host().unwrap_or_default();
    let host = host.trim_start_matches('[').trim_end_matches(']');
    let port = uri.port_u16().unwrap_or(if secured { 443 } else { 80 });
    let dial = if secured {
        Dial::tls(host, port)
    } else {
        Dial::plain(host, port)
    };
    let mut dial = dial.map_err(|why| refused(why.to_string()))?;
    dial.addresses.clone_from(&handshake.addresses);
    let wire = native.wire(&dial).await?;
    let mut request = uri
        .into_client_request()
        .map_err(|why| refused(why.to_string()))?;
    let headers = request.headers_mut();
    for (name, value) in &handshake.headers {
        let name = HeaderName::try_from(name).map_err(|why| refused(why.to_string()))?;
        let value = HeaderValue::try_from(value.expose().as_str())
            .map_err(|_| refused(format!("the header {name} cannot be sent")))?;
        headers.append(name, value);
    }
    if !handshake.protocols.is_empty() {
        let offered = HeaderValue::try_from(handshake.protocols.join(", "))
            .map_err(|_| refused("its sub-protocols cannot be sent".to_owned()))?;
        headers.insert("sec-websocket-protocol", offered);
    }
    let config = WebSocketConfig::default()
        .max_message_size(Some(handshake.most))
        .max_frame_size(Some(handshake.most));
    let opened = tokio_tungstenite::client_async_with_config(request, wire, Some(config)).await;
    match opened {
        Ok((socket, _)) => Ok(NativeSocket {
            socket,
            place: handshake.url.clone(),
            closed: false,
        }),
        Err(Error::Http(answer)) => {
            let status = answer.status().as_u16();
            let why = if answer.status().is_redirection() {
                format!(
                    "it answered the handshake with {status}, a redirect, which is not followed"
                )
            } else {
                format!("it answered the handshake with {status}")
            };
            Err(refused(why))
        }
        Err(error) => Err(HttpError::new(UnansweredKind::Broken, place, error)),
    }
}

impl NativeSocket {
    fn failed(&self, error: impl std::fmt::Display) -> HttpError {
        HttpError::new(UnansweredKind::Broken, &self.place, error.to_string())
    }

    async fn sent(&mut self, message: Message) -> Result<(), HttpError> {
        let sent = self.socket.send(message).await;
        sent.map_err(|error| self.failed(error))
    }
}

impl WebSocket for NativeSocket {
    async fn send(&mut self, text: SecretText) -> Result<(), HttpError> {
        // The only place the secrets in `text` are written out.
        self.sent(Message::text(text.expose().as_str().to_owned()))
            .await
    }

    async fn send_binary(&mut self, bytes: Vec<u8>) -> Result<(), HttpError> {
        self.sent(Message::binary(bytes)).await
    }

    async fn receive(&mut self) -> Result<Received, HttpError> {
        loop {
            if self.closed {
                return Ok(Received::Closed(None));
            }
            let next = self.socket.next().await;
            return match next {
                Some(Ok(Message::Text(text))) => Ok(Received::Text(text.as_str().to_owned())),
                Some(Ok(Message::Binary(bytes))) => Ok(Received::Binary(bytes.to_vec())),
                // The answer to a ping, or to a close, waits in the socket
                // until it is written: it is written now, not at the next
                // receive, which a protocol may never make.
                Some(Ok(Message::Ping(_) | Message::Pong(_))) => {
                    let _ = self.socket.flush().await;
                    Ok(Received::Heard)
                }
                Some(Ok(Message::Close(frame))) => {
                    self.closed = true;
                    let _ = self.socket.flush().await;
                    Ok(Received::Closed(frame.map(|frame| u16::from(frame.code))))
                }
                Some(Ok(Message::Frame(_))) => continue,
                Some(Err(Error::Capacity(_))) => {
                    self.close(TOO_BIG).await;
                    Ok(Received::Closed(Some(TOO_BIG)))
                }
                Some(Err(Error::ConnectionClosed | Error::AlreadyClosed)) | None => {
                    self.closed = true;
                    Ok(Received::Closed(None))
                }
                Some(Err(error)) => Err(self.failed(error)),
            };
        }
    }

    async fn ping(&mut self) -> Result<bool, HttpError> {
        self.sent(Message::Ping(Vec::new().into()))
            .await
            .map(|()| true)
    }

    async fn close(&mut self, code: u16) {
        self.closed = true;
        let frame = CloseFrame {
            code: CloseCode::from(code),
            reason: "".into(),
        };
        let _ = self.socket.close(Some(frame)).await;
    }
}
