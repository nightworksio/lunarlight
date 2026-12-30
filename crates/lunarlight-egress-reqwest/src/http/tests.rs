use std::net::Ipv4Addr;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use lunarlight_egress::Timeout;
use lunarlight_http::{Credential, Method};
use lunarlight_secret::{Secret, SecretText};
use lunarlight_testkit::SilentHost;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpListener;

use super::*;
use crate::testing::{answer, get, serve};

const HERE: IpAddr = IpAddr::V4(Ipv4Addr::LOCALHOST);

fn http(policy: Policy) -> ReqwestHttp {
    ReqwestHttp::new(policy).unwrap()
}

/// A client that may reach this machine.
fn internal() -> ReqwestHttp {
    http(Policy::STANDARD.outward(Outward::InternalAllowed))
}

fn held(url: &str, addresses: &[IpAddr]) -> Request {
    Request {
        addresses: Some(addresses.to_vec()),
        ..get(url)
    }
}

/// Assembled rather than written out, so no value that reads as a credential
/// sits in this source.
fn token(parts: [&str; 2]) -> Secret<String> {
    Secret::named("HOOK", parts.concat())
}

async fn body_of(http: &ReqwestHttp, request: Request) -> String {
    let answered = http.send(request).await.unwrap();
    String::from_utf8(answered.body.unwrap()).unwrap()
}

/// How far a request to `url` got that nothing answered.
async fn got(http: &ReqwestHttp, url: &str) -> UnansweredKind {
    http.send(get(url)).await.unwrap_err().unanswered()
}

async fn unsent(http: &ReqwestHttp, request: Request) -> String {
    refused_as(http, request, UnansweredKind::Refused).await
}

/// Why `request` is not sent, where it goes unanswered as `kind`.
async fn refused_as(http: &ReqwestHttp, request: Request, kind: UnansweredKind) -> String {
    let error = http.send(request).await.unwrap_err();
    assert_eq!(error.unanswered(), kind, "{error}");
    error.reason().to_owned()
}

#[tokio::test]
async fn a_request_is_sent_as_given_and_its_response_read_back() {
    let (port, server) = serve(vec![answer("201 Created", "X-Test: yes\r\n", "made")]).await;
    let request = Request {
        method: Method::Post,
        ..get(&format!("http://127.0.0.1:{port}/items"))
    };
    let request = request
        .bearer(&Credential::new(token(["hunter", "2"])).unwrap())
        .body("{}");
    let answered = internal().send(request).await.unwrap();
    assert_eq!(answered.status, 201);
    assert_eq!(
        answered.headers.get("x-test").unwrap().expose().as_str(),
        "yes"
    );
    assert_eq!(answered.body.as_deref(), Some(&b"made"[..]));
    let asked = server.await.unwrap().remove(0);
    assert!(asked.starts_with("POST /items HTTP/1.1\r\n"), "{asked}");
    let sent = ["authorization: Bearer hunter", "2\r\n"].concat();
    assert!(asked.contains(&sent), "{asked}");
    assert!(asked.ends_with("\r\n\r\n{}"), "{asked}");
}

/// A value past ASCII is read a character for each byte, as Fetch reads
/// it: the UTF-8 of `é` is two characters, and no byte is replaced.
#[tokio::test]
async fn a_header_past_ascii_is_read_a_character_for_each_byte() {
    let (port, server) = serve(vec![answer("200 OK", "X-Note: caf\u{e9}\r\n", "")]).await;
    let answered = internal()
        .send(get(&format!("http://127.0.0.1:{port}/")))
        .await
        .unwrap();
    let note = answered.headers.get("x-note").unwrap().expose().to_string();
    assert_eq!(note, "caf\u{c3}\u{a9}");
    server.await.unwrap();
}

#[tokio::test]
async fn each_method_is_sent_as_http_spells_it() {
    let methods = [
        Method::Get,
        Method::Head,
        Method::Post,
        Method::Put,
        Method::Patch,
        Method::Delete,
    ];
    let (port, server) = serve(vec![answer("204 No Content", "", ""); 6]).await;
    for method in methods {
        let request = Request {
            method,
            ..get(&format!("http://127.0.0.1:{port}/"))
        };
        assert_eq!(internal().send(request).await.unwrap().status, 204);
    }
    for (asked, method) in server.await.unwrap().iter().zip(methods) {
        assert!(asked.starts_with(&format!("{method} / ")), "{asked}");
    }
}

/// The length a `HEAD` is answered with is that of a `GET`'s body, which is
/// not sent: the answer is read with an empty body, however long that is.
#[tokio::test]
async fn a_head_is_answered_without_a_body_whatever_length_it_names() {
    let head =
        "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: 1048576\r\nETag: \"x\"\r\n\r\n";
    let (port, server) = serve(vec![head.to_owned()]).await;
    let request = Request {
        method: Method::Head,
        ..get(&format!("http://127.0.0.1:{port}/blob"))
    };
    let answered = internal().send(request.at_most(1)).await.unwrap();
    assert_eq!(answered.status, 200);
    assert_eq!(answered.body.as_deref(), Some(&b""[..]));
    assert_eq!(
        answered
            .headers
            .get("content-length")
            .unwrap()
            .expose()
            .as_str(),
        "1048576"
    );
    let asked = server.await.unwrap().remove(0);
    assert!(asked.starts_with("HEAD /blob HTTP/1.1\r\n"), "{asked}");
}

/// The name stands for nothing anywhere, so only the addresses the request is
/// held to can have led here.
#[tokio::test]
async fn a_request_connects_to_the_addresses_it_is_held_to_and_asks_no_resolver() {
    let (port, server) = serve(vec![answer("200 OK", "", "held"); 2]).await;
    let http = http(Policy::STANDARD);
    let url = format!("http://service.invalid:{port}/");
    assert_eq!(body_of(&http, held(&url, &[HERE])).await, "held");
    let url = format!("http://127.0.0.1:{port}/");
    assert_eq!(body_of(&http, held(&url, &[HERE])).await, "held");
    let asked = server.await.unwrap().remove(0);
    let host = format!("host: service.invalid:{port}\r\n");
    assert!(asked.contains(&host), "{asked}");
}

#[tokio::test]
async fn a_request_that_was_not_checked_or_is_held_elsewhere_is_not_sent() {
    let http = http(Policy::STANDARD);
    let elsewhere = IpAddr::V4(Ipv4Addr::new(192, 0, 2, 7));
    assert_eq!(
        unsent(&http, get("http://127.0.0.1:9/")).await,
        "the addresses its host stands for were not checked"
    );
    // Held to no address at all, it is refused as every client refuses it.
    let nowhere = held("http://service.invalid/", &[]);
    let nowhere = refused_as(&http, nowhere, UnansweredKind::Unsendable).await;
    assert_eq!(nowhere, "there is no address it may connect to");
    for request in [
        held("http://127.0.0.1:9/", &[elsewhere]),
        held("http://127.1:9/", &[elsewhere]),
        held("http://[::1]:9/", &[HERE]),
    ] {
        assert_eq!(
            unsent(&http, request).await,
            "its host stands for no address it may connect to"
        );
    }
}

#[tokio::test]
async fn what_is_no_request_is_not_sent() {
    for request in [get("not a url"), get("ftp://127.0.0.1/")] {
        unsent(&internal(), request).await;
    }
    // A header that cannot be written as one is refused before anything is
    // asked, as every client refuses it.
    let broken = get("http://127.0.0.1:9/").header("X-Test", SecretText::plain("a\u{1}b"));
    let refused = broken.unsendable().unwrap();
    let unsendable = refused_as(&internal(), broken, UnansweredKind::Unsendable).await;
    assert_eq!(unsendable, refused.reason());
}

/// The URL reqwest is handed is the one the policy read, so the host, the
/// port and the path it sends are those that were judged, however the
/// request spelled them.
#[tokio::test]
async fn a_request_is_sent_to_its_url_as_the_policy_reads_it() {
    let (port, server) = serve(vec![answer("200 OK", "", "read")]).await;
    let url = format!("http://0x7f.1:{port}/a\\b/../c");
    assert_eq!(body_of(&internal(), get(&url)).await, "read");
    let asked = server.await.unwrap().remove(0);
    assert!(asked.starts_with("GET /a/c HTTP/1.1\r\n"), "{asked}");
    let host = format!("host: 127.0.0.1:{port}\r\n");
    assert!(asked.contains(&host), "{asked}");
}

/// The policy reads `xn--a` as the URL Standard does, as a name, and
/// reqwest's reader refuses it: what reqwest cannot read as it was judged
/// is not sent, as a URL nobody can read is not.
#[tokio::test]
async fn a_url_the_client_reads_otherwise_is_not_sent() {
    for (url, why) in [
        ("http://xn--a/", "the client cannot read its URL"),
        ("http://xn--a.example:9/", "the client cannot read its URL"),
        ("not a url", "its URL cannot be read"),
    ] {
        assert_eq!(unsent(&internal(), get(url)).await, why, "{url}");
    }
}

#[test]
fn a_url_is_read_once_and_handed_on_as_read() {
    let url = SecretText::plain("HTTPS://API.example:443/a\\b?q");
    let (judged, sent) = read(&url).unwrap();
    assert_eq!(judged.expose_href(), "https://api.example/a/b?q");
    assert_eq!(sent.as_str(), judged.expose_href());
}

#[tokio::test]
async fn a_redirect_is_answered_and_not_followed() {
    let moved = answer("302 Found", "Location: http://127.0.0.1:9/\r\n", "");
    let (port, server) = serve(vec![moved.clone(), moved]).await;
    let url = format!("http://127.0.0.1:{port}/");
    for request in [get(&url), held(&url, &[HERE])] {
        assert_eq!(internal().send(request).await.unwrap().status, 302);
    }
    assert_eq!(server.await.unwrap().len(), 2);
}

#[tokio::test]
async fn a_body_longer_than_the_request_reads_is_absent_whether_or_not_its_length_is_said() {
    let unsaid = |body| format!("HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n{body}");
    let answers = vec![
        answer("200 OK", "", "abcd"),
        answer("200 OK", "", "abcde"),
        unsaid("abcd"),
        unsaid("abcde"),
    ];
    let (port, server) = serve(answers).await;
    for expected in [Some(&b"abcd"[..]), None, Some(&b"abcd"[..]), None] {
        let request = get(&format!("http://127.0.0.1:{port}/")).at_most(4);
        let answered = internal().send(request).await.unwrap();
        assert_eq!(answered.status, 200);
        assert_eq!(answered.body.as_deref(), expected);
    }
    server.await.unwrap();
}

/// A body announced as longer than the request reads is not read, so a
/// server that breaks off before the end leaves an answer with no body,
/// where reading it would have found the connection broken.
#[tokio::test]
async fn a_body_announced_as_too_long_is_absent_however_it_ends() {
    let cut = "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: 1048576\r\n\r\nabcdef";
    let (port, server) = serve(vec![cut.to_owned()]).await;
    let request = get(&format!("http://127.0.0.1:{port}/")).at_most(11);
    let answered = internal().send(request).await.unwrap();
    assert_eq!((answered.status, answered.body), (200, None));
    server.await.unwrap();
}

/// A `304` names the length of a body it does not send.
#[tokio::test]
async fn a_status_with_no_content_is_answered_with_an_empty_body_whatever_length_it_names() {
    let unchanged =
        "HTTP/1.1 304 Not Modified\r\nConnection: close\r\nContent-Length: 1048576\r\n\r\n";
    let (port, server) = serve(vec![unchanged.to_owned()]).await;
    let request = get(&format!("http://127.0.0.1:{port}/")).at_most(1);
    let answered = internal().send(request).await.unwrap();
    assert_eq!((answered.status, answered.body), (304, Some(Vec::new())));
    server.await.unwrap();
}

/// What a request reading at most `most` bytes is answered by a server that
/// sends `parts` one at a time and says no length, and whether the server
/// could send them all.
async fn in_parts(most: usize, parts: Vec<Vec<u8>>, pause: Duration) -> (Option<Vec<u8>>, bool) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        stream.read_buf(&mut Vec::new()).await.unwrap();
        stream.write_all(b"HTTP/1.1 200 OK\r\n\r\n").await.unwrap();
        for part in parts {
            tokio::time::sleep(pause).await;
            if stream.write_all(&part).await.is_err() {
                return false;
            }
        }
        true
    });
    let request = get(&format!("http://127.0.0.1:{port}/")).at_most(most);
    let answered = internal().send(request).await.unwrap();
    (answered.body, server.await.unwrap())
}

#[tokio::test]
async fn a_body_is_measured_whole_and_not_by_its_parts() {
    let parts = || vec![b"abcdef".to_vec(), b"ghijkl".to_vec()];
    let pause = Duration::from_millis(50);
    let (body, _) = in_parts(12, parts(), pause).await;
    assert_eq!(body.as_deref(), Some(&b"abcdefghijkl"[..]));
    assert_eq!(in_parts(11, parts(), pause).await.0, None);
}

/// 64 MiB, far more than the buffers between the two hold, so the server can
/// send it all only to a client that goes on reading.
#[tokio::test]
async fn a_body_that_is_too_long_is_not_read_to_its_end() {
    let parts = vec![vec![b'a'; 1 << 20]; 64];
    assert_eq!(in_parts(10_000, parts, Duration::ZERO).await, (None, false));
}

/// The secret is one a URL spells percent-encoded, which no search for it
/// would find in a message.
#[tokio::test]
async fn a_host_that_cannot_be_reached_says_why_without_its_url() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);
    let url = SecretText::plain(format!("http://127.0.0.1:{port}/"))
        .and_secret(token(["hunter ", "two"]));
    let request = Request::new(Method::Get, url);
    let error = internal().send(request).await.unwrap_err();
    assert_eq!(error.unanswered(), UnansweredKind::Unconnected);
    assert!(error.reason().contains("refused"), "{error}");
    assert!(!error.reason().contains("hunter"), "{error}");
    assert!(!error.reason().contains("127.0.0.1"), "{error}");
}

/// A host that takes a connection, reads from it, and hangs up.
async fn hanging_up() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        stream.read_buf(&mut Vec::new()).await.unwrap();
    });
    port
}

#[tokio::test]
async fn a_host_that_hangs_up_once_connected_may_have_taken_the_request() {
    let port = hanging_up().await;
    let url = format!("http://127.0.0.1:{port}/");
    assert_eq!(got(&internal(), &url).await, UnansweredKind::Broken);
}

#[tokio::test]
async fn a_request_is_given_no_more_time_than_the_policy_gives() {
    let hour = Duration::from_secs(3600);
    let within = |connect, total| {
        http(Policy {
            connect: Timeout::new(connect).unwrap(),
            total: Some(Timeout::new(total).unwrap()),
            ..Policy::STANDARD.outward(Outward::InternalAllowed)
        })
    };
    let brief = Duration::from_millis(200);
    let silent = SilentHost::bound().unwrap();
    let url = format!("http://127.0.0.1:{}/", silent.port());
    assert_eq!(
        got(&within(hour, brief), &url).await,
        UnansweredKind::TimedOut
    );
    // It takes the connection and never answers the TLS handshake.
    let silent = SilentHost::bound().unwrap();
    let url = format!("https://127.0.0.1:{}/", silent.port());
    assert_eq!(
        got(&within(brief, hour), &url).await,
        UnansweredKind::Unconnected
    );
}

#[tokio::test]
async fn a_held_request_s_connection_is_given_the_time_its_lookup_left() {
    let hour = Duration::from_secs(3600);
    let brief = Duration::from_millis(200);
    let client = http(Policy {
        connect: Timeout::new(hour).unwrap(),
        ..Policy::STANDARD.outward(Outward::InternalAllowed)
    });
    // It takes the connection and never answers the TLS handshake.
    let silent = SilentHost::bound().unwrap();
    let url = format!("https://127.0.0.1:{}/", silent.port());
    let left = Request {
        connect: Some(brief),
        ..held(&url, &[HERE])
    };
    let sent = tokio::time::timeout(Duration::from_secs(5), client.send(left)).await;
    let unopened = sent.unwrap().unwrap_err();
    assert_eq!(unopened.unanswered(), UnansweredKind::Unconnected);
    // An answer that takes longer than that, once connected, is read whole.
    let pause = Duration::from_millis(150);
    let url = format!(
        "http://127.0.0.1:{}/",
        pausing(3, pause, Duration::ZERO).await
    );
    let slow = Request {
        connect: Some(brief),
        ..held(&url, &[HERE])
    };
    assert_eq!(body_of(&client, slow).await, "ab".repeat(3));
}

#[tokio::test]
async fn a_held_request_s_connection_is_given_no_more_than_the_policy_s_connect() {
    let hour = Duration::from_secs(3600);
    let client = http(Policy {
        connect: Timeout::new(Duration::from_millis(200)).unwrap(),
        ..Policy::STANDARD.outward(Outward::InternalAllowed)
    });
    // It takes the connection and never answers the TLS handshake.
    let silent = SilentHost::bound().unwrap();
    let url = format!("https://127.0.0.1:{}/", silent.port());
    let longer = Request {
        connect: Some(hour),
        ..held(&url, &[HERE])
    };
    let sent = tokio::time::timeout(Duration::from_secs(5), client.send(longer)).await;
    let unopened = sent.unwrap().unwrap_err();
    assert_eq!(unopened.unanswered(), UnansweredKind::Unconnected);
}

/// A host that answers with a head that says no length, then with `parts`
/// parts of its body, each after `pause`, and then waits `then` before it
/// hangs up.
async fn pausing(parts: usize, pause: Duration, then: Duration) -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        stream.read_buf(&mut Vec::new()).await.unwrap();
        stream.write_all(b"HTTP/1.1 200 OK\r\n\r\n").await.unwrap();
        for _ in 0..parts {
            tokio::time::sleep(pause).await;
            stream.write_all(b"ab").await.unwrap();
        }
        tokio::time::sleep(then).await;
    });
    port
}

#[tokio::test]
async fn a_request_with_no_total_is_given_up_on_at_the_idle_and_not_before() {
    let hour = Duration::from_secs(3600);
    let idle = Timeout::new(Duration::from_millis(300)).unwrap();
    let waiting = Policy::STANDARD.outward(Outward::InternalAllowed);
    let quiet = http(waiting.idle(idle).without_total());
    // It takes the request and never answers it.
    let silent = SilentHost::bound().unwrap();
    let url = format!("http://127.0.0.1:{}/", silent.port());
    assert_eq!(got(&quiet, &url).await, UnansweredKind::TimedOut);
    // It answers, and stops between two parts of the body.
    let url = format!(
        "http://127.0.0.1:{}/",
        pausing(2, Duration::ZERO, hour).await
    );
    assert_eq!(got(&quiet, &url).await, UnansweredKind::TimedOut);
    // Each part comes well within the idle, the whole of them past it.
    let pause = Duration::from_millis(50);
    let url = format!(
        "http://127.0.0.1:{}/",
        pausing(10, pause, Duration::ZERO).await
    );
    assert_eq!(body_of(&quiet, get(&url)).await, "ab".repeat(10));
}

/// The redirect and the answer it leads to are each well within the policy's
/// total, and the answer keeps coming: the deadline is over both.
#[tokio::test]
async fn a_request_led_to_an_answer_that_keeps_coming_is_given_up_on_at_the_deadline() {
    let pause = Duration::from_millis(20);
    let dripping = pausing(500, pause, Duration::ZERO).await;
    let onward = format!("Location: http://127.0.0.1:{dripping}/\r\n");
    let (port, _) = serve(vec![answer("302 Found", &onward, "")]).await;
    let policy = Policy {
        redirects: 1,
        ..Policy::STANDARD.outward(Outward::InternalAllowed)
    };
    let brief = Timeout::new(Duration::from_millis(300)).unwrap();
    let client = crate::client(policy.deadline(brief)).unwrap();
    let url = format!("http://127.0.0.1:{port}/");
    let passed = client.send(get(&url)).await.unwrap_err();
    assert_eq!(passed.unanswered(), UnansweredKind::TimedOut);
    assert_eq!(passed.reason(), Policy::DEADLINE_PASSED);
}

fn through(proxy: Proxy) -> Policy {
    Policy {
        proxy,
        ..Policy::STANDARD.outward(Outward::InternalAllowed)
    }
}

#[tokio::test]
async fn a_request_goes_through_the_proxy_a_policy_names() {
    let (port, server) = serve(vec![answer("200 OK", "", "proxied")]).await;
    let proxy = SecretText::plain(format!("http://127.0.0.1:{port}"));
    let http = http(through(Proxy::At(proxy)));
    let url = "http://service.invalid/x";
    assert_eq!(body_of(&http, get(url)).await, "proxied");
    assert_eq!(
        unsent(&http, held(url, &[HERE])).await,
        "it is held to addresses, and a proxy looks names up itself"
    );
    let asked = server.await.unwrap().remove(0);
    let line = "GET http://service.invalid/x HTTP/1.1\r\n";
    assert!(asked.starts_with(line), "{asked}");
}

#[test]
fn a_policy_that_leaves_names_unchecked_is_refused() {
    let policy = Policy::STANDARD.outward(Outward::NamesUnchecked);
    assert_eq!(ReqwestHttp::new(policy).err(), Some(BuildError::Unchecked));
}

#[test]
fn a_proxy_is_refused_where_internal_addresses_are() {
    let proxy = Proxy::At(SecretText::plain("http://proxy.example:3128"));
    for proxy in [proxy, Proxy::Environment] {
        let policy = Policy {
            proxy,
            ..Policy::STANDARD
        };
        assert_eq!(ReqwestHttp::new(policy).err(), Some(BuildError::Proxied));
    }
}

#[test]
fn a_proxy_that_is_no_url_is_refused_without_being_shown() {
    let url = SecretText::plain("http://ana:")
        .and_secret(token(["hunter", "2"]))
        .and("@exa mple:3128");
    let error = ReqwestHttp::new(through(Proxy::At(url))).unwrap_err();
    assert!(matches!(error, BuildError::Proxy { .. }), "{error}");
    assert!(!error.to_string().contains("hunter"), "{error}");
}

/// The policy reads the proxy's host `xn--a` as a name, as the URL Standard
/// does, and reqwest's reader refuses it: a proxy reqwest cannot read as
/// it was read is refused, as a request's URL is not sent.
#[test]
fn a_proxy_the_client_cannot_read_is_refused() {
    for proxy in ["http://xn--a:3128", "http://xn--a.example:3128"] {
        let policy = through(Proxy::At(SecretText::plain(proxy)));
        assert_eq!(
            ReqwestHttp::new(policy).err(),
            Some(BuildError::Proxy {
                reason: "the client cannot read its URL".to_owned()
            }),
            "{proxy}"
        );
    }
}

#[test]
fn a_user_is_told_to_a_proxy_over_https_alone() {
    let clear = SecretText::plain("http://ana:")
        .and_secret(token(["hunter", "2"]))
        .and("@proxy.example:3128");
    let error = ReqwestHttp::new(through(Proxy::At(clear))).unwrap_err();
    assert_eq!(error.kind(), "proxy");
    assert!(!error.to_string().contains("hunter"), "{error}");
    let secured = SecretText::plain("https://ana:")
        .and_secret(token(["hunter", "2"]))
        .and("@proxy.example:3128");
    assert!(ReqwestHttp::new(through(Proxy::At(secured))).is_ok());
    let anonymous = SecretText::plain("http://proxy.example:3128");
    assert!(ReqwestHttp::new(through(Proxy::At(anonymous))).is_ok());
}

/// A user in a proxy's URL crosses the network in the clear only where the
/// policy sends proxy credentials so, and then reqwest tells the proxy as
/// it tells one over TLS.
#[tokio::test]
async fn a_proxy_in_the_clear_is_told_who_asks_where_the_policy_sends_it_so() {
    let (port, server) = serve(vec![answer("200 OK", "", "proxied")]).await;
    let url = SecretText::plain("http://ana:")
        .and_secret(token(["s3c", "ret"]))
        .and(format!("@127.0.0.1:{port}"));
    let clear = through(Proxy::At(url)).proxy_credentials_in_the_clear();
    let http = http(clear);
    assert_eq!(
        body_of(&http, get("http://service.invalid/x")).await,
        "proxied"
    );
    let asked = server.await.unwrap().remove(0);
    assert!(
        asked.starts_with("GET http://service.invalid/x HTTP/1.1\r\n"),
        "{asked}"
    );
    let told = ["proxy-authorization: Basic YW5hOnMz", "Y3JldA==\r\n"].concat();
    assert!(asked.contains(&told), "{asked}");
    let environment = through(Proxy::Environment).proxy_credentials_in_the_clear();
    let named = made(environment, &[("http_proxy", "http://ana@proxy.example")]);
    assert!(named.is_ok());
}

/// What a client of `policy` is built as, `pairs` its environment.
fn made(policy: Policy, pairs: &[(&str, &str)]) -> Result<ReqwestHttp, BuildError> {
    let pairs: Vec<(String, String)> = pairs
        .iter()
        .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
        .collect();
    ReqwestHttp::made(policy, move |name| {
        let found = pairs.iter().find(|(named, _)| named == name);
        found.map(|(_, value)| value.clone())
    })
}

#[test]
fn the_environment_s_users_are_judged_as_a_policy_s_are() {
    let environment = through(Proxy::Environment);
    let clear = made(
        environment.clone(),
        &[("http_proxy", "http://ana@proxy.example")],
    );
    assert_eq!(clear.err().map(|error| error.kind()), Some("proxy"));
    let secured = made(
        environment.clone(),
        &[("ALL_PROXY", "https://ana@proxy.example")],
    );
    assert!(secured.is_ok());
    assert!(made(environment, &[("HTTPS_PROXY", "")]).is_ok());
}

/// `NO_PROXY` is read as every native adapter reads it, a port included.
#[tokio::test]
async fn a_host_no_proxy_names_is_reached_directly() {
    let (proxy, server) = serve(vec![answer("200 OK", "", "proxied")]).await;
    let (port, direct) = serve(vec![answer("200 OK", "", "direct"); 2]).await;
    let http = made(
        through(Proxy::Environment),
        &[
            ("HTTP_PROXY", &format!("http://127.0.0.1:{proxy}")),
            ("NO_PROXY", &format!("localhost:{port}, 192.0.2.0/24")),
        ],
    )
    .unwrap();
    let url = format!("http://localhost:{port}/");
    assert_eq!(body_of(&http, get(&url)).await, "direct");
    let held = held(&format!("http://localhost:{port}/"), &[HERE]);
    assert_eq!(body_of(&http, held).await, "direct");
    let elsewhere = "http://service.invalid/x";
    assert_eq!(body_of(&http, get(elsewhere)).await, "proxied");
    assert_eq!(
        unsent(&http, held_to(elsewhere)).await,
        "it is held to addresses, and a proxy looks names up itself"
    );
    assert_eq!(server.await.unwrap().len(), 1);
    assert_eq!(direct.await.unwrap().len(), 2);
}

fn held_to(url: &str) -> Request {
    held(url, &[HERE])
}

/// A policy that takes the environment's proxy where the environment names
/// none sends a request held to addresses as it is held.
#[tokio::test]
async fn a_request_is_held_to_its_addresses_where_no_proxy_is_named() {
    let (port, server) = serve(vec![answer("200 OK", "", "direct")]).await;
    let http = made(through(Proxy::Environment), &[]).unwrap();
    let held = held(&format!("http://service.invalid:{port}/"), &[HERE]);
    assert_eq!(body_of(&http, held).await, "direct");
    assert_eq!(server.await.unwrap().len(), 1);
}

/// The environment is a process's own, so this test runs itself again in one
/// whose environment names a proxy.
#[tokio::test]
async fn the_environment_s_proxy_is_taken_only_where_the_policy_says_so() {
    const NAME: &str =
        "http::tests::the_environment_s_proxy_is_taken_only_where_the_policy_says_so";
    const INSIDE: &str = "LUNARLIGHT_TEST_PROXIED";
    if std::env::var_os(INSIDE).is_some() {
        let (port, _server) = serve(vec![answer("200 OK", "", "direct"); 2]).await;
        let url = format!("http://127.0.0.1:{port}/");
        assert_eq!(body_of(&internal(), get(&url)).await, "direct");
        let held = held(&format!("http://service.invalid:{port}/"), &[HERE]);
        assert_eq!(body_of(&http(Policy::STANDARD), held).await, "direct");
        let proxied = http(through(Proxy::Environment));
        assert_eq!(body_of(&proxied, get(&url)).await, "proxied");
        return;
    }
    let (port, server) = serve(vec![answer("200 OK", "", "proxied")]).await;
    let inside = tokio::task::spawn_blocking(move || {
        let proxy = format!("http://127.0.0.1:{port}");
        Command::new(std::env::current_exe().unwrap())
            .args(["--exact", NAME, "--nocapture"])
            .env(INSIDE, "1")
            .env("HTTP_PROXY", &proxy)
            .env("http_proxy", &proxy)
            .env_remove("NO_PROXY")
            .env_remove("no_proxy")
            .env_remove("REQUEST_METHOD")
            .output()
            .unwrap()
    });
    let output = inside.await.unwrap();
    assert!(output.status.success(), "{output:?}");
    assert_eq!(server.await.unwrap().len(), 1);
}

#[test]
fn a_client_is_shown_by_its_policy() {
    let policy = Policy::STANDARD;
    assert_eq!(
        format!("{:?}", http(policy.clone())),
        format!("ReqwestHttp {{ policy: {policy:?}, .. }}")
    );
}

/// reqwest reaches a proxy in the clear at the host and the port `native`
/// read, however its URL spells them, and tells it who asks in the words
/// `native` wrote of its user.
#[tokio::test]
async fn a_proxy_in_the_clear_is_reached_where_native_read_it() {
    let (port, server) = serve(vec![answer("200 OK", "", "proxied")]).await;
    let url = SecretText::plain("HTTP://ana:")
        .and_secret(token(["s3c", "ret"]))
        .and(format!("@0x7f.1:{port}"));
    let environment = through(Proxy::Environment).proxy_credentials_in_the_clear();
    let http = made(environment, &[("http_proxy", &url.expose())]).unwrap();
    let asked = "http://service.invalid/x";
    assert_eq!(body_of(&http, get(asked)).await, "proxied");
    let asked = server.await.unwrap().remove(0);
    let told = ["proxy-authorization: Basic YW5hOnMz", "Y3JldA==\r\n"].concat();
    assert!(asked.contains(&told), "{asked}");
    // An address of IPv6 is handed on in its brackets.
    let six = [("http_proxy", "http://[0:0::1]:3128")];
    assert!(made(through(Proxy::Environment), &six).is_ok());
}

/// A host on loopback that keeps each connection open and answers every
/// `GET` on it, and how many connections it accepted.
async fn keeping() -> (u16, Arc<AtomicUsize>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let accepted = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&accepted);
    tokio::spawn(async move {
        loop {
            let (mut stream, _) = listener.accept().await.unwrap();
            counted.fetch_add(1, Ordering::SeqCst);
            tokio::spawn(async move {
                let mut seen = Vec::new();
                while stream.read_buf(&mut seen).await.unwrap_or(0) > 0 {
                    while let Some(end) = seen.windows(4).position(|four| four == b"\r\n\r\n") {
                        seen.drain(..end + 4);
                        let kept = "HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok";
                        stream.write_all(kept.as_bytes()).await.unwrap();
                    }
                }
            });
        }
    });
    (port, accepted)
}

#[tokio::test]
async fn an_unheld_request_is_sent_on_the_kept_connections_unless_its_connect_is_shorter() {
    let client = internal();
    let (port, accepted) = keeping().await;
    let url = format!("http://127.0.0.1:{port}/");
    let policy = Policy::STANDARD.connect.get();
    let asking = |connect: Option<Duration>| Request {
        connect,
        ..get(&url)
    };
    // None of its own, the policy's, or longer: the one kept connection.
    for connect in [None, Some(policy), Some(policy * 2)] {
        assert_eq!(body_of(&client, asking(connect)).await, "ok");
    }
    assert_eq!(accepted.load(Ordering::SeqCst), 1);
    // Shorter: a client of that time, and a connection of its own, which
    // the same time asked again keeps.
    for _ in 0..3 {
        assert_eq!(body_of(&client, asking(Some(policy / 2))).await, "ok");
    }
    assert_eq!(accepted.load(Ordering::SeqCst), 2);
    assert_eq!(client.shorter_kept(), [step(policy / 2)]);
    // Another shorter time is another client.
    assert_eq!(body_of(&client, asking(Some(policy / 4))).await, "ok");
    assert_eq!(accepted.load(Ordering::SeqCst), 3);
}

#[tokio::test]
async fn no_more_clients_of_a_shorter_connect_are_kept_than_a_few_and_the_one_used_longest_ago_goes()
 {
    let client = internal();
    let (port, accepted) = keeping().await;
    let url = format!("http://127.0.0.1:{port}/");
    let asking = |millis: u64| Request {
        connect: Some(Duration::from_millis(millis)),
        ..get(&url)
    };
    // Steps of 896, 1792, 2560, 3584 and 4096 ms.
    for millis in [1_000, 2_000, 3_000, 4_000, 1_000, 5_000] {
        assert_eq!(body_of(&client, asking(millis)).await, "ok");
    }
    // 1 s was used again before 5 s came, so 2 s went.
    let kept = [2_560, 3_584, 896, 4_096].map(Duration::from_millis);
    assert_eq!(client.shorter_kept(), kept);
    assert_eq!(accepted.load(Ordering::SeqCst), 5);
    assert_eq!(body_of(&client, asking(2_000)).await, "ok");
    assert_eq!(accepted.load(Ordering::SeqCst), 6);
}

#[tokio::test]
async fn through_an_egress_a_steady_connect_of_the_caller_s_keeps_one_connection() {
    let policy = Policy::STANDARD.outward(Outward::InternalAllowed);
    let resolver = lunarlight_native::SystemResolver::within(policy.connect.get());
    let egress = lunarlight_egress::Egress::new(internal(), resolver, policy.clone());
    let (port, accepted) = keeping().await;
    let url = format!("http://127.0.0.1:{port}/");
    for connect in [policy.connect.get(), policy.connect.get() * 2] {
        for _ in 0..3 {
            let asking = Request {
                connect: Some(connect),
                ..get(&url)
            };
            let answered = egress.send(asking).await.unwrap();
            assert_eq!(answered.body.as_deref(), Some(&b"ok"[..]));
        }
    }
    assert_eq!(accepted.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn an_unheld_request_s_shorter_connect_holds() {
    let hour = Duration::from_secs(3600);
    let client = http(Policy {
        connect: Timeout::new(hour).unwrap(),
        ..Policy::STANDARD.outward(Outward::InternalAllowed)
    });
    // It takes the connection and never answers the TLS handshake.
    let silent = SilentHost::bound().unwrap();
    let url = format!("https://127.0.0.1:{}/", silent.port());
    let brief = Request {
        connect: Some(Duration::from_millis(200)),
        ..get(&url)
    };
    let sent = tokio::time::timeout(Duration::from_secs(5), client.send(brief)).await;
    let unopened = sent.unwrap().unwrap_err();
    assert_eq!(unopened.unanswered(), UnansweredKind::Unconnected);
}

#[tokio::test]
async fn a_connect_that_drifts_as_a_deadline_s_does_keeps_one_client() {
    let client = internal();
    let (port, accepted) = keeping().await;
    let url = format!("http://127.0.0.1:{port}/");
    let asking = |micros: u64| Request {
        connect: Some(Duration::from_micros(micros)),
        ..get(&url)
    };
    // What a deadline leaves, less each request: all in the step of 3584 ms.
    for micros in [3_987_400, 3_941_000, 3_902_900, 3_700_000, 3_584_000] {
        assert_eq!(body_of(&client, asking(micros)).await, "ok");
    }
    assert_eq!(client.shorter_kept(), [Duration::from_millis(3_584)]);
    assert_eq!(accepted.load(Ordering::SeqCst), 1);
    // Rounded down, never up: just short of it is the step below.
    assert_eq!(body_of(&client, asking(3_583_999)).await, "ok");
    let kept = [3_584, 3_072].map(Duration::from_millis);
    assert_eq!(client.shorter_kept(), kept);
    assert_eq!(accepted.load(Ordering::SeqCst), 2);
}

#[test]
fn a_connect_rounds_down_to_one_of_four_steps_in_each_doubling() {
    let steps = [
        (0, 0),
        (999, 0),
        (1_000, 1),
        (2_000, 2),
        (3_999, 3),
        (4_000, 4),
        (7_999, 7),
        (8_000, 8),
        (9_999, 8),
        (10_000, 10),
        (2_559_999, 2_048),
        (2_560_000, 2_560),
        (3_987_000, 3_584),
        (4_096_000, 4_096),
    ];
    for (micros, millis) in steps {
        let given = Duration::from_micros(micros);
        assert_eq!(step(given), Duration::from_millis(millis), "{given:?}");
        assert!(step(given) <= given, "{given:?}");
    }
    // The longest time is read as the most milliseconds there are, 7 × 2⁶¹ its step.
    assert_eq!(step(Duration::MAX), Duration::from_millis(7 << 61));
}

#[tokio::test]
async fn a_connect_under_a_millisecond_is_given_up_on_at_once() {
    let hour = Duration::from_secs(3600);
    let client = http(Policy {
        connect: Timeout::new(hour).unwrap(),
        ..Policy::STANDARD.outward(Outward::InternalAllowed)
    });
    // It takes the connection and never answers the TLS handshake.
    let silent = SilentHost::bound().unwrap();
    let url = format!("https://127.0.0.1:{}/", silent.port());
    let under = Request {
        connect: Some(Duration::from_micros(500)),
        ..get(&url)
    };
    // Without the call's own bound the handshake is waited for past the
    // outer one, which is no answer at all.
    let sent = tokio::time::timeout(Duration::from_secs(5), client.send(under)).await;
    let unopened = sent.unwrap().unwrap_err();
    assert_eq!(unopened.unanswered(), UnansweredKind::Unconnected);
    assert_eq!(client.shorter_kept(), [Duration::ZERO]);
}

#[tokio::test]
async fn a_client_built_while_another_call_kept_one_for_the_same_time_gives_way() {
    let client = internal();
    let (port, accepted) = keeping().await;
    let url = format!("http://127.0.0.1:{port}/");
    let connect = Duration::from_millis(3_584);
    let first = client.unheld(connect).unwrap();
    let response = first.get(&url).send().await.unwrap();
    assert_eq!(response.text().await.unwrap(), "ok");
    // Built by a call that raced the first, and kept by none.
    let raced = builder(&client.policy, &client.tls).build().unwrap();
    let given = client.shorter.keep(connect, raced);
    let response = given.get(&url).send().await.unwrap();
    assert_eq!(response.text().await.unwrap(), "ok");
    // The first call's client, and its connection.
    assert_eq!(client.shorter_kept(), [connect]);
    assert_eq!(accepted.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn requests_held_to_the_same_addresses_keep_their_connections() {
    let client = http(Policy::STANDARD);
    let (port, accepted) = keeping().await;
    let url = format!("http://service.invalid:{port}/");
    let policy = Policy::STANDARD.connect.get();
    // The same set in another order, or with an address twice, is the same
    // client, and its one connection. The client made first answers in its
    // request's order, so this machine is tried first.
    let other = IpAddr::from([127, 0, 0, 2]);
    for addresses in [
        [HERE, other, other],
        [other, HERE, HERE],
        [HERE, other, HERE],
    ] {
        assert_eq!(body_of(&client, held(&url, &addresses)).await, "ok");
    }
    assert_eq!(accepted.load(Ordering::SeqCst), 1);
    assert_eq!(client.held_kept(), [(vec![HERE, other], policy)]);
    // Another set of addresses is another client, and a connection of its
    // own: no pool holds one its requests may not reach.
    assert_eq!(body_of(&client, held(&url, &[HERE])).await, "ok");
    assert_eq!(accepted.load(Ordering::SeqCst), 2);
    let kept = [(vec![HERE, other], policy), (vec![HERE], policy)];
    assert_eq!(client.held_kept(), kept);
}

#[test]
fn a_held_client_is_kept_by_its_set_of_addresses_and_its_step_of_connect() {
    let client = http(Policy::STANDARD);
    let policy = Policy::STANDARD.connect.get();
    let (a, b) = (IpAddr::from([192, 0, 2, 1]), IpAddr::from([192, 0, 2, 2]));
    client.held(&[b, a, b], policy).unwrap();
    client.held(&[a, b], policy * 2).unwrap();
    // What a deadline leaves, a little less each time: one step, rounded
    // down, and the policy's own never rounded.
    client.held(&[a], Duration::from_micros(3_987_400)).unwrap();
    client.held(&[a], Duration::from_micros(3_941_000)).unwrap();
    let step = Duration::from_millis(3_584);
    assert_eq!(client.held_kept(), [(vec![a, b], policy), (vec![a], step)]);
}

#[test]
fn no_more_held_clients_are_kept_than_a_few_and_the_one_used_longest_ago_goes() {
    let client = http(Policy::STANDARD);
    let connect = Policy::STANDARD.connect.get();
    let at = |last: u8| vec![IpAddr::from([192, 0, 2, last])];
    for last in 0..16 {
        client.held(&at(last), connect).unwrap();
    }
    // The first is used again before a seventeenth comes, so the second goes.
    client.held(&at(0), connect).unwrap();
    client.held(&at(16), connect).unwrap();
    let kept: Vec<_> = client.held_kept().into_iter().map(|(set, _)| set).collect();
    let expected: Vec<_> = (2..16).chain([0, 16]).map(at).collect();
    assert_eq!(HELD, 16);
    assert_eq!(kept, expected);
}
