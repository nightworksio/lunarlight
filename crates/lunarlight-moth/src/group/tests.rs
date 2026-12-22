use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use http::{Request, StatusCode};

use super::*;
use crate::Response;
use crate::admission::Admission;
use crate::extract::Path;
use crate::json::Json;
use crate::testing::answered;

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
    let admin = Group::new("/admin").guard(ada_alone(&asked));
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
        .group(Group::new("/admin").guard(ada_alone(&asked_of)), |admin| {
            // A `Json` of a request with no `Content-Type` is refused
            // `415`: the guard's `403` says the extractor was not asked.
            admin.post("/notes", move |Json(_): Json<String>| {
                counted.fetch_add(1, Ordering::SeqCst);
                async {}
            })
        })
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
        .group(Group::new("/admin").guard(ada_alone(&asked_of)), |admin| {
            admin.get("/users", users)
        })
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
            Group::new("/b").guard(ada_alone(&asked_of)).guard(nobody),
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
    let outer = Group::new("/teams/{team}").guard(ada_alone(&asked_of));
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
fn a_group_shows_its_prefix_and_how_many_guards_it_has() {
    let group = Group::from("/admin").guard(nobody);
    assert_eq!(
        format!("{group:?}"),
        r#"Group { prefix: "/admin", guards: 1 }"#
    );
}
