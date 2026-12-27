use std::collections::VecDeque;
use std::num::NonZeroU32;
use std::sync::Mutex;

use lunarlight_encoding::encode_base64;
use lunarlight_moth::{App, Peer};
use lunarlight_native::{Accepting, Roots, client};
use lunarlight_testkit::Scratch;
use tokio::io::{AsyncWriteExt as _, DuplexStream, duplex};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::oneshot;
use tokio::task::JoinSet;
use tokio::time::Instant;
use tokio_rustls::TlsConnector;
use tokio_rustls::rustls::pki_types::ServerName;

use super::*;
use crate::connections::{Connections, Terms};
use crate::doors::{Door, Listener, Through};
use crate::serve::{Background, serve};
use crate::testing::{Kept, redacted, said};
#[cfg(feature = "host")]
use crate::{Backend, Config, Host};
use crate::{Beside, Server};

/// A certificate for `name` and its key, made for one test.
fn made(name: &str) -> Held {
    let made = rcgen::generate_simple_self_signed([name.to_owned()]).unwrap();
    let pem = |label: &str, der: &[u8]| {
        let body = encode_base64(der);
        format!("-----BEGIN {label}-----\n{body}\n-----END {label}-----\n")
    };
    Held {
        chain: pem("CERTIFICATE", made.cert.der()),
        key: Secret::new(pem("PRIVATE KEY", &made.signing_key.serialize_der())),
    }
}

/// The authorities a certificate that signed itself is, `of` it.
fn roots(of: &Held) -> Roots<'_> {
    Roots {
        origin: "a test",
        pem: &of.chain,
    }
}

/// A client that trusts the service of `service`, shows `shows` and offers
/// `protocols`.
fn connector(service: &Held, shows: Option<&Held>, protocols: &[&str]) -> TlsConnector {
    let accepting = Accepting {
        roots: Some(roots(service)),
        identity: shows.map(Held::identity),
        ..Accepting::PUBLIC
    };
    let mut config = client(&accepting).unwrap();
    config.alpn_protocols = protocols.iter().map(|name| (*name).into()).collect();
    TlsConnector::from(Arc::new(config))
}

/// The name the tests' service is reached by.
fn service() -> ServerName<'static> {
    ServerName::try_from("notes.example").unwrap()
}

/// A request for `/` after which the connection closes.
const ASKED: &[u8] = b"GET / HTTP/1.1\r\nHost: notes.example\r\nConnection: close\r\n\r\n";

/// What `connector` is answered over a connection to `address`, and the
/// protocol the two agreed on; or none where the handshake or the answer
/// failed.
async fn answered(
    connector: &TlsConnector,
    address: std::net::SocketAddr,
) -> Option<(String, Option<Vec<u8>>)> {
    let stream = TcpStream::connect(address).await.unwrap();
    let mut stream = connector.connect(service(), stream).await.ok()?;
    let agreed = stream.get_ref().1.alpn_protocol().map(<[u8]>::to_vec);
    if agreed.as_deref() == Some(b"h2") {
        return Some((String::new(), agreed));
    }
    stream.write_all(ASKED).await.ok()?;
    let mut answer = String::new();
    stream.read_to_string(&mut answer).await.ok()?;
    Some((answer, agreed))
}

/// Serves `app` over `tls` as `connections` say, and what `asking` a client of
/// its address comes to.
async fn served<T>(
    app: App<()>,
    tls: Tls,
    connections: Connections,
    asking: impl AsyncFnOnce(std::net::SocketAddr) -> T,
) -> T {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let (stop, stopped) = oneshot::channel::<()>();
    let server = Server::new().tls(tls).connections(connections);
    let serving = server.serve_on(app, listener, async {
        stopped.await.ok();
    });
    let asking = async {
        let answered = asking(address).await;
        stop.send(()).ok();
        answered
    };
    let (ran, answered) = tokio::join!(serving, asking);
    ran.unwrap();
    answered
}

/// An application that answers with the client it sees.
fn seeing() -> App<()> {
    let seen = |peer: Option<Peer>| async move {
        peer.map_or("nobody".to_owned(), |peer| peer.address().to_string())
    };
    App::new(()).get("/", seen).unwrap()
}

#[tokio::test]
async fn an_application_is_served_over_tls_in_http_2_only_where_it_is_named() {
    let held = made("notes.example");
    let tls = Tls::new(held.identity()).unwrap();
    let mut both = Connections::new();
    let streams = NonZeroU32::MIN;
    both.protocols = Protocols::OneAndTwo { streams };
    for (connections, h2) in [(Connections::new(), None), (both, Some(&b"h2"[..]))] {
        served(seeing(), tls.clone(), connections, async |address| {
            for offered in [&["http/1.1"][..], &[]] {
                let connector = connector(&held, None, offered);
                let (answer, agreed) = answered(&connector, address).await.unwrap();
                assert!(answer.starts_with("HTTP/1.1 200 OK\r\n"), "{answer}");
                assert!(answer.ends_with("\r\n\r\n127.0.0.1"), "{answer}");
                // It is told the connection is over TLS.
                assert!(answer.contains("strict-transport-security: "), "{answer}");
                assert_eq!(agreed, offered.first().map(|name| name.as_bytes().to_vec()));
            }
            // A client of HTTP/2 alone is refused where it is not named.
            let connector = connector(&held, None, &["h2"]);
            let agreed = answered(&connector, address)
                .await
                .map(|(_, agreed)| agreed);
            assert_eq!(agreed.flatten().as_deref(), h2);
        })
        .await;
    }
}

#[tokio::test]
async fn a_handler_takes_the_certificate_a_client_showed_and_refuses_one_that_showed_none() {
    let (held, known) = (made("notes.example"), made("client.example"));
    let app = || {
        App::new(())
            .get("/", |shown: ClientCertificate| async move {
                assert_eq!(pin(shown.der()), shown.pin());
                format!("{shown:?}")
            })
            .unwrap()
    };
    let tls = |clients| Tls::new(held.identity()).unwrap().clients(clients).unwrap();
    let connections = Connections::new();
    let asks = async |address| {
        let shows = connector(&held, Some(&known), &[]);
        let (answer, _) = answered(&shows, address).await.unwrap();
        assert!(answer.contains("\r\n\r\nClientCertificate("), "{answer}");
        assert_eq!(answer.rsplit('(').next().unwrap().len(), PIN * 2 + 1);
        answered(&connector(&held, None, &[]), address).await
    };
    let asked = tls(Clients::Asked(roots(&known)));
    let (refused, _) = served(app(), asked, connections, &asks).await.unwrap();
    assert!(refused.starts_with("HTTP/1.1 403 "), "{refused}");
    let needed = tls(Clients::Needed(roots(&known)));
    let refused = served(app(), needed, connections, &asks).await;
    assert!(refused.is_none(), "its handshake is refused");
}

#[test]
fn a_guard_reads_the_certificate_a_client_showed_where_it_did() {
    let (mut request, ()) = http::Request::new(()).into_parts();
    assert_eq!(ClientCertificate::of(&request), None);
    let shown = ClientCertificate(Arc::from(&b"in DER"[..]));
    request.extensions.insert(shown.clone());
    assert_eq!(ClientCertificate::of(&request), Some(&shown));
}

/// A listener that hands over what a test gave it, in order.
struct Given(VecDeque<DuplexStream>);

impl Listener for Given {
    type Stream = DuplexStream;

    fn poll_accept(
        &mut self,
        _: &mut std::task::Context<'_>,
    ) -> std::task::Poll<std::io::Result<(DuplexStream, Option<std::net::IpAddr>)>> {
        match self.0.pop_front() {
            Some(stream) => std::task::Poll::Ready(Ok((stream, None))),
            None => std::task::Poll::Pending,
        }
    }
}

/// Serves `tls` to the client of `far` until `asking` is done: what that came
/// to, and what the host said.
async fn handshaking<T>(tls: Tls, far: DuplexStream, asking: impl Future<Output = T>) -> (T, Kept) {
    let (notes, kept) = redacted();
    let (stop, stopped) = oneshot::channel::<()>();
    let through = Through::over(tls, Protocols::One);
    let listener = Given(VecDeque::from([far]));
    let background = Background {
        tasks: JoinSet::new(),
        stopping: watch::channel(false).0,
    };
    let terms = Terms {
        connections: Connections::new(),
        grace: Duration::from_secs(1),
    };
    let doors = vec![Door { listener, through }];
    let stop_told = async {
        stopped.await.ok();
    };
    let serving = serve(
        Arc::new(seeing()),
        doors,
        stop_told,
        background,
        terms,
        &notes,
    );
    let asking = async {
        let answered = asking.await;
        stop.send(()).ok();
        answered
    };
    let ((), answered) = tokio::join!(serving, asking);
    (answered, kept)
}

#[tokio::test(start_paused = true)]
async fn a_handshake_has_the_time_of_a_head_and_a_stop_waits_for_none() {
    let tls = Tls::new(made("notes.example").identity()).unwrap();
    // A client that says nothing is let go of.
    let (mut near, far) = duplex(1_024);
    let began = Instant::now();
    let closed = async { near.read_to_end(&mut Vec::new()).await.unwrap() };
    let (read, kept) = handshaking(tls.clone(), far, closed).await;
    assert_eq!((read, began.elapsed()), (0, Duration::from_secs(30)));
    let late = "debug a TLS handshake was not done in time";
    assert_eq!(said(&kept), [late, "info stopped"]);
    // One that speaks no TLS fails it, and is noted.
    let (mut near, far) = duplex(1_024);
    let spoken = async {
        near.write_all(ASKED).await.unwrap();
        near.read_to_end(&mut Vec::new()).await.ok();
    };
    let ((), kept) = handshaking(tls.clone(), far, spoken).await;
    let failed = said(&kept).remove(0);
    assert!(
        failed.starts_with("debug a TLS handshake failed: "),
        "{failed}"
    );
    // One under way as the process stops is not waited for.
    let (_near, far) = duplex(1_024);
    let began = Instant::now();
    let waiting = tokio::time::sleep(Duration::from_secs(5));
    let ((), kept) = handshaking(tls, far, waiting).await;
    assert_eq!(began.elapsed(), Duration::from_secs(5));
    assert_eq!(said(&kept), ["info stopped"]);
}

/// Whether a client that trusts `held` alone agrees with `tls`.
async fn agrees(tls: &Tls, held: &Held) -> bool {
    let (near, far) = duplex(65_536);
    let connector = connector(held, None, &[]);
    let connecting = connector.connect(service(), near);
    let accepting = tls.acceptor(Protocols::One).accept(far);
    let (connected, accepted) = tokio::join!(connecting, accepting);
    connected.is_ok() && accepted.is_ok()
}

/// Until the files were read again once more, and had settled.
async fn minute() {
    tokio::time::sleep(AGAIN.saturating_add(Duration::from_secs(5))).await;
}

#[tokio::test(start_paused = true)]
async fn a_renewed_certificate_is_shown_with_no_restart() {
    let made_in = Scratch::new("lunarlight-moth-tokio-tls").unwrap();
    let [first, second] = [(); 2].map(|()| made("notes.example"));
    made_in.write("chain.pem", &first.chain).unwrap();
    made_in.write("key.pem", first.key.expose()).unwrap();
    let at = |name: &str| made_in.path().join(name);
    let tls = Tls::from_files(at("chain.pem"), at("key.pem"));
    let tls = tls.await.unwrap();
    let (notes, kept) = redacted();
    let (stop, told) = watch::channel(false);
    let renewing = tokio::spawn(renewing(tls.clone(), told, notes));
    minute().await;
    assert_eq!(said(&kept), Vec::<String>::new(), "nothing changed");
    // The certificate is written, and its key not yet.
    made_in.write("chain.pem", &second.chain).unwrap();
    minute().await;
    assert!(agrees(&tls, &first).await);
    let lines = said(&kept);
    assert_eq!(lines.len(), 1);
    let stays = "warning the certificate was not read again, and the one there is stays: ";
    assert!(lines[0].starts_with(stays), "{lines:?}");
    made_in.write("key.pem", second.key.expose()).unwrap();
    minute().await;
    assert!(agrees(&tls, &second).await);
    assert!(!agrees(&tls, &first).await);
    let changed = "info the certificate changed, and is shown from the next connection on";
    assert_eq!(said(&kept)[1..], [changed]);
    minute().await;
    assert_eq!(said(&kept).len(), 2, "it is told of once");
    tokio::fs::remove_file(at("key.pem")).await.unwrap();
    minute().await;
    assert!(said(&kept)[2].starts_with(stays));
    assert!(agrees(&tls, &second).await);
    stop.send_replace(true);
    renewing.await.unwrap();
}

#[tokio::test(start_paused = true)]
async fn a_chain_that_is_still_written_is_not_shown_until_it_is_whole() {
    let made_in = Scratch::new("lunarlight-moth-tokio-tls-written").unwrap();
    let [first, second] = [(); 2].map(|()| made("notes.example"));
    made_in.write("chain.pem", &first.chain).unwrap();
    made_in.write("key.pem", first.key.expose()).unwrap();
    let at = |name: &str| made_in.path().join(name);
    let tls = Tls::from_files(at("chain.pem"), at("key.pem"));
    let tls = tls.await.unwrap();
    let (notes, kept) = redacted();
    let (stop, told) = watch::channel(false);
    let renewing = tokio::spawn(renewing(tls, told, notes));
    // As the minute passes the chain is one that could be shown, and half a
    // second later there is more of it.
    let part = format!("{}\n", first.chain);
    made_in.write("chain.pem", &part).unwrap();
    tokio::time::sleep(AGAIN + SETTLED / 2).await;
    made_in.write("chain.pem", part + &second.chain).unwrap();
    tokio::time::sleep(SETTLED).await;
    assert_eq!(said(&kept), Vec::<String>::new());
    minute().await;
    let changed = "info the certificate changed, and is shown from the next connection on";
    assert_eq!(said(&kept), [changed]);
    stop.send_replace(true);
    renewing.await.unwrap();
}

#[tokio::test(start_paused = true)]
async fn a_process_that_stops_waits_for_no_certificate_that_is_written() {
    let made_in = Scratch::new("lunarlight-moth-tokio-tls-stopped").unwrap();
    let held = made("notes.example");
    made_in.write("chain.pem", &held.chain).unwrap();
    made_in.write("key.pem", held.key.expose()).unwrap();
    let at = |name: &str| made_in.path().join(name);
    let tls = Tls::from_files(at("chain.pem"), at("key.pem"));
    let tls = tls.await.unwrap();
    made_in.write("chain.pem", "half of one").unwrap();
    let (notes, kept) = redacted();
    let (stop, told) = watch::channel(false);
    let stopping = async {
        tokio::time::sleep(AGAIN + SETTLED / 2).await;
        stop.send_replace(true);
    };
    tokio::join!(renewing(tls, told, notes), stopping);
    assert_eq!(said(&kept), Vec::<String>::new());
}

#[tokio::test]
async fn a_clone_shows_another_and_one_of_no_files_reads_none_again() {
    let [first, second] = [(); 2].map(|()| made("notes.example"));
    let tls = Tls::new(first.identity()).unwrap();
    assert_eq!(format!("{tls:?}"), "Tls { .. }");
    tls.clone().show(second.identity()).unwrap();
    assert!(agrees(&tls, &second).await);
    let (_stop, told) = watch::channel(false);
    renewing(tls, told, redacted().0).await;
}

#[tokio::test]
async fn a_file_that_is_no_certificate_s_is_refused_by_its_path() {
    let made_in = Scratch::new("lunarlight-moth-tokio-tls-read").unwrap();
    let most = usize::try_from(MOST).unwrap();
    made_in.write("whole.pem", "a".repeat(most)).unwrap();
    made_in.write("long.pem", "a".repeat(most) + "a").unwrap();
    let whole = text(&made_in.path().join("whole.pem")).await.unwrap();
    assert_eq!(whole.len(), most);
    for (name, why) in [("long.pem", "it is longer than"), ("none.pem", "")] {
        let path = made_in.path().join(name);
        let refused = Tls::from_files(&path, &path).await.unwrap_err();
        assert_eq!(refused.kind(), "certificate");
        let said = refused.to_string();
        assert!(
            said.contains(&format!("{}: {why}", path.display())),
            "{said}"
        );
    }
}

#[tokio::test]
async fn a_listener_beside_the_first_speaks_tls_of_its_own() {
    let held = made("notes.example");
    let tls = Tls::new(held.identity()).unwrap();
    let [first, beside] = [
        TcpListener::bind("127.0.0.1:0").await.unwrap(),
        TcpListener::bind("127.0.0.1:0").await.unwrap(),
    ];
    let address = beside.local_addr().unwrap();
    let lines = Arc::new(Mutex::new(Vec::new()));
    let into = Arc::clone(&lines);
    let (stop, stopped) = oneshot::channel::<()>();
    let server = Server::new()
        .beside(Beside::tls(beside, tls))
        .notes(move |line| into.lock().unwrap().push(line.to_string()));
    let serving = server.serve_on(seeing(), first, async {
        stopped.await.ok();
    });
    let asking = async {
        let answered = answered(&connector(&held, None, &[]), address).await;
        stop.send(()).ok();
        answered.unwrap().0
    };
    let (ran, answer) = tokio::join!(serving, asking);
    ran.unwrap();
    assert!(answer.ends_with("\r\n\r\n127.0.0.1"), "{answer}");
    let said = format!("info listening over TLS on {address}");
    assert!(lines.lock().unwrap().contains(&said));
}

#[cfg(feature = "host")]
#[tokio::test]
async fn a_process_with_a_database_speaks_tls_too() {
    let held = made("notes.example");
    let tls = Tls::new(held.identity()).unwrap();
    let host = Host::open(Config::new(Backend::Memory)).await.unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let (stop, stopped) = oneshot::channel::<()>();
    let serving = Box::pin(host.tls(tls).serve_on(seeing(), listener, async {
        stopped.await.ok();
    }));
    let asking = async {
        let answered = answered(&connector(&held, None, &[]), address).await;
        stop.send(()).ok();
        answered.unwrap().0
    };
    let (served, answer) = tokio::join!(serving, asking);
    served.unwrap();
    assert!(answer.ends_with("\r\n\r\n127.0.0.1"), "{answer}");
}
