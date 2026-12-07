use lunarlight_http::Headers;

use super::*;
use crate::registry::Credentials;
use crate::{Flow, Step};

const REGISTRY: &str = "https://registry.example";
const MANIFEST: &str = "https://registry.example/v2/acme/app/manifests/v1";
const CHALLENGE: &str = r#"Bearer realm="https://registry.example/token",service="registry.example",scope="repository:acme/app:pull""#;

fn answer(status: u16, headers: &[(&str, &str)], body: &str) -> Response {
    Response::new(status, Headers::received(headers.iter().copied()), body)
}

fn challenged(challenge: &str) -> Response {
    answer(401, &[("WWW-Authenticate", challenge)], "")
}

fn registry() -> Registry {
    Registry::at(REGISTRY).unwrap()
}

fn sent(step: Step<impl std::fmt::Debug>) -> Request {
    match step {
        Step::Send(request) => request,
        Step::Done(found) => panic!("done with {found:?}"),
    }
}

fn header(request: &Request, name: &str) -> Option<String> {
    request
        .headers
        .get(name)
        .map(|value| value.expose().to_string())
}

/// The kind a manifest's flow fails with after `answers`.
fn failed(session: &mut Session, answers: Vec<Response>) -> (Kind, Option<u16>, Option<String>) {
    let mut flow = session.manifest("v1").unwrap();
    flow.start();
    for response in answers {
        match flow.answer(response) {
            Ok(Step::Send(_)) => {}
            Ok(Step::Done(found)) => panic!("done with {found:?}"),
            Err(error) => {
                return (
                    error.reason(),
                    error.status(),
                    error.origin().map(str::to_owned),
                );
            }
        }
    }
    panic!("not failed");
}

#[test]
fn a_session_is_for_one_repository_and_its_scope() {
    let pull = Session::pull(&registry(), "acme/app").unwrap();
    assert_eq!(pull.scope(), "repository:acme/app:pull");
    assert_eq!(pull.repository(), "acme/app");
    assert_eq!(pull.registry().base(), REGISTRY);
    assert!(!pull.authorized());
    let push = Session::push(&registry(), "acme/app").unwrap();
    assert_eq!(push.scope(), "repository:acme/app:pull,push");
    for refused in ["", "Acme/app", "acme//app", "../x"] {
        assert_eq!(
            Session::pull(&registry(), refused)
                .map(|_| ())
                .map_err(|e| e.reason()),
            Err(Kind::BadRepository)
        );
    }
}

#[test]
fn a_bearer_challenge_is_answered_with_an_anonymous_token() {
    let mut session = Session::pull(&registry().identified("agent/1"), "acme/app").unwrap();
    let mut flow = session.manifest("v1").unwrap();
    let first = flow.start();
    assert_eq!(first.url.expose().as_str(), MANIFEST);
    assert_eq!(header(&first, "authorization"), None);
    assert_eq!(header(&first, "user-agent").as_deref(), Some("agent/1"));

    let token = sent(flow.answer(challenged(CHALLENGE)).unwrap());
    assert_eq!(
        token.url.expose().as_str(),
        "https://registry.example/token?service=registry.example&scope=repository%3Aacme%2Fapp%3Apull"
    );
    assert_eq!(header(&token, "authorization"), None);
    assert_eq!(header(&token, "user-agent").as_deref(), Some("agent/1"));
    assert_eq!(token.most, MOST_TOKEN);

    let again = sent(
        flow.answer(answer(200, &[], r#"{"token":"t0k","expires_in":300}"#))
            .unwrap(),
    );
    assert_eq!(again.url.expose().as_str(), MANIFEST);
    assert_eq!(
        header(&again, "authorization").as_deref(),
        Some("Bearer t0k")
    );
    assert_eq!(
        again.headers.get("authorization").unwrap().redacted(),
        "Bearer [REDACTED]"
    );
    assert!(!format!("{session:?}").contains("t0k"));
}

#[test]
fn a_token_once_issued_goes_with_every_later_request() {
    let mut session = Session::pull(&registry(), "acme/app").unwrap();
    {
        let mut flow = session.manifest("v1").unwrap();
        flow.start();
        sent(flow.answer(challenged(CHALLENGE)).unwrap());
        sent(
            flow.answer(answer(200, &[], r#"{"token":"","access_token":"a"}"#))
                .unwrap(),
        );
    }
    assert!(session.authorized());
    let mut flow = session.manifest("v2").unwrap();
    assert_eq!(
        header(&flow.start(), "authorization").as_deref(),
        Some("Bearer a")
    );
    // Refused once it expires, it is asked for again.
    let token = sent(flow.answer(challenged(CHALLENGE)).unwrap());
    assert!(
        token
            .url
            .expose()
            .starts_with("https://registry.example/token?")
    );
}

#[test]
fn the_challenge_s_own_scope_is_asked_for_beside_the_session_s() {
    let registry = registry().credentials(Credentials::new("robot", Secret::new("pw".to_owned())));
    let mut session = Session::push(&registry, "acme/app").unwrap();
    let mut flow = session.manifest("v1").unwrap();
    flow.start();
    let token = sent(
        flow.answer(challenged(r#"Bearer realm="https://registry.example/token?x=1",scope="repository:other/app:pull""#))
            .unwrap(),
    );
    assert_eq!(
        token.url.expose().as_str(),
        "https://registry.example/token?x=1&scope=repository%3Aacme%2Fapp%3Apull%2Cpush&scope=repository%3Aother%2Fapp%3Apull"
    );
    assert_eq!(
        header(&token, "authorization").as_deref(),
        Some("Basic cm9ib3Q6cHc=")
    );
    let mut flow = session.manifest("v1").unwrap();
    flow.start();
    let token = sent(
        flow.answer(challenged(r#"Bearer realm="https://registry.example/token",scope="repository:acme/app:pull,push""#))
            .unwrap(),
    );
    assert_eq!(
        token.url.expose().as_str(),
        "https://registry.example/token?scope=repository%3Aacme%2Fapp%3Apull%2Cpush"
    );
}

#[test]
fn a_token_is_asked_only_where_the_registry_was_told_it_may_be() {
    let mut session = Session::pull(&registry(), "acme/app").unwrap();
    for (challenge, origin) in [
        (
            r#"Bearer realm="https://auth.example/token""#,
            Some("https://auth.example"),
        ),
        (
            r#"Bearer realm="http://registry.example/token""#,
            Some("http://registry.example"),
        ),
        (r#"Bearer realm="ftp://registry.example/token""#, None),
    ] {
        assert_eq!(
            failed(&mut session, vec![challenged(challenge)]),
            (Kind::UntrustedRealm, None, origin.map(str::to_owned)),
            "{challenge}"
        );
    }
    let trusting = registry().trusting(["https://auth.example"]).unwrap();
    let mut session = Session::pull(&trusting, "acme/app").unwrap();
    let mut flow = session.manifest("v1").unwrap();
    flow.start();
    let token = sent(
        flow.answer(challenged(r#"Bearer realm="https://auth.example/token""#))
            .unwrap(),
    );
    assert!(
        token
            .url
            .expose()
            .starts_with("https://auth.example/token?scope=")
    );
}

#[test]
fn a_challenge_that_cannot_be_read_or_answered_is_refused() {
    let mut session = Session::pull(&registry(), "acme/app").unwrap();
    for (challenge, kind) in [
        (r#"Bearer service="registry.example""#, Kind::BadChallenge),
        (r#"Bearer realm="not a url""#, Kind::BadChallenge),
        (r#"Bearer realm="a", realm="b""#, Kind::BadChallenge),
        (r#"Basic realm="registry""#, Kind::Unauthorized),
        (r#"Digest realm="registry""#, Kind::Unauthorized),
    ] {
        assert_eq!(
            failed(&mut session, vec![challenged(challenge)]).0,
            kind,
            "{challenge}"
        );
    }
    assert_eq!(
        failed(&mut session, vec![answer(401, &[], "")]),
        (Kind::Unauthorized, Some(401), None)
    );
}

#[test]
fn a_basic_challenge_is_answered_with_the_credentials() {
    let registry = registry().credentials(Credentials::new("robot", Secret::new("pw".to_owned())));
    let mut session = Session::pull(&registry, "acme/app").unwrap();
    let mut flow = session.manifest("v1").unwrap();
    flow.start();
    let again = sent(
        flow.answer(challenged(r#"Basic realm="registry""#))
            .unwrap(),
    );
    assert_eq!(again.url.expose().as_str(), MANIFEST);
    assert_eq!(
        header(&again, "authorization").as_deref(),
        Some("Basic cm9ib3Q6cHc=")
    );
    assert_eq!(
        flow.answer(answer(401, &[], "")).unwrap_err().reason(),
        Kind::Unauthorized
    );
}

#[test]
fn a_token_service_that_issues_no_token_is_refused() {
    let mut session = Session::pull(&registry(), "acme/app").unwrap();
    let long = Response {
        body: None,
        ..answer(200, &[], "")
    };
    for (token, expected) in [
        (answer(401, &[], ""), (Kind::Unauthorized, Some(401))),
        (answer(403, &[], ""), (Kind::Unauthorized, Some(403))),
        (answer(500, &[], ""), (Kind::Answered, Some(500))),
        (long, (Kind::TooLong, None)),
        (answer(200, &[], "[]"), (Kind::Malformed, None)),
        (answer(200, &[], r#"{"token":1}"#), (Kind::Malformed, None)),
        (
            answer(200, &[], r#"{"expires_in":300}"#),
            (Kind::NoToken, None),
        ),
        (
            answer(200, &[], r#"{"token":"","access_token":""}"#),
            (Kind::NoToken, None),
        ),
    ] {
        let (kind, status, _) = failed(&mut session, vec![challenged(CHALLENGE), token]);
        assert_eq!((kind, status), expected);
    }
}

#[test]
fn a_credential_refused_after_the_challenge_is_refused() {
    let mut session = Session::pull(&registry(), "acme/app").unwrap();
    for status in [401, 403] {
        let refused = failed(
            &mut session,
            vec![
                challenged(CHALLENGE),
                answer(200, &[], r#"{"token":"t"}"#),
                answer(status, &[], ""),
            ],
        );
        assert_eq!(refused, (Kind::Unauthorized, Some(status), None));
    }
}
