//! A process each of whose places is taken.

use std::sync::Mutex;

use lunarlight_moth::{EventStream, Publisher};
use tokio::time::timeout;

use super::*;

/// The terms of a process that serves one connection at a time.
fn one_place() -> Terms {
    let mut terms = within(SECOND);
    terms.connections.most = NonZeroU32::MIN;
    terms
}

/// Serves `app`, one connection at a time, to a client that sends `request`
/// and to a second one, which is answered only once `ending` ended the
/// first one's connection.
async fn one_after_the_other<K, F, Fut>(app: App<(), K>, request: &[u8], ending: F)
where
    K: Hold,
    F: FnOnce(DuplexStream) -> Fut,
    Fut: Future<Output = ()>,
{
    let (holding, server) = connected(request).await;
    let (waiting, other) = connected(HELLO).await;
    let listener = Given(VecDeque::from([Ok(server), Ok(other)]));
    let asking = async {
        let mut answered = pin!(answer(waiting));
        let early = timeout(SECOND, answered.as_mut()).await;
        assert!(early.is_err(), "there is no place for it: {early:?}");
        ending(holding).await;
        answered.await
    };
    let (answered, said) = asked(app, listener, one_place(), asking).await;
    assert!(answered.ends_with("\r\n\r\nhello"), "{answered}");
    let full = "warning every place is taken (1): the next connection waits";
    let count = said.iter().filter(|line| *line == full).count();
    assert_eq!(count, 1, "{said:?}");
}

/// An application that greets, whose `/late` answers and whose `/panic`
/// panics once `told` says so.
fn late(told: &watch::Sender<bool>) -> App<()> {
    let (answering, panicking) = (told.subscribe(), told.subscribe());
    hello()
        .get("/late", move || {
            let mut told = answering.clone();
            async move {
                told.wait_for(|told| *told).await.ok();
                "late"
            }
        })
        .unwrap()
        .get("/panic", move || {
            let mut told = panicking.clone();
            async move {
                let gone = told.wait_for(|told| *told).await.is_err();
                assert!(gone, "a handler that panics");
                "gone"
            }
        })
        .unwrap()
}

#[tokio::test(start_paused = true)]
async fn a_place_is_given_back_once_its_connection_is_answered() {
    let (tell, _) = watch::channel(false);
    let asking = b"GET /late HTTP/1.1\r\nHost: notes.example\r\nConnection: close\r\n\r\n";
    one_after_the_other(late(&tell), asking, |client| async {
        tell.send_replace(true);
        let answered = answer(client).await;
        assert!(answered.ends_with("\r\n\r\nlate"), "{answered}");
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn a_place_is_given_back_where_a_handler_panics() {
    let (tell, _) = watch::channel(false);
    let asking = b"GET /panic HTTP/1.1\r\nHost: notes.example\r\nConnection: close\r\n\r\n";
    one_after_the_other(late(&tell), asking, |client| async {
        tell.send_replace(true);
        let answered = answer(client).await;
        assert!(answered.starts_with("HTTP/1.1 500 "), "{answered}");
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn a_place_is_given_back_where_its_client_leaves() {
    let (tell, _) = watch::channel(false);
    let asking = b"GET /late HTTP/1.1\r\nHost: notes.example\r\n\r\n";
    one_after_the_other(late(&tell), asking, |client| async { drop(client) }).await;
}

#[tokio::test(start_paused = true)]
async fn a_websocket_has_the_place_of_its_connection_until_it_closes() {
    one_after_the_other(socketed(), HANDSHAKE, |client| async { drop(client) }).await;
}

#[tokio::test(start_paused = true)]
async fn a_stop_ends_the_wait_for_a_place() {
    let (tell, _) = watch::channel(false);
    let asking = b"GET /late HTTP/1.1\r\nHost: notes.example\r\n\r\n";
    let (_client, server) = connected(asking).await;
    let listener = Given(VecDeque::from([Ok(server)]));
    let waiting = tokio::time::sleep(SECOND);
    let (began, terms) = (tokio::time::Instant::now(), one_place());
    let ((), said) = asked(late(&tell), listener, terms, waiting).await;
    let cut =
        "warning stopped after 1000 ms of grace, cutting connections: 1, and jobs and polls: 0";
    assert_eq!(said.last().unwrap(), cut, "{said:?}");
    assert_eq!(
        began.elapsed(),
        Duration::from_secs(2),
        "the wait and the grace"
    );
}

#[tokio::test(start_paused = true)]
async fn an_application_aside_is_answered_while_every_place_is_taken() {
    let (tell, _) = watch::channel(false);
    let asking = b"GET /late HTTP/1.1\r\nHost: notes.example\r\n\r\n";
    let (holding, taken) = connected(asking).await;
    let (probing, probe) = connected(HELLO).await;
    let aside = App::new(()).get("/hello", || async { "aside" }).unwrap();
    let door = |stream, through| Door {
        listener: Given(VecDeque::from([Ok(stream)])),
        through,
    };
    let doors = vec![
        door(taken, Through::App),
        door(probe, Through::Aside(Arc::new(aside))),
    ];
    let (notes, _said) = sent();
    let (stop, stopped) = oneshot::channel::<()>();
    let stop_told = async {
        stopped.await.ok();
    };
    let app = Arc::new(late(&tell));
    let serving = super::super::serve(app, doors, stop_told, idle(), one_place(), &notes);
    let asking = async {
        tokio::time::sleep(SECOND).await;
        let answered = answer(probing).await;
        assert!(answered.ends_with("\r\n\r\naside"), "{answered}");
        drop(holding);
        stop.send(()).ok();
    };
    tokio::join!(serving, asking);
}

/// The publishers of the streams an application answered with.
type Kept = Arc<Mutex<Vec<Publisher>>>;

/// An application that greets, whose `/socket` is held until its client
/// closes it and whose `/events` until its publisher in `kept` goes.
fn holding(kept: &Kept) -> App<(), Held> {
    let kept = Arc::clone(kept);
    socketed()
        .events("/events", move |stream: EventStream| {
            let (publisher, events) = stream.channel(4);
            kept.lock().unwrap().push(publisher);
            async move { events }
        })
        .unwrap()
}

/// A request for `/events`.
const EVENTS: &[u8] = b"GET /events HTTP/1.1\r\nHost: notes.example\r\n\r\n";

#[tokio::test(start_paused = true)]
async fn a_stream_or_a_websocket_more_than_may_be_held_is_refused_and_no_request_is() {
    for (request, status) in [(EVENTS, "HTTP/1.1 200 "), (HANDSHAKE, "HTTP/1.1 101 ")] {
        let kept = Kept::default();
        let (mut one, first_end) = connected(request).await;
        let (mut stream, second_end) = connected(EVENTS).await;
        let (mut socket, third_end) = connected(HANDSHAKE).await;
        let (greeted, fourth_end) = connected(HELLO).await;
        let (mut later, last_end) = duplex(65_536);
        let listener = [first_end, second_end, third_end, fourth_end, last_end];
        let listener = Given(listener.into_iter().map(Ok).collect());
        let mut terms = within(SECOND);
        terms.connections.held = 1;
        let app = holding(&kept);
        let asking = async {
            let opened = head(&mut one).await;
            assert!(opened.starts_with(status), "{opened}");
            for refused in [&mut stream, &mut socket] {
                let refused = head(refused).await;
                assert!(refused.starts_with("HTTP/1.1 503 "), "{refused}");
                assert!(refused.contains("content-length: 0\r\n"), "{refused}");
            }
            let greeted = answer(greeted).await;
            assert!(greeted.ends_with("\r\n\r\nhello"), "{greeted}");
            // The one held ends, and gives its place to the next.
            drop(one);
            tokio::time::sleep(SECOND).await;
            later.write_all(request).await.unwrap();
            let opened = head(&mut later).await;
            assert!(opened.starts_with(status), "{opened}");
        };
        let ((), said) = asked(app, listener, terms, asking).await;
        let full = "warning every place a stream or a WebSocket may hold is taken (1): refused since this was last said: 1";
        let count = said.iter().filter(|line| *line == full).count();
        assert_eq!(count, 1, "{said:?}");
    }
}
