use std::sync::Arc;
use std::time::Duration;

use http::StatusCode;
use lunarlight_contract::Keyed;
use lunarlight_http::Retirement;
use lunarlight_moth::{
    App, Extract, Group, IdempotencyRefused, Idempotent, Incoming, RequestId, Runs, StartError,
    Wiring,
};
use lunarlight_store::Once;
use lunarlight_testkit::answered as came;
use lunarlight_testkit::{FakeKv, FakeRandom, StoppedClock};
use serde_json::Value;

use super::*;
use crate::testing::{NewNote, Note};

async fn answered() -> &'static str {
    "{}"
}

#[test]
fn an_application_that_describes_no_route_has_no_contract() {
    let app = App::new(()).get("/notes/{id}", answered).unwrap();
    assert!(app.contract().is_none());
}

#[test]
fn each_route_described_is_an_operation_of_the_contract_in_its_order() {
    let app = App::new(())
        .get("/notes/{id}", answered)
        .unwrap()
        .post("/notes", answered)
        .unwrap()
        .post("/hooks/forge", answered)
        .unwrap()
        .describe(
            Operation::post("write note", "/notes")
                .body::<NewNote>()
                .answers::<Note>(201),
        )
        .unwrap()
        .describe(Operation::get("show note", "/notes/{id}").answers::<Note>(200))
        .unwrap();
    let contract = app.contract().unwrap();
    let names: Vec<&str> = contract.operations().iter().map(Operation::name).collect();
    assert_eq!(names, ["write note", "show note"]);
    assert_eq!(app.feature::<Kept>().unwrap().work(), None);
    assert_eq!(contract.types().count(), 3);
}

#[test]
fn an_operation_of_no_route_is_unrouted() {
    let app = App::new(()).get("/notes/{id}", answered).unwrap();
    for operation in [
        Operation::get("show note", "/notes/{note}"),
        Operation::put("show note", "/notes/{id}"),
        Operation::get("show note", "/notes"),
    ] {
        let at = format!("{} {}", operation.method().as_str(), operation.template());
        let error = App::new(())
            .get("/notes/{id}", answered)
            .unwrap()
            .describe(operation)
            .err()
            .unwrap();
        assert_eq!((error.reason(), error.at()), (Kind::Unrouted, at.as_str()));
    }
    assert!(
        app.describe(Operation::get("show note", "/notes/{id}"))
            .is_ok()
    );
}

#[test]
fn an_operation_the_contract_refuses_is_refused() {
    let error = App::new(())
        .get("/notes/{id}", answered)
        .unwrap()
        .describe(Operation::get("show note", "/notes/{id}").answers_nothing(404))
        .err()
        .unwrap();
    assert_eq!(error.reason(), Kind::Status);
}

#[test]
fn an_application_guarded_by_a_credential_has_a_contract_that_is() {
    let app = App::new(())
        .get("/notes/{id}", answered)
        .unwrap()
        .guarded_by(Carrier::header("X-Token"))
        .unwrap()
        .describe(Operation::get("show note", "/notes/{id}").answers::<Note>(200))
        .unwrap();
    let contract = app.contract().unwrap();
    assert_eq!(contract.carrier(), Some(&Carrier::header("x-token")));
    assert_eq!(contract.operations().len(), 1);
    let refused = App::new(()).guarded_by(Carrier::header("accept"));
    assert_eq!(refused.err().map(|error| error.kind()), Some("header"));
}

#[test]
fn a_route_of_a_group_is_described_by_its_whole_template() {
    let grouped = || {
        App::new(())
            .group("/v1", |v1| {
                v1.group("/notes", |notes| notes.get("/{id}", answered))
            })
            .unwrap()
    };
    let app = grouped()
        .describe(Operation::get("show note", "/v1/notes/{id}").answers::<Note>(200))
        .unwrap();
    let openapi = app.contract().unwrap().openapi("Notes", "1.0.0");
    assert_eq!(openapi.matches(r#""/v1/notes/{id}": {"#).count(), 1);
    for inside in ["/notes/{id}", "/{id}"] {
        let error = grouped()
            .describe(Operation::get("show note", inside))
            .err()
            .unwrap();
        assert_eq!(error.reason(), Kind::Unrouted, "{inside}");
    }
}

#[test]
fn an_application_lists_each_webhook_it_sends_beside_its_routes() {
    let app = App::new(())
        .get("/notes/{id}", answered)
        .unwrap()
        .describe(Operation::get("show note", "/notes/{id}").answers::<Note>(200))
        .unwrap()
        .sends(Delivery::of::<Note>("note.kept"))
        .unwrap();
    let contract = app.contract().unwrap();
    assert_eq!(contract.operations().len(), 1);
    assert_eq!(contract.deliveries()[0].name(), "note.kept");
    let refused = App::new(()).sends(Delivery::of::<Note>(""));
    assert_eq!(refused.err().map(|error| error.kind()), Some("name"));
}

/// Whom the tests' application admits first: whoever says who they are.
struct Known;

impl<C> Extract<C> for Known {
    type Refused = StatusCode;

    fn wiring() -> Wiring {
        Wiring::nothing()
    }

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, StatusCode> {
        let known = incoming.headers().contains_key("x-known");
        known.then_some(Self).ok_or(StatusCode::UNAUTHORIZED)
    }
}

/// An application of a sign-in, notes and a page by its name.
fn routed() -> App<()> {
    App::new(())
        .get("/sign-in", answered)
        .unwrap()
        .get("/notes/{id}", answered)
        .unwrap()
        .get("/{page}", answered)
        .unwrap()
}

fn sign_in() -> Operation {
    Operation::get("sign in", "/sign-in").answers::<Note>(200)
}

fn show_note() -> Operation {
    Operation::get("show note", "/notes/{id}").answers::<Note>(200)
}

fn show_page() -> Operation {
    Operation::get("show page", "/{page}").refuses("PAGE_GONE", 410)
}

/// The code and the status of each refusal each operation names.
fn named(app: &App<()>) -> Vec<Vec<(&str, u16)>> {
    let operations = app.contract().unwrap().operations().iter();
    let refusals = operations.map(|operation| {
        let refusals = operation.refusals().iter();
        refusals.map(|one| (one.code(), one.status())).collect()
    });
    refusals.collect()
}

#[test]
fn an_operation_a_stranger_is_refused_first_names_the_refusal() {
    let first = |app: App<()>| {
        app.admitting_first::<Known>(&["/sign-in"])
            .unwrap()
            .refusing_first("UNKNOWN", 401)
            .unwrap()
    };
    let described = |app: App<()>| {
        let app = app.describe(sign_in()).unwrap();
        let app = app.describe(show_note()).unwrap();
        app.describe(show_page()).unwrap()
    };
    // Whichever is said first, the open path alone names nothing, and a
    // route that takes the open path among others names it.
    for app in [described(first(routed())), first(described(routed()))] {
        assert_eq!(
            named(&app),
            [
                vec![],
                vec![("UNKNOWN", 401)],
                vec![("UNKNOWN", 401), ("PAGE_GONE", 410)],
            ]
        );
        let contract = app.contract().unwrap();
        let openapi = contract.openapi("Notes", "1.0.0");
        assert_eq!(openapi.matches(r#""401": {"#).count(), 2);
        assert_eq!(openapi.matches(r#""UNKNOWN""#).count(), 2);
        let read = Contract::read(&openapi).unwrap();
        for (read, own) in read.operations().iter().zip(contract.operations()) {
            assert_eq!(read.refusals(), own.refusals(), "{}", own.name());
        }
    }
}

#[test]
fn an_application_that_describes_nothing_has_no_contract_for_whom_it_admits() {
    let app = routed().admitting_first::<Known>(&[]).unwrap();
    let app = app.refusing_first("UNKNOWN", 401).unwrap();
    assert!(app.contract().is_none());
    assert_eq!(app.feature::<First>().unwrap().work(), None);
    assert_eq!(Unnamed::default().work(), None);
}

#[test]
fn a_refusal_of_whom_is_admitted_first_is_named_where_it_is_and_nowhere_else() {
    let admitting = || {
        let app = routed().describe(show_page()).unwrap();
        app.admitting_first::<Known>(&["/sign-in"]).unwrap()
    };
    let refused = |app: Result<App<()>, Error>| {
        let error = app.err().unwrap();
        (error.reason(), error.at().to_owned())
    };
    let first = |at: &str| (Kind::AdmittedFirst, at.to_owned());
    // Nobody is admitted first.
    assert_eq!(
        refused(routed().refusing_first("UNKNOWN", 401)),
        first("UNKNOWN")
    );
    // Somebody is, and no refusal is named: a route that is open is
    // described all the same.
    assert_eq!(
        refused(admitting().describe(show_note())),
        first("GET /notes/{id}")
    );
    assert!(admitting().describe(sign_in()).is_ok());
    // One code has one status, in one operation and over the contract.
    let gone = (Kind::Conflict, "PAGE_GONE".to_owned());
    assert_eq!(refused(admitting().refusing_first("PAGE_GONE", 401)), gone);
    let open = routed()
        .describe(show_note())
        .unwrap()
        .describe(sign_in().refuses("PAGE_GONE", 410))
        .unwrap()
        .admitting_first::<Known>(&["/sign-in"])
        .unwrap();
    assert_eq!(refused(open.refusing_first("PAGE_GONE", 401)), gone);
    let named = admitting().refusing_first("UNKNOWN", 401).unwrap();
    let other = named.describe(show_note().refuses("UNKNOWN", 403));
    assert_eq!(refused(other), (Kind::Conflict, "UNKNOWN".to_owned()));
    // A refusal is an error's.
    let (reason, _) = refused(admitting().refusing_first("UNKNOWN", 200));
    assert_eq!(reason, Kind::Status);
}

#[test]
fn an_application_that_left_a_refusal_unnamed_does_not_start_whatever_was_said_first() {
    let described = || {
        let app = routed().describe(sign_in()).unwrap();
        let app = app.describe(show_note()).unwrap();
        app.describe(show_page()).unwrap()
    };
    let start = |app: App<()>| came(app.start(Runs::everything())).unwrap();
    assert!(start(described()).is_ok());
    let admitting = |app: App<()>| app.admitting_first::<Known>(&["/sign-in"]).unwrap();
    let Err(StartError::Unnamed { routes }) = start(admitting(described())) else {
        panic!("the routes described before it are not told");
    };
    assert_eq!(routes, ["GET /notes/{id}", "GET /{page}"]);
    let named = |app: App<()>| app.refusing_first("UNKNOWN", 401).unwrap();
    assert!(start(named(admitting(described()))).is_ok());
    // Asked of more paths once the refusal was named, of the sign-in too.
    let more = named(admitting(described())).admitting_first::<Known>(&[]);
    let Err(StartError::Unnamed { routes }) = start(more.unwrap()) else {
        panic!("the path that was open is not told");
    };
    assert_eq!(routes, ["GET /sign-in"]);
}

/// An application of a route asked with a key, `/payments`, of one asked
/// with none, `/plain`, and of one that is not described, `GET /payments`.
fn paying() -> App<()> {
    let once = Once::new(
        FakeKv::default(),
        StoppedClock::default(),
        FakeRandom::seeded(1),
        Vec::new(),
    );
    // Whom a key is of is nothing a contract says.
    let caller = |id: Option<RequestId>| id.map(|id| id.to_string());
    let paying = Group::new("/payments").idempotent(Idempotent::new(once, caller));
    App::new(())
        .post("/plain", || async { "plain" })
        .unwrap()
        .group(paying, |app| {
            app.post("", || async { "paid" })?
                .get("", || async { "all" })
        })
        .unwrap()
}

#[test]
fn an_application_s_operation_is_asked_with_a_key_as_its_route_is() {
    let pay = || Operation::post("pay", "/payments");
    for operation in [pay(), pay().keyed(Keyed::Required)] {
        let app = paying().describe(operation).unwrap();
        let said = app.contract().unwrap().operations()[0].asks_a_key();
        assert_eq!(said, Some(Keyed::Required));
    }
    for operation in [
        Operation::get("list payments", "/payments"),
        Operation::post("plain", "/plain"),
    ] {
        let app = paying().describe(operation).unwrap();
        let said = app.contract().unwrap().operations()[0].asks_a_key();
        assert_eq!(said, None);
    }
    for (operation, at) in [
        (pay().keyed(Keyed::Optional), "POST /payments"),
        (
            Operation::post("plain", "/plain").keyed(Keyed::Required),
            "POST /plain",
        ),
    ] {
        let error = paying().describe(operation).err().unwrap();
        assert_eq!((error.reason(), error.at()), (Kind::IdempotencyKey, at));
    }
}

#[test]
fn the_document_names_each_kind_moth_refuses_a_key_by_on_its_status() {
    let app = paying()
        .describe(Operation::post("pay", "/payments"))
        .unwrap();
    let document = app.contract().unwrap().openapi("Payments", "1.0.0");
    let document: Value = serde_json::from_str(&document).unwrap();
    let named = |status: u16| {
        let at = format!(
            "/paths/~1payments/post/responses/{status}/content/application~1problem+json/schema/properties/kind/anyOf/0/enum"
        );
        let kinds = document.pointer(&at).and_then(Value::as_array).cloned();
        kinds.unwrap_or_default()
    };
    let wait = Duration::ZERO;
    let every = [
        IdempotencyRefused::Missing,
        IdempotencyRefused::Unread,
        IdempotencyRefused::Callerless,
        IdempotencyRefused::Reused,
        IdempotencyRefused::Busy { wait },
        IdempotencyRefused::Unsettled,
        IdempotencyRefused::Unkept,
        IdempotencyRefused::Broken,
        IdempotencyRefused::Full,
        IdempotencyRefused::Unavailable,
    ];
    for refused in every {
        let kind = Value::from(refused.kind());
        let on = named(refused.status().as_u16());
        assert!(on.contains(&kind), "{refused:?}");
    }
    let statuses = [400, 403, 409, 422, 429, 503];
    let all = statuses
        .into_iter()
        .map(|status| named(status).len())
        .sum::<usize>();
    assert_eq!(all, every.len());
}

/// Deprecated in June 2026, and gone on `sunset`.
fn going(sunset: Option<&str>) -> Retirement {
    Retirement::read("2026-06-30T00:00:00Z", sunset).unwrap()
}

/// Everything a retirement says.
fn whole() -> Retirement {
    let going = going(Some("2027-06-30T00:00:00Z"))
        .followed_by("/v2/notes")
        .unwrap();
    going.explained_at("https://notes.example/retired").unwrap()
}

#[test]
fn an_application_s_operation_goes_as_its_route_says() {
    let app = || {
        App::new(())
            .get("/kept", || async { "{}" })
            .unwrap()
            .group(Group::new("/v1").retired(whole()), |app| {
                app.get("/notes", || async { "{}" })
            })
            .unwrap()
    };
    let notes = || Operation::get("list notes", "/v1/notes");
    for operation in [notes(), notes().retired(whole())] {
        let app = app().describe(operation).unwrap();
        let said = app.contract().unwrap().operations()[0].retirement();
        assert_eq!(said, Some(&whole()));
    }
    let kept = || Operation::get("keep", "/kept");
    let described = app().describe(kept()).unwrap();
    let said = described.contract().unwrap().operations()[0].retirement();
    assert_eq!(said, None);
    for (operation, at) in [
        (notes().retired(going(None)), "GET /v1/notes"),
        (kept().retired(whole()), "GET /kept"),
    ] {
        let error = app().describe(operation).err().unwrap();
        assert_eq!(error.reason(), Kind::Retirement);
        assert_eq!(error.at(), at);
    }
}
