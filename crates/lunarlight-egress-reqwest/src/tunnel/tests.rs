use std::time::Duration;

use lunarlight_egress::{Identity, Outward, Pin, Proxy, Roots, Timeout};
use lunarlight_http::{Http as _, HttpError, Method, Request};
use lunarlight_secret::SecretText;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;
use tokio_rustls::TlsAcceptor;

use super::*;
use crate::http::ReqwestHttp;
use crate::pin;
use crate::testing::{Made, answer, certificate, certificate_for, served};

/// What a proxy and the host behind it were told: the proxy's `CONNECT`,
/// read over its TLS, whether a certificate was shown to each, and the
/// request the host read.
#[derive(Debug, Default)]
struct Told {
    connect: String,
    shown_to_the_proxy: bool,
    shown_to_the_host: bool,
    asked: String,
}

/// The host behind a proxy: over TLS with `acceptor`, or in the clear,
/// answering with `answer`, and holding the connection open after it where
/// it `stalls`.
struct Host {
    acceptor: Option<TlsAcceptor>,
    answer: String,
    stalls: bool,
}

fn over_tls(acceptor: TlsAcceptor) -> Host {
    Host {
        acceptor: Some(acceptor),
        answer: answer("200 OK", "", "tunnelled"),
        stalls: false,
    }
}

/// A proxy on loopback reached over TLS with `proxy`, which answers one
/// `CONNECT` with `status` and is then `host`. What it was told is
/// answered once it is done.
async fn proxy(proxy: TlsAcceptor, status: &'static str, host: Host) -> (u16, JoinHandle<Told>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let task = tokio::spawn(async move {
        let mut told = Told::default();
        let (socket, _) = listener.accept().await.unwrap();
        let Ok(mut outer) = proxy.accept(socket).await else {
            return told;
        };
        told.shown_to_the_proxy = outer.get_ref().1.peer_certificates().is_some();
        let mut connect = Vec::new();
        while !connect.ends_with(b"\r\n\r\n") {
            connect.push(outer.read_u8().await.unwrap());
        }
        told.connect = String::from_utf8(connect).unwrap();
        let answer = format!("HTTP/1.1 {status}\r\n\r\n");
        outer.write_all(answer.as_bytes()).await.unwrap();
        outer.flush().await.unwrap();
        if !status.starts_with('2') {
            return told;
        }
        match host.acceptor {
            Some(acceptor) => {
                let Ok(mut inner) = acceptor.accept(outer).await else {
                    return told;
                };
                told.shown_to_the_host = inner.get_ref().1.peer_certificates().is_some();
                if host.stalls {
                    let mut asked = [0; 1];
                    let _ = inner.read(&mut asked).await;
                    inner.write_all(host.answer.as_bytes()).await.unwrap();
                    inner.flush().await.unwrap();
                    std::future::pending::<()>().await;
                }
                told.asked = served(inner, &host.answer).await;
            }
            None => told.asked = served(outer, &host.answer).await,
        }
        told
    });
    (port, task)
}

/// A policy whose proxy is the one on `port`, told who asks, and which
/// trusts each of `roots`.
fn through(port: u16, roots: &[&Made]) -> Policy {
    let url = format!("https://ana:s3cret@127.0.0.1:{port}");
    Policy {
        proxy: Proxy::At(SecretText::plain(url)),
        roots: Some(Roots {
            origin: "roots.pem".to_owned(),
            pem: roots.iter().map(|made| made.pem()).collect(),
        }),
        ..Policy::STANDARD.outward(Outward::InternalAllowed)
    }
}

async fn sent(policy: Policy, url: &str) -> Result<lunarlight_http::Response, HttpError> {
    let request = Request::new(Method::Get, SecretText::plain(url));
    ReqwestHttp::made(policy, |_| None)
        .unwrap()
        .send(request)
        .await
}

fn pinning(policy: Policy, host: &Made) -> Policy {
    let pins: Vec<Pin> = vec![pin(&host.der)];
    Policy {
        pins: Some(pins),
        ..policy
    }
}

/// A pin is the host's certificate, which no proxy shows: a proxy whose
/// certificate the roots trust is reached, and the host behind it is still
/// held to its pin.
#[tokio::test]
async fn a_proxy_is_checked_against_the_policy_s_roots_and_never_the_host_s_pins() {
    let at = certificate_for("127.0.0.1");
    let host = certificate();
    let (port, told) = proxy(
        at.acceptor(None),
        "200 Connection established",
        over_tls(host.acceptor(None)),
    )
    .await;
    let policy = pinning(through(port, &[&at]), &host);
    let answered = sent(policy, "https://service.example/x?y=1").await.unwrap();
    assert_eq!(answered.body.as_deref(), Some(&b"tunnelled"[..]));
    let told = told.await.unwrap();
    assert_eq!(
        told.connect,
        "CONNECT service.example:443 HTTP/1.1\r\nHost: service.example:443\r\n\
         Proxy-Authorization: Basic YW5hOnMzY3JldA==\r\n\r\n"
    );
    assert!(
        told.asked.starts_with("GET /x?y=1 HTTP/1.1\r\n"),
        "{told:?}"
    );
    assert!(told.asked.contains("host: service.example\r\n"), "{told:?}");
    assert!(told.asked.contains("accept: */*\r\n"), "{told:?}");

    let elsewhere = certificate();
    let (port, _told) = proxy(
        at.acceptor(None),
        "200 Connection established",
        over_tls(elsewhere.acceptor(None)),
    )
    .await;
    let policy = pinning(through(port, &[&at]), &host);
    let refused = sent(policy, "https://service.example/").await.unwrap_err();
    assert_eq!(
        refused.unconnected(),
        Some(UnconnectedKind::Untrusted),
        "a host behind the proxy that is not pinned is refused: {refused}"
    );
}

/// The identity says who connects to the host: a proxy that asks who
/// connects is shown none, and the host behind it is shown the identity.
#[tokio::test]
async fn a_proxy_is_shown_none_of_the_host_s_identity() {
    let at = certificate_for("127.0.0.1");
    let host = certificate();
    let client = certificate_for("client.example");
    let (port, told) = proxy(
        at.acceptor(Some(&client)),
        "200 Connection established",
        over_tls(host.acceptor(Some(&client))),
    )
    .await;
    let policy = Policy {
        identity: Some(Identity::new(client.pem(), client.key_pem())),
        ..through(port, &[&at, &host])
    };
    let answered = sent(policy, "https://service.example:8443/").await.unwrap();
    assert_eq!(answered.status, 200);
    let told = told.await.unwrap();
    assert!(told.connect.starts_with("CONNECT service.example:8443 "));
    assert!(
        told.asked.contains("host: service.example:8443\r\n"),
        "{told:?}"
    );
    assert!(!told.shown_to_the_proxy, "the proxy was shown the identity");
    assert!(
        told.shown_to_the_host,
        "the host was not shown the identity"
    );
}

#[tokio::test]
async fn a_request_in_the_clear_goes_through_the_tunnel_in_the_clear_unless_certificates_are_pinned()
 {
    let at = certificate_for("127.0.0.1");
    let clear = Host {
        acceptor: None,
        answer: answer("200 OK", "", "in the clear"),
        stalls: false,
    };
    let (port, told) = proxy(at.acceptor(None), "200 OK", clear).await;
    let answered = sent(through(port, &[&at]), "http://[2001:db8::7]/").await;
    assert_eq!(
        answered.unwrap().body.as_deref(),
        Some(&b"in the clear"[..])
    );
    let told = told.await.unwrap();
    assert!(
        told.connect
            .starts_with("CONNECT [2001:db8::7]:80 HTTP/1.1\r\n"),
        "{told:?}"
    );
    assert!(told.asked.contains("host: [2001:db8::7]\r\n"), "{told:?}");
    assert!(told.asked.contains("accept: */*\r\n"), "{told:?}");

    let pinned = pinning(through(1, &[&at]), &certificate());
    let refused = sent(pinned, "http://service.example/").await.unwrap_err();
    assert_eq!(refused.unanswered(), UnansweredKind::Refused);
    assert!(
        refused.to_string().contains("nothing in the clear"),
        "{refused}"
    );
}

#[tokio::test]
async fn a_host_that_hangs_up_behind_the_tunnel_broke_off() {
    let at = certificate_for("127.0.0.1");
    let host = certificate();
    let silent = Host {
        acceptor: Some(host.acceptor(None)),
        answer: String::new(),
        stalls: false,
    };
    let (port, _told) = proxy(at.acceptor(None), "200 OK", silent).await;
    let broken = sent(through(port, &[&at, &host]), "https://service.example/")
        .await
        .unwrap_err();
    assert_eq!(broken.unanswered(), UnansweredKind::Broken, "{broken}");
}

#[tokio::test]
async fn a_tunnel_the_proxy_refuses_is_unconnected_with_its_status() {
    let at = certificate_for("127.0.0.1");
    let host = over_tls(certificate().acceptor(None));
    let (port, _told) = proxy(at.acceptor(None), "403 Forbidden", host).await;
    let refused = sent(through(port, &[&at]), "https://service.example/")
        .await
        .unwrap_err();
    assert_eq!(refused.unanswered(), UnansweredKind::Unconnected);
    assert!(refused.to_string().contains("403"), "{refused}");
}

#[tokio::test]
async fn a_tunnel_is_given_the_policy_s_time_to_open_and_its_request_the_policy_s_time_to_end() {
    let at = certificate_for("127.0.0.1");
    let silent = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = silent.local_addr().unwrap().port();
    let policy = Policy {
        connect: Timeout::new(Duration::from_millis(200)).unwrap(),
        ..through(port, &[&at])
    };
    let unopened = sent(policy, "https://service.example/").await.unwrap_err();
    assert_eq!(unopened.unconnected(), Some(UnconnectedKind::TimedOut));
    assert!(unopened.to_string().contains("in the time"), "{unopened}");
    drop(silent);

    let host = certificate();
    let stalled = Host {
        acceptor: Some(host.acceptor(None)),
        answer: "HTTP/1.1 200 OK\r\nContent-Length: 10\r\n\r\nab".to_owned(),
        stalls: true,
    };
    let (port, _told) = proxy(at.acceptor(None), "200 OK", stalled).await;
    let policy = Policy {
        total: Some(Timeout::new(Duration::from_millis(300)).unwrap()),
        ..through(port, &[&at, &host])
    };
    let unfinished = sent(policy, "https://service.example/").await.unwrap_err();
    assert_eq!(
        unfinished.unanswered(),
        UnansweredKind::TimedOut,
        "{unfinished}"
    );
}

#[tokio::test]
async fn a_tunnel_opens_within_the_request_s_connect_where_it_is_shorter() {
    let at = certificate_for("127.0.0.1");
    let silent = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = silent.local_addr().unwrap().port();
    let policy = Policy {
        connect: Timeout::new(Duration::from_secs(3600)).unwrap(),
        ..through(port, &[&at])
    };
    let request = Request {
        connect: Some(Duration::from_millis(200)),
        ..Request::new(Method::Get, SecretText::plain("https://service.example/"))
    };
    let http = ReqwestHttp::made(policy, |_| None).unwrap();
    let sent = tokio::time::timeout(Duration::from_secs(5), http.send(request)).await;
    let unopened = sent.unwrap().unwrap_err();
    assert_eq!(unopened.unconnected(), Some(UnconnectedKind::TimedOut));
    // The time it was given is said, the caller's and not the policy's.
    assert!(unopened.to_string().contains("given, 200 ms"), "{unopened}");
    // The request was only built by a client: the kept one, and no other.
    assert_eq!(http.shorter_kept(), Vec::<Duration>::new());
    drop(silent);
}

#[tokio::test]
async fn a_tunnel_s_request_with_no_total_is_given_up_on_once_its_service_goes_quiet() {
    let at = certificate_for("127.0.0.1");
    let host = certificate();
    let brief = Timeout::new(Duration::from_millis(300)).unwrap();
    // The one says nothing once asked, the other stops between two parts.
    for answer in ["", "HTTP/1.1 200 OK\r\nContent-Length: 10\r\n\r\nab"] {
        let quiet = Host {
            acceptor: Some(host.acceptor(None)),
            answer: answer.to_owned(),
            stalls: true,
        };
        let (port, _told) = proxy(at.acceptor(None), "200 OK", quiet).await;
        let policy = through(port, &[&at, &host]).idle(brief).without_total();
        let unfinished = sent(policy, "https://service.example/").await.unwrap_err();
        assert_eq!(
            unfinished.unanswered(),
            UnansweredKind::TimedOut,
            "{answer}"
        );
        assert!(
            unfinished.to_string().contains("between two parts"),
            "{unfinished}"
        );
    }
}
