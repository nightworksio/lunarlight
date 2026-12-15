use std::borrow::Cow;
use std::convert::Infallible;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};

use bytes::Bytes;
use hyper::body::{Frame, Incoming};
use hyper::server::conn::http2 as server;
use hyper::service::service_fn;
use lunarlight_secret::Secret;
use lunarlight_testkit::{FakeClock, FakeRandom};
use lunarlight_trace::{Endpoint, Kind, Scrub, Signal, Tracing, grpc};
use tokio::net::TcpListener;

use super::*;

/// A scrubber that keeps every text as it is.
struct Kept;

impl Scrub for Kept {
    fn text<'t>(&self, text: &'t str) -> Cow<'t, str> {
        Cow::Borrowed(text)
    }

    fn value(&self, _: &mut serde_json::Value) {}
}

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

/// A collector over HTTP/2 with prior knowledge on a port of its own, each
/// call answered with `message` framed and the status `status`; and what
/// it was sent.
async fn collector(message: Vec<u8>, status: &'static str) -> (String, Seen) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let seen: Seen = Arc::default();
    let kept = Arc::clone(&seen);
    tokio::spawn(async move {
        loop {
            let (stream, _) = listener.accept().await.unwrap();
            let (seen, message) = (Arc::clone(&kept), message.clone());
            let service = service_fn(move |request: hyper::Request<Incoming>| {
                let (seen, message) = (Arc::clone(&seen), message.clone());
                async move {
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
                        message: Some(Bytes::from(grpc::framed(&message))),
                        trailers: Some(trailers),
                    };
                    let response = hyper::Response::builder()
                        .header("content-type", "application/grpc")
                        .body(answer)
                        .unwrap();
                    Ok::<_, Infallible>(response)
                }
            });
            tokio::spawn(
                server::Builder::new(TokioExecutor::new())
                    .serve_connection(TokioIo::new(stream), service),
            );
        }
    });
    (origin, seen)
}

fn client() -> Grpc {
    Grpc::new(&Accepting::PUBLIC).unwrap()
}

/// A tracer of the service `notes` sending to `endpoint`.
fn tracer(endpoint: Endpoint) -> lunarlight_trace::Tracer {
    let clock = FakeClock::at("2026-12-15T09:00:00Z".parse().unwrap());
    Tracing::new("notes", endpoint, Kept).start(clock, FakeRandom::seeded(3))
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
