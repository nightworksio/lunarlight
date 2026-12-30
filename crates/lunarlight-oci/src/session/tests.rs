use lunarlight_testkit::StoppedClock;
use lunarlight_testkit::exchange::{header, response};

use super::*;
use crate::registry::{Answering, Credentials};
use crate::testing::sent;
use crate::{Flow, Step};

const REGISTRY: &str = "https://registry.example";
const MANIFEST: &str = "https://registry.example/v2/acme/app/manifests/v1";
const CHALLENGE: &str = r#"Bearer realm="https://registry.example/token",service="registry.example",scope="repository:acme/app:pull""#;

fn challenged(challenge: &str) -> Response {
    response(401, &[("WWW-Authenticate", challenge)], "")
}

fn registry() -> Registry {
    Registry::at(REGISTRY).unwrap()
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
    assert_eq!(
        token.url.redacted(),
        "https://registry.example[REDACTED:a URL the registry led to]"
    );
    assert_eq!(header(&token, "authorization"), None);
    assert_eq!(header(&token, "user-agent").as_deref(), Some("agent/1"));
    // A token is read as JSON whatever its answer says, so none is asked for.
    assert_eq!(header(&token, "accept"), None);
    assert_eq!(token.most, Some(MOST_TOKEN));

    let again = sent(
        flow.answer(response(200, &[], r#"{"token":"t0k","expires_in":300}"#))
            .unwrap(),
    );
    assert_eq!(again.url.expose().as_str(), MANIFEST);
    assert_eq!(
        header(&again, "authorization").as_deref(),
        Some("Bearer t0k")
    );
    assert_eq!(
        again.headers.get("authorization").unwrap().redacted(),
        "Bearer [REDACTED:the registry's token]"
    );
    let shown = format!("{session:?}");
    assert!(!shown.contains("t0k"), "{shown}");
    assert!(shown.contains("Service { realm: "), "{shown}");
}

#[test]
fn a_token_is_named_after_the_password_it_was_issued_for() {
    let password = Secret::named("REGISTRY_PASSWORD", "pw".to_owned());
    let named = registry().credentials(Credentials::new("robot", &password).unwrap());
    let mut session = Session::pull(&named, "acme/app").unwrap();
    let mut flow = session.manifest("v1").unwrap();
    flow.start();
    let token = sent(flow.answer(challenged(CHALLENGE)).unwrap());
    assert_eq!(
        token.headers.get("authorization").unwrap().redacted(),
        "Basic [REDACTED:REGISTRY_PASSWORD]"
    );
    let again = sent(
        flow.answer(response(200, &[], r#"{"token":"t0k"}"#))
            .unwrap(),
    );
    let authorization = again.headers.get("authorization").unwrap();
    assert_eq!(
        authorization.redacted(),
        "Bearer [REDACTED:REGISTRY_PASSWORD]"
    );
    assert_eq!(authorization.expose().as_str(), "Bearer t0k");
    // A password with no name leaves the token the registry's.
    let unnamed =
        registry().credentials(Credentials::new("robot", &Secret::new("pw".to_owned())).unwrap());
    let mut session = Session::pull(&unnamed, "acme/app").unwrap();
    let mut flow = session.manifest("v1").unwrap();
    flow.start();
    sent(flow.answer(challenged(CHALLENGE)).unwrap());
    let again = sent(
        flow.answer(response(200, &[], r#"{"token":"t0k"}"#))
            .unwrap(),
    );
    assert_eq!(
        again.headers.get("authorization").unwrap().redacted(),
        "Bearer [REDACTED:the registry's token]"
    );
}

#[test]
fn a_token_once_issued_goes_with_every_later_request() {
    let mut session = Session::pull(&registry(), "acme/app").unwrap();
    {
        let mut flow = session.manifest("v1").unwrap();
        flow.start();
        sent(flow.answer(challenged(CHALLENGE)).unwrap());
        sent(
            flow.answer(response(200, &[], r#"{"token":"","access_token":"a"}"#))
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
    let registry =
        registry().credentials(Credentials::new("robot", &Secret::new("pw".to_owned())).unwrap());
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
fn the_challenge_s_scope_alone_is_asked_for_where_the_registry_says() {
    let registry = registry().answering(Answering::new().challenge_scope());
    let mut session = Session::push(&registry, "acme/app").unwrap();
    session.widen("repository:acme/base:pull".to_owned());
    let mut flow = session.manifest("v1").unwrap();
    flow.start();
    let token = sent(
        flow.answer(challenged(r#"Bearer realm="https://registry.example/token",service="registry.example",scope="repository:acme/app:pull""#))
            .unwrap(),
    );
    assert_eq!(
        token.url.expose().as_str(),
        "https://registry.example/token?service=registry.example&scope=repository%3Aacme%2Fapp%3Apull"
    );
    // A challenge that names no scope is answered with the session's.
    let mut flow = session.manifest("v1").unwrap();
    flow.start();
    let token = sent(
        flow.answer(challenged(
            r#"Bearer realm="https://registry.example/token""#,
        ))
        .unwrap(),
    );
    assert_eq!(
        token.url.expose().as_str(),
        "https://registry.example/token?scope=repository%3Aacme%2Fapp%3Apull%2Cpush&scope=repository%3Aacme%2Fbase%3Apull"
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
        // A realm with a login is at no origin, as a page's link with one is.
        (
            r#"Bearer realm="https://user@registry.example/token""#,
            None,
        ),
        (r#"Bearer realm="https://:pw@registry.example/token""#, None),
        (
            r#"Bearer realm="https://user:pw@registry.example/token""#,
            None,
        ),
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
        (r#"Basic realm="registry""#, Kind::NoCredentials),
        (r#"Digest realm="registry""#, Kind::Unauthorized),
        (
            r#"Bearer service="registry.example", Basic realm="registry""#,
            Kind::BadChallenge,
        ),
    ] {
        assert_eq!(
            failed(&mut session, vec![challenged(challenge)]).0,
            kind,
            "{challenge}"
        );
    }
    assert_eq!(
        failed(&mut session, vec![response(401, &[], "")]),
        (Kind::Unauthorized, Some(401), None)
    );
    assert_eq!(
        failed(&mut session, vec![challenged(r#"Basic realm="registry""#)]),
        (Kind::NoCredentials, Some(401), None)
    );
}

#[test]
fn a_401_without_a_challenge_this_answers_is_handed_back_where_the_registry_says() {
    let registry = registry().answering(Answering::new().hand_back_unchallenged());
    let mut session = Session::pull(&registry, "acme/app").unwrap();
    for unchallenged in [
        response(401, &[], ""),
        challenged(r#"Bearer realm="a", realm="b""#),
        challenged(r#"Bearer service="registry.example""#),
        challenged(r#"Digest realm="registry""#),
    ] {
        assert_eq!(
            failed(&mut session, vec![unchallenged]),
            (Kind::Answered, Some(401), None)
        );
    }
    // A challenge this answers is answered all the same.
    assert_eq!(
        failed(&mut session, vec![challenged(r#"Basic realm="registry""#)]),
        (Kind::NoCredentials, Some(401), None)
    );
    let mut flow = session.manifest("v1").unwrap();
    flow.start();
    assert!(
        url_of(flow.answer(challenged(CHALLENGE))).starts_with("https://registry.example/token?")
    );
    // Past a `Bearer` challenge without a realm, a `Basic` one is answered.
    let basic =
        registry.credentials(Credentials::new("robot", &Secret::new("pw".to_owned())).unwrap());
    let mut session = Session::pull(&basic, "acme/app").unwrap();
    let mut flow = session.manifest("v1").unwrap();
    flow.start();
    let again = sent(
        flow.answer(challenged(
            r#"Bearer service="registry.example", Basic realm="registry""#,
        ))
        .unwrap(),
    );
    assert_eq!(again.url.expose().as_str(), MANIFEST);
    assert_eq!(
        header(&again, "authorization").as_deref(),
        Some("Basic cm9ib3Q6cHc=")
    );
}

/// The URL of the request `step` asks for.
fn url_of<T>(step: Result<Step<T>, Error>) -> String {
    sent(step.unwrap()).url.expose().to_string()
}

#[test]
fn a_basic_challenge_is_answered_with_the_credentials() {
    let registry =
        registry().credentials(Credentials::new("robot", &Secret::new("pw".to_owned())).unwrap());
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
        flow.answer(response(401, &[], "")).unwrap_err().reason(),
        Kind::Unauthorized
    );
    // Credentials are sent only where a `Basic` challenge asks for them.
    let mut session = Session::pull(&registry, "acme/app").unwrap();
    for refusal in [
        challenged(r#"Digest realm="registry""#),
        response(401, &[], ""),
    ] {
        assert_eq!(
            failed(&mut session, vec![refusal]),
            (Kind::Unauthorized, Some(401), None)
        );
    }
}

#[test]
fn a_body_longer_than_was_read_names_the_limit_that_held() {
    let cut = response(200, &[], "{}").within(1);
    let refused = crate::read::read_body(&cut).unwrap_err();
    assert_eq!((refused.reason(), refused.most()), (Kind::TooLong, Some(1)));
    assert!(
        refused.to_string().ends_with(", which is 1 byte"),
        "{refused}"
    );
    assert_eq!(Error::new(Kind::TooLong).most(), None);
    // A body read within no limit names none.
    let unbound = Response {
        body: None,
        ..response(200, &[], "{}")
    };
    let refused = crate::read::read_body(&unbound).unwrap_err();
    assert_eq!((refused.reason(), refused.most()), (Kind::TooLong, None));
    assert!(!refused.to_string().contains("which is"), "{refused}");
}

#[test]
fn a_token_service_that_issues_no_token_is_refused() {
    let mut session = Session::pull(&registry(), "acme/app").unwrap();
    let long = Response {
        body: None,
        ..response(200, &[], "")
    };
    for (token, expected) in [
        (response(401, &[], ""), (Kind::Unauthorized, Some(401))),
        (response(403, &[], ""), (Kind::Unauthorized, Some(403))),
        (response(500, &[], ""), (Kind::Answered, Some(500))),
        (long, (Kind::TooLong, None)),
        (response(200, &[], "[]"), (Kind::Malformed, None)),
        (
            response(200, &[], r#"{"token":1}"#),
            (Kind::Malformed, None),
        ),
        (
            response(200, &[], r#"{"expires_in":300}"#),
            (Kind::NoToken, None),
        ),
        (
            response(200, &[], r#"{"token":"","access_token":""}"#),
            (Kind::NoToken, None),
        ),
        // A token no header carries as it is is none to send.
        (
            response(200, &[], r#"{"token":"t\r\nX-Other: 1"}"#),
            (Kind::NoToken, None),
        ),
        (
            response(200, &[], r#"{"access_token":" t"}"#),
            (Kind::NoToken, None),
        ),
    ] {
        // Each says the token service answered it, by the service's origin.
        let (kind, status, origin) = failed(&mut session, vec![challenged(CHALLENGE), token]);
        assert_eq!((kind, status), expected);
        assert_eq!(origin.as_deref(), Some(REGISTRY));
    }
    let trusting = registry().trusting(["https://auth.example"]).unwrap();
    let mut session = Session::pull(&trusting, "acme/app").unwrap();
    assert_eq!(
        failed(
            &mut session,
            vec![
                challenged(r#"Bearer realm="https://auth.example/token""#),
                response(401, &[], "")
            ]
        ),
        (
            Kind::Unauthorized,
            Some(401),
            Some("https://auth.example".to_owned())
        )
    );
}

#[test]
fn a_credential_refused_after_the_challenge_is_refused() {
    let mut session = Session::pull(&registry(), "acme/app").unwrap();
    for status in [401, 403] {
        let refused = failed(
            &mut session,
            vec![
                challenged(CHALLENGE),
                response(200, &[], r#"{"token":"t"}"#),
                response(status, &[], ""),
            ],
        );
        // The registry refused it, so the error carries no origin.
        assert_eq!(refused, (Kind::Unauthorized, Some(status), None));
    }
}

const SECOND: &str = "https://registry.example/v2/acme/app/manifests/v2";
const TOKEN: &str =
    "https://registry.example/token?service=registry.example&scope=repository%3Aacme%2Fapp%3Apull";

/// A session that holds a token from the token service, issued with
/// `issued` as the service's answer.
fn holding(session: &mut Session, issued: &str) {
    let mut flow = session.manifest("v1").unwrap();
    flow.start();
    sent(flow.answer(challenged(CHALLENGE)).unwrap());
    sent(flow.answer(response(200, &[], issued)).unwrap());
}

fn first_url(session: &mut Session) -> String {
    let mut flow = session.manifest("v2").unwrap();
    flow.start().url.expose().to_string()
}

#[test]
fn a_token_is_asked_for_again_a_margin_before_it_ends_by_the_clock() {
    let clock = StoppedClock::at(Timestamp::from_second(1_800_000_000).unwrap());
    let registry = registry().clock(clock.clone());
    let mut session = Session::pull(&registry, "acme/app").unwrap();
    holding(&mut session, r#"{"token":"t0k","expires_in":300}"#);
    clock.advance(Duration::from_secs(289));
    assert_eq!(first_url(&mut session), SECOND);
    clock.advance(Duration::from_secs(1));
    let mut flow = session.manifest("v2").unwrap();
    let token = flow.start();
    assert_eq!(token.url.expose().as_str(), TOKEN);
    let again = sent(
        flow.answer(response(200, &[], r#"{"token":"n3w"}"#))
            .unwrap(),
    );
    assert_eq!(again.url.expose().as_str(), SECOND);
    assert_eq!(
        header(&again, "authorization").as_deref(),
        Some("Bearer n3w")
    );
    // Without its lifetime said, a token lasts the minute the protocol gives it.
    clock.advance(Duration::from_secs(49));
    assert_eq!(first_url(&mut session), SECOND);
    clock.advance(Duration::from_secs(1));
    assert_eq!(first_url(&mut session), TOKEN);
}

#[test]
fn a_lifetime_that_cannot_be_read_is_the_protocol_s_and_one_within_the_margin_ends_at_once() {
    let clock = StoppedClock::at(Timestamp::from_second(1_800_000_000).unwrap());
    let registry = registry().clock(clock.clone());
    for (issued, lasts) in [
        (r#"{"token":"t","expires_in":"300"}"#, 50_u64),
        (r#"{"token":"t","expires_in":12.5}"#, 50),
        (r#"{"token":"t","expires_in":-1}"#, 50),
        (r#"{"token":"t","expires_in":10}"#, 0),
        (r#"{"token":"t","expires_in":0}"#, 0),
    ] {
        let mut session = Session::pull(&registry, "acme/app").unwrap();
        holding(&mut session, issued);
        if lasts > 0 {
            clock.advance(Duration::from_secs(lasts.saturating_sub(1)));
            assert_eq!(first_url(&mut session), SECOND, "{issued}");
            clock.advance(Duration::from_secs(1));
        }
        assert_eq!(first_url(&mut session), TOKEN, "{issued}");
    }
    // A lifetime past the end of time is never reached.
    assert_eq!(renewal(Timestamp::MAX, Duration::from_secs(60)), None);
    assert_eq!(
        renewal(Timestamp::from_second(0).unwrap(), Duration::MAX),
        None
    );
}

#[test]
fn without_a_clock_a_token_is_sent_until_it_is_refused() {
    let mut session = Session::pull(&registry(), "acme/app").unwrap();
    holding(&mut session, r#"{"token":"t","expires_in":0}"#);
    assert_eq!(first_url(&mut session), SECOND);
    assert!(!format!("{session:?}").contains("registry.example/token"));
}

#[test]
fn a_token_refused_with_403_is_asked_for_once_again() {
    let mut session = Session::pull(&registry(), "acme/app").unwrap();
    holding(&mut session, r#"{"token":"old"}"#);
    let mut flow = session.manifest("v2").unwrap();
    flow.start();
    let token = sent(flow.answer(response(403, &[], "")).unwrap());
    assert_eq!(token.url.expose().as_str(), TOKEN);
    let again = sent(
        flow.answer(response(200, &[], r#"{"token":"new"}"#))
            .unwrap(),
    );
    assert_eq!(
        header(&again, "authorization").as_deref(),
        Some("Bearer new")
    );
    let refused = flow.answer(response(403, &[], "")).unwrap_err();
    assert_eq!(
        (refused.reason(), refused.status()),
        (Kind::Unauthorized, Some(403))
    );

    // A 403 to a session with no token service is the answer.
    let basic =
        registry().credentials(Credentials::new("robot", &Secret::new("pw".to_owned())).unwrap());
    let mut session = Session::pull(&basic, "acme/app").unwrap();
    let mut flow = session.manifest("v1").unwrap();
    flow.start();
    let answered = flow.answer(response(403, &[], "")).unwrap_err();
    assert_eq!(
        (answered.reason(), answered.status()),
        (Kind::Answered, Some(403))
    );
}

#[test]
fn a_403_is_handed_back_where_the_registry_says() {
    let registry = registry().answering(Answering::new().hand_back_forbidden());
    let mut session = Session::pull(&registry, "acme/app").unwrap();
    holding(&mut session, r#"{"token":"old"}"#);
    assert_eq!(
        failed(&mut session, vec![response(403, &[], "")]),
        (Kind::Answered, Some(403), None)
    );
    // A 401 with a challenge still asks for a new token.
    let mut flow = session.manifest("v2").unwrap();
    flow.start();
    assert_eq!(url_of(flow.answer(challenged(CHALLENGE))), TOKEN);
}

#[test]
fn a_scope_added_is_asked_for_beside_the_session_s_and_renews_a_narrower_token() {
    let mut session = Session::push(&registry(), "acme/app").unwrap();
    session.widen("repository:acme/base:pull".to_owned());
    session.widen("repository:acme/base:pull".to_owned());
    session.widen("repository:acme/app:pull,push".to_owned());
    assert!(!session.narrow, "nothing held, nothing to renew");
    let mut flow = session.manifest("v1").unwrap();
    flow.start();
    let token = sent(
        flow.answer(challenged(
            r#"Bearer realm="https://registry.example/token",scope="repository:acme/base:pull""#,
        ))
        .unwrap(),
    );
    assert_eq!(
        token.url.expose().as_str(),
        "https://registry.example/token?scope=repository%3Aacme%2Fapp%3Apull%2Cpush&scope=repository%3Aacme%2Fbase%3Apull"
    );
    sent(flow.answer(response(200, &[], r#"{"token":"t"}"#)).unwrap());
    assert_eq!(first_url(&mut session), SECOND);
    session.widen("repository:acme/other:pull".to_owned());
    assert_eq!(
        first_url(&mut session),
        "https://registry.example/token?scope=repository%3Aacme%2Fapp%3Apull%2Cpush&scope=repository%3Aacme%2Fbase%3Apull&scope=repository%3Aacme%2Fother%3Apull"
    );
}

/// A password named `REGISTRY_PASSWORD`, bound to `hosts`.
fn bound_password(hosts: &[&str]) -> Secret<String> {
    let password: Secret<String> = Secret::named("REGISTRY_PASSWORD", "pw".to_owned());
    password.only_to(hosts).unwrap()
}

/// The token is issued for the credentials, so it is bound as they are,
/// and goes with later requests to the hosts they may go to alone.
#[test]
fn a_token_is_bound_to_the_hosts_the_password_it_was_issued_for_is() {
    let password = bound_password(&["registry.example"]);
    let bound = registry().credentials(Credentials::new("robot", &password).unwrap());
    let mut session = Session::pull(&bound, "acme/app").unwrap();
    let mut flow = session.manifest("v1").unwrap();
    flow.start();
    let token = sent(flow.answer(challenged(CHALLENGE)).unwrap());
    assert_eq!(token.misdirected(), None);
    let again = sent(
        flow.answer(response(200, &[], r#"{"token":"t0k"}"#))
            .unwrap(),
    );
    let authorization = again.headers.get("authorization").unwrap();
    assert_eq!(authorization.expose().as_str(), "Bearer t0k");
    assert_eq!(authorization.bound().as_ref(), password.bound());
    assert_eq!(again.misdirected(), None);
    let elsewhere = SecretText::plain("https://registry.evil.example/v2/");
    let refused = again.misdirected_to(&elsewhere).unwrap();
    assert_eq!(refused.secret(), Some("REGISTRY_PASSWORD"));
    assert_eq!(refused.host(), Some("registry.evil.example"));
}

/// A token service on another host is asked with the credentials, so its
/// host is one the password is bound to, or the request is not sent.
#[test]
fn a_token_service_on_another_host_is_one_the_password_is_bound_to() {
    let elsewhere = r#"Bearer realm="https://auth.example/token",service="registry.example""#;
    let asked = |hosts: &[&str]| {
        let credentials = Credentials::new("robot", &bound_password(hosts)).unwrap();
        let trusting = registry().trusting(["https://auth.example"]).unwrap();
        let mut session = Session::pull(&trusting.credentials(credentials), "acme/app").unwrap();
        let mut flow = session.manifest("v1").unwrap();
        flow.start();
        sent(flow.answer(challenged(elsewhere)).unwrap())
    };
    let unlisted = asked(&["registry.example"]);
    let refused = unlisted.misdirected().unwrap();
    assert_eq!(refused.kind(), "unlisted");
    assert_eq!(refused.secret(), Some("REGISTRY_PASSWORD"));
    assert_eq!(refused.host(), Some("auth.example"));
    assert!(unlisted.unsendable().is_some());

    let listed = asked(&["registry.example", "auth.example"]);
    assert_eq!(listed.misdirected(), None);
}

/// A password bound to nothing leaves its token bound to nothing.
#[test]
fn a_token_issued_for_a_password_bound_to_nothing_is_bound_to_nothing() {
    let password = Secret::named("REGISTRY_PASSWORD", "pw".to_owned());
    let named = registry().credentials(Credentials::new("robot", &password).unwrap());
    let mut session = Session::pull(&named, "acme/app").unwrap();
    let mut flow = session.manifest("v1").unwrap();
    flow.start();
    sent(flow.answer(challenged(CHALLENGE)).unwrap());
    let again = sent(
        flow.answer(response(200, &[], r#"{"token":"t0k"}"#))
            .unwrap(),
    );
    assert_eq!(again.headers.get("authorization").unwrap().bound(), None);
}
