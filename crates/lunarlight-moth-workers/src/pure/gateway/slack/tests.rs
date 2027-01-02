use std::collections::BTreeSet;
use std::future::pending;
use std::sync::Arc;

use lunarlight_gateway::Reason;
use lunarlight_gateway::slack::{CLOSE, Event, Session, Settings};
use lunarlight_http::UnansweredKind;
use lunarlight_secret::Secret;
use lunarlight_socket::Received;
use lunarlight_store::Dialect;
use lunarlight_store_sqlite::SqliteSql;
use lunarlight_testkit::gateway::slack::{ADDRESS, FakeSlackApp, OPEN, opening};
use lunarlight_testkit::{
    FakeRandom, ScriptedHttp, ScriptedSql, ScriptedWebSocket, ScriptedWebSockets, StoppedClock,
    StoppedTimer, answered,
};

use super::*;
use crate::pure::gateway::tests::noted;
use crate::pure::gateway::{STALE, WORK_WITHIN};

const HELLO: &str = r#"{"type":"hello","num_connections":1}"#;

/// The frame of the event `event`, in the envelope `envelope`.
fn event(envelope: &str, event: &str) -> Received {
    text(&format!(
        r#"{{"envelope_id":"{envelope}","type":"events_api","payload":{{"event_id":"{event}"}}}}"#
    ))
}

/// The frame of a slash command, in the envelope `envelope`.
fn command(envelope: &str) -> Received {
    text(&format!(
        r#"{{"envelope_id":"{envelope}","type":"slash_commands","payload":{{}},"accepts_response_payload":true}}"#
    ))
}

fn text(frame: &str) -> Received {
    Received::Text(frame.to_owned())
}

fn acknowledged(envelope: &str) -> String {
    format!(r#"{{"envelope_id":"{envelope}"}}"#)
}

/// What was handed over, which outlives a serving as an object's storage
/// does, and what the console was told was dropped.
#[derive(Default)]
struct Kept {
    marked: Mutex<BTreeSet<String>>,
    told: Mutex<Vec<Unfinished>>,
}

impl Marks for Kept {
    fn first(&self, name: &str) -> impl Future<Output = bool> + Send {
        std::future::ready(self.marked.lock().unwrap().insert(name.to_owned()))
    }

    fn unfinished(&self, unfinished: &Unfinished) {
        noted(&self.told, unfinished);
    }
}

/// The time, the object's knowledge of its serving, its storage, and how long
/// the app has for a piece of its work.
struct Held {
    clock: StoppedClock,
    live: Arc<Live>,
    kept: Kept,
    within: Duration,
}

impl Held {
    fn new() -> Self {
        Self {
            clock: StoppedClock::default(),
            live: Arc::default(),
            kept: Kept::default(),
            within: WORK_WITHIN,
        }
    }

    /// A serving of `generation` to `app` over `sockets`: what it came to,
    /// once the app's work is done too.
    fn serves<H: Handler>(
        &self,
        app: &H,
        sockets: &ScriptedWebSockets,
        http: &ScriptedHttp,
        generation: u64,
    ) -> Result<(), Error> {
        match self.raced(app, sockets, http, generation, pending::<()>()) {
            Raced::One(served) => served,
            Raced::Other(()) => panic!("what never ends ended"),
        }
    }

    /// The same, `beside` going on with it, and what of the two was done
    /// first. Where that is `beside`, the serving is cut off there.
    fn raced<H: Handler, B: Future>(
        &self,
        app: &H,
        sockets: &ScriptedWebSockets,
        http: &ScriptedHttp,
        generation: u64,
        beside: B,
    ) -> Raced<Result<(), Error>, B::Output> {
        let timer = StoppedTimer::new(&self.clock);
        let live = Arc::clone(&self.live);
        let reads = Reads::new(self.clock.clone(), timer.clone(), live, generation);
        let token = Secret::new("app-level-token".to_owned());
        let session = Session::new(token, Settings::new(), FakeRandom::of([])).unwrap();
        let driven = Driven::new(session, sockets, http, &self.clock, &reads);
        let serving = Serving::new(app, &self.kept, &reads, self.within);
        let work = async {
            let served = served(driven, &serving).await;
            serving.finished().await;
            served
        };
        timer.ran(first(work, beside)).unwrap()
    }

    /// The same, of a serving begun now.
    fn serving<H: Handler>(&self, app: &H, socket: ScriptedWebSocket) -> Result<(), Error> {
        let (sockets, http) = (
            ScriptedWebSockets::default().opening(ADDRESS, socket),
            opening(),
        );
        let served = self.serves(app, &sockets, &http, self.live.begin(self.clock.now()));
        assert_eq!(sockets.finish(), Ok(()));
        assert_eq!(http.finish(), Ok(()));
        served
    }
}

/// The ids of the envelopes `app` was handed.
fn handed(app: &FakeSlackApp) -> Vec<String> {
    let envelopes = app.seen().into_iter().filter_map(|event| match event {
        Event::Envelope(envelope) => Some(envelope.id().to_owned()),
        _ => None,
    });
    envelopes.collect()
}

/// An app that stops its session once it was told of a connection lost.
fn until_lost() -> FakeSlackApp {
    FakeSlackApp::stopping_on(|event| matches!(event, Event::Lost { .. }))
}

fn envelope(kind: &str, id: &str, payload: &str) -> Envelope {
    let mut session = Session::new(
        Secret::new("t".to_owned()),
        Settings::new(),
        FakeRandom::of([]),
    )
    .unwrap();
    session.start();
    let now = Timestamp::UNIX_EPOCH;
    let answer = format!(r#"{{"ok": true, "url": "{ADDRESS}"}}"#);
    let answer = lunarlight_http::Response::new(200, lunarlight_http::Headers::new(), answer);
    session.answered(now, &Ok(answer));
    let frame = format!(r#"{{"envelope_id":"{id}","type":"{kind}","payload":{payload}}}"#);
    let effects = session.received(now, Link::new(1), &frame).unwrap();
    match effects.into_iter().next() {
        Some(lunarlight_gateway::slack::Effect::Envelope(envelope)) => envelope,
        other => panic!("{other:?} is no envelope"),
    }
}

#[test]
fn an_event_is_known_by_its_own_id_and_all_else_by_its_envelope_s() {
    let known = |kind: &str, id: &str, payload: &str| name(&envelope(kind, id, payload));
    let event = r#"{"event_id":"Ev1","event":{"event_id":"Ev2"}}"#;
    assert_eq!(
        known("events_api", "e", event).as_deref(),
        Some("event/Ev1")
    );
    for (kind, payload) in [
        ("slash_commands", event),
        ("events_api", "{}"),
        ("events_api", r#"{"event_id":1}"#),
        ("events_api", "[]"),
    ] {
        let named = known(kind, "e", payload);
        assert_eq!(named.as_deref(), Some("envelope/e"), "{kind} {payload}");
    }
    // One no id of Slack's is like is not kept.
    let long = "e".repeat(MOST_NAME - "envelope/".len());
    assert_eq!(
        known("interactive", &long, "{}").as_deref().map(str::len),
        Some(MOST_NAME)
    );
    for id in [format!("{long}e"), "a b".to_owned(), "\u{e9}".to_owned()] {
        assert_eq!(known("interactive", &id, "{}"), None, "{id}");
    }
}

#[tokio::test]
async fn an_envelope_is_marked_once_and_forgotten_past_the_day_slack_sends_it_again_for() {
    let sql = SqliteSql::in_memory().unwrap();
    let at = |millisecond| Timestamp::from_millisecond(millisecond).unwrap();
    let mark = async |name: &str, millisecond| marked(&sql, name, at(millisecond)).await.unwrap();
    assert!(mark("event/a", 1_000).await);
    assert!(!mark("event/a", 1_001).await);
    assert!(mark("event/b", 1_001).await);
    let last = 1_000 + 25 * 60 * 60 * 1_000;
    assert!(!mark("event/a", last).await);
    assert!(mark("event/a", last + 1).await);
    assert!(!mark("event/b", last + 1).await, "it was marked later");
}

#[test]
fn a_mark_the_database_did_not_keep_is_its_error() {
    let away = StoreError::unavailable("no answer in 5s");
    let sql = ScriptedSql::new(Dialect::Sqlite).failing([TABLE, INDEX, FORGET, MARK], away.clone());
    let marked = answered(marked(&sql, "event/a", Timestamp::UNIX_EPOCH)).unwrap();
    assert_eq!(marked, Err(away));
    assert_eq!(sql.finish(), Ok(()));
}

#[test]
fn an_event_is_acknowledged_once_and_handed_over_once_over_two_servings() {
    let held = Held::new();
    let app = until_lost();
    let socket = ScriptedWebSocket::default()
        .receives(text(HELLO))
        .receives(event("e-1", "Ev1"))
        .expects(&acknowledged("e-1"))
        // Delivered again, as where the acknowledgement was lost.
        .receives(event("e-2", "Ev1"))
        .expects(&acknowledged("e-2"))
        .receives(event("e-3", "Ev2"))
        .expects(&acknowledged("e-3"))
        .receives(Received::Closed(None));
    assert_eq!(held.serving(&app, socket), Ok(()));
    assert_eq!(handed(&app), ["e-1", "e-3"]);
    // The object is let go of and made again: a serving of its own, and the
    // storage that was.
    let again = until_lost();
    let socket = ScriptedWebSocket::default()
        .receives(text(HELLO))
        .receives(event("e-4", "Ev2"))
        .expects(&acknowledged("e-4"))
        .receives(event("e-5", "Ev3"))
        .expects(&acknowledged("e-5"))
        .receives(Received::Closed(None));
    assert_eq!(held.serving(&again, socket), Ok(()));
    assert_eq!(handed(&again), ["e-5"]);
}

#[test]
fn an_envelope_that_cannot_be_read_holds_up_no_other() {
    let held = Held::new();
    let app = until_lost();
    let socket = ScriptedWebSocket::default()
        .receives(text(HELLO))
        .receives(text(r#"{"envelope_id":1,"type":"events_api"}"#))
        .receives(Received::Binary(vec![1]))
        .receives(event("e-1", "Ev1"))
        .expects(&acknowledged("e-1"))
        .receives(Received::Closed(None));
    assert_eq!(held.serving(&app, socket), Ok(()));
    let seen = app.seen();
    assert!(matches!(
        seen[0],
        Event::Hello {
            connections: Some(1)
        }
    ));
    assert!(matches!(seen[1], Event::Unreadable(_)));
    assert!(matches!(seen[2], Event::Unreadable(_)));
    assert!(matches!(seen[3], Event::Envelope(_)));
    assert!(matches!(seen[4], Event::Lost { .. }));
}

/// An app that takes `takes` over each envelope, by the clock, and answers
/// it with a payload and with whether to serve on.
struct Slow {
    timer: StoppedTimer,
    clock: StoppedClock,
    takes: Duration,
    flow: Flow,
    /// The second each envelope was begun and the second it was done.
    begun: Mutex<Vec<(String, i64)>>,
    done: Mutex<Vec<(String, i64)>>,
}

impl Slow {
    fn new(held: &Held, takes: Duration, flow: Flow) -> Self {
        Self {
            timer: StoppedTimer::new(&held.clock),
            clock: held.clock.clone(),
            takes,
            flow,
            begun: Mutex::default(),
            done: Mutex::default(),
        }
    }

    fn done(&self) -> Vec<(String, i64)> {
        self.done.lock().unwrap().clone()
    }
}

impl Handler for Slow {
    async fn envelope(&self, envelope: Envelope) -> Acknowledged {
        let told = |clock: &StoppedClock| (envelope.id().to_owned(), clock.now().as_second());
        self.begun.lock().unwrap().push(told(&self.clock));
        self.timer.sleep(self.takes).await;
        self.done.lock().unwrap().push(told(&self.clock));
        Acknowledged::new().payload(r#""late""#).then(self.flow)
    }
}

const SECOND: Duration = Duration::from_secs(1);

#[test]
fn an_event_is_acknowledged_before_the_app_is_done_with_it() {
    let held = Held::new();
    let app = Slow::new(&held, SECOND * 5, Flow::On);
    let timer = StoppedTimer::new(&held.clock);
    let socket = ScriptedWebSocket::default()
        .receives(text(HELLO))
        .receives(event("e-1", "Ev1"))
        .expects(&acknowledged("e-1"))
        .receives(event("e-2", "Ev2"))
        .expects(&acknowledged("e-2"))
        // Socket Mode is turned off while the app still works.
        .receives_at(
            text(r#"{"type":"disconnect","reason":"link_disabled"}"#),
            SECOND,
            &timer,
        );
    let stopped = held.serving(&app, socket).unwrap_err();
    assert_eq!(stopped.reason(), Reason::Disabled);
    // Both were begun at once, and done though the session had stopped.
    let of = |id: &str, second| (id.to_owned(), second);
    assert_eq!(*app.begun.lock().unwrap(), [of("e-1", 0), of("e-2", 0)]);
    assert_eq!(app.done(), [of("e-1", 5), of("e-2", 5)]);
}

#[test]
fn a_command_waits_for_its_answer_as_long_as_slack_leaves_it() {
    assert!(ANSWER_WITHIN < SECOND * 3);
    let under = |takes: Duration, expected: &str| {
        let held = Held::new();
        let app = Slow::new(&held, takes, Flow::On);
        let socket = ScriptedWebSocket::default()
            .receives(text(HELLO))
            .receives(command("c-1"))
            .expects(expected)
            .receives(text(r#"{"type":"disconnect","reason":"link_disabled"}"#));
        assert!(held.serving(&app, socket).is_err());
        app.done().len()
    };
    let answered = r#"{"envelope_id":"c-1","payload":"late"}"#;
    assert_eq!(under(ANSWER_WITHIN, answered), 1);
    // Past it the acknowledgement carries nothing, and the work goes on.
    let past = ANSWER_WITHIN + Duration::from_millis(1);
    assert_eq!(under(past, &acknowledged("c-1")), 1);
}

#[test]
fn the_app_works_on_so_many_envelopes_at_once_and_the_next_waits() {
    let held = Held::new();
    let app = Slow::new(&held, SECOND, Flow::On);
    let mut socket = ScriptedWebSocket::default().receives(text(HELLO));
    for number in 0..=MOST_AT_ONCE {
        let id = format!("e-{number}");
        socket = socket
            .receives(event(&id, &format!("Ev{number}")))
            .expects(&acknowledged(&id));
    }
    let socket = socket.receives(text(r#"{"type":"disconnect","reason":"link_disabled"}"#));
    assert!(held.serving(&app, socket).is_err());
    let begun = app.begun.lock().unwrap().clone();
    let at = |second: i64| begun.iter().filter(|(_, at)| *at == second).count();
    assert_eq!((at(0), at(1)), (MOST_AT_ONCE, 1));
}

#[test]
fn an_app_stops_the_session_by_its_answer_or_by_its_work_beside_it() {
    // By the answer to a command, which is acknowledged first.
    let held = Held::new();
    let app = Slow::new(&held, SECOND, Flow::Stop);
    let socket = ScriptedWebSocket::default()
        .receives(text(HELLO))
        .receives(command("c-1"))
        .expects(r#"{"envelope_id":"c-1","payload":"late"}"#);
    let sockets = ScriptedWebSockets::default().opening(ADDRESS, socket);
    let http = opening();
    let generation = held.live.begin(held.clock.now());
    assert_eq!(held.serves(&app, &sockets, &http, generation), Ok(()));
    let closed = format!("CLOSE {CLOSE}");
    assert_eq!(sockets.transcript().last(), Some(&closed));
    assert!(held.live.lapsed(held.clock.now(), STALE), "none runs");
    assert_eq!(sockets.finish(), Ok(()));
    assert_eq!(http.finish(), Ok(()));
    // By the work on an event, at the next thing the session is told.
    let held = Held::new();
    let app = Slow::new(&held, SECOND, Flow::Stop);
    let timer = StoppedTimer::new(&held.clock);
    let socket = ScriptedWebSocket::default()
        .receives(text(HELLO))
        .receives(event("e-1", "Ev1"))
        .expects(&acknowledged("e-1"))
        .receives_at(event("e-2", "Ev2"), SECOND * 2, &timer)
        .expects(&acknowledged("e-2"));
    assert_eq!(held.serving(&app, socket), Ok(()));
    assert_eq!(app.done().len(), 2);
}

#[test]
fn a_serving_another_took_the_place_of_hands_over_what_it_has_and_stops() {
    let held = Held::new();
    let outdone = held.live.begin(held.clock.now());
    held.live.begin(held.clock.now());
    // A greeting: the app is told nothing, and the session stops.
    let app = FakeSlackApp::new();
    let socket = ScriptedWebSocket::default().receives(text(HELLO));
    let sockets = ScriptedWebSockets::default().opening(ADDRESS, socket);
    assert_eq!(held.serves(&app, &sockets, &opening(), outdone), Ok(()));
    assert_eq!(app.seen(), []);
    assert_eq!(sockets.finish(), Ok(()));
    // An envelope, answered or not: it is handed over, acknowledged, and the
    // session stops.
    for (delivered, sent) in [
        (command("c-1"), acknowledged("c-1")),
        (event("e-1", "Ev1"), acknowledged("e-1")),
        (event("e-2", "Ev1"), acknowledged("e-2")),
    ] {
        let socket = ScriptedWebSocket::default()
            .receives(delivered)
            .expects(&sent);
        let sockets = ScriptedWebSockets::default().opening(ADDRESS, socket);
        assert_eq!(held.serves(&app, &sockets, &opening(), outdone), Ok(()));
        assert_eq!(sockets.finish(), Ok(()));
    }
    assert_eq!(handed(&app), ["c-1", "e-1"]);
    // An address not had, a frame not read.
    let http = ScriptedHttp::default().unreached(lunarlight_http::Method::Post, OPEN);
    let sockets = ScriptedWebSockets::default();
    assert_eq!(held.serves(&app, &sockets, &http, outdone), Ok(()));
    assert_eq!(sockets.finish(), Ok(()));
    assert_eq!(http.finish(), Ok(()));
    let socket = ScriptedWebSocket::default().receives(Received::Binary(vec![1]));
    let sockets = ScriptedWebSockets::default().opening(ADDRESS, socket);
    assert_eq!(held.serves(&app, &sockets, &opening(), outdone), Ok(()));
    assert_eq!(app.seen().len(), 2);
    assert_eq!(sockets.finish(), Ok(()));
    assert!(
        !held.live.lapsed(held.clock.now(), STALE),
        "the serving that took its place runs on"
    );
}

#[test]
fn an_acknowledgement_not_sent_is_told_to_a_current_serving_s_app_alone() {
    for current in [true, false] {
        let held = Held::new();
        let generation = held.live.begin(held.clock.now());
        if !current {
            held.live.begin(held.clock.now());
        }
        let app = until_lost();
        // The greeting stops a serving outdone, so it is left out for both.
        let socket = ScriptedWebSocket::default()
            .receives(event("e-1", "Ev1"))
            .breaks(UnansweredKind::Broken);
        let sockets = ScriptedWebSockets::default().opening(ADDRESS, socket);
        let served = held.serves(&app, &sockets, &opening(), generation);
        assert_eq!(served, Ok(()));
        assert_eq!(app.unacknowledged().len(), usize::from(current));
        assert_eq!(sockets.finish(), Ok(()));
    }
}

mod stuck;
