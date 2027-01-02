//! What the adapter keeps of a policy, beside the ports' promises.

use std::net::{IpAddr, Ipv4Addr};
use std::process::Command;
use std::time::Duration;

use lunarlight_egress::{Outward, Policy, Proxy, Timeout};
use lunarlight_egress_tokio::{BuildError, TokioDialer, client};
use lunarlight_http::{UnansweredKind, UnconnectedKind};
use lunarlight_secret::SecretText;
use lunarlight_socket::{Dial, Dialer as _, Stream as _};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpListener;

use crate::peer::{HOST, listening, served};

fn internal() -> Policy {
    Policy::STANDARD.outward(Outward::InternalAllowed)
}

#[test]
fn a_policy_that_cannot_be_kept_builds_no_client() {
    assert_eq!(
        client(Policy::STANDARD.outward(Outward::NamesUnchecked)).err(),
        Some(BuildError::Unchecked)
    );
    let proxied = Policy {
        proxy: Proxy::At(SecretText::plain("http://proxy.example:3128")),
        ..Policy::STANDARD
    };
    // Its tunnel goes to the address the policy checked, so a proxy keeps
    // connections out of internal addresses as well as no proxy does.
    assert!(client(proxied.clone()).is_ok());
    assert!(client(proxied.outward(Outward::InternalAllowed)).is_ok());
    let unreadable = Policy {
        proxy: Proxy::At(SecretText::plain("socks5://proxy.example")),
        ..internal()
    };
    assert_eq!(
        client(unreadable).err().map(|error| error.kind()),
        Some("proxy")
    );
    // No policy allows a secret in the clear, and a proxy's user is one.
    let told = Policy {
        proxy: Proxy::At(SecretText::plain("http://mail:s3cret@proxy.example:3128")),
        ..Policy::STANDARD
    };
    let refused = client(told).err().unwrap();
    assert_eq!(refused.kind(), "proxy");
    assert!(!refused.to_string().contains("s3cret"), "{refused}");
    let roots = Policy {
        roots: Some(lunarlight_egress::Roots {
            origin: "ca.pem".to_owned(),
            pem: String::new(),
        }),
        ..Policy::STANDARD
    };
    assert_eq!(client(roots).err().map(|error| error.kind()), Some("roots"));
}

/// The environment is a process's own, so this test runs itself again in one
/// whose environment names a proxy that cannot be read.
#[test]
fn the_environment_s_proxy_is_read_only_where_the_policy_says_so() {
    const NAME: &str = "policy::the_environment_s_proxy_is_read_only_where_the_policy_says_so";
    const INSIDE: &str = "LUNARLIGHT_TEST_PROXIED";
    if std::env::var_os(INSIDE).is_some() {
        let environment = Policy {
            proxy: Proxy::Environment,
            ..Policy::STANDARD
        };
        assert_eq!(
            client(environment).err().map(|error| error.kind()),
            Some("proxy")
        );
        assert!(client(Policy::STANDARD).is_ok());
        return;
    }
    let output = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", NAME, "--nocapture"])
        .env(INSIDE, "1")
        .env("HTTPS_PROXY", "socks5://proxy.example")
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let told = String::from_utf8_lossy(&output.stdout);
    assert!(told.contains("1 passed"), "{told}");
}

#[tokio::test]
async fn a_dial_is_made_to_the_checked_addresses_alone() {
    let native = TokioDialer::new(&Policy::STANDARD).unwrap();
    let (_listener, held) = listening(false);
    for (addresses, why) in [
        (None, "the addresses its host stands for were not checked"),
        (
            Some(Vec::new()),
            "its host stands for no address it may connect to",
        ),
    ] {
        let mut dial = held.clone();
        dial.addresses = addresses;
        let refused = native.dial(dial).await.err().unwrap();
        assert_eq!(refused.unanswered(), UnansweredKind::Refused);
        assert!(refused.to_string().contains(why), "{refused}");
    }
    let mut written = Dial::plain("127.0.0.2", held.port()).unwrap();
    written.addresses = held.addresses.clone();
    let refused = native.dial(written).await.err().unwrap();
    assert_eq!(
        refused.unanswered(),
        UnansweredKind::Refused,
        "an address is connected to as written"
    );
}

#[tokio::test]
async fn a_policy_that_allows_internal_addresses_connects_by_name() {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        socket.write_all(b"220 here\r\n").await.unwrap();
    });
    let outward = client(internal()).unwrap();
    let mut stream = outward
        .dial(Dial::plain("localhost", port).unwrap())
        .await
        .unwrap();
    let mut read = [0; 10];
    let mut stream_read = 0;
    while stream_read < read.len() {
        stream_read += stream.read(&mut read[stream_read..]).await.unwrap();
    }
    assert_eq!(&read, b"220 here\r\n");
    server.await.unwrap();
}

#[tokio::test]
async fn a_name_that_stands_for_nothing_is_unconnected() {
    // RFC 6761 §6.4: no name under `invalid` stands for an address.
    let outward = client(internal()).unwrap();
    let none = outward
        .dial(Dial::plain("nowhere.invalid", 25).unwrap())
        .await
        .err()
        .unwrap();
    assert_eq!(none.unanswered(), UnansweredKind::Unconnected);
}

#[tokio::test]
async fn nothing_listening_is_unconnected_and_silence_runs_out_of_time() {
    let native = TokioDialer::new(&Policy {
        connect: Timeout::new(Duration::from_millis(200)).unwrap(),
        ..served().policy
    })
    .unwrap();
    let (listener, dial) = listening(true);
    drop(listener);
    let none = native.dial(dial).await.err().unwrap();
    assert_eq!(none.unconnected(), Some(UnconnectedKind::Other));
    // Accepted by the system, and never spoken to: TLS waits for an answer.
    let (listener, dial) = listening(true);
    let silent = native.dial(dial).await.err().unwrap();
    assert_eq!(silent.unconnected(), Some(UnconnectedKind::TimedOut));
    drop(listener);
    // TLS begun over a plain connection never spoken to waits as long.
    let (listener, dial) = listening(false);
    let mut plain = native.dial(dial).await.unwrap();
    let late = plain.start_tls().await.err().unwrap();
    assert_eq!(late.unanswered(), UnansweredKind::TimedOut);
    assert!(
        late.to_string().contains("TLS did not begin in time"),
        "{late}"
    );
    drop(listener);
}

#[tokio::test]
async fn a_certificate_that_is_not_pinned_is_refused() {
    let elsewhere = served();
    let native = TokioDialer::new(&served().policy).unwrap();
    let (listener, dial) = listening(true);
    tokio::spawn(async move {
        let listener = TcpListener::from_std(listener).unwrap();
        let (socket, _) = listener.accept().await.unwrap();
        let _ = elsewhere.acceptor.accept(socket).await;
    });
    let refused = native.dial(dial).await.err().unwrap();
    assert_eq!(refused.unconnected(), Some(UnconnectedKind::Untrusted));
}

/// A proxy on loopback that answers one `CONNECT` with `status`, and is the
/// host it tunnels to: it greets, as a mail server does. What it was asked
/// is answered once it is done.
async fn proxy(status: &'static str) -> (u16, tokio::task::JoinHandle<String>) {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let task = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut asked = Vec::new();
        while !asked.ends_with(b"\r\n\r\n") {
            asked.push(socket.read_u8().await.unwrap());
        }
        let answer = format!("HTTP/1.1 {status}\r\n\r\n220 tunnelled\r\n");
        socket.write_all(answer.as_bytes()).await.unwrap();
        String::from_utf8(asked).unwrap()
    });
    (port, task)
}

fn through(port: u16) -> Policy {
    let url = format!("http://127.0.0.1:{port}");
    Policy {
        proxy: Proxy::At(SecretText::plain(url)),
        ..internal()
    }
}

#[tokio::test]
async fn a_proxy_under_a_policy_that_checks_names_is_asked_for_the_checked_address_alone() {
    let (port, asked) = proxy("200 Connection established").await;
    let only = Policy {
        outward: Outward::Only,
        ..through(port)
    };
    let native = TokioDialer::new(&only).unwrap();
    let refused = native
        .dial(Dial::plain(HOST, 587).unwrap())
        .await
        .err()
        .unwrap();
    assert_eq!(refused.unanswered(), UnansweredKind::Refused);
    assert!(
        refused.to_string().contains("were not checked"),
        "{refused}"
    );
    let mut dial = Dial::plain(HOST, 587).unwrap();
    dial.addresses = Some(vec![IpAddr::V4(Ipv4Addr::new(192, 0, 2, 7))]);
    let mut stream = native.dial(dial).await.unwrap();
    let mut greeting = [0; 15];
    let mut read = 0;
    while read < greeting.len() {
        read += stream.read(&mut greeting[read..]).await.unwrap();
    }
    assert_eq!(&greeting, b"220 tunnelled\r\n");
    let asked = asked.await.unwrap();
    assert!(
        asked.starts_with("CONNECT 192.0.2.7:587 HTTP/1.1\r\n"),
        "no name is sent to the proxy: {asked}"
    );
}

#[tokio::test]
async fn a_policy_s_proxy_tunnels_to_the_checked_address() {
    let (port, asked) = proxy("200 Connection established").await;
    let native = TokioDialer::new(&through(port)).unwrap();
    let mut dial = Dial::plain(HOST, 587).unwrap();
    dial.addresses = Some(vec![IpAddr::V4(Ipv4Addr::new(192, 0, 2, 7))]);
    let mut stream = native.dial(dial).await.unwrap();
    let mut greeting = [0; 15];
    let mut read = 0;
    while read < greeting.len() {
        read += stream.read(&mut greeting[read..]).await.unwrap();
    }
    assert_eq!(
        &greeting, b"220 tunnelled\r\n",
        "nothing of the proxy's answer is read"
    );
    assert_eq!(
        asked.await.unwrap(),
        "CONNECT 192.0.2.7:587 HTTP/1.1\r\nHost: 192.0.2.7:587\r\n\r\n"
    );
}

/// A proxy reached in the clear whose URL carries a user is refused, unless
/// the policy sends proxy credentials in the clear: then it is told who
/// asks as one over TLS is.
#[tokio::test]
async fn a_proxy_in_the_clear_is_told_who_asks_where_the_policy_sends_it_so() {
    let (port, asked) = proxy("200 Connection established").await;
    let url = format!("http://mail%2Bbox:s%40cret@127.0.0.1:{port}");
    let told = Policy {
        proxy: Proxy::At(SecretText::plain(url)),
        ..internal()
    };
    let refused = TokioDialer::new(&told).err().map(|error| error.kind());
    assert_eq!(refused, Some("proxy"));
    let native = TokioDialer::new(&told.proxy_credentials_in_the_clear()).unwrap();
    let mut dial = Dial::plain(HOST, 587).unwrap();
    dial.addresses = Some(vec![IpAddr::V4(Ipv4Addr::new(192, 0, 2, 7))]);
    let mut stream = native.dial(dial).await.unwrap();
    let mut greeting = [0; 15];
    let mut read = 0;
    while read < greeting.len() {
        read += stream.read(&mut greeting[read..]).await.unwrap();
    }
    assert_eq!(&greeting, b"220 tunnelled\r\n");
    assert_eq!(
        asked.await.unwrap(),
        "CONNECT 192.0.2.7:587 HTTP/1.1\r\nHost: 192.0.2.7:587\r\n\
         Proxy-Authorization: Basic bWFpbCtib3g6c0BjcmV0\r\n\r\n"
    );
}

/// An IPv6 address is written in brackets where a port follows it, or the
/// proxy reads its last group as the port.
#[tokio::test]
async fn an_ipv6_address_is_asked_of_a_proxy_in_brackets() {
    let (port, asked) = proxy("200 Connection established").await;
    let native = TokioDialer::new(&through(port)).unwrap();
    let stream = native.dial(Dial::plain("::1", 587).unwrap()).await.unwrap();
    drop(stream);
    assert_eq!(
        asked.await.unwrap(),
        "CONNECT [::1]:587 HTTP/1.1\r\nHost: [::1]:587\r\n\r\n"
    );
}

#[tokio::test]
async fn a_tunnel_the_proxy_refuses_is_unconnected_with_its_status() {
    let (port, _asked) = proxy("403 Forbidden").await;
    let native = TokioDialer::new(&through(port)).unwrap();
    let refused = native
        .dial(Dial::plain(HOST, 587).unwrap())
        .await
        .err()
        .unwrap();
    assert_eq!(refused.unanswered(), UnansweredKind::Unconnected);
    assert!(refused.to_string().contains("403"), "{refused}");
}

#[test]
fn what_it_connects_as_is_shown_and_never_the_proxy_s_user() {
    let told = Policy {
        proxy: Proxy::At(SecretText::plain(
            "https://mail%2Bbox:s%40cret@127.0.0.1:3128",
        )),
        ..internal()
    };
    let native = TokioDialer::new(&told).unwrap();
    let shown = format!("{native:?}");
    assert!(shown.contains("checks: false"), "{shown}");
    assert!(
        !shown.contains("cret") && !shown.contains("mail"),
        "{shown}"
    );
    assert_eq!(Policy::STANDARD.outward, Outward::Only);
}
