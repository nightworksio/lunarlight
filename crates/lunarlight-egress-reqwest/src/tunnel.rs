//! A request a proxy reached over TLS carries, sent through a tunnel of
//! `lunarlight-native`'s.
//!
//! reqwest reaches a proxy over TLS with the TLS it speaks to the host,
//! which would hold the proxy's certificate to the host's pins and show the
//! proxy who connects to the host. So such a request is not handed to
//! reqwest's connector: `native`'s tunnel reaches the proxy over the
//! proxy's own TLS (the policy's roots, and nothing of the host's), the
//! host's TLS runs inside it, and hyper sends the request reqwest built
//! over that. Each request has a tunnel of its own, as one held to
//! addresses has a client of its own.

use std::sync::Arc;
use std::time::Duration;

use hyper::header::{ACCEPT, HOST, HeaderValue};
use hyper::{Request as HyperRequest, Uri};
use hyper_util::rt::TokioIo;
use lunarlight_egress::Policy;
use lunarlight_http::{UnansweredKind, UnconnectedKind};
use lunarlight_native::{Accepting, BuildError, Proxied, secure, unconnected};
use rustls::ClientConfig;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio_rustls::TlsConnector;

use crate::error::{Failure, failure};
use crate::http::quiet;

/// The TLS of each end of a tunnel, and how long the head of an answer is
/// waited for once it is open.
#[derive(Clone)]
pub(crate) struct Tunnels {
    /// The proxy's: the policy's roots, and neither its pins nor its
    /// identity, which are the host's.
    proxy: TlsConnector,
    /// The host's, as the policy asks for it, inside the tunnel.
    host: TlsConnector,
    idle: Duration,
    /// Whether certificates are pinned, so that nothing is sent in the
    /// clear, as reqwest sends nothing of a pinned client's.
    pinned: bool,
}

impl Tunnels {
    /// The tunnels of `policy`, whose host's TLS is `tls`.
    pub(crate) fn of(policy: &Policy, tls: &ClientConfig) -> Result<Self, BuildError> {
        let proxy = lunarlight_native::client(&Accepting::proxy_of(policy))?;
        let mut host = tls.clone();
        host.alpn_protocols = vec![b"http/1.1".to_vec()];
        Ok(Self {
            proxy: TlsConnector::from(Arc::new(proxy)),
            host: TlsConnector::from(Arc::new(host)),
            idle: policy.idle.get(),
            pinned: policy.pins.is_some(),
        })
    }

    /// `built` sent through `via`, and the answer's head, its body still to
    /// be read. The tunnel opens within `given`: the policy's `connect`, or
    /// the request's own where that is shorter, as
    /// [`Request::connect_within`](lunarlight_http::Request::connect_within)
    /// reads it.
    pub(crate) async fn send(
        &self,
        via: &Proxied,
        built: reqwest::Request,
        given: Duration,
    ) -> Result<reqwest::Response, Failure> {
        let url = built.url().clone();
        let secured = url.scheme() == "https";
        if self.pinned && !secured {
            let why = "a client that pins certificates sends nothing in the clear";
            return Err(Failure::Ended(UnansweredKind::Refused, why.to_owned()));
        }
        // A URL a proxy carries is an `http` or an `https` one, which has
        // both; an IPv6 address is in brackets, as `CONNECT` and `Host`
        // name it.
        let host = url.host_str().unwrap_or_default();
        let port = url.port_or_known_default().unwrap_or_default();
        let authority = match url.port() {
            Some(port) => format!("{host}:{port}"),
            None => host.to_owned(),
        };
        let mut request = HyperRequest::try_from(built).map_err(failure)?;
        // The host is asked in origin form, as it is asked over a
        // connection of its own.
        let origin = request.uri().path_and_query().cloned();
        *request.uri_mut() = origin.map_or_else(|| Uri::from_static("/"), Uri::from);
        if let Ok(named) = HeaderValue::from_str(&authority) {
            request.headers_mut().entry(HOST).or_insert(named);
        }
        // reqwest's client adds its default `accept` as it sends, which a
        // request it only builds lacks, so one through a tunnel asks as
        // one reqwest sends does.
        let any = HeaderValue::from_static("*/*");
        request.headers_mut().entry(ACCEPT).or_insert(any);
        let target = format!("{host}:{port}");
        let opened = tokio::time::timeout(given, async {
            let link = via.tunnel(&self.proxy, &target).await?;
            if !secured {
                return Ok(Opened::Plain(link));
            }
            let name = host.trim_start_matches('[').trim_end_matches(']');
            secure(&self.host, name, link)
                .await
                .map(|tls| Opened::Tls(Box::new(tls)))
        });
        match opened.await {
            Ok(Ok(Opened::Plain(link))) => over(link, request, self.idle).await,
            Ok(Ok(Opened::Tls(tls))) => over(tls, request, self.idle).await,
            Ok(Err(why)) => Err(Failure::Unconnected(unconnected(&why), why.to_string())),
            Err(_) => Err(Failure::Unconnected(
                UnconnectedKind::TimedOut,
                format!(
                    "it was not connected to in the time it was given, {} ms",
                    given.as_millis()
                ),
            )),
        }
    }
}

/// A tunnel opened, and the host's TLS inside it where the request is for
/// `https`.
enum Opened {
    Plain(lunarlight_native::Link),
    Tls(Box<tokio_rustls::client::TlsStream<lunarlight_native::Link>>),
}

/// `request` sent over `stream` with HTTP/1.1, and the answer's head,
/// which is waited for no longer than `idle`: reqwest's clock between reads
/// is not on a tunnel's connection, so this one is.
async fn over<S: AsyncRead + AsyncWrite + Send + Unpin + 'static>(
    stream: S,
    request: HyperRequest<reqwest::Body>,
    idle: Duration,
) -> Result<reqwest::Response, Failure> {
    let headed = tokio::time::timeout(idle, headed(stream, request)).await;
    headed.unwrap_or_else(|_| Err(quiet()))
}

/// `request` sent over `stream` with HTTP/1.1, and the answer's head.
async fn headed<S: AsyncRead + AsyncWrite + Send + Unpin + 'static>(
    stream: S,
    request: HyperRequest<reqwest::Body>,
) -> Result<reqwest::Response, Failure> {
    let broken = |error: hyper::Error| Failure::Ended(UnansweredKind::Broken, error.to_string());
    let (mut sender, connection) = hyper::client::conn::http1::handshake(TokioIo::new(stream))
        .await
        .map_err(broken)?;
    // The connection is driven apart from the answer, whose body is read
    // after its head; it ends once both ends are done with it.
    drop(tokio::spawn(connection));
    let answer = sender.send_request(request).await.map_err(broken)?;
    Ok(reqwest::Response::from(answer.map(reqwest::Body::wrap)))
}

#[cfg(test)]
mod tests;
