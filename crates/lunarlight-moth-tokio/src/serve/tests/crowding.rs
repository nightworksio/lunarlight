//! A process that bounds the places of each of its clients.

use lunarlight_http::proxy::Forwarding;
use lunarlight_moth::{AnswerStream, EventStream, TrustedProxies};

use super::*;
use crate::clients::PerClient;

/// A listener that hands over what a test gave it with the address of each
/// client, in order, and then waits for ever.
struct Addressed(VecDeque<(DuplexStream, IpAddr)>);

impl Listener for Addressed {
    type Stream = DuplexStream;

    fn poll_accept(
        &mut self,
        _: &mut Context<'_>,
    ) -> Poll<io::Result<(DuplexStream, Option<IpAddr>)>> {
        match self.0.pop_front() {
            Some((stream, client)) => Poll::Ready(Ok((stream, Some(client)))),
            None => Poll::Pending,
        }
    }
}

/// A connection of each of `clients`, by its address, and the end the client
/// has of it.
fn arriving<const N: usize>(clients: [&str; N]) -> ([DuplexStream; N], Addressed) {
    let mut handed = VecDeque::new();
    let ends = clients.map(|client| {
        let (near, far) = duplex(65_536);
        handed.push_back((far, client.parse().unwrap()));
        near
    });
    (ends, Addressed(handed))
}

/// The terms of a process that gives each client one place.
fn one_each() -> Terms {
    let mut terms = within(SECOND);
    terms.connections.per_client = Some(PerClient::new(NonZeroU32::MIN));
    terms
}

/// An application that greets, whose `/socket` and `/events` are held until
/// their client goes, whose `/stuck` is never answered and whose `/written`
/// never ends, behind the proxies in `10.0.0.0/8`.
fn behind() -> App<(), Held> {
    let ranges = ["10.0.0.0/8".parse().unwrap()];
    socketed()
        .events("/events", |stream: EventStream| {
            let (publisher, events) = stream.channel(4);
            tokio::spawn(async move {
                let _kept = publisher;
                std::future::pending::<()>().await;
            });
            async move { events }
        })
        .unwrap()
        .get("/stuck", std::future::pending::<&'static str>)
        .unwrap()
        .get("/written", |answer: AnswerStream| async move {
            answer.produced(1, |mut writer| async move {
                writer.send("begun").await?;
                std::future::pending::<()>().await;
                writer.end()
            })
        })
        .unwrap()
        .trusting(TrustedProxies::new(Forwarding::Forwarded, ranges).unwrap())
}

/// A request for `/hello` that a proxy names `client` the client of.
fn greeting(client: &str) -> Vec<u8> {
    let head = "GET /hello HTTP/1.1\r\nHost: notes.example\r\nConnection: close\r\n";
    format!("{head}Forwarded: for={client}\r\n\r\n").into_bytes()
}

/// How often `said` tells that a client was refused.
fn told(said: &[String]) -> usize {
    let refused = "warning a client was refused a place: ";
    said.iter().filter(|line| line.starts_with(refused)).count()
}

#[tokio::test(start_paused = true)]
async fn a_client_past_its_places_is_closed_at_once_and_every_other_is_served() {
    for held in [HANDSHAKE, SLOW, b""] {
        let same = "192.0.2.7";
        let ([mut one, more, again, other], listener) = arriving([same, same, same, "192.0.2.8"]);
        let asking = async {
            // Its place is its connection's, whatever it carries, and one that
            // carries nothing takes it as well.
            one.write_all(held).await.unwrap();
            for refused in [more, again] {
                assert_eq!(answer(refused).await, "", "it is answered nothing");
            }
            let mut other = other;
            other.write_all(HELLO).await.unwrap();
            assert!(answer(other).await.ends_with("\r\n\r\nhello"));
        };
        let app = behind().get("/slow", std::future::pending::<&'static str>);
        let ((), said) = asked(app.unwrap(), listener, one_each(), asking).await;
        assert_eq!(told(&said), 1, "{said:?}");
        drop(one);
    }
}

#[tokio::test(start_paused = true)]
async fn a_client_s_place_is_given_back_as_its_connection_ends() {
    let (near, far) = duplex(65_536);
    let (later, last) = duplex(65_536);
    let client: IpAddr = "192.0.2.7".parse().unwrap();
    // One place in all, so the second is accepted once the first has ended.
    let mut terms = one_each();
    terms.connections.most = NonZeroU32::MIN;
    let listener = Addressed(VecDeque::from([(far, client), (last, client)]));
    let asking = async {
        for mut stream in [near, later] {
            stream.write_all(HELLO).await.unwrap();
            assert!(answer(stream).await.ends_with("\r\n\r\nhello"));
        }
    };
    let ((), said) = asked(hello(), listener, terms, asking).await;
    assert_eq!(told(&said), 0, "{said:?}");
}

#[tokio::test(start_paused = true)]
async fn behind_a_trusted_proxy_each_request_counts_for_the_client_it_names() {
    for held in ["/stuck", "/events", "/socket", "/written"] {
        let proxy = "10.0.0.1";
        let ([mut one, mut more, mut other, mut own, mut after], listener) = arriving([proxy; 5]);
        let asking = async {
            let upgrading = String::from_utf8(HANDSHAKE.to_vec()).unwrap();
            let asked = upgrading.replace("/socket", held);
            let asked = asked.replacen("\r\n", "\r\nForwarded: for=192.0.2.7\r\n", 1);
            one.write_all(asked.as_bytes()).await.unwrap();
            tokio::time::sleep(SECOND).await;
            more.write_all(&greeting("192.0.2.7")).await.unwrap();
            let refused = answer(more).await;
            assert!(refused.starts_with("HTTP/1.1 429 "), "{refused}");
            // Another client is served, and so is what the proxy asks itself.
            other.write_all(&greeting("192.0.2.8")).await.unwrap();
            assert!(answer(other).await.ends_with("\r\n\r\nhello"));
            own.write_all(HELLO).await.unwrap();
            assert!(answer(own).await.ends_with("\r\n\r\nhello"));
            // Once what it held is over it is served again.
            drop(one);
            tokio::time::sleep(SECOND).await;
            after.write_all(&greeting("192.0.2.7")).await.unwrap();
            let greeted = answer(after).await;
            assert!(greeted.ends_with("\r\n\r\nhello"), "{greeted}");
        };
        let ((), said) = asked(behind(), listener, one_each(), asking).await;
        assert_eq!(told(&said), 1, "{said:?}");
    }
}

#[tokio::test(start_paused = true)]
async fn a_client_that_breaks_the_proxy_s_header_is_counted_all_the_same() {
    let proxy = "10.0.0.1";
    let ([mut one, mut more, mut own], listener) = arriving([proxy; 3]);
    // The proxy added what follows the comma, within the quote its client
    // left open.
    let forged = "\", for=192.0.2.7";
    let asking = async {
        let stuck = String::from_utf8(greeting(forged)).unwrap();
        let stuck = stuck.replace("/hello", "/stuck");
        one.write_all(stuck.as_bytes()).await.unwrap();
        tokio::time::sleep(SECOND).await;
        more.write_all(&greeting(forged)).await.unwrap();
        let refused = answer(more).await;
        assert!(refused.starts_with("HTTP/1.1 429 "), "{refused}");
        own.write_all(HELLO).await.unwrap();
        assert!(answer(own).await.ends_with("\r\n\r\nhello"));
        drop(one);
    };
    let ((), said) = asked(behind(), listener, one_each(), asking).await;
    assert_eq!(told(&said), 1, "{said:?}");
}
