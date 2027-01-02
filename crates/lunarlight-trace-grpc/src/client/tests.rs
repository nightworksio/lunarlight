use std::convert::Infallible;
use std::pin::Pin;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};

use bytes::Bytes;
use hyper::body::{Frame, Incoming};
use hyper::server::conn::http2 as server;
use hyper::service::service_fn;
use lunarlight_secret::Secret;
use lunarlight_testkit::{FakeRandom, FakeScrub, SilentHost, StoppedClock};
use lunarlight_trace::{Endpoint, Kind, Signal, Tracing, grpc};
use tokio::net::TcpListener;
use tokio_rustls::TlsAcceptor;

use super::*;

/// What a collector was sent: each call's path, headers and body.
type Seen = Arc<Mutex<Vec<(String, hyper::HeaderMap, Vec<u8>)>>>;

/// An answer's body: one frame of data, then trailers.
struct Answer {
    message: Option<Bytes>,
    trailers: Option<hyper::HeaderMap>,
}

impl hyper::body::Body for Answer {
    type Data = Bytes;
    type Error = Infallible;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        _: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, Infallible>>> {
        if let Some(message) = self.message.take() {
            return Poll::Ready(Some(Ok(Frame::data(message))));
        }
        Poll::Ready(
            self.trailers
                .take()
                .map(|trailers| Ok(Frame::trailers(trailers))),
        )
    }
}

/// A collector over HTTP/2 on a port of its own, each call answered with a
/// message framed and a status, through TLS where it is given an acceptor:
/// its origin, what it was sent, how many connections it took, and the
/// task of each, which a test may end.
struct Collector {
    origin: String,
    seen: Seen,
    accepted: Arc<AtomicUsize>,
    connections: Arc<Mutex<Vec<tokio::task::JoinHandle<()>>>>,
}

/// A collector over HTTP/2 with prior knowledge, each call answered with
/// `message` framed and the status `status`; and what it was sent.
async fn collector(message: Vec<u8>, status: &'static str) -> (String, Seen) {
    let collector = serving(message, status, None).await;
    (collector.origin, collector.seen)
}

/// A collector answering each call with `message` framed and the status
/// `status`, over TLS where `tls` is given, at `localhost`.
async fn serving(message: Vec<u8>, status: &'static str, tls: Option<TlsAcceptor>) -> Collector {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let origin = match tls {
        Some(_) => format!("https://localhost:{port}"),
        None => format!("http://127.0.0.1:{port}"),
    };
    let seen: Seen = Arc::default();
    let accepted = Arc::new(AtomicUsize::new(0));
    let connections: Arc<Mutex<Vec<tokio::task::JoinHandle<()>>>> = Arc::default();
    let collector = Collector {
        origin,
        seen: Arc::clone(&seen),
        accepted: Arc::clone(&accepted),
        connections: Arc::clone(&connections),
    };
    tokio::spawn(async move {
        loop {
            let (stream, _) = listener.accept().await.unwrap();
            accepted.fetch_add(1, Ordering::SeqCst);
            let (seen, message, tls) = (Arc::clone(&seen), message.clone(), tls.clone());
            let task = tokio::spawn(async move {
                let service = service_fn(move |request: hyper::Request<Incoming>| {
                    let (seen, message) = (Arc::clone(&seen), message.clone());
                    async move { Ok::<_, Infallible>(answered(request, &seen, &message, status).await) }
                });
                let server = server::Builder::new(TokioExecutor::new());
                match tls {
                    Some(tls) => {
                        if let Ok(stream) = tls.accept(stream).await {
                            server
                                .serve_connection(TokioIo::new(stream), service)
                                .await
                                .ok();
                        }
                    }
                    None => {
                        server
                            .serve_connection(TokioIo::new(stream), service)
                            .await
                            .ok();
                    }
                }
            });
            connections.lock().unwrap().push(task);
        }
    });
    collector
}

/// The collector's answer to `request`, which it keeps in `seen`: `message`
/// framed, and the status `status` in its trailers.
async fn answered(
    request: hyper::Request<Incoming>,
    seen: &Seen,
    message: &[u8],
    status: &'static str,
) -> hyper::Response<Answer> {
    let path = request.uri().path().to_owned();
    let (parts, incoming) = request.into_parts();
    let read = body::read(incoming, 1 << 20).await.unwrap();
    seen.lock()
        .unwrap()
        .push((path, parts.headers, read.bytes.unwrap()));
    let mut trailers = hyper::HeaderMap::new();
    trailers.insert("grpc-status", HeaderValue::from_static(status));
    trailers.insert("grpc-message", HeaderValue::from_static("said"));
    let answer = Answer {
        message: Some(Bytes::from(grpc::framed(message))),
        trailers: Some(trailers),
    };
    hyper::Response::builder()
        .header("content-type", "application/grpc")
        .body(answer)
        .unwrap()
}

fn client() -> GrpcHttp {
    GrpcHttp::new(&Accepting::PUBLIC).unwrap()
}

/// A tracer of the service `notes` sending to `endpoint`.
fn tracer(endpoint: Endpoint) -> lunarlight_trace::Tracer {
    let clock = StoppedClock::at("2026-12-15T09:00:00Z".parse().unwrap());
    Tracing::new("notes", endpoint, FakeScrub::shipped()).start(clock, FakeRandom::seeded(3))
}

#[tokio::test]
async fn a_request_is_sent_over_http2_and_its_trailers_come_back_among_its_headers() {
    let (origin, seen) = collector(vec![0x0a, 0x02, 0x08, 0x01], "0").await;
    let grpc = client().wait(Duration::from_secs(5));
    let request = Request::new(Method::Post, SecretText::plain(format!("{origin}/a.B/C")))
        .header("content-type", SecretText::plain("application/grpc"))
        .body(grpc::framed(b"hi"));
    let response = grpc.send(request).await.unwrap();
    assert_eq!(response.status, 200);
    let said = |name: &str| response.headers.get(name).unwrap().expose().to_string();
    assert_eq!(said("grpc-status"), "0");
    assert_eq!(said("grpc-message"), "said");
    assert_eq!(
        grpc::unframed(response.body.as_deref().unwrap()),
        Some([0x0a, 0x02, 0x08, 0x01].as_slice())
    );
    {
        let seen = seen.lock().unwrap();
        assert_eq!(seen[0].0, "/a.B/C");
        assert_eq!(seen[0].2, grpc::framed(b"hi"));
        assert_eq!(seen[0].1["content-type"], "application/grpc");
    }
    // The same connection carries the next.
    let again = Request::new(Method::Post, SecretText::plain(format!("{origin}/a.B/C")));
    grpc.send(again).await.unwrap();
    assert!(format!("{grpc:?}").contains("connections: 1"));
    // An answer longer than the request reads comes back without its body.
    let short = Request::new(Method::Post, SecretText::plain(format!("{origin}/a.B/C"))).at_most(2);
    assert_eq!(grpc.send(short).await.unwrap().body, None);
}

#[tokio::test]
async fn a_tracer_exports_over_grpc_and_reads_the_collector_s_partial_success() {
    // A partial success that says one span was rejected.
    let (origin, seen) = collector(vec![0x0a, 0x02, 0x08, 0x01], "0").await;
    let tracer = tracer(Endpoint::grpc(origin, Signal::Traces));
    for _ in 0..2 {
        tracer.begin("job", Kind::Internal, None).unwrap().end();
    }
    assert_eq!(tracer.flush(&client()).await, Ok(1));
    let seen = seen.lock().unwrap();
    assert_eq!(seen[0].0, grpc::path(Signal::Traces));
    assert_eq!(seen[0].1["te"], "trailers");
}

#[tokio::test]
async fn a_status_other_than_ok_is_an_error_of_the_export() {
    let (origin, _) = collector(Vec::new(), "14").await;
    let tracer = tracer(Endpoint::grpc(origin, Signal::Traces));
    tracer.begin("job", Kind::Internal, None).unwrap().end();
    let failed = tracer.flush(&client()).await.unwrap_err();
    assert!(failed.may_pass());
    assert_eq!(failed.kind(), "failed");
}

#[tokio::test]
async fn a_secret_is_not_sent_in_cleartext_and_an_address_that_cannot_be_reached_is_said() {
    // The collector's whole address is a secret, as an endpoint holds it.
    let endpoint = Endpoint::grpc("http://127.0.0.1:9", Signal::Traces);
    let tracer = tracer(endpoint);
    tracer.begin("job", Kind::Internal, None).unwrap().end();
    let refused = tracer.flush(&client()).await.unwrap_err();
    assert_eq!(refused.kind(), "unanswered");
    let keyed = Request::new(
        Method::Post,
        SecretText::plain("http://collector.example:9/x"),
    )
    .header(
        "authorization",
        SecretText::secret(Secret::new("key".to_owned())),
    );
    let refused = client().send(keyed).await.unwrap_err();
    assert_eq!(refused.unanswered(), UnansweredKind::Refused);
    let unread = Request::new(Method::Post, SecretText::plain("ftp://host/x"));
    assert_eq!(
        client().send(unread).await.unwrap_err().unanswered(),
        UnansweredKind::Unsendable
    );
    let nowhere = Request::new(Method::Post, SecretText::plain("http://127.0.0.1:9/x"));
    assert_eq!(
        client().send(nowhere).await.unwrap_err().unanswered(),
        UnansweredKind::Unconnected
    );
    let held = Request::new(
        Method::Post,
        SecretText::plain("http://collector.invalid:9/x"),
    );
    let mut held = held;
    held.addresses = Some(vec!["127.0.0.1".parse().unwrap()]);
    assert_eq!(
        client().send(held).await.unwrap_err().unanswered(),
        UnansweredKind::Unconnected
    );
}

#[tokio::test]
async fn an_https_collector_that_does_not_answer_tls_is_not_reached() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!(
        "https://localhost:{}",
        listener.local_addr().unwrap().port()
    );
    tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        drop(stream);
    });
    let request = Request::new(Method::Post, SecretText::plain(format!("{origin}/x")));
    assert_eq!(
        client().send(request).await.unwrap_err().unanswered(),
        UnansweredKind::Unconnected
    );
}

/// What a request with `connect` to a collector that never answers TLS
/// came to on `grpc`, given five seconds at most.
async fn unanswered_with(grpc: &GrpcHttp, connect: Duration) -> HttpError {
    let silent = SilentHost::bound().unwrap();
    let url = format!("https://localhost:{}/x", silent.port());
    let request = Request {
        connect: Some(connect),
        ..Request::new(Method::Post, SecretText::plain(url))
    };
    let sent = tokio::time::timeout(Duration::from_secs(5), grpc.send(request)).await;
    sent.unwrap().unwrap_err()
}

#[tokio::test]
async fn a_connection_is_made_within_the_shorter_of_the_request_s_connect_and_the_wait() {
    let hour = Duration::from_secs(3600);
    let brief = Duration::from_millis(200);
    for (wait, connect) in [(hour, brief), (brief, hour)] {
        let unopened = unanswered_with(&client().wait(wait), connect).await;
        assert_eq!(unopened.unanswered(), UnansweredKind::Unconnected);
        assert!(unopened.reason().contains("in time"), "{unopened}");
    }
}

/// A certificate for `localhost` made for one test, the acceptor that shows
/// it offering `alpn`, and what a client that pins it accepts.
fn certified(alpn: &[&[u8]]) -> (TlsAcceptor, [u8; lunarlight_native::PIN]) {
    let made = rcgen::generate_simple_self_signed(["localhost".to_owned()]).unwrap();
    let der = made.cert.der().clone();
    let key = rustls::pki_types::PrivatePkcs8KeyDer::from(made.signing_key.serialize_der());
    let pin = lunarlight_native::pin(&der);
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let mut config = rustls::ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![der], key.into())
        .unwrap();
    config.alpn_protocols = alpn.iter().map(|protocol| protocol.to_vec()).collect();
    (TlsAcceptor::from(Arc::new(config)), pin)
}

/// A client that accepts the certificate of `pin` alone.
fn pinned(pin: [u8; lunarlight_native::PIN]) -> GrpcHttp {
    GrpcHttp::new(&Accepting {
        pins: Some(vec![pin]),
        ..Accepting::PUBLIC
    })
    .unwrap()
}

#[tokio::test]
async fn a_collector_over_tls_is_reached_where_it_speaks_http2_alone() {
    let (acceptor, pin) = certified(&[H2]);
    let collector = serving(vec![0x0a, 0x02, 0x08, 0x01], "0", Some(acceptor)).await;
    let request = Request::new(
        Method::Post,
        SecretText::plain(format!("{}/a.B/C", collector.origin)),
    )
    .header(
        "authorization",
        SecretText::secret(Secret::new("Bearer key".to_owned())),
    );
    let response = pinned(pin).send(request).await.unwrap();
    assert_eq!(response.status, 200);
    let (acceptor, pin) = certified(&[]);
    let plain = serving(Vec::new(), "0", Some(acceptor)).await;
    let request = Request::new(
        Method::Post,
        SecretText::plain(format!("{}/x", plain.origin)),
    );
    assert_eq!(
        pinned(pin).send(request).await.unwrap_err().unanswered(),
        UnansweredKind::Unconnected
    );
}

#[tokio::test]
async fn a_connection_is_kept_per_origin_and_made_again_once_it_closed() {
    let one = serving(Vec::new(), "0", None).await;
    let two = serving(Vec::new(), "0", None).await;
    let grpc = client();
    let to = |origin: &str| Request::new(Method::Post, SecretText::plain(format!("{origin}/x")));
    grpc.send(to(&one.origin)).await.unwrap();
    grpc.send(to(&one.origin)).await.unwrap();
    assert_eq!(one.accepted.load(Ordering::SeqCst), 1);
    grpc.send(to(&two.origin)).await.unwrap();
    assert_eq!(two.seen.lock().unwrap().len(), 1);
    assert_eq!(one.seen.lock().unwrap().len(), 2);
    // The collector ends its connection; the next request makes another.
    for task in one.connections.lock().unwrap().drain(..) {
        task.abort();
    }
    for _ in 0..100 {
        if grpc.connections().iter().all(|(_, send)| !send.is_closed()) {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }
    grpc.send(to(&one.origin)).await.unwrap();
    assert_eq!(one.accepted.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn two_first_requests_to_one_origin_keep_one_connection() {
    let one = serving(Vec::new(), "0", None).await;
    let grpc = client();
    let to = || Request::new(Method::Post, SecretText::plain(format!("{}/x", one.origin)));
    let (first, second) = tokio::join!(grpc.send(to()), grpc.send(to()));
    first.unwrap();
    second.unwrap();
    assert_eq!(grpc.connections().len(), 1);
    grpc.send(to()).await.unwrap();
    assert_eq!(grpc.connections().len(), 1);
    assert_eq!(one.seen.lock().unwrap().len(), 3);
}

#[test]
fn each_method_is_sent_as_http_spells_it() {
    let methods = [
        (Method::Get, HyperMethod::GET),
        (Method::Head, HyperMethod::HEAD),
        (Method::Post, HyperMethod::POST),
        (Method::Put, HyperMethod::PUT),
        (Method::Patch, HyperMethod::PATCH),
        (Method::Delete, HyperMethod::DELETE),
    ];
    for (ours, hypers) in methods {
        assert_eq!(method(ours), hypers);
    }
}

#[test]
fn a_secret_header_is_never_indexed_and_a_plain_one_may_be() {
    // What the collector reads loses the mark, so the request is read as it
    // is handed to hyper.
    let request = Request::new(Method::Get, SecretText::plain("http://localhost/x"))
        .header(
            "authorization",
            SecretText::secret(Secret::new("Bearer key".to_owned())),
        )
        .header("accept", SecretText::plain("application/grpc"));
    let outgoing = outgoing(&request, "http://localhost/x".parse().unwrap()).unwrap();
    assert!(outgoing.headers()["authorization"].is_sensitive());
    assert!(!outgoing.headers()["accept"].is_sensitive());
}

#[tokio::test]
async fn an_answer_as_long_as_the_request_reads_comes_back_whole() {
    let collector = serving(vec![0x0a, 0x02, 0x08, 0x01], "0", None).await;
    // The message framed is nine bytes.
    let request = Request::new(
        Method::Post,
        SecretText::plain(format!("{}/x", collector.origin)),
    )
    .at_most(9);
    let response = client().send(request).await.unwrap();
    assert_eq!(response.body.map(|body| body.len()), Some(9));
    let unwritable = Request::new(
        Method::Post,
        SecretText::plain(format!("{}/x", collector.origin)),
    )
    .header("x-note", SecretText::plain("a\nb"));
    assert_eq!(
        client().send(unwritable).await.unwrap_err().unanswered(),
        UnansweredKind::Unsendable
    );
}
