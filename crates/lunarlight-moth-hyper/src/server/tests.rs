use lunarlight_log::Level;
use lunarlight_queue::{Consumer, KvQueue, Received, WorkError};
use lunarlight_rand::Undrawn;
use lunarlight_secret::Secret;

use super::*;
use crate::testing::{Errand, errand_queue, said, send};

#[test]
fn a_server_is_held_as_one_nobody_tuned_until_it_is_told() {
    let server = Server::default();
    assert_eq!(server.terms.connections, Connections::new());
    assert_eq!(server.terms.grace, Duration::from_secs(20));
    let mut connections = Connections::new();
    connections.held = 7;
    let told = server
        .connections(connections)
        .grace(Duration::from_secs(3));
    assert_eq!(told.terms.connections.held, 7);
    assert_eq!(told.terms.grace, Duration::from_secs(3));
    let shown = format!("{told:?}");
    assert!(shown.starts_with("Server { connections: "), "{shown}");
    assert!(shown.ends_with(", grace: 3s, .. }"), "{shown}");
}

#[test]
fn what_a_server_says_of_itself_goes_where_and_through_what_it_is_told() {
    let (notes, kept) = crate::testing::kept(None);
    let sink = Arc::clone(&notes.sink);
    let redactor = Redactor::builder()
        .known(vec![Secret::new("swordfish")])
        .build()
        .unwrap();
    let server = Server::new()
        .notes(move |line: &Line| sink(line))
        .redactor(redactor);
    server.notes.write(Level::Info, "the password is swordfish");
    let said = said(&kept);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].starts_with("info the password is "), "{said:?}");
    assert!(!said[0].contains("swordfish"), "{said:?}");
}

#[tokio::test]
async fn an_application_that_consumes_a_queue_is_refused_before_it_starts() {
    let handler = |_: Received<Errand>| async { Ok::<(), WorkError>(()) };
    let app = App::new(())
        .starting("never", async {
            Err::<(), _>(std::io::Error::other("the application is not started"))
        })
        .queue(Consumer::new(errand_queue().unwrap(), handler, Undrawn))
        .unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let serving = Server::new().serve_on(app, listener, std::future::pending());
    let refused = serving.await.unwrap_err();
    assert_eq!(refused.kind(), "start");
    assert_eq!(
        std::error::Error::source(&refused).unwrap().to_string(),
        "the application keeps what its host does not run: the consumers of its queues"
    );
}

#[tokio::test]
async fn a_queue_in_memory_is_polled_until_the_server_stops_and_said_to_be_lost_then() {
    let (handing, mut handed) = tokio::sync::mpsc::unbounded_channel();
    let handler = move |received: Received<Errand>| {
        handing.send(received.message().0).ok();
        async { Ok::<(), WorkError>(()) }
    };
    let app = App::new(())
        .queue(Consumer::new(errand_queue().unwrap(), handler, Undrawn))
        .unwrap();
    let queue = KvQueue::in_memory(SystemClock, Duration::from_secs(60)).unwrap();
    let queue = Arc::new(queue);
    let sender = Arc::clone(&queue);
    let (notes, kept) = crate::testing::kept(None);
    let sink = Arc::clone(&notes.sink);
    let server = Server::new()
        .queue(queue, Duration::from_millis(1))
        .notes(move |line: &Line| sink(line));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let stop = async {
        // One sent before the first poll or after it is handed over alike.
        send(&*sender, &[("a", 1)]).await.unwrap();
        assert_eq!(handed.recv().await, Some(1));
        send(&*sender, &[("b", 2)]).await.unwrap();
        assert_eq!(handed.recv().await, Some(2));
    };
    server.serve_on(app, listener, stop).await.unwrap();
    let said = said(&kept);
    assert_eq!(
        said.first(),
        Some(&format!("warning {FORGETS}")),
        "{said:?}"
    );
}

#[tokio::test]
async fn a_server_over_a_queue_that_lasts_says_nothing_of_a_stop() {
    let clock = lunarlight_testkit::StoppedClock::default();
    let queue = lunarlight_testkit::FakeBacklog::new(&clock, Duration::from_secs(60)).unwrap();
    let (notes, kept) = crate::testing::kept(None);
    let sink = Arc::clone(&notes.sink);
    let server = Server::new()
        .queue(Arc::new(queue), Duration::from_millis(1))
        .notes(move |line: &Line| sink(line));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let app = App::new(());
    server.serve_on(app, listener, async {}).await.unwrap();
    assert!(!said(&kept).iter().any(|line| line.contains("memory")));
}
