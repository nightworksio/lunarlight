//! The client: a connection of HTTP/2 to each collector, made once and
//! kept.

use std::fmt;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use hyper::client::conn::http2::{self, SendRequest};
use hyper::header::{HeaderName, HeaderValue};
use hyper::{Method as HyperMethod, Uri};
use hyper_util::rt::{TokioExecutor, TokioIo};
use lunarlight_http::{Headers, Http, HttpError, Method, Request, Response, UnansweredKind};
use lunarlight_native::{Accepting, TlsError};
use lunarlight_secret::SecretText;
use rustls::ClientConfig;
use rustls::pki_types::ServerName;
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;

use crate::body::{self, Whole};

/// How long a request waits for its connection and its answer, by default.
const WAIT: Duration = Duration::from_secs(10);

/// The protocol offered by ALPN: HTTP/2, which gRPC is spoken over, alone.
const H2: &[u8] = b"h2";

/// A client of HTTP/2 that hands back an answer's trailers among its
/// headers: what OTLP over gRPC is sent through.
///
/// A connection it makes for a request that carries a `connect` is made
/// within that time where it is shorter than the client's wait, so the
/// lookup an egress policy made and the opening take no longer than the
/// policy's `connect` together.
///
/// Cloning one is cheap, and shares its connections.
#[derive(Clone)]
pub struct GrpcHttp(Arc<Inner>);

struct Inner {
    tls: TlsConnector,
    wait: Duration,
    /// A connection to each origin, by its scheme, host and port.
    connections: Mutex<Vec<(String, SendRequest<Whole>)>>,
}

/// The open connection to `origin` among `kept`, those that closed let go of.
fn open_to(
    kept: &mut Vec<(String, SendRequest<Whole>)>,
    origin: &str,
) -> Option<SendRequest<Whole>> {
    kept.retain(|(_, send)| !send.is_closed());
    let held = kept.iter().find(|(held, _)| held == origin);
    held.map(|(_, send)| send.clone())
}

impl GrpcHttp {
    /// The client whose TLS accepts what `accepting` does, as
    /// `lunarlight-native` makes it for every native adapter, each request
    /// waiting ten seconds at most for its connection and its answer.
    ///
    /// # Errors
    ///
    /// [`TlsError`], where the roots or the identity `accepting` names
    /// cannot be read.
    pub fn new(accepting: &Accepting<'_>) -> Result<Self, TlsError> {
        let mut config: ClientConfig = lunarlight_native::client(accepting)?;
        config.alpn_protocols = vec![H2.to_vec()];
        Ok(Self(Arc::new(Inner {
            tls: TlsConnector::from(Arc::new(config)),
            wait: WAIT,
            connections: Mutex::new(Vec::new()),
        })))
    }

    /// The same, each request waiting `wait` at most for its connection
    /// and its answer.
    #[must_use]
    pub fn wait(self, wait: Duration) -> Self {
        let inner = &*self.0;
        let connections = inner
            .connections
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        Self(Arc::new(Inner {
            tls: inner.tls.clone(),
            wait,
            connections: Mutex::new(connections),
        }))
    }

    /// The answer to `request`, sent over the connection to its origin.
    async fn sent(&self, request: Request) -> Result<Response, HttpError> {
        if let Some(refused) = request.unsendable() {
            return Err(refused);
        }
        let failed = |unanswered: UnansweredKind, reason: &dyn fmt::Display| {
            HttpError::new(unanswered, &request.url, reason)
        };
        let uri: Uri = request
            .url
            .expose()
            .parse()
            .map_err(|_| failed(UnansweredKind::Unsendable, &"its URL cannot be read"))?;
        let Some(origin) = Origin::of(&uri) else {
            return Err(failed(
                UnansweredKind::Unsendable,
                &"its URL names no host over http or https",
            ));
        };
        if !origin.secure && !origin.is_loopback() && holds_secret(&request) {
            return Err(failed(
                UnansweredKind::Refused,
                &"a secret leaves this machine only over TLS, and its URL says http",
            ));
        }
        let mut send = self
            .connection(
                &origin,
                request.addresses.as_deref(),
                request.connect_within(self.0.wait),
            )
            .await
            .map_err(|reason| failed(UnansweredKind::Unconnected, &reason))?;
        let outgoing = outgoing(&request, uri)
            .map_err(|reason| failed(UnansweredKind::Unsendable, &reason))?;
        let most = request.reads();
        let answered = tokio::time::timeout(self.0.wait, async {
            send.ready().await?;
            let answer = send.send_request(outgoing).await?;
            let (parts, incoming) = answer.into_parts();
            let read = body::read(incoming, most).await?;
            Ok::<_, hyper::Error>((parts, read))
        })
        .await
        .map_err(|_| failed(UnansweredKind::TimedOut, &"no answer came in time"))?
        .map_err(|error| failed(UnansweredKind::Broken, &error))?;
        let (parts, read) = answered;
        let mut headers = Headers::new();
        for (name, value) in parts.headers.iter().chain(read.trailers.iter()) {
            if let Ok(value) = value.to_str() {
                headers.add(name.as_str(), SecretText::plain(value));
            }
        }
        let mut response = Response::new(parts.status.as_u16(), headers, Vec::new());
        response.body = read.bytes;
        Ok(response.within(most))
    }

    /// The connection to `origin`: the one kept, where it is open, and
    /// otherwise one made, to one of `addresses` where it is held to them.
    ///
    /// One made waits no longer than `opening`: the client's own `wait`, or
    /// the request's `connect` where that is shorter, what the lookup of its
    /// name left of a policy's. The answer is never held to it.
    async fn connection(
        &self,
        origin: &Origin,
        addresses: Option<&[IpAddr]>,
        opening: Duration,
    ) -> Result<SendRequest<Whole>, String> {
        let key = origin.key();
        if let Some(send) = open_to(&mut self.connections(), &key) {
            return Ok(send);
        }
        let made = tokio::time::timeout(opening, self.made(origin, addresses))
            .await
            .map_err(|_| "no connection was made in time".to_owned())??;
        // Another request may have made one meanwhile: it is kept, and this
        // one let go of, so an origin keeps one connection.
        let mut kept = self.connections();
        Ok(open_to(&mut kept, &key).unwrap_or_else(|| {
            kept.push((key, made.clone()));
            made
        }))
    }

    /// A connection made to `origin`, its work handed to tokio.
    async fn made(
        &self,
        origin: &Origin,
        addresses: Option<&[IpAddr]>,
    ) -> Result<SendRequest<Whole>, String> {
        let stream = match addresses {
            Some(addresses) => {
                let each: Vec<SocketAddr> = addresses
                    .iter()
                    .map(|address| SocketAddr::new(*address, origin.port))
                    .collect();
                TcpStream::connect(each.as_slice()).await
            }
            None => TcpStream::connect((origin.host.as_str(), origin.port)).await,
        }
        .map_err(|error| error.to_string())?;
        stream
            .set_nodelay(true)
            .map_err(|error| error.to_string())?;
        if origin.secure {
            let name =
                ServerName::try_from(origin.host.clone()).map_err(|error| error.to_string())?;
            let secured = self
                .0
                .tls
                .connect(name, stream)
                .await
                .map_err(|error| error.to_string())?;
            if secured.get_ref().1.alpn_protocol() != Some(H2) {
                return Err("the collector does not speak HTTP/2".to_owned());
            }
            handshake(TokioIo::new(secured)).await
        } else {
            handshake(TokioIo::new(stream)).await
        }
    }

    fn connections(&self) -> std::sync::MutexGuard<'_, Vec<(String, SendRequest<Whole>)>> {
        self.0
            .connections
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

/// HTTP/2's handshake over `io`, the connection's own work spawned as a
/// task of tokio's that ends as the connection does.
async fn handshake<T>(io: T) -> Result<SendRequest<Whole>, String>
where
    T: hyper::rt::Read + hyper::rt::Write + Unpin + Send + 'static,
{
    let (send, connection) = http2::handshake(TokioExecutor::new(), io)
        .await
        .map_err(|error| error.to_string())?;
    tokio::spawn(async move {
        // How the connection ended is read by the next request, which
        // finds it closed and makes another.
        connection.await.ok();
    });
    Ok(send)
}

/// `request` as hyper sends it to `uri`.
fn outgoing(request: &Request, uri: Uri) -> Result<hyper::Request<Whole>, String> {
    let mut outgoing = hyper::Request::builder()
        .method(method(request.method))
        .uri(uri)
        .body(Whole::new(request.body.clone()))
        .map_err(|error| error.to_string())?;
    for (name, value) in &request.headers {
        let name = HeaderName::from_bytes(name.as_bytes()).map_err(|error| error.to_string())?;
        let mut value = HeaderValue::from_str(&value.expose())
            .map_err(|_| "a header cannot be sent".to_owned())?;
        value.set_sensitive(value_is_secret(request, &name));
        outgoing.headers_mut().append(name, value);
    }
    Ok(outgoing)
}

/// The method hyper sends for `method`, named by hyper's own constant, so
/// that no method can fail to be read and none is sent as another.
const fn method(method: Method) -> HyperMethod {
    match method {
        Method::Get => HyperMethod::GET,
        Method::Head => HyperMethod::HEAD,
        Method::Post => HyperMethod::POST,
        Method::Put => HyperMethod::PUT,
        Method::Patch => HyperMethod::PATCH,
        Method::Delete => HyperMethod::DELETE,
    }
}

/// Whether the header `name` of `request` holds a secret, which HTTP/2's
/// header compression is told never to index.
fn value_is_secret(request: &Request, name: &HeaderName) -> bool {
    request
        .headers
        .all(name.as_str())
        .any(SecretText::holds_secret)
}

/// Whether `request`'s address or any of its headers holds a secret.
fn holds_secret(request: &Request) -> bool {
    request.url.holds_secret()
        || request
            .headers
            .iter()
            .any(|(_, value)| value.holds_secret())
}

/// Where a request is sent: whether over TLS, its host and its port.
struct Origin {
    secure: bool,
    host: String,
    port: u16,
}

impl Origin {
    /// The origin `uri` names; none where it names no host, or a scheme
    /// other than `http` and `https`.
    fn of(uri: &Uri) -> Option<Self> {
        let secure = match uri.scheme_str()? {
            "https" => true,
            "http" => false,
            _ => return None,
        };
        let host = uri
            .host()?
            .trim_start_matches('[')
            .trim_end_matches(']')
            .to_owned();
        let port = uri.port_u16().unwrap_or(if secure { 443 } else { 80 });
        Some(Self { secure, host, port })
    }

    /// Whether it is this machine, which a request in cleartext reaches
    /// without crossing a network.
    fn is_loopback(&self) -> bool {
        self.host.eq_ignore_ascii_case("localhost")
            || self
                .host
                .parse::<IpAddr>()
                .is_ok_and(|address| address.is_loopback())
    }

    /// What its connection is kept by.
    fn key(&self) -> String {
        let scheme = if self.secure { "https" } else { "http" };
        format!("{scheme}://{}:{}", self.host, self.port)
    }
}

impl Http for GrpcHttp {
    fn send(&self, request: Request) -> impl Future<Output = Result<Response, HttpError>> + Send {
        self.sent(request)
    }
}

/// How long it waits, and how many connections it keeps.
impl fmt::Debug for GrpcHttp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GrpcHttp")
            .field("wait", &self.0.wait)
            .field("connections", &self.connections().len())
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests;
