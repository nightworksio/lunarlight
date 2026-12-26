//! A process each of whose places is taken.

use std::num::NonZeroU32;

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
    let asking = b"GET /panic HTTP/1.1\r\nHost: notes.example\r\n\r\n";
    one_after_the_other(late(&tell), asking, |client| async {
        tell.send_replace(true);
        assert_eq!(answer(client).await, "");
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
