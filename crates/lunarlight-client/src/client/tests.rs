use lunarlight_http::{Headers, Plain, UnansweredKind};
use lunarlight_secret::Secret;
use lunarlight_testkit::{ScriptedHttp, answered};

use super::*;
use crate::{Either, Kind};

const ONE: &str = "https://notes.example/api/one";

fn token() -> Credential {
    Credential::new(Secret::new("s3cret".to_owned())).unwrap()
}

fn client<H>(http: H, base: &str) -> Client<H> {
    Client::new(http, Base::new(base, Plain::Refused).unwrap())
}

fn response(status: u16, media: &str, body: &str) -> Response {
    Response::new(status, Headers::received([("Content-Type", media)]), body)
}

/// What a question of `ONE` reads of `response`, a number on success and a
/// text on `409`, asked by a client that takes `NOTES-9` for an end.
fn read(response: Response) -> Result<Either<u8, String>, ClientError> {
    let http = ScriptedHttp::default().answering(Method::Get, ONE, response);
    let client = client(&http, "https://notes.example").ended_by("NOTES-9");
    let ask = Ask::get("/api/one").reads::<u8>().or::<String>(409);
    let answer = answered(client.ask(ask)).unwrap();
    http.finish().unwrap();
    answer
}

#[test]
fn an_answer_is_read_by_its_status_and_a_problem_is_a_failure_on_any() {
    let json = "application/json";
    assert_eq!(read(response(200, json, "7")), Ok(Either::Answer(7)));
    assert_eq!(
        read(response(409, json, "\"theirs\"")),
        Ok(Either::Other("theirs".to_owned()))
    );
    for status in [200, 409, 500] {
        let problem = response(
            status,
            "Application/Problem+JSON; charset=utf-8",
            r#"{"kind": "a"}"#,
        );
        let error = read(problem).unwrap_err();
        assert_eq!(
            (error.reason(), error.status()),
            (Kind::Refused, Some(status))
        );
        assert_eq!(error.problem().and_then(Problem::kind), Some("a"));
    }
    // What says it is a problem and is none, and what is none, say nothing.
    for (media, body) in [
        ("application/problem+json", "7"),
        (json, r#"{"kind": "a"}"#),
    ] {
        let error = read(response(500, media, body)).unwrap_err();
        assert_eq!((error.reason(), error.problem()), (Kind::Refused, None));
    }
    let long = response(200, json, "123").within(2);
    assert_eq!(read(long).unwrap_err().reason(), Kind::Unreadable);
}

#[test]
fn a_session_that_ended_is_told_from_any_other_401() {
    let refused = |document: &str| {
        let problem = response(401, "application/problem+json", document);
        read(problem).unwrap_err().reason()
    };
    for kind in ENDED {
        assert_eq!(refused(&format!(r#"{{"kind": "{kind}"}}"#)), Kind::Ended);
    }
    assert_eq!(refused(r#"{"code": "NOTES-9"}"#), Kind::Ended);
    assert_eq!(refused(r#"{"kind": "credentials"}"#), Kind::Refused);
    assert_eq!(refused("{}"), Kind::Refused);
}

#[test]
fn a_service_that_does_not_answer_is_told_by_why() {
    let http = ScriptedHttp::default()
        .failing(Method::Get, ONE, UnansweredKind::Unconnected)
        .failing(Method::Get, ONE, UnansweredKind::TimedOut);
    let client = client(&http, "https://notes.example");
    for kind in [Kind::Offline, Kind::Unanswered] {
        let error = answered(client.ask(Ask::get("/api/one")))
            .unwrap()
            .unwrap_err();
        assert_eq!(error.reason(), kind);
    }
    http.finish().unwrap();
}

#[test]
fn the_token_goes_with_each_change_and_to_the_application_alone() {
    let elsewhere = "https://other.example/api/one";
    let changes = [Method::Post, Method::Put, Method::Patch, Method::Delete];
    let mut http = ScriptedHttp::default();
    for method in [Method::Get, Method::Head].into_iter().chain(changes) {
        http = http.answering(method, ONE, Response::new(204, Headers::new(), ""));
    }
    http = http.answering(
        Method::Post,
        elsewhere,
        Response::new(204, Headers::new(), ""),
    );
    let client = client(&http, "https://notes.example").csrf(token());
    for method in [Method::Get, Method::Head].into_iter().chain(changes) {
        answered(client.ask(Ask::new(method, "/api/one")))
            .unwrap()
            .unwrap();
    }
    let request = Request::new(Method::Post, SecretText::plain(elsewhere));
    answered(client.send(request)).unwrap().unwrap();
    let carried: Vec<bool> = http
        .sent()
        .iter()
        .map(|sent| sent.headers.get(CSRF_HEADER) == Some(&token().value()))
        .collect();
    assert_eq!(carried, [false, false, true, true, true, true, false]);
    http.finish().unwrap();
    let shown = format!("{client:?}");
    assert!(shown.starts_with("Client { base: \"https://notes.example\", csrf: true, "));
    assert!(!shown.contains("s3cret"), "{shown}");
}

#[test]
fn an_address_the_service_handed_over_takes_no_token_elsewhere() {
    // Where a page of answers says the next one is, say: a client reads it
    // from an answer, so whoever wrote the answer chose it.
    let handed = [
        ("https://notes.example/api/next?after=7", true),
        ("https://NOTES.example:443/api/next", true),
        ("https://notes.example/apiary", false),
        ("https://notes.example/", false),
        ("https://notes.example/api/../admin", false),
        ("https://notes.example/api/%2e%2E/admin", false),
        ("https://notes.example/api/..\\admin", false),
        ("https://notes.example@other.example/api/a", false),
        ("https://a:b@notes.example/api/a", false),
        ("https://notes.example.other.example/api/a", false),
        ("https://notes.example:8443/api/a", false),
        ("http://notes.example/api/a", false),
        ("//notes.example/api/a", false),
        ("/api/a", false),
    ];
    let client = client((), "https://notes.example/api").csrf(token());
    for (url, carries) in handed {
        let request = Request::new(Method::Post, SecretText::plain(url));
        let sent = client.guarded(request);
        let carried = sent.headers.get(CSRF_HEADER).is_some();
        assert_eq!(carried, carries, "{url}");
    }
}

#[test]
fn a_question_is_asked_below_the_address_and_nowhere_else() {
    let below = |base: &str, target: &str| {
        let url = client((), base).url(target);
        url.map(|url| url.expose().to_string()).ok()
    };
    let origin = "https://notes.example";
    assert_eq!(
        below(origin, "/a?b=c").as_deref(),
        Some("https://notes.example/a?b=c")
    );
    assert_eq!(
        below("https://notes.example/v1/", "/a").as_deref(),
        Some("https://notes.example/v1/a")
    );
    for target in [
        "a",
        "",
        "@other.example/",
        ".other.example/",
        "/../a",
        "/a\\b",
        "/%2E./a",
        "https://other.example/a",
    ] {
        assert_eq!(below(origin, target), None, "{target}");
    }
    // A target that looks like another host's is a path of this one's.
    assert_eq!(
        below(origin, "//other.example/a").as_deref(),
        Some("https://notes.example//other.example/a")
    );
    let http = ScriptedHttp::default();
    let error = answered(client(&http, origin).ask(Ask::get("a")))
        .unwrap()
        .unwrap_err();
    assert_eq!(error.reason(), Kind::Unsendable);
    http.finish().unwrap();
}
