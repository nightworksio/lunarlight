//! A serving that stands still: behind work of the app's that does not end, or
//! over a connection that died without a word.

use std::sync::atomic::AtomicUsize;

use super::*;

/// An app whose work on an envelope never ends, and, where it is `deaf`, nor
/// does what it does as it is told of a connection. It stops its session as it
/// is told of a loss.
#[derive(Default)]
struct Endless {
    deaf: bool,
    handed: Mutex<Vec<String>>,
    /// How many of its works were dropped.
    dropped: AtomicUsize,
}

impl Endless {
    fn handed(&self) -> usize {
        self.handed.lock().unwrap().len()
    }

    fn dropped(&self) -> usize {
        self.dropped.load(Ordering::SeqCst)
    }
}

/// Counts as it is dropped.
struct Counted<'a>(&'a AtomicUsize);

impl Drop for Counted<'_> {
    fn drop(&mut self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

impl Handler for Endless {
    async fn envelope(&self, envelope: Envelope) -> Acknowledged {
        self.handed.lock().unwrap().push(envelope.id().to_owned());
        let _counted = Counted(&self.dropped);
        pending().await
    }

    async fn hello(&self, _connections: Option<u64>) -> Flow {
        if self.deaf { pending().await } else { Flow::On }
    }

    fn lost(
        &self,
        _link: Option<Link>,
        _cause: &Lost,
        _wait: Duration,
    ) -> impl Future<Output = Flow> + Send {
        std::future::ready(Flow::Stop)
    }
}

/// A socket over which `count` events come at once, each acknowledged.
fn events(count: usize) -> ScriptedWebSocket {
    let mut socket = ScriptedWebSocket::default().receives(text(HELLO));
    for number in 0..count {
        let id = format!("e-{number}");
        socket = socket
            .receives(event(&id, &format!("Ev{number}")))
            .expects(&acknowledged(&id));
    }
    socket
}

/// What `looked` answers at each of `seconds`, by the clock of `held`.
async fn looked<A>(held: &Held, seconds: &[u64], looked: impl Fn() -> A) -> Vec<A> {
    let timer = StoppedTimer::new(&held.clock);
    let mut answers = Vec::new();
    let mut now = 0;
    for second in seconds {
        let wait = u32::try_from(second.checked_sub(now).unwrap()).unwrap();
        timer.sleep(SECOND.saturating_mul(wait)).await;
        now = *second;
        answers.push(looked());
    }
    answers
}

/// A later serving takes the place of the one under way after `seconds`.
async fn outdone_after(held: &Held, seconds: u32) {
    StoppedTimer::new(&held.clock)
        .sleep(SECOND.saturating_mul(seconds))
        .await;
    held.live.begin(held.clock.now());
    pending::<()>().await;
}

#[test]
fn work_that_does_not_end_is_dropped_in_time_and_its_serving_lapses_until_then() {
    assert_eq!(WORK_WITHIN, SECOND * 900);
    let held = Held::new();
    let app = Endless::default();
    let socket = events(MOST_AT_ONCE + 1).pings(false).silent();
    let sockets = ScriptedWebSockets::default().opening(ADDRESS, socket);
    let generation = held.live.begin(held.clock.now());
    let look = || {
        let lapsed = held.live.lapsed(held.clock.now(), STALE);
        (lapsed, app.handed(), app.dropped())
    };
    let beside = looked(&held, &[90, 91, 899, 901], look);
    let Raced::Other(seen) = held.raced(&app, &sockets, &opening(), generation, beside) else {
        panic!("the session stopped")
    };
    // It last read a frame at the start, for half a minute at its word
    // and a minute's grace, and waits for one again once there is room.
    let (full, one) = (MOST_AT_ONCE, MOST_AT_ONCE + 1);
    assert_eq!(
        seen,
        [
            (false, full, 0),
            (true, full, 0),
            (true, full, 0),
            (false, one, full)
        ]
    );
    let told = held.kept.told.lock().unwrap().clone();
    let dropped = |number| Unfinished::Envelope(Quoted::new(format!("e-{number}")), WORK_WITHIN);
    assert_eq!(told, (0..full).map(dropped).collect::<Vec<_>>());
    assert_eq!(sockets.finish(), Ok(()));
}

#[test]
fn a_serving_runs_while_it_reads_beside_work_that_does_not_end_and_no_longer() {
    let held = Held::new();
    let app = Endless::default();
    let socket = events(MOST_AT_ONCE - 1).pings(false).silent();
    let sockets = ScriptedWebSockets::default().opening(ADDRESS, socket);
    let generation = held.live.begin(held.clock.now());
    let lapsed = || held.live.lapsed(held.clock.now(), STALE);
    let beside = looked(&held, &[91, 200, 310], lapsed);
    let cut = held.raced(&app, &sockets, &opening(), generation, beside);
    assert_eq!(cut, Raced::Other(vec![false; 3]));
    // Cut off there, in a wait of most of an hour: known to run for half a
    // minute of it from its last beat, at 300, and a minute's grace.
    held.clock.advance(SECOND * 80);
    assert!(!lapsed());
    held.clock.advance(Duration::from_millis(1));
    assert!(lapsed());
    assert_eq!(sockets.finish(), Ok(()));
}

#[test]
fn a_serving_whose_next_frame_is_always_there_runs_though_it_never_waits_for_one() {
    let held = Held::new();
    let app = Slow::new(&held, SECOND, Flow::On);
    let mut socket = ScriptedWebSocket::default().receives(text(HELLO));
    // Two minutes of commands, each answered in a second.
    for number in 0..120 {
        let id = format!("c-{number}");
        let sent = format!(r#"{{"envelope_id":"{id}","payload":"late"}}"#);
        socket = socket.receives(command(&id)).expects(&sent);
    }
    let socket = socket.receives(text(r#"{"type":"disconnect","reason":"link_disabled"}"#));
    let sockets = ScriptedWebSockets::default().opening(ADDRESS, socket);
    let generation = held.live.begin(held.clock.now());
    let lapsed = Mutex::new(Vec::new());
    let beside = async {
        let look = || held.live.lapsed(held.clock.now(), STALE);
        let seen = looked(&held, &[61, 91, 119], look).await;
        *lapsed.lock().unwrap() = seen;
        pending::<()>().await;
    };
    let served = held.raced(&app, &sockets, &opening(), generation, beside);
    assert!(matches!(served, Raced::One(Err(_))), "{served:?}");
    assert_eq!(app.done().len(), 120);
    assert_eq!(*lapsed.lock().unwrap(), [false; 3]);
    assert_eq!(sockets.finish(), Ok(()));
}

#[test]
fn a_full_serving_another_took_the_place_of_hands_over_its_last_and_stops() {
    let held = Held::new();
    let app = Endless::default();
    let sockets = ScriptedWebSockets::default().opening(ADDRESS, events(MOST_AT_ONCE + 1));
    let generation = held.live.begin(held.clock.now());
    let beside = outdone_after(&held, 100);
    let served: Raced<_, ()> = held.raced(&app, &sockets, &opening(), generation, beside);
    assert_eq!(served, Raced::One(Ok(())));
    assert_eq!(app.handed(), MOST_AT_ONCE + 1);
    assert_eq!(sockets.finish(), Ok(()));
    // At the next beat, and the last piece had its time from there.
    assert_eq!(held.clock.now().as_second(), 120 + 900);
    assert_eq!(app.dropped(), MOST_AT_ONCE + 1);
}

#[test]
fn an_app_that_hangs_as_it_is_told_of_a_connection_is_given_up_in_time() {
    let held = Held::new();
    let app = Endless {
        deaf: true,
        ..Endless::default()
    };
    let socket = ScriptedWebSocket::default()
        .receives(text(HELLO))
        .pings(false)
        .receives(event("e-1", "Ev1"))
        .expects(&acknowledged("e-1"))
        .receives(Received::Closed(None));
    let sockets = ScriptedWebSockets::default().opening(ADDRESS, socket);
    let generation = held.live.begin(held.clock.now());
    let lapsed = Mutex::new(Vec::new());
    let beside = async {
        let look = || held.live.lapsed(held.clock.now(), STALE);
        let seen = looked(&held, &[90, 91], look).await;
        *lapsed.lock().unwrap() = seen;
        pending::<()>().await;
    };
    let served = held.raced(&app, &sockets, &opening(), generation, beside);
    assert_eq!(served, Raced::One(Ok(())));
    assert_eq!(*lapsed.lock().unwrap(), [false, true]);
    assert_eq!(app.handed(), 1, "the session goes on past it");
    assert_eq!(sockets.finish(), Ok(()));
    let envelope = Unfinished::Envelope(Quoted::new("e-1"), WORK_WITHIN);
    let told = held.kept.told.lock().unwrap().clone();
    assert_eq!(told, [Unfinished::Told, envelope]);
}

#[test]
fn a_wait_given_up_as_a_frame_comes_claims_nothing_for_the_app_that_hangs_on_it() {
    let held = Held::new();
    let app = Endless {
        deaf: true,
        ..Endless::default()
    };
    // The greeting comes five seconds into a wait of ten, and the app hangs on
    // it: the driver reads nothing from there.
    let timer = StoppedTimer::new(&held.clock);
    let socket = ScriptedWebSocket::default().receives_at(text(HELLO), SECOND * 5, &timer);
    let sockets = ScriptedWebSockets::default().opening(ADDRESS, socket);
    let generation = held.live.begin(held.clock.now());
    let lapsed = || held.live.lapsed(held.clock.now(), STALE);
    let beside = looked(&held, &[95, 96, 200], lapsed);
    let cut = held.raced(&app, &sockets, &opening(), generation, beside);
    // Half a minute from the greeting and a minute's grace, and no beat since.
    assert_eq!(cut, Raced::Other(vec![false, true, true]));
    assert_eq!(sockets.finish(), Ok(()));
}

#[test]
fn an_app_that_hangs_so_is_given_up_as_another_serving_takes_the_place_of_its_own() {
    let held = Held::new();
    let app = Endless {
        deaf: true,
        ..Endless::default()
    };
    let socket = ScriptedWebSocket::default().receives(text(HELLO));
    let sockets = ScriptedWebSockets::default().opening(ADDRESS, socket);
    let generation = held.live.begin(held.clock.now());
    let beside = outdone_after(&held, 100);
    let served: Raced<_, ()> = held.raced(&app, &sockets, &opening(), generation, beside);
    assert_eq!(served, Raced::One(Ok(())));
    assert_eq!(held.clock.now().as_second(), 120, "at the next beat");
    assert_eq!(*held.kept.told.lock().unwrap(), [Unfinished::Told]);
    let closed = format!("CLOSE {CLOSE}");
    assert_eq!(sockets.transcript().last(), Some(&closed));
    assert_eq!(sockets.finish(), Ok(()));
}

#[test]
fn the_app_has_as_long_for_its_work_as_it_was_told() {
    let past = Duration::from_millis(1);
    // How many pieces were done and how many dropped, of an app that `takes`
    // so long over the envelope of `frame`, acknowledged as `sent`.
    let under = |within: Duration, takes: Duration, frame: Received, sent: &str| {
        let held = Held {
            within,
            ..Held::new()
        };
        let app = Slow::new(&held, takes, Flow::On);
        let socket = ScriptedWebSocket::default()
            .receives(text(HELLO))
            .receives(frame)
            .expects(sent)
            .receives(text(r#"{"type":"disconnect","reason":"link_disabled"}"#));
        assert!(held.serving(&app, socket).is_err());
        let told = held.kept.told.lock().unwrap().len();
        (app.done().len(), told)
    };
    let five = SECOND * 5;
    let sent = acknowledged("e-1");
    assert_eq!(under(five, five, event("e-1", "Ev1"), &sent), (1, 0));
    assert_eq!(under(five, five + past, event("e-1", "Ev1"), &sent), (0, 1));
    // A command's answer is waited for no longer than its work has.
    let late = r#"{"envelope_id":"c-1","payload":"late"}"#;
    assert_eq!(under(SECOND, SECOND, command("c-1"), late), (1, 0));
    let sent = acknowledged("c-1");
    assert_eq!(under(SECOND, SECOND + past, command("c-1"), &sent), (0, 1));
}

#[test]
fn what_was_dropped_is_said_on_a_line_of_its_own() {
    let said = |id: &str| Unfinished::Envelope(Quoted::new(id), WORK_WITHIN).to_string();
    assert_eq!(
        said("e-1"),
        "the app's work on the envelope \"e-1\" of Slack's was dropped, as it was not done within 900s"
    );
    assert!(!said("e-1\nanother line").contains('\n'));
    assert_eq!(
        Unfinished::Told.to_string(),
        "what the app does as its Slack session tells it of a connection or a failure was dropped, as it did not end"
    );
}

#[test]
fn a_connection_that_died_without_a_word_is_replaced_within_the_hour() {
    let held = Held::new();
    let app = until_lost();
    // Slack said nothing of how long the connection lasts, and a Worker
    // cannot ping.
    let dead = ScriptedWebSocket::default()
        .receives(text(HELLO))
        .pings(false)
        .silent();
    let next = ScriptedWebSocket::default()
        .receives(text(HELLO))
        .receives(event("e-1", "Ev1"))
        .expects(&acknowledged("e-1"))
        .receives(Received::Closed(None));
    let sockets = ScriptedWebSockets::default()
        .opening(ADDRESS, dead)
        .opening(ADDRESS, next);
    let body = format!(r#"{{"ok": true, "url": "{ADDRESS}"}}"#);
    let answer = lunarlight_http::Response::new(200, lunarlight_http::Headers::new(), body);
    let http = opening().answering(lunarlight_http::Method::Post, OPEN, answer);
    let generation = held.live.begin(held.clock.now());
    let lapsed = Mutex::new(Vec::new());
    let beside = async {
        let look = || held.live.lapsed(held.clock.now(), STALE);
        let seen = looked(&held, &[91, 1_000, 3_299], look).await;
        *lapsed.lock().unwrap() = seen;
        pending::<()>().await;
    };
    let served = held.raced(&app, &sockets, &http, generation, beside);
    assert_eq!(served, Raced::One(Ok(())));
    assert_eq!(
        *lapsed.lock().unwrap(),
        [false; 3],
        "it waits, and is known to"
    );
    assert_eq!(held.clock.now().as_second(), 3_300);
    assert_eq!(handed(&app), ["e-1"]);
    assert_eq!(sockets.finish(), Ok(()));
    assert_eq!(http.finish(), Ok(()));
}
