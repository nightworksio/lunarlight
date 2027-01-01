use std::collections::VecDeque;
use std::io;
use std::net::IpAddr;
use std::num::NonZeroU32;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::{Context, Poll};

use lunarlight_moth::{After, App, Held, Upgrade};
use lunarlight_port::Boxed;
use lunarlight_socket::{Received, WebSocket as _};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _, DuplexStream, duplex};
use tokio::sync::{mpsc, oneshot};

use super::*;
use crate::connections::{Connections, Protocols};
use crate::doors::Through;
use crate::socket::tests::HANDSHAKE;
use lunarlight_moth::Line;

mod ahead;
mod crowding;
mod full;
mod later;
mod speaking;
mod times;
mod waking;

/// A listener that hands over what a test gave it, in order, and then
/// waits for ever.
struct Given(VecDeque<io::Result<DuplexStream>>);

impl Listener for Given {
    type Stream = DuplexStream;

    fn poll_accept(
        &mut self,
        _: &mut Context<'_>,
    ) -> Poll<io::Result<(DuplexStream, Option<IpAddr>)>> {
        match self.0.pop_front() {
            Some(accepted) => Poll::Ready(accepted.map(|stream| (stream, None))),
            None => Poll::Pending,
        }
    }
}

/// Serves `app` on `listener` alone, in plain text, as [`super::serve`] does.
async fn serve<K: Hold, L: Listener>(
    app: Arc<App<(), K>>,
    listener: L,
    stop: impl Future<Output = ()>,
    background: Background,
    terms: Terms,
    notes: &Notes,
) {
    let through = Through::App;
    let doors = vec![Door { listener, through }];
    super::serve(app, doors, stop, background, terms, notes).await;
}

/// Notes sent to a test as they are written.
fn sent() -> (Notes, mpsc::UnboundedReceiver<String>) {
    let (sender, received) = mpsc::unbounded_channel();
    let notes = Notes {
        sink: Arc::new(move |line: &Line| {
            sender.send(line.to_string()).ok();
        }),
        redactor: lunarlight_redact::Redactor::builder().build().ok(),
    };
    (notes, received)
}

/// No work beside the connections.
fn idle() -> Background {
    Background {
        tasks: JoinSet::new(),
        stopping: watch::channel(false).0,
        wakes: Wakes::none(),
    }
}

/// A connection whose client wrote `request`, and the client's end.
async fn connected(request: &[u8]) -> (DuplexStream, DuplexStream) {
    let (mut client, server) = duplex(65_536);
    client.write_all(request).await.unwrap();
    (client, server)
}

/// What the server wrote to `client` until it closed.
async fn answer(mut client: DuplexStream) -> String {
    let mut written = Vec::new();
    client.read_to_end(&mut written).await.unwrap();
    String::from_utf8(written).unwrap()
}

/// The grace of the tests whose work ends within it.
const SECOND: Duration = Duration::from_secs(1);

/// A request for `/slow`, which keeps its connection.
const SLOW: &[u8] = b"GET /slow HTTP/1.1\r\nHost: notes.example\r\n\r\n";

/// A request for `/hello` after which the connection closes.
const HELLO: &[u8] = b"GET /hello HTTP/1.1\r\nHost: notes.example\r\nConnection: close\r\n\r\n";

/// A request for `/hello` after which the connection is kept.
const KEEPING: &[u8] = b"GET /hello HTTP/1.1\r\nHost: notes.example\r\n\r\n";

/// Each protocol a connection may speak HTTP/1.1 in.
const EACH: [Protocols; 2] = [
    Protocols::One,
    Protocols::OneAndTwo {
        streams: NonZeroU32::MIN,
    },
];

/// An application that greets.
fn hello() -> App<()> {
    App::new(()).get("/hello", || async { "hello" }).unwrap()
}

/// The terms of a process nobody tuned, which gives its work `grace`.
fn within(grace: Duration) -> Terms {
    Terms {
        connections: Connections::new(),
        grace,
    }
}

/// Every line `said` holds by now.
fn lines(said: &mut mpsc::UnboundedReceiver<String>) -> Vec<String> {
    std::iter::from_fn(|| said.try_recv().ok()).collect()
}

/// Serves `app` on what `listener` hands over, under `terms`, while
/// `client` asks it, and stops once the client is done: what the client
/// answered, and what the host said.
async fn asked<K: Hold, L: Listener, T>(
    app: App<(), K>,
    listener: L,
    terms: Terms,
    client: impl Future<Output = T>,
) -> (T, Vec<String>) {
    let (notes, mut said) = sent();
    let (stop, stopped) = oneshot::channel::<()>();
    let stop_told = async {
        stopped.await.ok();
    };
    let serving = serve(Arc::new(app), listener, stop_told, idle(), terms, &notes);
    let asking = async {
        let answered = client.await;
        stop.send(()).ok();
        answered
    };
    let ((), answered) = tokio::join!(serving, asking);
    (answered, lines(&mut said))
}

/// Serves `app` to a client that wrote `request` and writes nothing more:
/// what it was answered by the time the server closed its connection, how
/// long that took, and what the host said.
async fn closed(app: App<()>, request: &[u8], terms: Terms) -> (String, Duration, Vec<String>) {
    let (client, server) = connected(request).await;
    let listener = Given(VecDeque::from([Ok(server)]));
    let began = tokio::time::Instant::now();
    let asking = async { (answer(client).await, began.elapsed()) };
    let ((answered, waited), said) = asked(app, listener, terms, asking).await;
    (answered, waited, said)
}

/// How long a client of a listener that first fails by each of `errors`
/// waits for its answer, and what the host said meanwhile.
async fn answered_after(errors: Vec<io::Error>) -> (Duration, Vec<String>) {
    let (client, server) = connected(HELLO).await;
    let failing = errors.into_iter().map(Err);
    let listener = Given(failing.chain([Ok(server)]).collect());
    let asking = async {
        let began = tokio::time::Instant::now();
        let answered = answer(client).await;
        (answered, began.elapsed())
    };
    let ((answered, waited), said) = asked(hello(), listener, within(SECOND), asking).await;
    assert!(answered.starts_with("HTTP/1.1 200 OK\r\n"), "{answered}");
    assert!(answered.ends_with("\r\n\r\nhello"), "{answered}");
    (waited, said)
}

#[tokio::test(start_paused = true)]
async fn a_listener_that_fails_rests_a_tenth_of_a_second_each_time_and_says_so_once() {
    let full = || io::Error::other("too many open files");
    let (waited, lines) = answered_after(vec![full(), full()]).await;
    assert_eq!(waited, Duration::from_millis(200));
    assert_eq!(
        lines,
        [
            "warning connections not accepted: 1, the last by: too many open files",
            "info stopped"
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn a_connection_its_client_gave_up_on_keeps_the_next_one_waiting_for_nothing() {
    for kind in [
        io::ErrorKind::ConnectionAborted,
        io::ErrorKind::ConnectionReset,
        io::ErrorKind::Interrupted,
    ] {
        let (waited, lines) = answered_after(vec![io::Error::from(kind)]).await;
        assert_eq!(waited, Duration::ZERO, "{kind}");
        assert_eq!(lines.len(), 2, "{lines:?}");
    }
}

#[tokio::test(start_paused = true)]
async fn a_stop_cuts_a_listener_s_rest() {
    let listener = Given(VecDeque::from([Err(io::Error::other(
        "too many open files",
    ))]));
    let (notes, mut said) = sent();
    let began = tokio::time::Instant::now();
    let halfway = Duration::from_millis(50);
    let stop = tokio::time::sleep(halfway);
    let terms = within(SECOND);
    serve(Arc::new(hello()), listener, stop, idle(), terms, &notes).await;
    assert_eq!(began.elapsed(), halfway);
    let first = said.recv().await.unwrap();
    assert!(first.starts_with("warning connections not accepted: 1"));
    assert_eq!(said.recv().await.unwrap(), "info stopped");
}

#[tokio::test]
async fn a_connection_that_ends_in_an_error_is_noted() {
    let (client, server) = connected(b"GARBAGE\r\n\r\n").await;
    let listener = Given(VecDeque::from([Ok(server)]));
    let (notes, mut said) = sent();
    let (stop, stopped) = oneshot::channel::<()>();
    let stop_told = async {
        stopped.await.ok();
    };
    let serving = serve(
        Arc::new(hello()),
        listener,
        stop_told,
        idle(),
        within(SECOND),
        &notes,
    );
    let asking = async {
        let answered = answer(client).await;
        let line = said.recv().await.unwrap();
        stop.send(()).ok();
        (answered, line)
    };
    let ((), (answered, line)) = tokio::join!(serving, asking);
    assert!(answered.starts_with("HTTP/1.1 400"), "{answered}");
    assert!(
        line.starts_with("debug a connection ended in an error: "),
        "{line}"
    );
}

#[tokio::test(start_paused = true)]
async fn work_still_under_way_after_the_grace_is_cut() {
    let (entered, mut entering) = mpsc::unbounded_channel();
    let app = App::new(())
        .get("/slow", move || {
            entered.send(()).ok();
            std::future::pending::<&'static str>()
        })
        .unwrap();
    let (client, server) = connected(SLOW).await;
    let listener = Given(VecDeque::from([Ok(server)]));
    let (notes, mut said) = sent();
    let mut background = idle();
    background.tasks.spawn(std::future::pending());
    let (stop, stopped) = oneshot::channel::<()>();
    let stop_told = async {
        stopped.await.ok();
    };
    let grace = Duration::from_millis(100);
    let serving = serve(
        Arc::new(app),
        listener,
        stop_told,
        background,
        within(grace),
        &notes,
    );
    let asking = async {
        entering.recv().await.unwrap();
        stop.send(()).ok();
        answer(client).await
    };
    let ((), answered) = tokio::join!(serving, asking);
    assert_eq!(answered, "", "a request cut answers nothing");
    assert_eq!(
        said.recv().await.unwrap(),
        "warning stopped after 100 ms of grace, cutting connections: 1, and jobs and polls: 1"
    );
}

#[tokio::test]
async fn the_work_beside_the_connections_is_told_to_stop_and_waited_for() {
    let (notes, mut said) = sent();
    let mut background = idle();
    let told = background.stopping.subscribe();
    let (finished, finishing) = oneshot::channel();
    background.tasks.spawn(async move {
        crate::task::stopped(told).await;
        finished.send(()).ok();
    });
    let listener = Given(VecDeque::new());
    serve(
        Arc::new(hello()),
        listener,
        async {},
        background,
        within(SECOND),
        &notes,
    )
    .await;
    finishing.await.unwrap();
    assert_eq!(said.recv().await.unwrap(), "info stopped");
}

/// What sends a test what each host said it does then, as its work is
/// done.
struct Told(mpsc::UnboundedSender<Then>);

impl After for Told {
    fn after(&self, then: Then) -> Option<Boxed<'static, ()>> {
        let told = self.0.clone();
        Some(Box::pin(async move {
            told.send(then).ok();
        }))
    }
}

#[tokio::test(start_paused = true)]
async fn the_work_after_the_answers_is_done_each_second_and_once_more_as_the_process_stops() {
    let (told, mut telling) = mpsc::unbounded_channel();
    let app = hello().after(Told(told));
    let (notes, _said) = sent();
    let stop = tokio::time::sleep(Duration::from_millis(2_500));
    let listener = Given(VecDeque::new());
    serve(
        Arc::new(app),
        listener,
        stop,
        idle(),
        within(SECOND),
        &notes,
    )
    .await;
    let mut thens = Vec::new();
    while let Ok(then) = telling.try_recv() {
        thens.push(then);
    }
    assert_eq!(thens, [Then::Runs, Then::Runs, Then::Stops]);
}

#[tokio::test(start_paused = true)]
async fn what_is_held_is_sent_as_the_process_stops_though_its_grace_was_spent() {
    let (told, mut telling) = mpsc::unbounded_channel();
    let (entered, mut entering) = mpsc::unbounded_channel();
    let app = App::new(())
        .get("/slow", move || {
            entered.send(()).ok();
            std::future::pending::<&'static str>()
        })
        .unwrap()
        .after(Told(told));
    let (client, server) = connected(SLOW).await;
    let listener = Given(VecDeque::from([Ok(server)]));
    let (notes, _said) = sent();
    let (stop, stopped) = oneshot::channel::<()>();
    let stop_told = async {
        stopped.await.ok();
    };
    let grace = Duration::from_millis(100);
    let serving = serve(
        Arc::new(app),
        listener,
        stop_told,
        idle(),
        within(grace),
        &notes,
    );
    let asking = async {
        entering.recv().await.unwrap();
        stop.send(()).ok();
        answer(client).await
    };
    tokio::join!(serving, asking);
    let mut thens = Vec::new();
    while let Ok(then) = telling.try_recv() {
        thens.push(then);
    }
    assert_eq!(thens.last(), Some(&Then::Stops));
}

/// Work after the answers that panics each time it is asked for while the
/// process goes on, and is told as it stops.
struct Panicking(mpsc::UnboundedSender<Then>);

impl After for Panicking {
    fn after(&self, then: Then) -> Option<Boxed<'static, ()>> {
        assert_eq!(
            then,
            Then::Stops,
            "the work panics while the process goes on"
        );
        let told = self.0.clone();
        Some(Box::pin(async move {
            told.send(then).ok();
            panic!("the work panics as the process stops, after it is told");
        }))
    }
}

#[tokio::test(start_paused = true)]
async fn work_after_the_answers_that_panics_is_noted_and_the_process_goes_on() {
    let (told, mut telling) = mpsc::unbounded_channel();
    let app = hello().after(Panicking(told));
    let (notes, mut said) = sent();
    let stop = tokio::time::sleep(Duration::from_millis(2_500));
    let listener = Given(VecDeque::new());
    serve(
        Arc::new(app),
        listener,
        stop,
        idle(),
        within(SECOND),
        &notes,
    )
    .await;
    assert_eq!(telling.try_recv(), Ok(Then::Stops));
    let lines = lines(&mut said);
    let panicked = "error the work after the answers stopped with a panic";
    assert_eq!(lines.iter().filter(|line| *line == panicked).count(), 3);
    assert!(lines.contains(&"info stopped".to_owned()));
}

/// Work after the answers that is never done, and counts how often it was
/// asked for while the process went on.
struct Hanging(Arc<AtomicUsize>);

impl After for Hanging {
    fn after(&self, then: Then) -> Option<Boxed<'static, ()>> {
        if then == Then::Runs {
            self.0.fetch_add(1, Ordering::Relaxed);
        }
        Some(Box::pin(std::future::pending()))
    }
}

#[tokio::test(start_paused = true)]
async fn work_after_the_answers_that_hangs_holds_the_next_up_only_past_a_bound() {
    let asked = Arc::new(AtomicUsize::new(0));
    let app = hello().after(Hanging(Arc::clone(&asked)));
    let (notes, mut said) = sent();
    let began = tokio::time::Instant::now();
    serve(
        Arc::new(app),
        Given(VecDeque::new()),
        tokio::time::sleep(Duration::from_millis(20_500)),
        idle(),
        within(SECOND),
        &notes,
    )
    .await;
    assert_eq!(asked.load(Ordering::Relaxed), 8);
    // The rounds under way have the grace, and the last what follows it.
    let whole = Duration::from_millis(20_500) + SECOND + LAST;
    assert_eq!(began.elapsed(), whole);
    let lines = lines(&mut said);
    assert_eq!(
        lines,
        [
            "warning stopped after 1000 ms of grace, cutting connections: 0, and jobs and polls: 0",
            "warning the work after the answers was cut after 5000 ms"
        ]
    );
}

/// Work after the answers that is done at once, and counts how often it was
/// asked for while the process went on.
struct Quick(Arc<AtomicUsize>);

impl After for Quick {
    fn after(&self, then: Then) -> Option<Boxed<'static, ()>> {
        if then == Then::Runs {
            self.0.fetch_add(1, Ordering::Relaxed);
        }
        Some(Box::pin(std::future::ready(())))
    }
}

#[tokio::test(start_paused = true)]
async fn work_after_the_answers_that_is_done_leaves_its_place_to_the_next() {
    let asked = Arc::new(AtomicUsize::new(0));
    let app = hello().after(Quick(Arc::clone(&asked)));
    let (notes, _said) = sent();
    serve(
        Arc::new(app),
        Given(VecDeque::new()),
        tokio::time::sleep(Duration::from_millis(20_500)),
        idle(),
        within(SECOND),
        &notes,
    )
    .await;
    // Each second's, well past as many as may be under way at once.
    assert_eq!(asked.load(Ordering::Relaxed), 20);
}

/// Work after the answers that is never done as the process stops, and
/// is asked for nothing while it goes on.
struct Endless;

impl After for Endless {
    fn after(&self, then: Then) -> Option<Boxed<'static, ()>> {
        (then == Then::Stops).then(|| -> Boxed<'static, ()> { Box::pin(std::future::pending()) })
    }
}

#[tokio::test(start_paused = true)]
async fn work_after_the_answers_still_under_way_as_the_process_ends_is_cut() {
    let app = hello().after(Endless);
    let (notes, mut said) = sent();
    let listener = Given(VecDeque::new());
    let began = tokio::time::Instant::now();
    serve(
        Arc::new(app),
        listener,
        async {},
        idle(),
        within(SECOND),
        &notes,
    )
    .await;
    // The grace that nothing else needed, and the time after it.
    assert_eq!(began.elapsed(), SECOND + LAST);
    let lines = lines(&mut said);
    assert_eq!(
        lines,
        [
            "info stopped",
            "warning the work after the answers was cut after 6000 ms"
        ]
    );
}

/// The head of the server's answer, read from `client` to its end and no
/// further.
async fn head(client: &mut DuplexStream) -> String {
    let mut head = String::new();
    while !head.ends_with("\r\n\r\n") {
        head.push(char::from(client.read_u8().await.unwrap()));
    }
    head
}

/// An application that greets, and whose `/socket` is held until its
/// client closes it.
fn socketed() -> App<(), Held> {
    hello()
        .any_origin()
        .socket("/socket", |upgrade: Upgrade| async move {
            upgrade.on(|mut socket| async move {
                while let Ok(Received::Text(_)) = socket.receive().await {}
            })
        })
        .unwrap()
}

#[tokio::test(start_paused = true)]
async fn a_client_that_leaves_before_its_socket_opens_leaves_nothing_behind() {
    // A connection that holds less than the head of the `101`, so the
    // server is still writing it as the client leaves.
    let (mut client, server) = duplex(64);
    let listener = Given(VecDeque::from([Ok(server)]));
    let leaving = async move {
        client.write_all(HANDSHAKE).await.unwrap();
        client.read_u8().await.unwrap();
    };
    let ((), said) = asked(socketed(), listener, within(SECOND), leaving).await;
    let unopened = "debug a WebSocket was not handed its connection: ";
    assert!(
        said.iter().any(|line| line.starts_with(unopened)),
        "{said:?}"
    );
    assert_eq!(said.last().unwrap(), "info stopped", "{said:?}");
}
