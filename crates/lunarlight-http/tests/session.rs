//! A session a service opens, kept and carried on each request of the
//! flows it signs, and opened again once a request is refused for it.

use lunarlight_http::{
    Flow, HttpError, Jar, Method, Request, Response, Session, SessionError, SessionKind, Step,
    UnansweredKind,
};
use lunarlight_secret::{Bound, Secret, SecretText};
use lunarlight_testkit::StoppedClock;
use lunarlight_testkit::exchange::{Each, driven, header, response};

/// Why the listing below fails: the session, or nothing answering.
#[derive(Debug, PartialEq)]
enum Failed {
    Session(SessionKind, u16),
    Unanswered,
}

impl From<SessionError> for Failed {
    fn from(error: SessionError) -> Self {
        Self::Session(error.reason(), error.status())
    }
}

impl From<HttpError> for Failed {
    fn from(_: HttpError) -> Self {
        Self::Unanswered
    }
}

/// Asks for each URL in turn, and finds the status each was answered with.
fn each(urls: &[&str]) -> Each<Failed> {
    Each::new(urls.iter().copied())
}

fn get(url: &str) -> Request {
    Request::new(Method::Get, SecretText::plain(url))
}

fn sign_in() -> Request {
    Request::new(Method::Post, SecretText::plain("https://api.example/login"))
        .sealed_body("user=ada&password=hunter2")
}

fn answer(status: u16, headers: &[(&str, &str)]) -> Response {
    response(status, headers, "")
}

/// What a request carries of a session: its method and URL, its cookies,
/// and the header named `header`.
type Seen = (String, Option<String>, Option<String>);

fn seen(request: &Request, named: &str) -> Seen {
    (
        format!("{} {}", request.method.as_str(), *request.url.expose()),
        header(request, "Cookie"),
        header(request, named),
    )
}

/// Each request a flow sent, seen as [`seen`] reads it, and what the flow
/// came to: none where it asked for more than was answered.
type Ran<F> = (
    Vec<Seen>,
    Option<Result<<F as Flow>::Output, <F as Flow>::Error>>,
);

/// Runs `flow` against the answers in turn.
fn ran<F: Flow>(flow: &mut F, named: &str, answers: Vec<Response>) -> Ran<F> {
    let ran = driven(flow, &mut answers.into_iter());
    let sent = ran
        .sent
        .iter()
        .map(|request| seen(request, named))
        .collect();
    (sent, ran.came)
}

fn line(what: &str, cookie: Option<&str>, header: Option<&str>) -> Seen {
    (
        what.to_owned(),
        cookie.map(str::to_owned),
        header.map(str::to_owned),
    )
}

fn jar() -> Jar<StoppedClock> {
    Jar::new(StoppedClock::default())
}

#[test]
fn a_session_is_signed_in_to_once_and_its_cookie_carried_on_each_request() {
    let session = Session::signing_in(jar(), sign_in());
    assert!(!session.is_open());
    let (sent, found) = ran(
        &mut session.signed(each(&["https://api.example/a", "https://api.example/b"])),
        "X-Token",
        vec![
            answer(204, &[("Set-Cookie", "SESSION=s1; Path=/")]),
            answer(200, &[]),
            answer(200, &[]),
        ],
    );
    assert_eq!(found, Some(Ok(vec![200, 200])));
    assert_eq!(
        sent,
        [
            line("POST https://api.example/login", None, None),
            line("GET https://api.example/a", Some("SESSION=s1"), None),
            line("GET https://api.example/b", Some("SESSION=s1"), None),
        ]
    );
    assert!(session.is_open());
    // A later flow carries the session open, and signs in no more.
    let (sent, found) = ran(
        &mut session.signed(each(&["https://api.example/c"])),
        "X-Token",
        vec![answer(200, &[])],
    );
    assert_eq!(found, Some(Ok(vec![200])));
    assert_eq!(
        sent,
        [line("GET https://api.example/c", Some("SESSION=s1"), None)]
    );
}

#[test]
fn a_request_refused_for_its_session_is_sent_again_once_signed_in_again() {
    let session = Session::signing_in(jar(), sign_in());
    let (sent, found) = ran(
        &mut session.signed(each(&["https://api.example/a", "https://api.example/b"])),
        "X-Token",
        vec![
            answer(204, &[("Set-Cookie", "SESSION=s1")]),
            answer(200, &[]),
            answer(401, &[]),
            answer(204, &[("Set-Cookie", "SESSION=s2")]),
            answer(200, &[]),
        ],
    );
    assert_eq!(found, Some(Ok(vec![200, 200])));
    assert_eq!(
        sent,
        [
            line("POST https://api.example/login", None, None),
            line("GET https://api.example/a", Some("SESSION=s1"), None),
            line("GET https://api.example/b", Some("SESSION=s1"), None),
            // The cookie the refused session rode in is let go before the
            // sign-in again, which carries none of it.
            line("POST https://api.example/login", None, None),
            line("GET https://api.example/b", Some("SESSION=s2"), None),
        ]
    );
}

#[test]
fn a_session_signed_in_to_again_keeps_the_cookies_no_sign_in_set() {
    let session = Session::signing_in(jar(), sign_in());
    let (sent, found) = ran(
        &mut session.signed(each(&["https://api.example/a", "https://api.example/b"])),
        "X-Token",
        vec![
            answer(204, &[("Set-Cookie", "SESSION=s1")]),
            answer(200, &[("Set-Cookie", "lang=nl")]),
            answer(401, &[]),
            answer(204, &[("Set-Cookie", "SESSION=s2")]),
            answer(200, &[]),
        ],
    );
    assert_eq!(found, Some(Ok(vec![200, 200])));
    assert_eq!(
        sent[3..],
        [
            line("POST https://api.example/login", Some("lang=nl"), None),
            line(
                "GET https://api.example/b",
                Some("lang=nl; SESSION=s2"),
                None
            ),
        ]
    );
}

#[test]
fn a_session_cookie_a_later_answer_renews_is_let_go_all_the_same() {
    let session = Session::signing_in(jar(), sign_in());
    let (sent, _) = ran(
        &mut session.signed(each(&["https://api.example/a", "https://api.example/b"])),
        "X-Token",
        vec![
            answer(204, &[("Set-Cookie", "SESSION=s1")]),
            // The service renews the id under the same name, domain and path.
            answer(200, &[("Set-Cookie", "SESSION=s1b")]),
            answer(401, &[]),
            answer(204, &[("Set-Cookie", "SESSION=s2")]),
            answer(200, &[]),
        ],
    );
    assert_eq!(
        sent[2..],
        [
            line("GET https://api.example/b", Some("SESSION=s1b"), None),
            line("POST https://api.example/login", None, None),
            line("GET https://api.example/b", Some("SESSION=s2"), None),
        ]
    );
}

#[test]
fn a_session_forgotten_lets_go_of_the_cookies_its_sign_in_set() {
    let session = Session::signing_in(jar(), sign_in());
    ran(
        &mut session.signed(each(&["https://api.example/a"])),
        "X-Token",
        vec![
            answer(
                204,
                &[("Set-Cookie", "SESSION=s1; Path=/; Secure; HttpOnly")],
            ),
            answer(200, &[]),
        ],
    )
    .1
    .unwrap()
    .unwrap();
    assert_eq!(session.jar().len(), 1);
    session.forget();
    assert!(session.jar().is_empty());
}

#[test]
fn a_handed_session_forgotten_leaves_the_jar_as_it_is() {
    let session = Session::handed(jar(), "X-Session-Id");
    ran(
        &mut session.signed(each(&["https://api.example/a"])),
        "X-Session-Id",
        vec![
            answer(409, &[("X-Session-Id", "h1"), ("Set-Cookie", "lang=nl")]),
            answer(200, &[]),
        ],
    )
    .1
    .unwrap()
    .unwrap();
    session.forget();
    assert!(!session.is_open());
    assert_eq!(session.jar().len(), 1);
}

#[test]
fn a_request_refused_once_more_after_signing_in_again_is_the_flows_to_read() {
    let session = Session::signing_in(jar(), sign_in());
    let (sent, found) = ran(
        &mut session.signed(each(&["https://api.example/a"])),
        "X-Token",
        vec![
            answer(204, &[("Set-Cookie", "SESSION=s1")]),
            answer(401, &[]),
            answer(204, &[("Set-Cookie", "SESSION=s2")]),
            answer(401, &[]),
        ],
    );
    assert_eq!(found, Some(Ok(vec![401])));
    assert_eq!(sent.len(), 4);
}

#[test]
fn a_refused_sign_in_fails_the_flow_with_its_status() {
    for status in [401, 403, 500, 302] {
        let session = Session::signing_in(jar(), sign_in());
        let (sent, found) = ran(
            &mut session.signed(each(&["https://api.example/a"])),
            "X-Token",
            vec![answer(status, &[("Set-Cookie", "SESSION=s1")])],
        );
        assert_eq!(
            found,
            Some(Err(Failed::Session(SessionKind::Refused, status)))
        );
        assert_eq!(sent.len(), 1);
        assert!(!session.is_open());
    }
}

#[test]
fn a_sign_in_that_opens_no_session_fails_the_flow() {
    for (headers, carried) in [
        (&[][..], None),
        (
            &[("Set-Cookie", "SESSION=s1; Domain=elsewhere.example")][..],
            None,
        ),
        (&[("Set-Cookie", "SESSION=s1")][..], Some("X-Token")),
    ] {
        let mut session = Session::signing_in(jar(), sign_in());
        if let Some(header) = carried {
            session = session.carried_in(header);
        }
        let (_, found) = ran(
            &mut session.signed(each(&["https://api.example/a"])),
            "X-Token",
            vec![answer(200, headers)],
        );
        assert_eq!(
            found,
            Some(Err(Failed::Session(SessionKind::Unopened, 200)))
        );
        assert!(!session.is_open());
    }
}

#[test]
fn a_session_carried_in_a_header_is_read_from_the_sign_ins_answer() {
    let session = Session::signing_in(jar(), sign_in()).carried_in("X-Auth-Token");
    let (sent, found) = ran(
        &mut session.signed(each(&["https://api.example/a"])),
        "X-Auth-Token",
        vec![
            answer(200, &[("X-Auth-Token", "t1"), ("Set-Cookie", "lang=nl")]),
            answer(401, &[]),
            answer(200, &[("X-Auth-Token", "t2")]),
            answer(200, &[]),
        ],
    );
    assert_eq!(found, Some(Ok(vec![200])));
    assert_eq!(
        sent,
        [
            line("POST https://api.example/login", None, None),
            line("GET https://api.example/a", Some("lang=nl"), Some("t1")),
            // A cookie the sign-in set beside its token is the session's,
            // and goes with it.
            line("POST https://api.example/login", None, None),
            line("GET https://api.example/a", None, Some("t2")),
        ]
    );
}

#[test]
fn a_session_read_from_a_body_is_written_as_its_reader_writes_it() {
    fn bearer(answer: &Response) -> Option<SecretText> {
        let body = std::str::from_utf8(answer.body.as_deref()?).ok()?;
        let token = body.strip_prefix("token=")?;
        Some(SecretText::plain("Bearer ").and_secret(Secret::new(token.to_owned())))
    }
    let session = Session::signing_in(jar(), sign_in()).read_by("Authorization", bearer);
    let mut flow = session.signed(each(&["https://api.example/a"]));
    assert_eq!(
        seen(&flow.start(), "Authorization").0,
        "POST https://api.example/login"
    );
    let Ok(Step::Send(carrying)) = flow.answer(response(200, &[], "token=t1")) else {
        panic!("the flow sends its request once signed in");
    };
    let token = carrying.headers.get("Authorization").unwrap();
    assert_eq!(&*token.expose(), "Bearer t1");
    assert!(!format!("{token:?}{carrying:?}").contains("t1"));
    let (_, found) = ran(
        &mut Session::signing_in(jar(), sign_in())
            .read_by("Authorization", bearer)
            .signed(each(&["https://api.example/a"])),
        "Authorization",
        vec![response(200, &[], "no token")],
    );
    assert_eq!(
        found,
        Some(Err(Failed::Session(SessionKind::Unopened, 200)))
    );
}

#[test]
fn a_session_handed_by_a_refusal_is_kept_and_carried() {
    let session = Session::handed(jar(), "X-Session-Id");
    let (sent, found) = ran(
        &mut session.signed(each(&[
            "https://rpc.example/rpc",
            "https://rpc.example/rpc",
        ])),
        "X-Session-Id",
        vec![
            answer(409, &[("X-Session-Id", "id1")]),
            answer(200, &[]),
            answer(409, &[("X-Session-Id", "id2")]),
            answer(200, &[]),
        ],
    );
    assert_eq!(found, Some(Ok(vec![200, 200])));
    assert_eq!(
        sent,
        [
            line("GET https://rpc.example/rpc", None, None),
            line("GET https://rpc.example/rpc", None, Some("id1")),
            line("GET https://rpc.example/rpc", None, Some("id1")),
            line("GET https://rpc.example/rpc", None, Some("id2")),
        ]
    );
    assert!(session.is_open());
}

#[test]
fn a_refusal_that_hands_no_session_fails_the_flow() {
    let session = Session::handed(jar(), "X-Session-Id");
    let (sent, found) = ran(
        &mut session.signed(each(&["https://rpc.example/rpc"])),
        "X-Session-Id",
        vec![answer(409, &[])],
    );
    assert_eq!(
        found,
        Some(Err(Failed::Session(SessionKind::Unopened, 409)))
    );
    assert_eq!(sent.len(), 1);
}

#[test]
fn a_session_opened_again_by_another_flow_is_carried_without_opening_it_once_more() {
    let session = Session::signing_in(jar(), sign_in());
    let mut first = session.signed(each(&["https://api.example/a"]));
    let mut second = session.signed(each(&["https://api.example/b"]));
    first.start();
    let Ok(Step::Send(_)) = first.answer(answer(204, &[("Set-Cookie", "SESSION=s1")])) else {
        panic!("signed in");
    };
    assert_eq!(seen(&second.start(), "-").1.as_deref(), Some("SESSION=s1"));
    // The first is refused, and signs in again.
    let Ok(Step::Send(signing)) = first.answer(answer(401, &[])) else {
        panic!("signs in again");
    };
    assert_eq!(seen(&signing, "-").0, "POST https://api.example/login");
    let Ok(Step::Send(again)) = first.answer(answer(204, &[("Set-Cookie", "SESSION=s2")])) else {
        panic!("sends again");
    };
    assert_eq!(seen(&again, "-").1.as_deref(), Some("SESSION=s2"));
    // The second was sent with the session the first's refusal spent: it
    // is sent again with the one opened since, and nothing signs in.
    let Ok(Step::Send(carried)) = second.answer(answer(401, &[])) else {
        panic!("sends again");
    };
    assert_eq!(
        seen(&carried, "-"),
        line("GET https://api.example/b", Some("SESSION=s2"), None)
    );
    let Ok(Step::Done(found)) = second.answer(answer(200, &[])) else {
        panic!("done");
    };
    assert_eq!(found, [200]);
}

#[test]
fn a_session_is_taken_for_refused_by_the_status_it_is_told() {
    let session = Session::signing_in(jar(), sign_in()).refused_with(403);
    let (sent, found) = ran(
        &mut session.signed(each(&["https://api.example/a"])),
        "-",
        vec![
            answer(204, &[("Set-Cookie", "SESSION=s1")]),
            answer(401, &[]),
        ],
    );
    assert_eq!((sent.len(), found), (2, Some(Ok(vec![401]))));
    let (sent, found) = ran(
        &mut session.signed(each(&["https://api.example/a"])),
        "-",
        vec![
            answer(403, &[]),
            answer(204, &[("Set-Cookie", "SESSION=s2")]),
            answer(200, &[]),
        ],
    );
    assert_eq!((sent.len(), found), (3, Some(Ok(vec![200]))));
}

#[test]
fn a_session_forgotten_is_signed_in_to_before_the_next_request() {
    let session = Session::signing_in(jar(), sign_in());
    ran(
        &mut session.signed(each(&["https://api.example/a"])),
        "-",
        vec![
            answer(204, &[("Set-Cookie", "SESSION=s1")]),
            answer(200, &[]),
        ],
    )
    .1
    .unwrap()
    .unwrap();
    session.forget();
    assert!(!session.is_open());
    let (sent, _) = ran(
        &mut session.signed(each(&["https://api.example/a"])),
        "-",
        vec![
            answer(204, &[("Set-Cookie", "SESSION=s2")]),
            answer(200, &[]),
        ],
    );
    assert_eq!(sent[0], line("POST https://api.example/login", None, None));
    assert_eq!(sent[1].1.as_deref(), Some("SESSION=s2"));
    session.jar().clear();
    assert!(session.jar().is_empty());
}

#[test]
fn the_jars_cookies_take_the_place_of_a_cookie_the_request_carried() {
    struct OwnCookie;
    impl Flow for OwnCookie {
        type Output = ();
        type Error = Failed;
        fn start(&mut self) -> Request {
            get("https://api.example/a").header("cookie", SecretText::plain("mine=1"))
        }
        fn answer(&mut self, _: Response) -> Result<Step<()>, Failed> {
            Ok(Step::Done(()))
        }
    }
    let session = Session::handed(jar(), "X-Session-Id");
    let mut flow = session.signed(OwnCookie);
    assert_eq!(seen(&flow.start(), "-").1.as_deref(), Some("mine=1"));
    let Ok(Step::Send(again)) = flow.answer(answer(
        409,
        &[("X-Session-Id", "id1"), ("Set-Cookie", "kept=2")],
    )) else {
        panic!("sends again");
    };
    assert_eq!(
        seen(&again, "X-Session-Id"),
        line("GET https://api.example/a", Some("kept=2"), Some("id1"))
    );
    assert_eq!(again.headers.all("Cookie").count(), 1);
}

#[test]
fn an_answer_before_any_request_is_the_flows() {
    let session = Session::handed(jar(), "X-Session-Id");
    let mut flow = session.signed(each(&["https://api.example/a"]));
    assert!(matches!(flow.answer(answer(409, &[])), Ok(Step::Done(found)) if found == [409]));
}

#[test]
fn nothing_answering_is_the_flows_to_say() {
    let session = Session::handed(jar(), "X-Session-Id");
    let flow = session.signed(each(&["https://api.example/a"]));
    let error = HttpError::new(
        UnansweredKind::Unconnected,
        &SecretText::plain("https://api.example/a"),
        "down",
    );
    assert_eq!(flow.unanswered(error), Failed::Unanswered);
}

#[test]
fn a_session_and_its_flow_show_no_cookie_and_no_token() {
    let session = Session::signing_in(jar(), sign_in()).carried_in("X-Auth-Token");
    let mut flow = session.signed(each(&["https://api.example/a"]));
    flow.start();
    let _ = flow.answer(answer(
        200,
        &[("X-Auth-Token", "t0ken"), ("Set-Cookie", "SESSION=c00kie")],
    ));
    let shown = format!("{session:?} {flow:?}");
    for secret in ["t0ken", "c00kie", "hunter2"] {
        assert!(!shown.contains(secret), "{shown}");
    }
    assert!(shown.contains("X-Auth-Token"), "{shown}");
    assert!(shown.contains("sending"), "{shown}");
    let handed = format!("{:?}", Session::handed(jar(), "X-Session-Id"));
    assert!(handed.contains("handed"), "{handed}");
    let cookies = format!("{:?}", Session::signing_in(jar(), sign_in()));
    assert!(
        cookies.contains("cookies") && cookies.contains("sign in"),
        "{cookies}"
    );
    let idle = format!("{:?}", session.signed(each(&["https://api.example/a"])));
    assert!(idle.contains("idle"), "{idle}");
    let mut signing = Session::signing_in(jar(), sign_in());
    signing = signing.read_by("Authorization", |_| None);
    let mut flow = signing.signed(each(&["https://api.example/a"]));
    flow.start();
    assert!(format!("{flow:?}").contains("signing in"));
}

/// Each request a flow sent, by its URL and the kind of refusal of the
/// token it carries, where a client refuses it for one.
fn misdirected<F: Flow>(
    flow: &mut F,
    answers: Vec<Response>,
) -> Vec<(String, Option<&'static str>)> {
    driven(flow, &mut answers.into_iter())
        .sent
        .iter()
        .map(|request| {
            let refused = request.misdirected().map(|refused| refused.kind());
            (request.url.expose().to_string(), refused)
        })
        .collect()
}

fn url(what: &str, refused: Option<&'static str>) -> (String, Option<&'static str>) {
    (what.to_owned(), refused)
}

#[test]
fn a_token_goes_to_the_host_it_was_signed_in_at_and_no_client_sends_it_elsewhere() {
    let session = Session::signing_in(jar(), sign_in()).carried_in("X-Auth-Token");
    let sent = misdirected(
        &mut session.signed(each(&[
            "https://API.example/a",
            "https://uploads.example/b",
            "http://api.example/c",
        ])),
        vec![
            answer(200, &[("X-Auth-Token", "t1")]),
            answer(200, &[]),
            answer(200, &[]),
            answer(200, &[]),
        ],
    );
    assert_eq!(
        sent,
        [
            url("https://api.example/login", None),
            url("https://API.example/a", None),
            url("https://uploads.example/b", Some("unlisted")),
            url("http://api.example/c", Some("plain")),
        ]
    );
}

#[test]
fn a_token_read_over_plain_http_goes_over_it() {
    let sign_in = Request::new(
        Method::Post,
        SecretText::plain("http://127.0.0.1:8080/login"),
    );
    let session = Session::signing_in(jar(), sign_in).carried_in("X-Auth-Token");
    let sent = misdirected(
        &mut session.signed(each(&[
            "http://127.0.0.1:8080/a",
            "http://127.0.0.2:8080/a",
        ])),
        vec![
            answer(200, &[("X-Auth-Token", "t1")]),
            answer(200, &[]),
            answer(200, &[]),
        ],
    );
    assert_eq!(
        sent,
        [
            url("http://127.0.0.1:8080/login", None),
            url("http://127.0.0.1:8080/a", None),
            url("http://127.0.0.2:8080/a", Some("unlisted")),
        ]
    );
}

#[test]
fn a_token_goes_to_the_hosts_named_in_place_of_the_sign_ins() {
    let hosts = Bound::new(["api.example", "uploads.example"]).unwrap();
    let sign_in = Request::new(Method::Post, SecretText::plain("https://login.example/"));
    let session = Session::signing_in(jar(), sign_in)
        .carried_in("X-Auth-Token")
        .for_hosts(hosts);
    let sent = misdirected(
        &mut session.signed(each(&[
            "https://api.example/a",
            "https://uploads.example/b",
            "https://login.example/c",
        ])),
        vec![
            answer(200, &[("X-Auth-Token", "t1")]),
            answer(200, &[]),
            answer(200, &[]),
            answer(200, &[]),
        ],
    );
    assert_eq!(
        sent,
        [
            url("https://login.example/", None),
            url("https://api.example/a", None),
            url("https://uploads.example/b", None),
            url("https://login.example/c", Some("unlisted")),
        ]
    );
}

#[test]
fn a_handed_token_is_taken_from_the_host_that_first_handed_it_alone() {
    let session = Session::handed(jar(), "X-Session-Id");
    let (sent, found) = ran(
        &mut session.signed(each(&[
            "https://rpc.example/rpc",
            "https://other.example/rpc",
        ])),
        "X-Session-Id",
        vec![
            answer(409, &[("X-Session-Id", "id1")]),
            answer(200, &[]),
            // Another host's refusal hands nothing: it is the flow's.
            answer(409, &[("X-Session-Id", "id2")]),
        ],
    );
    assert_eq!(found, Some(Ok(vec![200, 409])));
    assert_eq!(
        sent,
        [
            line("GET https://rpc.example/rpc", None, None),
            line("GET https://rpc.example/rpc", None, Some("id1")),
            line("GET https://other.example/rpc", None, Some("id1")),
        ]
    );
    // Forgotten, it is opened again by the host it was first handed by.
    session.forget();
    let (_, found) = ran(
        &mut session.signed(each(&["https://other.example/rpc"])),
        "X-Session-Id",
        vec![answer(409, &[("X-Session-Id", "id3")])],
    );
    assert_eq!(found, Some(Ok(vec![409])));
    assert!(!session.is_open());
    let sent = misdirected(
        &mut session.signed(each(&[
            "https://rpc.example/rpc",
            "https://rpc.example/rpc",
        ])),
        vec![
            answer(409, &[("X-Session-Id", "id4")]),
            answer(200, &[]),
            answer(200, &[]),
        ],
    );
    assert_eq!(
        sent,
        [
            url("https://rpc.example/rpc", None),
            url("https://rpc.example/rpc", None),
            url("https://rpc.example/rpc", None),
        ]
    );
    assert!(session.is_open());
}

#[test]
fn a_session_in_cookies_is_signed_in_to_again_whatever_host_refuses_it() {
    let session = Session::signing_in(jar(), sign_in());
    let (sent, found) = ran(
        &mut session.signed(each(&["https://other.example/a"])),
        "X-Token",
        vec![
            answer(204, &[("Set-Cookie", "SESSION=s1")]),
            answer(401, &[]),
            answer(204, &[("Set-Cookie", "SESSION=s2")]),
            answer(200, &[]),
        ],
    );
    assert_eq!(found, Some(Ok(vec![200])));
    assert_eq!(sent.len(), 4);
}

#[test]
fn a_token_from_an_answer_with_no_host_every_reader_finds_opens_nothing() {
    let sign_in = Request::new(Method::Post, SecretText::plain("https://a b/login"));
    let session = Session::signing_in(jar(), sign_in).carried_in("X-Auth-Token");
    let (_, found) = ran(
        &mut session.signed(each(&["https://api.example/a"])),
        "X-Auth-Token",
        vec![answer(200, &[("X-Auth-Token", "t1")])],
    );
    assert_eq!(
        found,
        Some(Err(Failed::Session(SessionKind::Unopened, 200)))
    );
}
