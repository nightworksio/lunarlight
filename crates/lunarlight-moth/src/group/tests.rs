use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use http::{Request, StatusCode};

use super::*;
use crate::Response;
use crate::admission::Admission;
use crate::before::before_fn;
use crate::extract::{Extract, Path};
use crate::json::Json;
use crate::testing::{answered, reading};

/// The answer of `app` to a request of `method` to `path`, with no body.
fn asked<K: Hold>(app: &App<(), K>, method: Method, path: &str) -> Response {
    let request = Request::builder()
        .method(method)
        .uri(path)
        .body(Vec::new())
        .unwrap();
    answered(app, request)
}

/// The status and the body of the answer of `app` to a `GET` of `path`.
fn got<K: Hold>(app: &App<(), K>, path: &str) -> (StatusCode, String) {
    let response = asked(app, Method::GET, path);
    let body = String::from_utf8(response.body().clone()).unwrap();
    (response.status(), body)
}

/// Each route of `app`, as its method and its whole template.
fn routes<K: Hold>(app: &App<(), K>) -> Vec<String> {
    app.routes()
        .map(|(method, template)| format!("{method} {}", template.as_str()))
        .collect()
}

async fn users() -> &'static str {
    "users"
}

async fn home() -> &'static str {
    "home"
}

async fn member(path: Path) -> String {
    let named = |name| path.get(name).unwrap_or_default().to_owned();
    format!("{} of {}", named("member"), named("team"))
}

/// Who sent a request, as the tests' admission puts it beside one.
#[derive(Clone)]
struct Sender(&'static str);

/// The tests' admission: every request is sent by the one it names.
struct Named(&'static str);

impl Admission for Named {
    fn admit(&self, request: &mut Parts) -> impl Future<Output = ()> + Send {
        request.extensions.insert(Sender(self.0));
        std::future::ready(())
    }
}

/// A guard that lets past what `ada` sent alone, and counts in `asked`
/// each request it is asked of.
fn ada_alone(
    asked: &Arc<AtomicUsize>,
) -> impl Fn(&Parts) -> Result<(), Refusal> + Send + Sync + 'static {
    let asked = Arc::clone(asked);
    move |request: &Parts| {
        asked.fetch_add(1, Ordering::SeqCst);
        match request.extensions.get::<Sender>() {
            Some(Sender("ada")) => Ok(()),
            _ => Err(Refusal::CrossOrigin),
        }
    }
}

/// A guard that refuses every request as sent elsewhere.
fn nobody(_: &Parts) -> Result<(), Refusal> {
    Err(Refusal::Misdirected)
}

// The example of the guide's page on routing.
#[test]
fn a_group_s_routes_answer_under_its_prefix_and_behind_its_guard() {
    let asked = Arc::new(AtomicUsize::new(0));
    let admin = Group::new("/admin")
        .wired(reading::<Named>())
        .guard(ada_alone(&asked));
    let app = App::new(())
        .admitting(Named("ada"))
        .group(admin, |admin| admin.get("", home)?.get("/users", users))
        .unwrap()
        .get("/users", home)
        .unwrap();
    assert_eq!(got(&app, "/admin/users"), (StatusCode::OK, "users".into()));
    assert_eq!(got(&app, "/admin"), (StatusCode::OK, "home".into()));
    assert_eq!(
        routes(&app),
        ["GET /admin", "GET /admin/users", "GET /users"]
    );
    assert_eq!(asked.load(Ordering::SeqCst), 2);
}

#[test]
fn a_route_added_after_a_group_has_neither_its_prefix_nor_its_guard() {
    let app = App::new(())
        .group(Group::new("/admin").guard(nobody), |admin| {
            admin.get("/users", users)
        })
        .unwrap()
        .get("/open", home)
        .unwrap();
    assert_eq!(
        asked(&app, Method::GET, "/admin/users").status(),
        StatusCode::MISDIRECTED_REQUEST
    );
    assert_eq!(got(&app, "/open"), (StatusCode::OK, "home".into()));
    assert_eq!(got(&app, "/admin/open").0, StatusCode::NOT_FOUND);
    assert_eq!(got(&app, "/users").0, StatusCode::NOT_FOUND);
}

#[test]
fn a_template_of_a_slash_alone_is_the_prefix_and_a_slash() {
    let app = App::new(())
        .group("/admin", |admin| admin.get("/", home))
        .unwrap();
    assert_eq!(routes(&app), ["GET /admin/"]);
    assert_eq!(got(&app, "/admin/"), (StatusCode::OK, "home".into()));
    assert_eq!(got(&app, "/admin").0, StatusCode::NOT_FOUND);
}

#[test]
fn a_request_a_guard_refuses_reaches_no_handler_and_no_extractor() {
    let ran = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&ran);
    let asked_of = Arc::new(AtomicUsize::new(0));
    let app = App::new(())
        .admitting(Named("grace"))
        .group(
            Group::new("/admin")
                .wired(reading::<Named>())
                .guard(ada_alone(&asked_of)),
            |admin| {
                // A `Json` of a request with no `Content-Type` is refused
                // `415`: the guard's `403` says the extractor was not asked.
                admin.post("/notes", move |Json(_): Json<String>| {
                    counted.fetch_add(1, Ordering::SeqCst);
                    async {}
                })
            },
        )
        .unwrap();
    let refused = asked(&app, Method::POST, "/admin/notes");
    assert_eq!(refused.status(), StatusCode::FORBIDDEN);
    assert_eq!(crate::testing::kind(&refused), "cross_origin");
    assert_eq!(ran.load(Ordering::SeqCst), 0);
    assert_eq!(asked_of.load(Ordering::SeqCst), 1);
}

#[test]
fn a_path_under_a_prefix_that_no_route_answers_is_asked_of_no_guard() {
    let asked_of = Arc::new(AtomicUsize::new(0));
    let app = App::new(())
        .group(
            Group::new("/admin")
                .wired(reading::<Named>())
                .guard(ada_alone(&asked_of)),
            |admin| admin.get("/users", users),
        )
        .unwrap();
    assert_eq!(got(&app, "/admin/elsewhere").0, StatusCode::NOT_FOUND);
    assert_eq!(
        asked(&app, Method::POST, "/admin/users").status(),
        StatusCode::METHOD_NOT_ALLOWED
    );
    assert_eq!(asked_of.load(Ordering::SeqCst), 0);
}

#[test]
fn the_guards_of_a_group_are_asked_in_the_order_they_were_given() {
    let asked_of = Arc::new(AtomicUsize::new(0));
    let first = Group::new("/a").guard(nobody).guard(ada_alone(&asked_of));
    let second = Group::new("/b").guard(ada_alone(&asked_of)).guard(nobody);
    let app = App::new(())
        .group(first, |group| group.get("", home))
        .unwrap()
        .group(second, |group| group.get("", home))
        .unwrap();
    assert_eq!(got(&app, "/a").0, StatusCode::MISDIRECTED_REQUEST);
    assert_eq!(asked_of.load(Ordering::SeqCst), 0, "the first refused it");
    assert_eq!(got(&app, "/b").0, StatusCode::FORBIDDEN);
    assert_eq!(asked_of.load(Ordering::SeqCst), 1);
    let let_past = App::new(())
        .admitting(Named("ada"))
        .group(
            Group::new("/b")
                .wired(reading::<Named>())
                .guard(ada_alone(&asked_of))
                .guard(nobody),
            |group| group.get("", home),
        )
        .unwrap();
    assert_eq!(
        got(&let_past, "/b").0,
        StatusCode::MISDIRECTED_REQUEST,
        "a guard that lets a request past hands it to the next"
    );
}

#[test]
fn a_group_inside_a_group_adds_its_prefix_and_its_guards_after_the_outer_one_s() {
    let asked_of = Arc::new(AtomicUsize::new(0));
    let inner = Group::new("/members").guard(nobody);
    let outer = Group::new("/teams/{team}")
        .wired(reading::<Named>())
        .guard(ada_alone(&asked_of));
    let build = |sender| {
        App::new(())
            .admitting(Named(sender))
            .group(outer.clone(), |teams| {
                teams
                    .get("", home)?
                    .group(inner.clone(), |members| members.get("/{member}", member))?
                    .get("/after", users)
            })
            .unwrap()
    };
    let app = build("ada");
    assert_eq!(
        routes(&app),
        [
            "GET /teams/{team}",
            "GET /teams/{team}/members/{member}",
            "GET /teams/{team}/after"
        ]
    );
    assert_eq!(got(&app, "/teams/7"), (StatusCode::OK, "home".into()));
    assert_eq!(
        got(&app, "/teams/7/members/3").0,
        StatusCode::MISDIRECTED_REQUEST,
        "the inner guard holds the inner group's route"
    );
    assert_eq!(
        got(&app, "/teams/7/after"),
        (StatusCode::OK, "users".into()),
        "and no route of the outer group after it"
    );
    assert_eq!(
        got(&build("grace"), "/teams/7/members/3").0,
        StatusCode::FORBIDDEN,
        "the outer guard is asked first, and holds the inner group's route too"
    );
}

#[test]
fn a_route_inside_a_group_reads_the_parameters_of_the_prefix() {
    let app = App::new(())
        .group("/teams/{team}", |teams| {
            teams.group("/members", |members| members.get("/{member}", member))
        })
        .unwrap();
    assert_eq!(
        got(&app, "/teams/red/members/ada"),
        (StatusCode::OK, "ada of red".into())
    );
}

#[test]
fn a_group_of_no_prefix_shares_a_guard_alone() {
    let app = App::new(())
        .group(Group::new("").guard(nobody), |held| {
            held.get("/users", users)
        })
        .unwrap()
        .group("/admin", |admin| {
            admin.group(Group::new("").guard(nobody), |held| {
                held.get("/users", users)
            })
        })
        .unwrap();
    assert_eq!(routes(&app), ["GET /users", "GET /admin/users"]);
    assert_eq!(got(&app, "/users").0, StatusCode::MISDIRECTED_REQUEST);
    assert_eq!(got(&app, "/admin/users").0, StatusCode::MISDIRECTED_REQUEST);
}

/// Why `app` was not built: the template that was refused and its fault.
fn refused(app: Result<App<()>, RouteError>) -> (String, TemplateError) {
    match app {
        Err(RouteError::Template { written, fault }) => (written, fault),
        other => panic!("no template was refused: {other:?}"),
    }
}

#[test]
fn a_prefix_that_is_no_template_or_ends_with_a_slash_is_refused_with_no_route_added() {
    for (prefix, fault) in [
        ("admin", TemplateError::Relative),
        ("/admin/", TemplateError::EmptySegment),
        ("/", TemplateError::EmptySegment),
        ("/a/../b", TemplateError::DotSegment),
        ("/{team", TemplateError::Unclosed),
    ] {
        let app = App::new(()).group(prefix, Ok);
        assert_eq!(refused(app), (prefix.to_owned(), fault), "{prefix}");
    }
    let joined = App::new(()).group("/admin", |admin| admin.group("users", Ok));
    assert_eq!(
        refused(joined),
        ("users".to_owned(), TemplateError::Relative),
        "a prefix inside a group does not end the outer one's last segment"
    );
    let twice = App::new(()).group("/teams/{id}", |teams| teams.group("/members/{id}", Ok));
    assert_eq!(
        refused(twice),
        ("/members/{id}".to_owned(), TemplateError::Repeated),
        "the whole prefix is held as one template, and the group's own part named"
    );
}

#[test]
fn a_template_in_a_group_that_starts_with_no_slash_is_refused() {
    let joined = App::new(()).group("/admin", |admin| admin.get("users", users));
    assert_eq!(
        refused(joined),
        ("users".to_owned(), TemplateError::Relative)
    );
    let alone = App::new(()).get("users", users);
    assert_eq!(
        refused(alone),
        ("users".to_owned(), TemplateError::Relative)
    );
    let empty = App::new(()).get("", users);
    assert_eq!(refused(empty), (String::new(), TemplateError::Relative));
}

#[test]
fn what_the_routes_of_a_group_fail_with_fails_the_group() {
    let app = App::new(()).group("/admin", |admin| {
        admin.get("/users", users)?.get("/users", home)
    });
    assert_eq!(
        app.unwrap_err(),
        RouteError::Repeated {
            method: Method::GET,
            written: "/admin/users".to_owned(),
        }
    );
}

#[cfg(feature = "sse")]
#[test]
fn a_route_that_holds_a_connection_is_added_in_a_group_as_any_other() {
    let app: App<(), crate::Held> = App::new(())
        .group(Group::new("/live").guard(nobody), |live| {
            live.events("/feed", |stream: crate::EventStream| async move {
                stream.channel(1).1
            })
        })
        .unwrap();
    assert_eq!(routes(&app), ["GET /live/feed"]);
    assert_eq!(got(&app, "/live/feed").0, StatusCode::MISDIRECTED_REQUEST);
}

#[cfg(feature = "health")]
#[test]
fn a_health_route_is_added_in_a_group_as_any_other() {
    let app = App::new(())
        .group("/internal", |internal| internal.liveness("/livez"))
        .unwrap();
    assert_eq!(routes(&app), ["GET /internal/livez"]);
    assert_eq!(got(&app, "/internal/livez").0, StatusCode::OK);
}

#[test]
fn a_group_shows_its_prefix_and_how_much_holds_a_request_and_no_more() {
    let shown = |group: &Group| {
        let shown = format!("{group:?}");
        let end = shown
            .find(", limited")
            .unwrap_or(shown.len().saturating_sub(2));
        shown[..end].to_owned()
    };
    let group = Group::from("/admin").guard(nobody);
    assert_eq!(
        shown(&group),
        r#"Group { prefix: "/admin", guards: 1, middleware: 0"#
    );
    let group = group.before(before_fn(|_: &mut Parts| Ok(())));
    assert_eq!(
        shown(&group),
        r#"Group { prefix: "/admin", guards: 1, middleware: 1"#
    );
}

/// What was asked of a request, in the order it was.
type Trail = Arc<Mutex<Vec<&'static str>>>;

/// Middleware that leaves `name` on `trail`, and answers a request that
/// carries the header `name` as a teapot.
struct Marks {
    name: &'static str,
    trail: Trail,
}

impl Before for Marks {
    fn before(&self, request: &mut Parts) -> impl Future<Output = Result<(), Answered>> + Send {
        self.trail.lock().unwrap().push(self.name);
        std::future::ready(if request.headers.contains_key(self.name) {
            Err((StatusCode::IM_A_TEAPOT, self.name).answer())
        } else {
            Ok(())
        })
    }
}

/// [`Marks`] of `name` on `trail`.
fn marks(name: &'static str, trail: &Trail) -> Marks {
    let trail = Arc::clone(trail);
    Marks { name, trail }
}

/// A guard that leaves `name` on `trail` and lets every request past.
fn passes(
    name: &'static str,
    trail: &Trail,
) -> impl Fn(&Parts) -> Result<(), Refusal> + Send + Sync + 'static {
    let trail = Arc::clone(trail);
    move |_: &Parts| {
        trail.lock().unwrap().push(name);
        Ok(())
    }
}

/// An application whose own middleware and that of two groups, one inside
/// the other, each with a guard, leave their names on `trail`.
fn layered(trail: &Trail) -> App<()> {
    let outer = Group::new("/outer")
        .before(marks("outer-first", trail))
        .guard(passes("outer-guard", trail))
        .before(marks("outer-second", trail));
    let inner = Group::new("/inner")
        .guard(passes("inner-guard", trail))
        .before(marks("inner", trail));
    App::new(())
        .before(marks("app", trail))
        .get("/home", home)
        .unwrap()
        .group(outer, |outer| {
            outer
                .get("", home)?
                .group(inner, |inner| inner.get("", users))
        })
        .unwrap()
}

/// The answer of `app` to a `GET` of `path` that carries the header
/// `named`, and what was asked of it.
fn trailed(app: &App<()>, trail: &Trail, path: &str, named: &str) -> (StatusCode, String, String) {
    trail.lock().unwrap().clear();
    let request = Request::get(path).header(named, "1").body(Vec::new());
    let response = answered(app, request.unwrap());
    let body = String::from_utf8(response.body().clone()).unwrap();
    let asked = trail.lock().unwrap().join(" ");
    (response.status(), body, asked)
}

#[test]
fn a_group_s_middleware_is_asked_after_the_application_s_and_its_own_guards() {
    let trail = Trail::default();
    let app = layered(&trail);
    let (status, body, asked) = trailed(&app, &trail, "/outer/inner", "x-none");
    assert_eq!((status, body.as_str()), (StatusCode::OK, "users"));
    assert_eq!(
        asked,
        "app outer-guard outer-first outer-second inner-guard inner"
    );
    let (_, body, asked) = trailed(&app, &trail, "/outer", "x-none");
    assert_eq!(body, "home");
    assert_eq!(asked, "app outer-guard outer-first outer-second");
    let (_, body, asked) = trailed(&app, &trail, "/home", "x-none");
    assert_eq!((body.as_str(), asked.as_str()), ("home", "app"));
}

#[test]
fn the_first_middleware_that_answers_a_request_answers_it_and_no_later_one_is_asked() {
    let trail = Trail::default();
    let app = layered(&trail);
    let (status, body, asked) = trailed(&app, &trail, "/outer/inner", "outer-first");
    assert_eq!(
        (status, body.as_str()),
        (StatusCode::IM_A_TEAPOT, "outer-first")
    );
    assert_eq!(asked, "app outer-guard outer-first");
    let (_, body, asked) = trailed(&app, &trail, "/outer/inner", "inner");
    assert_eq!(body, "inner");
    assert_eq!(
        asked,
        "app outer-guard outer-first outer-second inner-guard inner"
    );
    let (_, body, asked) = trailed(&app, &trail, "/outer/inner", "app");
    assert_eq!((body.as_str(), asked.as_str()), ("app", "app"));
}

#[test]
fn a_guard_that_refuses_a_request_keeps_it_from_the_group_s_middleware() {
    let trail = Trail::default();
    let closed = Group::new("/closed")
        .before(marks("never", &trail))
        .guard(nobody);
    let app = App::new(())
        .group(closed, |closed| closed.get("", home))
        .unwrap();
    let (status, _, asked) = trailed(&app, &trail, "/closed", "x-none");
    assert_eq!(status, StatusCode::MISDIRECTED_REQUEST);
    assert_eq!(asked, "");
}

/// The team a request is for, as the tests' middleware puts it beside
/// one.
#[derive(Clone)]
struct Team(&'static str);

impl<C> Extract<C> for Team {
    type Refused = StatusCode;

    fn wiring() -> Wiring {
        Wiring::nothing()
    }

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, StatusCode> {
        let found = incoming.extensions().get::<Self>().cloned();
        found.ok_or(StatusCode::NOT_FOUND)
    }
}

async fn team(team: Team) -> &'static str {
    team.0
}

#[test]
fn what_a_group_s_middleware_puts_beside_a_request_its_handler_reads() {
    let named = before_fn(|request: &mut Parts| {
        request.extensions.insert(Team("blue"));
        Ok(())
    });
    let app = App::new(())
        .group(Group::new("/teams").before(named), |teams| {
            teams.get("/mine", team)
        })
        .unwrap()
        .get("/other", team)
        .unwrap();
    assert_eq!(
        got(&app, "/teams/mine"),
        (StatusCode::OK, "blue".to_owned())
    );
    assert_eq!(got(&app, "/other").0, StatusCode::NOT_FOUND);
}

#[cfg(feature = "limit")]
mod limited {
    use std::time::Duration;

    use lunarlight_store::{Limit, Limiter, Rate, StoreError};
    use lunarlight_testkit::{FakeKv, StoppedClock};

    use super::*;
    use crate::testing::kind;
    use crate::{Fails, RateLimits};

    /// Limits of one request a minute for each subject `subject` makes of
    /// a request, kept in a store of their own.
    fn once(subject: impl Fn(&Parts) -> Option<String> + Send + Sync + 'static) -> RateLimits {
        let limiter = Limiter::new(
            Arc::new(FakeKv::default()),
            StoppedClock::default(),
            vec!["limits".to_owned()],
        );
        let once = Limit::new("once", Rate::every(Duration::from_mins(1)).burst(1));
        RateLimits::new(limiter).limit(once, Fails::Closed, subject)
    }

    #[test]
    fn a_group_s_limit_counts_each_route_by_its_template_and_holds_no_other_route() {
        let app = App::new(())
            .group(
                Group::new("/shop").rate_limits(once(|_| Some(String::new()))),
                |shop| shop.get("/orders/{id}", home)?.get("/carts/{id}", users),
            )
            .unwrap()
            .get("/home", home)
            .unwrap();
        assert_eq!(got(&app, "/shop/orders/1").0, StatusCode::OK);
        let refused = asked(&app, Method::GET, "/shop/orders/2");
        assert_eq!(refused.status(), StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(kind(&refused), "rate_limited");
        assert!(refused.headers().contains_key("retry-after"));
        assert_eq!(
            got(&app, "/shop/carts/1"),
            (StatusCode::OK, "users".to_owned()),
            "another route of the group has a bucket of its own"
        );
        assert_eq!(got(&app, "/shop/carts/1").0, StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(got(&app, "/home").0, StatusCode::OK);
        assert_eq!(got(&app, "/home").0, StatusCode::OK);
    }

    /// Counts as many requests more as the request's body has bytes.
    struct Costing;

    impl crate::Handler<(), ()> for Costing {
        fn wiring() -> Wiring {
            Wiring::nothing()
        }

        fn call(&self, incoming: Incoming, _: &Arc<()>) -> Answering {
            let more = u32::try_from(incoming.body().len()).unwrap();
            let counted = incoming.costing(more);
            Answering::new(async move { counted.await.answer() })
        }
    }

    #[test]
    fn what_a_request_asks_for_beside_the_first_is_counted_by_each_limit_that_held_it() {
        let of = |name: &str, burst| {
            let limiter = Limiter::new(FakeKv::default(), StoppedClock::default(), Vec::new());
            let limit = Limit::new(name, Rate::every(Duration::from_secs(1)).burst(burst));
            RateLimits::new(limiter).limit(limit, Fails::Closed, |_| Some(String::new()))
        };
        let sent = |app: &App<()>, path: &str, body: &str| {
            let request = Request::post(path).body(body.as_bytes().to_vec());
            answered(app, request.unwrap())
        };
        let left = |answer: &Response| {
            let said = answer.headers()["ratelimit"].to_str().unwrap();
            said.to_owned()
        };
        let app = App::new(())
            .rate_limits(of("all", 9))
            .group(Group::new("/in").rate_limits(of("group", 6)), |app| {
                app.post::<_, ()>("", Costing)
            })
            .unwrap()
            .post::<_, ()>("/out", Costing)
            .unwrap();
        let two = sent(&app, "/in", "ab");
        assert_eq!(two.status(), StatusCode::NO_CONTENT);
        assert_eq!(left(&two), r#""group";a=3;w=3, "all";a=6;w=3"#);
        let past = sent(&app, "/in", "abcd");
        assert_eq!(past.status(), StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(kind(&past), "rate_limited");
        // One that asks for nothing more costs one, and one without limits
        // is refused nothing.
        let one = sent(&app, "/out", "");
        assert_eq!(one.status(), StatusCode::NO_CONTENT);
        assert_eq!(left(&one), r#""all";a=0;w=9"#);
        let free = App::new(()).post::<_, ()>("/out", Costing).unwrap();
        let many = sent(&free, "/out", "abcd");
        assert_eq!(many.status(), StatusCode::NO_CONTENT);
    }

    /// Counts as [`Costing`] does, while the store of the limits fails the
    /// next call.
    struct Unstored(Arc<FakeKv>);

    impl crate::Handler<(), ()> for Unstored {
        fn wiring() -> Wiring {
            Wiring::nothing()
        }

        fn call(&self, incoming: Incoming, context: &Arc<()>) -> Answering {
            self.0
                .fail_next(StoreError::unavailable("the store is down"));
            crate::Handler::call(&Costing, incoming, context)
        }
    }

    #[test]
    fn nothing_more_is_counted_without_the_store() {
        let kv = Arc::new(FakeKv::default());
        let limiter = Limiter::new(Arc::clone(&kv), StoppedClock::default(), Vec::new());
        let limit = Limit::new("all", Rate::every(Duration::from_secs(1)).burst(9));
        let limits = RateLimits::new(limiter).limit(limit, Fails::Closed, |_| Some(String::new()));
        let app = App::new(())
            .rate_limits(limits)
            .post::<_, ()>("/", Unstored(kv))
            .unwrap();
        let sent = |body: &str| {
            let request = Request::post("/").body(body.as_bytes().to_vec());
            answered(&app, request.unwrap()).status()
        };
        assert_eq!(sent("a"), StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(sent(""), StatusCode::NO_CONTENT);
    }

    #[test]
    fn a_group_s_limit_is_said_beside_the_application_s_and_the_nearest_its_end_of_one_name() {
        let everyone = |_: &Parts| Some(String::new());
        let of = |name: &str, burst| {
            let limiter = Limiter::new(FakeKv::default(), StoppedClock::default(), Vec::new());
            let limit = Limit::new(name, Rate::every(Duration::from_secs(1)).burst(burst));
            RateLimits::new(limiter).limit(limit, Fails::Closed, everyone)
        };
        let app = App::new(())
            .rate_limits(of("all", 9))
            .group(Group::new("/a").rate_limits(of("group", 3)), |app| {
                app.get("", home)
            })
            .unwrap()
            .group(Group::new("/b").rate_limits(of("ALL", 3)), |app| {
                app.get("", home)
            })
            .unwrap();
        let left = |path: &str| {
            let answer = asked(&app, Method::GET, path);
            answer.headers()["ratelimit"].to_str().unwrap().to_owned()
        };
        assert_eq!(left("/a"), r#""group";a=2;w=1, "all";a=8;w=1"#);
        assert_eq!(left("/b"), r#""ALL";a=2;w=1"#);
    }

    #[test]
    fn a_subject_of_one_route_is_never_a_subject_of_another() {
        let limits = once(|request: &Parts| {
            let named = request.headers.get("x-subject")?;
            named.to_str().ok().map(str::to_owned)
        });
        let subjects = |template: &str, subject: &str| {
            let request = Request::get("/").header("x-subject", subject).body(());
            let (parts, ()) = request.unwrap().into_parts();
            format!("{:?}", limits.asked_at(&parts, template))
        };
        assert_eq!(
            subjects("/a", "/b c"),
            r#"Asked { subjects: [(0, "2 /a /b c")], peerless: false }"#
        );
        assert_eq!(
            subjects("/a /b", "c"),
            r#"Asked { subjects: [(0, "5 /a /b c")], peerless: false }"#
        );
    }

    #[test]
    fn a_group_s_limit_counts_what_its_guards_let_past_before_its_middleware() {
        let trail = Trail::default();
        let limited = Group::new("/limited")
            .wired(reading::<Named>())
            .before(marks("middleware", &trail))
            .rate_limits(once(|_| Some(String::new())))
            .guard(ada_alone(&Arc::new(AtomicUsize::new(0))));
        let routes = |app: App<()>| app.get("", home);
        let strangers = App::new(()).group(limited.clone(), routes).unwrap();
        assert_eq!(got(&strangers, "/limited").0, StatusCode::FORBIDDEN);
        assert_eq!(
            got(&strangers, "/limited").0,
            StatusCode::FORBIDDEN,
            "a request a guard refuses costs the limit nothing"
        );
        let app = App::new(())
            .admitting(Named("ada"))
            .group(limited, routes)
            .unwrap();
        assert_eq!(got(&app, "/limited").0, StatusCode::OK);
        assert_eq!(*trail.lock().unwrap(), ["middleware"]);
        assert_eq!(got(&app, "/limited").0, StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(
            *trail.lock().unwrap(),
            ["middleware"],
            "a request past the limit is asked of no middleware"
        );
    }

    #[test]
    fn a_group_s_limit_of_whoever_sent_a_request_warns_where_nothing_looked_for_them() {
        let sender = |request: &Parts| {
            let found = request.extensions.get::<Sender>();
            found.map(|sender| sender.0.to_owned())
        };
        let warned = |app: App<()>, group: Group| {
            let lines = Arc::new(Mutex::new(Vec::new()));
            let kept = Arc::clone(&lines);
            let app = app
                .log(move |line: &lunarlight_log::Line| kept.lock().unwrap().push(line.to_string()))
                .group(group, |app| app.get("", home))
                .unwrap();
            let statuses = [(); 2].map(|()| got(&app, "/in").0);
            let lines = lines.lock().unwrap();
            let warned = lines.iter().filter(|line| line.contains("`Group::wired`"));
            (statuses, warned.count())
        };
        let unnamed = || Group::new("/in").rate_limits(once(sender));
        let named = || App::new(()).admitting(Named("ada"));
        let (ok, past) = (StatusCode::OK, StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(warned(named(), unnamed()), ([ok, ok], 2));
        let wired = unnamed().wired(reading::<Named>());
        assert_eq!(warned(named(), wired), ([ok, past], 0));
        // An application that admits nobody has nobody to look for, and a
        // limit that finds its subject is held to.
        assert_eq!(warned(App::new(()), unnamed()), ([ok, ok], 0));
        let everyone = Group::new("/in").rate_limits(once(|_| Some(String::new())));
        assert_eq!(warned(named(), everyone), ([ok, past], 0));
    }

    #[test]
    fn a_group_s_limits_replace_those_it_was_given_and_show_as_there() {
        let nobody_counted = once(|_: &Parts| None);
        let group = Group::new("/once")
            .rate_limits(once(|_| Some(String::new())))
            .rate_limits(nobody_counted);
        assert_eq!(
            format!("{group:?}"),
            r#"Group { prefix: "/once", guards: 0, middleware: 0, limited: true }"#
        );
        assert_eq!(
            format!("{:?}", Group::new("")),
            r#"Group { prefix: "", guards: 0, middleware: 0, limited: false }"#
        );
        let app = App::new(())
            .group(group, |once| once.get("", home))
            .unwrap();
        assert_eq!(got(&app, "/once").0, StatusCode::OK);
        assert_eq!(got(&app, "/once").0, StatusCode::OK);
    }
}
