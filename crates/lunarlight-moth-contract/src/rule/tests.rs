use std::sync::atomic::{AtomicUsize, Ordering};

use http::StatusCode;
use lunarlight_contract::{Kind, is_rule_kind};
use lunarlight_moth::{App, FeatureRefusal, Param, Parameter, Runs};
use lunarlight_typed::Typed;
use serde::{Deserialize, Deserializer};

use super::*;
use crate::valid::{Invalid, MOST_PLACES};

/// A stay to be booked.
#[derive(Deserialize)]
struct Stay {
    room: String,
    guest: String,
    from: u32,
    to: u32,
}

impl Typed for Stay {
    const NAME: &str = "Stay";
    const SCHEMA: &str = r#"{
        "type": "object",
        "properties": {
            "room": {"type": "string", "minLength": 1},
            "guest": {"type": "string"},
            "from": {"type": "integer"},
            "to": {"type": "integer"}
        },
        "required": ["room", "guest", "from", "to"]
    }"#;
}

/// What the tests' store holds: the words taken, whether it answers, and
/// how often it was asked.
#[derive(Default)]
struct Store {
    taken: Vec<&'static str>,
    down: bool,
    asked: AtomicUsize,
}

impl Store {
    /// Whether `word` is taken, or that the store does not answer.
    fn takes(&self, word: &str) -> Result<bool, StatusCode> {
        self.asked.fetch_add(1, Ordering::SeqCst);
        if self.down {
            return Err(StatusCode::SERVICE_UNAVAILABLE);
        }
        Ok(self.taken.contains(&word))
    }
}

/// The tests' context.
struct Hotel(Arc<Store>);

impl Holds<Arc<Store>> for Hotel {
    fn part(&self) -> Arc<Store> {
        Arc::clone(&self.0)
    }
}

/// The rule that a member of a stay is not taken, by its name and how it
/// is read.
struct Free(&'static str, fn(&Stay) -> &str);

impl Ask<Stay> for Free {
    type Part = Arc<Store>;
    type Failed = StatusCode;

    fn ask<'a>(
        &'a self,
        store: Arc<Store>,
        stay: &'a Stay,
        faults: &'a mut Faults,
    ) -> Asking<'a, StatusCode> {
        let taken = store.takes(self.1(stay));
        if matches!(taken, Ok(true)) {
            faults.at(&Pointer::root().child(self.0));
        }
        Asking::new(std::future::ready(taken.map(|_| ())))
    }
}

/// The rule that asks, and names one place more than an answer holds.
struct Everywhere;

impl Ask<Stay> for Everywhere {
    type Part = Arc<Store>;
    type Failed = StatusCode;

    fn ask<'a>(
        &'a self,
        store: Arc<Store>,
        _: &'a Stay,
        faults: &'a mut Faults,
    ) -> Asking<'a, StatusCode> {
        everywhere(faults);
        Asking::new(std::future::ready(store.takes("").map(|_| ())))
    }
}

/// Names one place more than an answer holds.
fn everywhere(faults: &mut Faults) {
    for at in 0..=MOST_PLACES {
        faults.at(&Pointer::root().child(at.to_string()));
    }
}

/// The rules of a stay: two over the value, and two that ask.
fn rules() -> Rules<Hotel, Stay> {
    Rules::new()
        .asks("room_taken", Free("room", |stay| &stay.room))
        .holds("ends_before_start", |stay: &Stay, faults: &mut Faults| {
            if stay.to <= stay.from {
                faults.at(&Pointer::root().child("to"));
            }
        })
        .asks("guest_known", Free("guest", |stay| &stay.guest))
        .holds("unnamed", |stay: &Stay, faults: &mut Faults| {
            if stay.guest.is_empty() {
                faults.at(&Pointer::root().child("guest"));
                faults.at(&Pointer::root());
            }
        })
}

async fn book(Valid(stay): Valid<Stay>) -> String {
    format!("{} for {}", stay.room, stay.guest)
}

/// An application that books a stay by `rules`, over `store`.
fn hotel(rules: Rules<Hotel, Stay>, store: &Arc<Store>) -> App<Hotel> {
    App::new(Hotel(Arc::clone(store)))
        .post("/stays", rules.before(book).unwrap())
        .unwrap()
}

/// What `app` answers `body` posted to `/stays`: its status and its text.
fn posted<C: Send + Sync + 'static>(app: &App<C>, body: &str) -> (u16, String) {
    let request = http::Request::post("/stays")
        .header("content-type", "application/json")
        .body(body.as_bytes().to_vec())
        .unwrap();
    let response = lunarlight_testkit::answered(app.answer(request)).unwrap();
    let status = response.status().as_u16();
    (status, String::from_utf8(response.into_body()).unwrap())
}

/// The body of a stay.
fn stay(room: &str, guest: &str, from: u32, to: u32) -> String {
    format!(r#"{{"room":"{room}","guest":"{guest}","from":{from},"to":{to}}}"#)
}

/// The document that names `errors` at `places`.
fn broken(places: &str, errors: &str) -> String {
    let (count, _) = places.split_once(' ').unwrap();
    let head = format!(
        r#"{{"type":"about:blank","title":"Unprocessable Entity","status":422,"detail":"the body breaks the rules of its route at {places}","kind":"invalid_body","#
    );
    let title = r#"{"id":"moth.title.unprocessable_entity","arguments":{}}"#;
    let detail =
        format!(r#"{{"id":"moth_contract.refused.rules.at","arguments":{{"places":{count}}}}}"#);
    format!(
        r#"{head}"message":{{"title":{title},"detail":{detail}}},"errors":[{errors}],"errors_cut":false}}"#
    )
}

/// How often `store` was asked.
fn asked(store: &Store) -> usize {
    store.asked.load(Ordering::SeqCst)
}

#[test]
fn a_body_that_breaks_no_rule_reaches_the_handler_once_each_was_asked() {
    let store = Arc::new(Store::default());
    let app = hotel(rules(), &store);
    assert_eq!(
        posted(&app, &stay("12", "Ada", 1, 2)),
        (200, "12 for Ada".to_owned())
    );
    assert_eq!(asked(&store), 2);
}

#[test]
fn a_body_off_its_schema_is_held_to_no_rule() {
    let store = Arc::new(Store::default());
    let app = hotel(rules(), &store);
    let (status, text) = posted(&app, &stay("", "", 2, 1));
    assert_eq!(status, 422);
    assert!(
        text.ends_with(
            r#""errors":[{"pointer":"/room","reason":"minLength"}],"errors_cut":false}"#
        ),
        "{text}"
    );
    assert!(text.contains("is off its type at 1 place"), "{text}");
    assert_eq!(posted(&app, "{").0, 400);
    assert_eq!(asked(&store), 0);
}

#[test]
fn every_rule_over_the_value_is_said_at_once_and_none_is_asked() {
    let store = Arc::new(Store {
        taken: vec!["12"],
        ..Store::default()
    });
    let app = hotel(rules(), &store);
    let errors = concat!(
        r#"{"pointer":"/to","reason":"ends_before_start"},"#,
        r#"{"pointer":"/guest","reason":"unnamed"},"#,
        r#"{"pointer":"","reason":"unnamed"}"#
    );
    assert_eq!(
        posted(&app, &stay("12", "", 1, 1)),
        (422, broken("3 places", errors))
    );
    assert_eq!(asked(&store), 0, "a body refused already asks no store");
}

#[test]
fn every_rule_that_asks_is_asked_in_the_order_written() {
    let store = Arc::new(Store {
        taken: vec!["Ada", "12"],
        ..Store::default()
    });
    let app = hotel(rules(), &store);
    let errors = concat!(
        r#"{"pointer":"/room","reason":"room_taken"},"#,
        r#"{"pointer":"/guest","reason":"guest_known"}"#
    );
    assert_eq!(
        posted(&app, &stay("12", "Ada", 1, 2)),
        (422, broken("2 places", errors))
    );
    let errors = r#"{"pointer":"/guest","reason":"guest_known"}"#;
    assert_eq!(
        posted(&app, &stay("14", "Ada", 1, 2)),
        (422, broken("1 place", errors))
    );
}

#[test]
fn a_store_that_fails_is_answered_as_the_handler_s_failure_and_asked_no_more() {
    let store = Arc::new(Store {
        down: true,
        ..Store::default()
    });
    let app = hotel(rules(), &store);
    assert_eq!(posted(&app, &stay("12", "Ada", 1, 2)), (503, String::new()));
    assert_eq!(asked(&store), 1);
}

#[test]
fn the_places_of_the_rules_are_bounded_and_no_rule_is_asked_past_them() {
    let store = Arc::new(Store::default());
    let held = Rules::new().holds("nowhere", |_: &Stay, faults: &mut Faults| {
        everywhere(faults);
    });
    let (status, text) = posted(&hotel(held, &store), &stay("12", "Ada", 1, 2));
    assert_eq!(status, 422);
    assert_eq!(text.matches("nowhere").count(), MOST_PLACES);
    assert!(text.contains("at more than 32 places"), "{text}");
    assert!(text.ends_with(r#""errors_cut":true}"#), "{text}");
    let asks = Rules::new()
        .asks("nowhere", Everywhere)
        .asks("room_taken", Free("room", |stay| &stay.room));
    let (status, text) = posted(&hotel(asks, &store), &stay("12", "Ada", 1, 2));
    assert_eq!(status, 422);
    assert_eq!(text.matches("nowhere").count(), MOST_PLACES);
    assert_eq!(asked(&store), 1);
}

#[test]
fn a_constraint_a_handler_meets_is_the_document_of_its_rule() {
    async fn race(Valid(_): Valid<Stay>) -> FeatureRefusal {
        Invalid::by_rule("room_taken", &Pointer::root().child("room"))
    }
    let store = Arc::new(Store::default());
    let raced = App::new(Hotel(Arc::clone(&store)))
        .post("/stays", rules().before(race).unwrap())
        .unwrap();
    let body = stay("12", "Ada", 1, 2);
    let by_constraint = posted(&raced, &body);
    let store = Arc::new(Store {
        taken: vec!["12"],
        ..Store::default()
    });
    assert_eq!(by_constraint.0, 422);
    assert_eq!(by_constraint, posted(&hotel(rules(), &store), &body));
}

/// How often a [`Read`] was read.
static READ: AtomicUsize = AtomicUsize::new(0);

/// A body that counts each reading of it.
struct Read;

impl<'de> Deserialize<'de> for Read {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        READ.fetch_add(1, Ordering::SeqCst);
        serde::de::IgnoredAny::deserialize(deserializer).map(|_| Self)
    }
}

impl Typed for Read {
    const NAME: &str = "Read";
    const SCHEMA: &str = r#"{"type": "object"}"#;
}

#[test]
fn a_body_the_rules_passed_is_read_once_and_again_by_whatever_takes_it_after() {
    async fn once(_: Valid<Read>) {}
    async fn twice(_: Valid<Read>, _: Valid<Read>) {}
    let app = App::new(())
        .post("/stays", Rules::<(), Read>::new().before(once).unwrap())
        .unwrap();
    assert_eq!(posted(&app, "{}").0, 204);
    assert_eq!(READ.swap(0, Ordering::SeqCst), 1);
    let app = App::new(())
        .post("/stays", Rules::<(), Read>::new().before(twice).unwrap())
        .unwrap();
    assert_eq!(posted(&app, "{}").0, 204);
    assert_eq!(READ.swap(0, Ordering::SeqCst), 2);
}

/// A type whose schema is none.
#[derive(Deserialize)]
struct Broken {}

impl Typed for Broken {
    const NAME: &str = "Broken";
    const SCHEMA: &str = r#"{"type": "nothing"}"#;
}

/// A parameter no route here names.
struct Id;

impl Parameter for Id {
    const NAME: &str = "id";
    type Value = String;
}

#[test]
fn a_route_behind_rules_needs_its_body_s_schema_and_what_its_handler_does() {
    async fn read(_: Valid<Broken>, _: Param<Id>) {}
    let app = App::new(())
        .post("/stays", Rules::<(), Broken>::new().before(read).unwrap())
        .unwrap();
    let started = lunarlight_testkit::answered(app.start(Runs::nothing())).unwrap();
    assert_eq!(
        started.err().map(|refused| refused.to_string()).as_deref(),
        Some(
            "the application lacks what its routes take: \
             POST /stays takes a body held to its type, and the type `Broken` has no schema a body can be held to; \
             POST /stays takes the path's `id`, which its template does not name"
        )
    );
    // The body is held to its type though the handler reads none.
    let app = App::new(())
        .post(
            "/stays",
            Rules::<(), Broken>::new().before(|| async {}).unwrap(),
        )
        .unwrap();
    let started = lunarlight_testkit::answered(app.start(Runs::nothing())).unwrap();
    let refused = started.err().map(|refused| refused.to_string()).unwrap();
    assert!(
        refused.contains("the type `Broken` has no schema"),
        "{refused}"
    );
}

#[test]
fn a_rule_is_named_by_a_word_of_its_own() {
    let misnamed = |kind: &'static str| {
        let rules = Rules::<(), Stay>::default().holds("fine", |_, _| {});
        let refused = rules.holds(kind, |_, _| {}).before(book).err();
        refused.map(|error| (error.reason(), error.at().to_owned()))
    };
    for kind in ["taken", "a", "ends_before_start", "at_2", "z9_"] {
        assert_eq!(misnamed(kind), None, "{kind}");
        assert!(is_rule_kind(kind), "{kind}");
    }
    for kind in [
        "",
        "Taken",
        "address-taken",
        "2_many",
        "_taken",
        "taken ",
        "t\u{e9}",
        "aB",
        "false",
        "type",
        "required",
        "minLength",
    ] {
        assert_eq!(misnamed(kind), Some((Kind::Rule, kind.to_owned())));
        assert!(!is_rule_kind(kind), "{kind}");
    }
    let asks = Rules::<Hotel, Stay>::new().asks("type", Free("room", |stay| &stay.room));
    assert_eq!(
        asks.before(book).err().map(|error| error.reason()),
        Some(Kind::Rule)
    );
}

#[test]
fn rules_say_their_kinds_in_the_order_they_run_and_no_value() {
    let kinds = ["ends_before_start", "unnamed", "room_taken", "guest_known"];
    assert_eq!(rules().kinds().collect::<Vec<_>>(), kinds);
    let shown = r#"Rules["ends_before_start", "unnamed", "room_taken", "guest_known"]"#;
    assert_eq!(format!("{:?}", rules()), shown);
    assert_eq!(
        format!("{:?}", rules().before(book).unwrap()),
        format!("Ruled {{ rules: {shown}, .. }}")
    );
    let asking = Asking::new(std::future::ready(Ok::<(), StatusCode>(())));
    assert_eq!(format!("{asking:?}"), "Asking { .. }");
    let mut faults = Faults::new();
    faults.at(&Pointer::root().child("hunter2"));
    assert_eq!(
        format!("{faults:?}"),
        "Faults { places: 1, cut: false, .. }"
    );
}

#[test]
fn an_operation_ruled_by_a_route_s_rules_names_their_kinds_and_its_body() {
    let operation = lunarlight_contract::Operation::post("book", "/stays").ruled(&rules());
    let kinds = ["ends_before_start", "unnamed", "room_taken", "guest_known"];
    assert_eq!(operation.rules(), kinds);
    assert_eq!(operation.body_type(), Some("Stay"));
}
