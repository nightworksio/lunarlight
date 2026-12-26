use lunarlight_moth::Level;
use lunarlight_moth_queue::AppQueues as _;
use lunarlight_queue::{Consumer, Failure, Queue, Received};
use lunarlight_rand::Undrawn;
use lunarlight_secret::Secret;

use super::*;
use crate::testing::{Errand, errands, said};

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
    let handler = |_: Received<Errand>| async { Ok::<(), Failure>(()) };
    let app = App::new(())
        .starting("never", async {
            Err::<(), _>(std::io::Error::other("the application is not started"))
        })
        .queue(Consumer::new(Queue::new(errands()), handler, Undrawn))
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
