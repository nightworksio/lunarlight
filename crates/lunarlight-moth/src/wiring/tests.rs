use std::sync::atomic::{AtomicUsize, Ordering};

use http::request::Parts;
use http::{Method, Request, StatusCode};

use super::*;
use crate::answer::Answered;
use crate::extract::Extract;
use crate::refusal::Refusal;
use crate::testing::{answered, beside, get, kind, unwired};
use crate::{Group, Param, Parameter};

/// Who sent a request, as [`Admits`] finds it.
#[derive(Clone)]
struct Sender;

/// The tests' admission.
struct Admits;

impl Admission for Admits {
    fn admit(&self, request: &mut Parts) -> impl Future<Output = ()> + Send {
        request.extensions.insert(Sender);
        std::future::ready(())
    }
}

/// An admission that finds nothing.
struct Idle;

impl Admission for Idle {
    fn admit(&self, _: &mut Parts) -> impl Future<Output = ()> + Send {
        std::future::ready(())
    }
}

impl<C> Extract<C> for Sender {
    type Refused = StatusCode;

    fn wiring() -> Wiring {
        Wiring::of(Need::admission::<Admits>("a sender", "`Admits`"))
    }

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, StatusCode> {
        beside(incoming)
    }
}

/// The team a request is for, as [`Teams`] puts it beside one.
#[derive(Clone)]
struct Team;

/// The tests' middleware.
struct Teams;

impl Before for Teams {
    fn before(&self, request: &mut Parts) -> impl Future<Output = Result<(), Answered>> + Send {
        request.extensions.insert(Team);
        std::future::ready(Ok(()))
    }
}

/// Middleware that puts nothing beside a request.
struct Passing;

impl Before for Passing {
    fn before(&self, _: &mut Parts) -> impl Future<Output = Result<(), Answered>> + Send {
        std::future::ready(Ok(()))
    }
}

impl<C> Extract<C> for Team {
    type Refused = StatusCode;

    fn wiring() -> Wiring {
        Wiring::of(Need::middleware::<Teams>("a team", "`Teams`"))
    }

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, StatusCode> {
        beside(incoming)
    }
}

/// The parameter `id`, as text.
struct Id;

impl Parameter for Id {
    const NAME: &str = "id";
    type Value = String;
}

async fn sender(_: Sender) {}

async fn team(_: Team) {}

async fn one(Param(id): Param<Id>) -> String {
    id
}

async fn each(_: Sender, _: Team, _: Param<Id>) {}

#[test]
fn a_need_says_what_is_taken_and_what_gives_it() {
    let session = Need::admission::<Admits>("a sender", "`Admits`");
    assert_eq!(session.to_string(), "a sender, which `Admits` gives");
    assert_eq!(
        format!("{session:?}"),
        r#"Need("a sender, which `Admits` gives")"#
    );
    let fault = Need::fault("a body of no schema");
    assert_eq!(fault.to_string(), "a body of no schema");
    assert_ne!(fault, session);
    assert_eq!(
        Need::parameter("id").to_string(),
        "the path's `id`, which its template does not name"
    );
}

#[test]
fn a_wiring_is_the_needs_of_each_it_is_made_of_and_how_much_it_keeps() {
    let wiring = Wiring::of(Need::parameter("id"))
        .keeping(1_u8)
        .and(Wiring::of(Need::fault("a fault")).keeping(2_u16));
    assert_eq!(
        format!("{wiring:?}"),
        r#"Wiring { needs: [Need("the path's `id`, which its template does not name"), Need("a fault")], reads: [], changing: [], meets: 0, held: false, kept: 2 }"#
    );
    assert_eq!(
        format!("{:?}", Wiring::nothing()),
        "Wiring { needs: [], reads: [], changing: [], meets: 0, held: false, kept: 0 }"
    );
    let session = || Wiring::where_given(Need::fault("a session"));
    assert_eq!(
        format!("{:?}", session().and(session())),
        r#"Wiring { needs: [], reads: [Need("a session")], changing: [], meets: 0, held: false, kept: 0 }"#
    );
}

#[test]
fn a_need_of_two_extractors_is_said_once() {
    let id = || Wiring::of(Need::parameter("id")).keeping(1_u8);
    let wiring = id().and(id()).and(Wiring::of(Need::parameter("page")));
    assert_eq!(
        wiring.needs,
        [Need::parameter("id"), Need::parameter("page")]
    );
    assert_eq!(wiring.kept.len(), 2);
}

#[test]
fn a_route_that_takes_what_an_admission_finds_needs_that_admission() {
    let route = "GET /me takes a sender, which `Admits` gives";
    let bare = App::new(()).get("/me", sender).unwrap();
    assert_eq!(unwired(bare), [route]);
    let other = App::new(()).admitting(Idle).get("/me", sender).unwrap();
    assert_eq!(unwired(other), [route], "another admission gives none");
    let before = App::new(()).admitting(Admits).get("/me", sender).unwrap();
    assert_eq!(unwired(before), Vec::<String>::new());
    let after = App::new(()).get("/me", sender).unwrap().admitting(Admits);
    assert_eq!(unwired(after), Vec::<String>::new());
}

#[test]
fn a_route_that_takes_what_middleware_puts_beside_it_needs_that_middleware() {
    let route = "GET /team takes a team, which `Teams` gives";
    let other = App::new(()).before(Passing).get("/team", team).unwrap();
    assert_eq!(unwired(other), [route]);
    let whole = App::new(()).get("/team", team).unwrap().before(Teams);
    assert_eq!(unwired(whole), Vec::<String>::new());
    let grouped = App::new(())
        .group(Group::new("/in").before(Teams), |inside| {
            inside
                .get("/team", team)?
                .group("/deep", |deep| deep.get("/team", team))
        })
        .unwrap()
        .get("/team", team)
        .unwrap();
    assert_eq!(
        unwired(grouped),
        [route],
        "a group gives what its middleware puts to its own routes alone"
    );
}

#[test]
fn a_route_s_parameters_are_those_its_whole_template_names() {
    let app = App::new(())
        .get("/notes/{id}", one)
        .unwrap()
        .group("/teams/{id}", |teams| teams.get("/home", one))
        .unwrap()
        .get("/notes/{note}/text", one)
        .unwrap();
    assert_eq!(
        unwired(app),
        ["GET /notes/{note}/text takes the path's `id`, which its template does not name"]
    );
}

#[test]
fn a_route_mounted_with_a_wiring_needs_it_besides_its_handler_s() {
    let team = || Need::given::<Team>("a team", "`Teams`");
    let mounted = |wiring: Wiring| {
        App::new(())
            .mounted(Method::POST, "/tools", wiring, sender)
            .unwrap()
    };
    assert_eq!(
        unwired(mounted(Wiring::of(team()))),
        [
            "POST /tools takes a sender, which `Admits` gives",
            "POST /tools takes a team, which `Teams` gives",
        ]
    );
    // What the route gives itself is no need of it, and nothing else is.
    let given = Wiring::of(team()).giving::<Sender>().giving::<Team>();
    assert_eq!(
        unwired(mounted(given)),
        ["POST /tools takes a sender, which `Admits` gives"]
    );
}

#[test]
fn what_every_request_carries_is_taken_of_no_admission() {
    let app = App::new(())
        .get("/method", |_: http::Method| async {})
        .unwrap()
        .get("/version", |_: http::Version| async {})
        .unwrap()
        .get("/headers", |_: lunarlight_http::Headers| async {})
        .unwrap()
        .post("/form", |_: crate::Form<()>| async {})
        .unwrap()
        .post("/files", |_: crate::Multipart| async {})
        .unwrap();
    assert_eq!(unwired(app), Vec::<String>::new());
}

#[test]
fn every_need_nothing_meets_is_named_in_order_and_no_step_runs() {
    let ran = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&ran);
    let app = App::new(())
        .starting("count", async move {
            counted.fetch_add(1, Ordering::SeqCst);
            Ok::<_, std::io::Error>(())
        })
        .post("/each", each)
        .unwrap()
        .fallback(one)
        .unwrap()
        .get("/me", sender)
        .unwrap();
    assert_eq!(
        unwired(app),
        [
            "POST /each takes a sender, which `Admits` gives",
            "POST /each takes a team, which `Teams` gives",
            "POST /each takes the path's `id`, which its template does not name",
            "the fallback takes the path's `id`, which its template does not name",
            "GET /me takes a sender, which `Admits` gives",
        ]
    );
    assert_eq!(ran.load(Ordering::SeqCst), 0);
}

#[test]
fn a_route_not_wired_says_its_route_and_its_need() {
    let need = Need::parameter("id");
    let found: Vec<Unwired> = Unwired::of("GET /", None, vec![need.clone()]).collect();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].route(), "GET /");
    assert_eq!(found[0].need(), &need);
}

#[test]
fn what_is_read_where_it_is_given_is_asked_of_no_start() {
    let read = Wiring::where_given(Need::admission::<Admits>("a sender", "`Admits`"));
    let app = App::new(())
        .mounted(Method::GET, "/", read, || async {})
        .unwrap();
    assert_eq!(unwired(app), Vec::<String>::new());
}

/// Whether nobody looked for what the admissions [`Admits`] and [`Idle`]
/// find, and for a parameter, which none gives.
struct Overlooked([bool; 3]);

impl<C> Extract<C> for Overlooked {
    type Refused = StatusCode;

    fn wiring() -> Wiring {
        Wiring::nothing()
    }

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, StatusCode> {
        let needs = [
            Need::admission::<Admits>("a sender", "`Admits`"),
            Need::admission::<Idle>("nothing", "`Idle`"),
            Need::parameter("id"),
        ];
        let extensions = incoming.extensions();
        Ok(Self(needs.map(|need| need.is_unasked(extensions))))
    }
}

#[test]
fn what_nobody_looked_for_is_told_from_what_was_not_found() {
    async fn told(Overlooked(told): Overlooked) -> String {
        format!("{told:?}")
    }
    let routed = |app: App<()>| {
        let named = Wiring::where_given(Need::admission::<Idle>("nothing", "`Idle`"));
        app.get("/open", told)
            .unwrap()
            .mounted(Method::GET, "/named", named, told)
            .unwrap()
    };
    let said = |app: &App<()>, path: &str| {
        let request = Request::get(path).body(Vec::new()).unwrap();
        String::from_utf8(answered(app, request).into_body()).unwrap()
    };
    let both = routed(App::new(()).admitting(Admits).admitting(Idle));
    assert_eq!(said(&both, "/open"), "[true, true, false]");
    // It ran, and found nothing.
    assert_eq!(said(&both, "/named"), "[true, false, false]");
    // There is none to have run.
    let one = routed(App::new(()).admitting(Idle));
    assert_eq!(said(&one, "/open"), "[false, true, false]");
    assert_eq!(said(&one, "/named"), "[false, false, false]");
}

/// The wiring of what reads who sent a request.
fn sent() -> Wiring {
    <Sender as Extract<()>>::wiring()
}

/// Middleware that reads who sent a request.
struct Reading;

impl Before for Reading {
    fn before(&self, _: &mut Parts) -> impl Future<Output = Result<(), Answered>> + Send {
        std::future::ready(Ok(()))
    }

    fn wiring(&self) -> Wiring {
        sent()
    }
}

#[test]
fn what_middleware_a_group_or_a_connection_reads_is_needed_as_a_route_s_is() {
    let whole = App::new(()).before(Reading);
    assert_eq!(
        unwired(whole),
        ["the application's middleware takes a sender, which `Admits` gives"]
    );
    let connecting = App::new(()).connecting(sent());
    assert_eq!(
        unwired(connecting),
        ["a connection its host holds takes a sender, which `Admits` gives"]
    );
    for group in [
        Group::new("/in").before(Reading),
        Group::new("/in").wired(sent()),
    ] {
        let grouped = App::new(())
            .group(group, |inside| {
                inside.group("/deep", |deep| deep.get("", || async {}))
            })
            .unwrap()
            .get("/out", || async {})
            .unwrap();
        assert_eq!(
            unwired(grouped),
            ["GET /in/deep takes a sender, which `Admits` gives"]
        );
    }
    let given = App::new(())
        .before(Reading)
        .connecting(sent())
        .admitting(Admits);
    assert_eq!(unwired(given), Vec::<String>::new());
}

/// How many times [`Made`] was made.
static MADE: AtomicUsize = AtomicUsize::new(0);

/// What an extractor makes once, as its route is added: its number.
#[derive(Clone)]
struct Made(usize);

impl<C> Extract<C> for Made {
    type Refused = Refusal;

    fn wiring() -> Wiring {
        Wiring::nothing().keeping(Self(MADE.fetch_add(1, Ordering::SeqCst)))
    }

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, Refusal> {
        let kept = incoming.extensions().get::<Self>().cloned();
        kept.ok_or_else(|| Refusal::Unwired {
            need: Need::fault("what was made"),
        })
    }
}

/// What was made, taken by an extractor that does not say it is wired to
/// it.
struct Undeclared(Made);

impl<C> Extract<C> for Undeclared {
    type Refused = Refusal;

    fn wiring() -> Wiring {
        Wiring::nothing()
    }

    fn extract(incoming: &Incoming, context: &Arc<C>) -> Result<Self, Refusal> {
        Made::extract(incoming, context).map(Self)
    }
}

#[test]
fn what_an_extractor_makes_is_made_once_for_its_route_and_put_beside_each_request() {
    let made = |Made(number): Made| async move { number.to_string() };
    let app = App::new(())
        .get("/one", made)
        .unwrap()
        .get("/none", |Undeclared(Made(number)): Undeclared| async move {
            number.to_string()
        })
        .unwrap()
        .fallback(made)
        .unwrap();
    for _ in 0..2 {
        assert_eq!(answered(&app, get("/one")).body(), b"0");
        assert_eq!(answered(&app, get("/elsewhere")).body(), b"1");
    }
    assert_eq!(MADE.load(Ordering::SeqCst), 2);
    let undeclared = answered(&app, get("/none"));
    assert_eq!(undeclared.status(), StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(kind(&undeclared), "unwired");
    assert_eq!(unwired(app), Vec::<String>::new());
}

/// An extractor of something that cannot be made.
struct Broken;

impl<C> Extract<C> for Broken {
    type Refused = StatusCode;

    fn wiring() -> Wiring {
        Wiring::of(Need::fault("a body of no schema"))
    }

    fn extract(_: &Incoming, _: &Arc<C>) -> Result<Self, StatusCode> {
        Err(StatusCode::INTERNAL_SERVER_ERROR)
    }
}

#[test]
fn a_route_that_takes_what_cannot_be_made_never_starts() {
    let app = App::new(())
        .admitting(Admits)
        .before(Teams)
        .get("/broken/{id}", |_: Broken| async {})
        .unwrap();
    assert_eq!(unwired(app), ["GET /broken/{id} takes a body of no schema"]);
}

/// A handler of a body read piece by piece.
async fn pieces(_: BodyStream) {}

/// A handler of a body read piece by piece, and of one read whole.
async fn both(_: BodyStream, _: crate::Body) {}

#[test]
fn a_body_read_piece_by_piece_and_whole_never_starts_and_either_alone_does() {
    let app = App::new(())
        .post("/pieces", pieces)
        .unwrap()
        .post("/whole", |_: crate::Body| async {})
        .unwrap()
        .post("/both", both)
        .unwrap()
        .fallback(both)
        .unwrap();
    let started = lunarlight_testkit::answered(app.start(Runs::nothing().streams())).unwrap();
    let Err(StartError::Unwired { unwired }) = started else {
        panic!("a route that takes both does not start");
    };
    let unwired: Vec<String> = unwired.iter().map(ToString::to_string).collect();
    let beside = "takes its body piece by piece beside its body as bytes, which needs it whole";
    assert_eq!(
        unwired,
        [
            format!("POST /both {beside}"),
            format!("the fallback {beside}"),
        ]
    );
}

#[test]
fn a_host_that_does_not_stream_refuses_an_application_that_does() {
    let app = || {
        App::new(())
            .post("/pieces", pieces)
            .unwrap()
            .get("/written", |_: AnswerStream| async {})
            .unwrap()
    };
    assert_eq!(
        unwired(app()),
        [
            "POST /pieces takes its body piece by piece, which a host that streams gives",
            "GET /written takes an answer written piece by piece, which a host that streams gives",
        ]
    );
    for runs in [Runs::nothing().streams(), Runs::everything()] {
        let started = lunarlight_testkit::answered(app().start(runs)).unwrap();
        assert!(started.is_ok());
    }
}

/// What the wiring of `E` reads whole, where a body piece by piece stands
/// beside it.
fn refused_beside<E: Extract<()>>() -> Vec<String> {
    let wiring = <BodyStream as Extract<()>>::wiring().and(E::wiring());
    let needs = wiring.settled().needs;
    needs.iter().skip(1).map(ToString::to_string).collect()
}

#[test]
fn whatever_reads_a_body_whole_says_what_for() {
    let whole = |what: &str| {
        vec![format!(
            "its body piece by piece beside {what}, which needs it whole"
        )]
    };
    assert_eq!(refused_beside::<crate::Body>(), whole("its body as bytes"));
    assert_eq!(refused_beside::<crate::Text>(), whole("its body as text"));
    assert_eq!(
        refused_beside::<Request<crate::Body>>(),
        whole("the whole request")
    );
    assert_eq!(
        refused_beside::<crate::Json<u8>>(),
        whole("a JSON document")
    );
    assert_eq!(refused_beside::<crate::Form<u8>>(), whole("a form"));
    assert_eq!(
        refused_beside::<crate::Multipart>(),
        whole("a form in parts")
    );
    assert_eq!(refused_beside::<Method>(), Vec::<String>::new());
    // Alone, it needs nothing.
    let alone = <crate::Body as Extract<()>>::wiring().settled();
    assert_eq!(alone.needs.len(), 0);
    for whole in [
        Wiring::whole_body("a form"),
        Wiring::whole_body_or("a form", "`Fields`"),
    ] {
        let need = format!("{:?}", whole.needs);
        assert_eq!(need, r#"[Need("a form, which is read whole")]"#);
    }
}

#[test]
fn what_reads_a_body_whole_names_what_is_taken_in_its_place() {
    let beside = <crate::BodyStream as Extract<()>>::wiring();
    let both = beside.and(Wiring::whole_body_or("a form", "`Fields`"));
    let needs = both.settled().needs;
    let said: Vec<String> = needs.iter().map(ToString::to_string).collect();
    let refused = "its body piece by piece beside a form, which needs it whole: \
                   take `Fields`, which reads none of it";
    assert!(said.iter().any(|said| said == refused), "{said:?}");
}

/// What [`Acting`] asks of a route that changes something, and [`Vouched`]
/// and [`Unvouched`] give.
struct Vouch;

/// Who a request acts for, which a page of another site could send.
struct Acting;

impl<C> Extract<C> for Acting {
    type Refused = StatusCode;

    fn wiring() -> Wiring {
        let vouched = Need::given::<Vouch>("a vouch", "`Vouched` or `Unvouched`");
        Wiring::nothing().and(Wiring::changing(vouched))
    }

    fn extract(_: &Incoming, _: &Arc<C>) -> Result<Self, StatusCode> {
        Ok(Self)
    }
}

/// That a request was vouched for.
struct Vouched;

impl<C> Extract<C> for Vouched {
    type Refused = StatusCode;

    fn wiring() -> Wiring {
        Wiring::nothing().meeting::<Vouch>()
    }

    fn extract(_: &Incoming, _: &Arc<C>) -> Result<Self, StatusCode> {
        Ok(Self)
    }
}

/// That a route goes without a vouch on purpose.
struct Unvouched;

impl<C> Extract<C> for Unvouched {
    type Refused = StatusCode;

    fn wiring() -> Wiring {
        Wiring::nothing().meeting::<Vouch>().meeting::<Vouch>()
    }

    fn extract(_: &Incoming, _: &Arc<C>) -> Result<Self, StatusCode> {
        Ok(Self)
    }
}

#[test]
fn what_a_change_needs_is_needed_of_a_route_that_changes_something_alone() {
    let app = App::new(())
        .get("/read", |_: Acting| async {})
        .unwrap()
        .route(Method::HEAD, "/read", |_: Acting| async {})
        .unwrap()
        .route(Method::OPTIONS, "/read", |_: Acting| async {})
        .unwrap()
        .post("/write", |_: Acting| async {})
        .unwrap()
        .route(Method::DELETE, "/write", |_: Acting, _: Acting| async {})
        .unwrap()
        .post("/vouched", |_: Vouched, _: Acting| async {})
        .unwrap()
        .post("/unvouched", |_: Acting, _: Unvouched| async {})
        .unwrap()
        .fallback(|_: Acting| async {})
        .unwrap();
    let what = "takes a vouch, which `Vouched` or `Unvouched` gives";
    assert_eq!(
        unwired(app),
        [
            format!("POST /write {what}"),
            format!("DELETE /write {what}"),
            format!("the fallback {what}"),
        ]
    );
    let vouched = App::new(())
        .fallback(|_: Vouched, _: Acting| async {})
        .unwrap();
    assert_eq!(unwired(vouched), [""; 0]);
}

#[test]
fn what_a_group_reads_of_a_change_is_needed_of_its_routes_that_change_something() {
    let app = App::new(())
        .group(
            Group::new("/a").wired(<Acting as Extract<()>>::wiring()),
            |app| {
                app.get("", || async {})?
                    .post("", || async {})?
                    .put("", |_: Vouched| async {})
            },
        )
        .unwrap();
    let what = "takes a vouch, which `Vouched` or `Unvouched` gives";
    assert_eq!(unwired(app), [format!("POST /a {what}")]);
    let given = Wiring::changing(Need::given::<Vouch>("a vouch", "")).given(TypeId::of::<Vouch>());
    assert_eq!(given.changing.len(), 0);
    let met = Wiring::changing(Need::given::<Vouch>("a vouch", "")).meeting::<Team>();
    assert_eq!(met.changes(true).needs.len(), 1);
}

/// Middleware that reads who a request acts for.
struct Acts;

impl Before for Acts {
    fn before(&self, _: &mut Parts) -> impl Future<Output = Result<(), Answered>> + Send {
        std::future::ready(Ok(()))
    }

    fn wiring(&self) -> Wiring {
        <Acting as Extract<()>>::wiring()
    }
}

/// The routes of the tests of what the application asks of a change: one
/// that changes something and checks nothing, one that is vouched for, and
/// one that reads.
fn changing(app: App<()>) -> App<()> {
    app.post("/naked", || async {})
        .unwrap()
        .post("/vouched", |_: Vouched| async {})
        .unwrap()
        .get("/read", || async {})
        .unwrap()
}

#[test]
fn what_middleware_asks_of_a_change_is_needed_of_each_route_that_changes_something() {
    let what = "takes a vouch, which `Vouched` or `Unvouched` gives";
    let before = changing(App::new(()).before(Acts));
    assert_eq!(unwired(before), [format!("POST /naked {what}")]);
    let after = changing(App::new(()))
        .before(Acts)
        .fallback(|| async {})
        .unwrap();
    assert_eq!(
        unwired(after),
        [
            format!("POST /naked {what}"),
            format!("the fallback {what}")
        ]
    );
    let first = changing(App::new(()))
        .admitting_first::<Acting>(&[])
        .unwrap();
    assert_eq!(unwired(first), [format!("POST /naked {what}")]);
    let met = App::new(()).admitting_first::<Vouching>(&[]).unwrap();
    assert_eq!(unwired(changing(met).before(VouchedActs)), [""; 0]);
}

/// Middleware that reads who a request acts for and vouches for it itself.
struct VouchedActs;

impl Before for VouchedActs {
    fn before(&self, _: &mut Parts) -> impl Future<Output = Result<(), Answered>> + Send {
        std::future::ready(Ok(()))
    }

    fn wiring(&self) -> Wiring {
        <Acting as Extract<()>>::wiring().meeting::<Vouch>()
    }
}

/// What is taken first, which reads who a request acts for and vouches
/// for it.
struct Vouching;

impl<C> Extract<C> for Vouching {
    type Refused = StatusCode;

    fn wiring() -> Wiring {
        <Acting as Extract<C>>::wiring().and(<Vouched as Extract<C>>::wiring())
    }

    fn extract(_: &Incoming, _: &Arc<C>) -> Result<Self, StatusCode> {
        Ok(Self)
    }
}

#[test]
fn a_connection_that_reads_what_a_change_needs_is_held_to_the_origin_alone() {
    let what = "takes a vouch, which `Vouched` or `Unvouched` gives";
    let vouched = <Acting as Extract<()>>::wiring().and(<Vouched as Extract<()>>::wiring());
    let open = App::new(()).any_origin().connecting(vouched);
    assert_eq!(
        unwired(open),
        [format!("a connection its host holds {what}")]
    );
    let listened = App::new(())
        .listening(crate::testing::listening())
        .connecting(<Acting as Extract<()>>::wiring());
    assert!(started(listened).is_ok());
}

/// What `app` starts as, on a host that runs nothing.
fn started<K: Hold>(app: App<(), K>) -> Result<(), StartError> {
    let started = lunarlight_testkit::answered(app.start(Runs::nothing()));
    started.expect("the start answers at once").map(drop)
}

#[cfg(feature = "sse")]
#[test]
fn a_stream_that_reads_what_a_change_needs_is_held_to_the_origin_alone() {
    let feed =
        |_: Acting, _: Vouched, stream: crate::EventStream| async move { stream.channel(4).1 };
    let what = "takes a vouch, which `Vouched` or `Unvouched` gives";
    let open = App::new(()).any_origin().events("/feed", feed).unwrap();
    assert_eq!(unwired(open), [format!("GET /feed {what}")]);
    let asked = App::new(())
        .any_origin()
        .before(Acts)
        .events("/feed", |stream: crate::EventStream| async move {
            stream.channel(4).1
        })
        .unwrap();
    assert_eq!(unwired(asked), [format!("GET /feed {what}")]);
    let listened = App::new(())
        .listening(crate::testing::listening())
        .events("/feed", feed)
        .unwrap();
    assert!(started(listened).is_ok());
}

#[cfg(feature = "sse")]
#[test]
fn a_connection_whose_origin_nobody_checks_never_starts() {
    let feed = |stream: crate::EventStream| async move { stream.channel(4).1 };
    let app = App::new(())
        .events("/feed", feed)
        .unwrap()
        .get("/read", || async {})
        .unwrap()
        .connecting(Wiring::nothing());
    let refused = started(app).unwrap_err();
    assert_eq!(refused.kind(), "unlistened");
    assert_eq!(
        refused.to_string(),
        "the application holds connections a page of any site may open, \
         and checks no origin: GET /feed, a connection its host holds"
    );
    assert!(refused.step().is_none() && std::error::Error::source(&refused).is_none());
    let open = App::new(()).any_origin().events("/feed", feed).unwrap();
    assert!(started(open).is_ok());
    let listened = App::new(())
        .listening(crate::testing::listening())
        .events("/feed", feed)
        .unwrap();
    assert!(started(listened).is_ok());
    assert!(started(App::new(()).get("/read", || async {}).unwrap()).is_ok());
}

#[test]
fn what_holds_a_connection_holds_it_with_anything_beside_it() {
    let held = || Wiring::nothing().holding();
    assert!(held().and(Wiring::nothing()).held);
    assert!(Wiring::nothing().and(held()).held);
    assert!(!Wiring::nothing().and(Wiring::nothing()).held);
}
