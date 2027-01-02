use std::time::Duration;

use lunarlight_clock::Timer as _;
use lunarlight_egress::{Outward, Policy};
use lunarlight_log::Level;
use lunarlight_moth::App;
use lunarlight_rand::Random as _;
use lunarlight_secret::Secret;
use lunarlight_store::{Dialect, Kv as _, Sql as _};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::oneshot;

use super::*;
use crate::Beside;
use crate::config::Backend;
use lunarlight_moth_hyper::testing::{said, send};
use lunarlight_store::address::DATABASE_URL;

/// A process over a database in memory.
async fn opened() -> Host {
    Host::open(Config::new(Backend::Memory)).await.unwrap()
}

#[tokio::test]
async fn a_process_hands_out_its_database_its_egress_its_clock_and_its_randomness() {
    let host = opened().await;
    assert_eq!(host.config().listen.to_string(), "127.0.0.1:8080");
    assert_eq!(host.store().dialect(), Dialect::Sqlite);

    let kv = host.kv("notes");
    kv.lay_out().await.unwrap();
    let key = ["greeting".to_owned()];
    let stamp = kv.set_if(&key, b"hello".to_vec(), None).await.unwrap();
    assert!(stamp.is_some());
    let kept = kv.get(&key).await.unwrap().unwrap();
    assert_eq!(kept.value, b"hello");

    // Each clone of the egress is held to the one policy.
    drop((host.http(), host.sockets()));

    let queue = host.queue();
    queue.lay_out().await.unwrap();
    send(&*queue, &[("a", 1)]).await.unwrap();
    let errands = lunarlight_moth_hyper::testing::errands().unwrap();
    let claimed = queue.claim(&errands).await.unwrap();
    assert_eq!(claimed.len(), 1);

    assert!(host.clock().now().as_second() > 1_700_000_000);
    let mut drawn = [0_u8; 16];
    host.random().fill(&mut drawn).unwrap();
    assert_ne!(drawn, [0_u8; 16]);
    host.timer().sleep(Duration::from_millis(1)).await;
}

#[tokio::test]
async fn a_process_shows_where_it_listens_and_its_database_and_no_configuration() {
    let address = Secret::named(DATABASE_URL, "sqlite::memory:");
    let host = Host::open(Config::new(Backend::from_address(address).unwrap()))
        .await
        .unwrap();
    assert_eq!(
        format!("{host:?}"),
        "Host { listen: 127.0.0.1:8080, store: Store { dialect: Sqlite, .. }, .. }"
    );
}

#[tokio::test]
async fn a_policy_that_cannot_be_built_is_refused_before_the_database_is_opened() {
    let mut config = Config::new(Backend::Memory);
    config.egress = Policy::default().outward(Outward::NamesUnchecked);
    let refused = Host::open(config).await.unwrap_err();
    assert_eq!(refused.kind(), "egress");
}

#[tokio::test]
async fn a_database_that_cannot_be_reached_is_refused_without_its_password() {
    let address = Secret::named(
        "DATABASE_URL",
        "postgres://moth:hunter2@127.0.0.1:1/moth?sslmode=disable",
    );
    let refused = Host::open(Config::new(Backend::from_address(address).unwrap()))
        .await
        .unwrap_err();
    assert_eq!(refused.kind(), "store");
    let source = std::error::Error::source(&refused).unwrap().to_string();
    assert!(!source.contains("hunter2"), "{source}");
    assert!(!format!("{refused:?}").contains("hunter2"));
}

#[tokio::test]
async fn a_queue_whose_messages_are_claimed_for_no_time_is_refused() {
    let mut config = Config::new(Backend::Memory);
    config.polling.claims.visibility = Duration::from_micros(999);
    let refused = Host::open(config).await.unwrap_err();
    assert_eq!(refused.kind(), "visibility");
}

#[tokio::test]
async fn the_queue_is_made_as_the_polling_says() {
    let mut config = Config::new(Backend::Memory);
    config.polling.claims.batch = 3;
    config.polling.claims.remembered = Duration::from_secs(7);
    let host = Host::open(config).await.unwrap();
    assert_eq!(
        format!("{:?}", host.queue()),
        "SqlQueue { visibility: 300000, remembered: 7000, batch: 3, .. }"
    );
}

#[tokio::test]
async fn what_a_process_says_of_itself_goes_where_and_through_what_it_is_told() {
    let (notes, kept) = lunarlight_moth_hyper::testing::kept(None);
    let sink = Arc::clone(&notes.sink);
    let redactor = Redactor::builder()
        .known(vec![Secret::new("swordfish")])
        .build()
        .unwrap();
    let host = opened()
        .await
        .notes(move |line: &Line| sink(line))
        .redactor(redactor);
    host.notes.write(Level::Info, "the password is swordfish");
    let said = said(&kept);
    let [note] = said.as_slice() else {
        panic!("one note: {said:?}");
    };
    assert!(note.starts_with("info the password is "), "{note}");
    assert!(!note.contains("swordfish"), "{note}");
}

#[tokio::test]
async fn a_process_hands_out_the_files_below_a_directory_it_is_named() {
    let host = opened().await;
    let files = host.files("/srv/notes");
    assert_eq!(files.directory().root(), std::path::Path::new("/srv/notes"));
}

#[tokio::test]
async fn a_process_with_a_database_serves_on_a_listener_beside_its_own() {
    let [own, beside] = [
        TcpListener::bind("127.0.0.1:0").await.unwrap(),
        TcpListener::bind("127.0.0.1:0").await.unwrap(),
    ];
    let address = beside.local_addr().unwrap();
    let host = opened().await.beside(Beside::app(beside));
    let app = App::new(()).get("/", || async { "hello" }).unwrap();
    let (stop, stopped) = oneshot::channel::<()>();
    let serving = Box::pin(host.serve_on(app, own, async {
        stopped.await.ok();
    }));
    let asking = async {
        let mut client = TcpStream::connect(address).await.unwrap();
        let asked = b"GET / HTTP/1.1\r\nHost: notes.example\r\nConnection: close\r\n\r\n";
        client.write_all(asked).await.unwrap();
        let mut answer = String::new();
        client.read_to_string(&mut answer).await.unwrap();
        stop.send(()).unwrap();
        answer
    };
    let (served, answer) = tokio::join!(serving, asking);
    served.unwrap();
    assert!(answer.ends_with("\r\n\r\nhello"), "{answer}");
}

/// A process that opened a database is served over the TLS it is handed, as
/// one that opened nothing is.
#[cfg(feature = "tls")]
#[tokio::test]
async fn a_process_with_a_database_speaks_tls_too() {
    use lunarlight_moth_hyper::Tls;
    use lunarlight_native::{Accepting, Identity, Roots, client};
    use tokio_rustls::TlsConnector;
    use tokio_rustls::rustls::pki_types::ServerName;

    let made = rcgen::generate_simple_self_signed(["notes.example".to_owned()]).unwrap();
    // rcgen writes no PEM without a dependency of its own; its DER in a
    // PEM's lines is what a file of one holds.
    let pem = |label: &str, der: &[u8]| {
        let body = lunarlight_encoding::encode_base64(der);
        format!("-----BEGIN {label}-----\n{body}\n-----END {label}-----\n")
    };
    let chain = pem("CERTIFICATE", made.cert.der());
    let key = Secret::new(pem("PRIVATE KEY", &made.signing_key.serialize_der()));
    let tls = Tls::new(Identity {
        chain: &chain,
        key: &key,
    })
    .unwrap();
    let app = App::new(()).get("/", || async { "over tls" }).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let (stop, stopped) = oneshot::channel::<()>();
    let serving = Box::pin(opened().await.tls(tls).serve_on(app, listener, async {
        stopped.await.ok();
    }));
    let asking = async {
        let accepting = Accepting {
            roots: Some(Roots {
                origin: "a test",
                pem: &chain,
            }),
            ..Accepting::PUBLIC
        };
        let connector = TlsConnector::from(Arc::new(client(&accepting).unwrap()));
        let stream = TcpStream::connect(address).await.unwrap();
        let name = ServerName::try_from("notes.example").unwrap();
        let mut stream = connector.connect(name, stream).await.unwrap();
        let asked = b"GET / HTTP/1.1\r\nHost: notes.example\r\nConnection: close\r\n\r\n";
        stream.write_all(asked).await.unwrap();
        let mut answer = String::new();
        stream.read_to_string(&mut answer).await.unwrap();
        stop.send(()).ok();
        answer
    };
    let (served, answer) = tokio::join!(serving, asking);
    served.unwrap();
    assert!(answer.ends_with("\r\n\r\nover tls"), "{answer}");
}
