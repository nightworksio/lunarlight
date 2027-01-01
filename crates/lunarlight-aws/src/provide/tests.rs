use std::collections::VecDeque;
use std::net::IpAddr;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use lunarlight_http::{Headers, Method, UnansweredKind};
use lunarlight_testkit::{FakeSecrets, ScriptedHttp, StoppedClock, answered};

use super::*;
use crate::Endpoint;

const NOW: &str = "2026-12-30T12:00:00Z";
const LATER: &str = "2026-12-30T13:00:00Z";

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

fn keys() -> Credentials {
    Credentials::new(Secret::new("the id"), Secret::new("the secret"))
}

fn temporary(token: &str) -> Credentials {
    keys().with_session_token(Secret::new(token))
}

fn answer(status: u16, body: &str) -> Response {
    Response::new(status, Headers::new(), body)
}

/// What `dated` holds, exposed: the id, the secret, the token and when it
/// expires.
fn shown(dated: &Dated) -> (String, String, Option<String>, Option<Timestamp>) {
    let keys = dated.credentials();
    (
        keys.access_key_id.expose().clone(),
        keys.secret_access_key.expose().clone(),
        keys.session_token
            .as_ref()
            .map(|token| token.expose().clone()),
        dated.until(),
    )
}

fn vars(pairs: &'static [(&'static str, &'static str)]) -> impl Fn(&str) -> Option<String> {
    move |name| {
        let found = pairs.iter().find(|(key, _)| *key == name);
        found.map(|(_, value)| (*value).to_owned())
    }
}

#[test]
fn dated_credentials_hold_until_they_expire() {
    let lasting = Dated::lasting(keys());
    assert_eq!(lasting.until(), None);
    assert_eq!(lasting.credentials(), &keys());
    assert!(lasting.holds_at(Timestamp::MAX));
    assert!(lasting.holds_for(Timestamp::MAX, Duration::from_secs(1)));
    assert_eq!(lasting.clone().into_credentials(), keys());

    let dated = Dated::new(keys(), Some(at(LATER)));
    assert_eq!(dated.until(), Some(at(LATER)));
    assert!(dated.holds_at(at(NOW)));
    assert!(dated.holds_at(at("2026-12-30T12:59:59Z")));
    assert!(!dated.holds_at(at(LATER)));
    assert!(!dated.holds_at(at("2026-12-30T13:00:01Z")));

    let hour = Duration::from_secs(3600);
    let less = Duration::from_secs(3599);
    assert!(dated.holds_for(at(NOW), less));
    assert!(
        !dated.holds_for(at(NOW), hour),
        "at its expiry it holds no more"
    );
    assert!(!dated.holds_for(at(NOW), Duration::from_secs(3601)));
    assert!(!dated.holds_for(Timestamp::MAX, Duration::from_secs(1)));
}

#[test]
fn nothing_prints_a_credential_dated_or_not() {
    let dated = Dated::new(temporary("the token"), Some(at(LATER)));
    let printed = format!("{dated:?}");
    for secret in ["the id", "the secret", "the token"] {
        assert!(!printed.contains(secret), "{printed}");
    }
    assert!(printed.contains("2026-12-30T13:00:00Z"), "{printed}");
}

#[test]
fn keys_are_their_own_provider_and_last() {
    let answered_by = |provider: &dyn DynProvide| answered(provider.credentials()).unwrap();
    assert_eq!(answered_by(&keys()), Ok(Dated::lasting(keys())));
    let boxed: Box<dyn DynProvide> = Box::new(keys());
    assert_eq!(
        answered(boxed.credentials()).unwrap(),
        Ok(Dated::lasting(keys()))
    );
}

#[test]
fn each_kind_has_its_name() {
    let names = [
        (CredentialsKind::Unset, "unset"),
        (CredentialsKind::Unreadable, "unreadable"),
        (CredentialsKind::NotAllowed, "not_allowed"),
        (CredentialsKind::Unavailable, "unavailable"),
        (CredentialsKind::Refused, "refused"),
        (CredentialsKind::Malformed, "malformed"),
    ];
    for (kind, name) in names {
        assert_eq!(kind.name(), name);
    }
    let error = CredentialsError::new(CredentialsKind::Refused, "no");
    assert_eq!(error.reason(), CredentialsKind::Refused);
    assert_eq!(error.kind(), "refused");
    assert_eq!(error.detail(), "no");
    assert_eq!(error.to_string(), "no");
}

#[test]
fn a_secret_that_cannot_be_read_is_told_by_why() {
    let missing = SecretError::Missing {
        name: "TOKEN".to_owned(),
    };
    assert_eq!(unread(&missing).reason(), CredentialsKind::Unset);
    assert_eq!(unread(&missing).detail(), missing.to_string());
    let away = SecretError::Unavailable {
        name: "TOKEN".to_owned(),
        reason: "the vault did not answer".to_owned(),
    };
    assert_eq!(unread(&away).reason(), CredentialsKind::Unavailable);
    let twice = SecretError::Clashing {
        name: "TOKEN".to_owned(),
    };
    assert_eq!(unread(&twice).reason(), CredentialsKind::Unreadable);
}

#[test]
fn a_refusal_is_unavailable_where_asking_later_may_pass() {
    for (status, code, kind) in [
        (403, None, CredentialsKind::Refused),
        (499, None, CredentialsKind::Refused),
        (429, None, CredentialsKind::Unavailable),
        (500, None, CredentialsKind::Unavailable),
        (503, None, CredentialsKind::Unavailable),
        (400, Some("Later"), CredentialsKind::Unavailable),
        (400, Some("Never"), CredentialsKind::Refused),
    ] {
        assert_eq!(refusal(status, code, &["Later"]).reason(), kind, "{status}");
    }
    let coded_detail = refusal(400, Some("Never"), &[]);
    assert_eq!(coded_detail.detail(), "the source answered 400, Never");
    assert_eq!(refusal(403, None, &[]).detail(), "the source answered 403");
}

#[test]
fn a_code_is_letters_and_digits_and_short() {
    let longest = "A".repeat(MOST_CODE);
    assert_eq!(coded(&longest), Some(longest.as_str()));
    assert_eq!(coded("Expired1"), Some("Expired1"));
    assert_eq!(coded(&"A".repeat(MOST_CODE + 1)), None);
    assert_eq!(coded(""), None);
    assert_eq!(coded("Not-a-code"), None);
}

#[test]
fn a_request_nothing_answered_is_unavailable_and_one_refused_is_refused() {
    const URL: &str = "http://169.254.170.2/v2/credentials/x";
    for (unanswered, kind) in [
        (UnansweredKind::Refused, CredentialsKind::Refused),
        (UnansweredKind::Unsendable, CredentialsKind::Refused),
        (UnansweredKind::Unconnected, CredentialsKind::Unavailable),
        (UnansweredKind::TimedOut, CredentialsKind::Unavailable),
    ] {
        let http = ScriptedHttp::default().failing(Method::Get, URL, unanswered);
        let request = Request::new(Method::Get, URL.into());
        let error = answered(asked(&http, request)).unwrap().unwrap_err();
        assert_eq!(error.reason(), kind, "{unanswered:?}");
        http.finish().unwrap();
    }
}

/// A provider that answers what it was given, in order, and counts how
/// often it was asked.
struct Scripted {
    answers: Mutex<VecDeque<Result<Dated, CredentialsError>>>,
    asked: AtomicUsize,
}

impl Scripted {
    fn new(answers: impl IntoIterator<Item = Result<Dated, CredentialsError>>) -> Self {
        Self {
            answers: Mutex::new(answers.into_iter().collect()),
            asked: AtomicUsize::new(0),
        }
    }

    fn asked(&self) -> usize {
        self.asked.load(Ordering::Relaxed)
    }
}

impl Provide for Scripted {
    fn credentials(&self) -> impl Future<Output = Result<Dated, CredentialsError>> + Send {
        self.asked.fetch_add(1, Ordering::Relaxed);
        ready(self.answers.lock().unwrap().pop_front().unwrap())
    }
}

fn down() -> CredentialsError {
    CredentialsError::new(CredentialsKind::Unavailable, "down")
}

#[test]
fn what_is_kept_is_answered_until_a_margin_before_it_expires() {
    let clock = StoppedClock::at(at(NOW));
    let first = Dated::new(temporary("first"), Some(at(LATER)));
    let second = Dated::new(temporary("second"), Some(at("2026-12-30T14:00:00Z")));
    let source = Scripted::new([Ok(first.clone()), Ok(second.clone())]);
    let kept = Kept::new(&source, clock.clone());
    assert_eq!(answered(kept.credentials()).unwrap(), Ok(first.clone()));
    assert_eq!(answered(kept.credentials()).unwrap(), Ok(first.clone()));
    assert_eq!(source.asked(), 1);
    // A second before the margin, still the first.
    clock.set(at("2026-12-30T12:54:59Z"));
    assert_eq!(answered(kept.credentials()).unwrap(), Ok(first));
    assert_eq!(source.asked(), 1);
    // Within the margin, the next.
    clock.set(at("2026-12-30T12:55:00Z"));
    assert_eq!(answered(kept.credentials()).unwrap(), Ok(second.clone()));
    assert_eq!(answered(kept.credentials()).unwrap(), Ok(second));
    assert_eq!(source.asked(), 2);
}

#[test]
fn a_margin_of_its_own_is_kept_to() {
    let clock = StoppedClock::at(at("2026-12-30T12:58:59Z"));
    let first = Dated::new(temporary("first"), Some(at(LATER)));
    let second = Dated::new(temporary("second"), None);
    let source = Scripted::new([Ok(first.clone()), Ok(second.clone())]);
    let kept = Kept::new(&source, clock.clone()).with_margin(Duration::from_secs(60));
    assert_eq!(answered(kept.credentials()).unwrap(), Ok(first));
    clock.set(at("2026-12-30T12:59:00Z"));
    assert_eq!(answered(kept.credentials()).unwrap(), Ok(second.clone()));
    // What does not expire is never asked for again.
    clock.set(Timestamp::MAX);
    assert_eq!(answered(kept.credentials()).unwrap(), Ok(second));
    assert_eq!(source.asked(), 2);
}

#[test]
fn what_is_kept_serves_while_the_source_fails_until_it_expires() {
    let clock = StoppedClock::at(at(NOW));
    let first = Dated::new(temporary("first"), Some(at(LATER)));
    let source = Scripted::new([Err(down()), Ok(first.clone()), Err(down()), Err(down())]);
    let kept = Kept::new(&source, clock.clone());
    // Nothing held: the failure is told.
    assert_eq!(answered(kept.credentials()).unwrap(), Err(down()));
    assert_eq!(answered(kept.credentials()).unwrap(), Ok(first.clone()));
    clock.set(at("2026-12-30T12:59:59Z"));
    assert_eq!(answered(kept.credentials()).unwrap(), Ok(first));
    clock.set(at(LATER));
    assert_eq!(answered(kept.credentials()).unwrap(), Err(down()));
    assert_eq!(source.asked(), 4);
}

#[test]
fn kept_shows_its_margin_and_nothing_it_holds() {
    let kept = Kept::new(temporary("the token"), StoppedClock::at(at(NOW)));
    assert_eq!(answered(kept.credentials()).unwrap().unwrap().until(), None);
    let printed = format!("{kept:?}");
    assert_eq!(printed, "Kept { margin: 300s, .. }");
}

#[test]
fn the_environment_s_keys_are_read_as_the_sdks_name_them() {
    let secrets = FakeSecrets::default()
        .with("AWS_ACCESS_KEY_ID", "the id")
        .with("AWS_SECRET_ACCESS_KEY", "the secret")
        .with("AWS_SESSION_TOKEN", "the token");
    let environment = Environment::new(secrets);
    let read = answered(environment.credentials()).unwrap().unwrap();
    let expected = (
        "the id".into(),
        "the secret".into(),
        Some("the token".into()),
        None,
    );
    assert_eq!(shown(&read), expected);
    assert_eq!(format!("{environment:?}"), "Environment { .. }");
    let none = Environment::new(FakeSecrets::default());
    let unset = answered(none.credentials()).unwrap().unwrap_err();
    assert_eq!(unset.reason(), CredentialsKind::Unset);
}

const ECS: &str = "http://169.254.170.2/v2/credentials/task";

const ANSWERED: &str = r#"{"RoleArn":"arn:aws:iam::123456789012:role/app","AccessKeyId":"the id","SecretAccessKey":"the secret","Token":"the token","Expiration":"2026-12-30T13:00:00Z"}"#;

#[test]
fn a_container_s_endpoint_is_named_by_its_path_or_whole() {
    const RELATIVE: &[(&str, &str)] = &[
        (
            "AWS_CONTAINER_CREDENTIALS_RELATIVE_URI",
            "/v2/credentials/task",
        ),
        (
            "AWS_CONTAINER_CREDENTIALS_FULL_URI",
            "http://127.0.0.1:8080/x",
        ),
    ];
    const FULL: &[(&str, &str)] = &[
        ("AWS_CONTAINER_CREDENTIALS_RELATIVE_URI", ""),
        (
            "AWS_CONTAINER_CREDENTIALS_FULL_URI",
            "http://169.254.170.23/v1/credentials",
        ),
    ];
    const EMPTY: &[(&str, &str)] = &[("AWS_CONTAINER_CREDENTIALS_FULL_URI", "")];
    let relative = ContainerEndpoint::configured(vars(RELATIVE)).unwrap();
    assert_eq!(relative.url(), ECS);
    let ecs: IpAddr = "169.254.170.2".parse().unwrap();
    assert_eq!(relative.address(), Some(ecs));
    let full = ContainerEndpoint::configured(vars(FULL)).unwrap();
    assert_eq!(full.url(), "http://169.254.170.23/v1/credentials");
    for unset in [vars(EMPTY), vars(&[])] {
        let error = ContainerEndpoint::configured(unset).unwrap_err();
        assert_eq!(error.reason(), CredentialsKind::Unset);
        assert_eq!(
            error.detail(),
            "neither AWS_CONTAINER_CREDENTIALS_RELATIVE_URI nor AWS_CONTAINER_CREDENTIALS_FULL_URI is set"
        );
    }
}

#[test]
fn a_container_s_endpoint_is_asked_in_the_clear_at_its_own_address_or_this_machine_alone() {
    for (url, address) in [
        (ECS, Some("169.254.170.2")),
        (
            "http://169.254.170.23/v1/credentials",
            Some("169.254.170.23"),
        ),
        ("http://[fd00:ec2::23]/v1/credentials", Some("fd00:ec2::23")),
        ("http://127.0.0.1:8080/creds", Some("127.0.0.1")),
        ("http://127.1.2.3/creds", Some("127.1.2.3")),
        ("http://[::1]:8080/creds", Some("::1")),
        ("http://localhost:8080/creds", None),
        ("https://creds.example/x?role=app", None),
        ("https://10.0.0.7/creds", Some("10.0.0.7")),
    ] {
        let endpoint = ContainerEndpoint::new(url).unwrap();
        assert_eq!(endpoint.url(), url);
        let address = address.map(|address| address.parse::<IpAddr>().unwrap());
        assert_eq!(endpoint.address(), address, "{url}");
    }
    for url in [
        "http://169.254.169.254/latest/meta-data/",
        "http://10.0.0.7/creds",
        "http://creds.example/x",
        "http://localhost.example/x",
        "http://169.254.170.2@creds.example/x",
        "https://user@creds.example/x",
        "https://creds.example/x#top",
        "ftp://169.254.170.2/x",
        "HTTP://169.254.170.2/x",
        "169.254.170.2/x",
        "",
    ] {
        let refused = ContainerEndpoint::new(url).unwrap_err();
        assert_eq!(refused.reason(), CredentialsKind::NotAllowed, "{url}");
    }
}

/// A path that would carry the request to another host is read as it.
#[test]
fn a_path_that_leads_to_another_host_is_refused_as_that_host() {
    const LEADING: &[(&str, &str)] =
        &[("AWS_CONTAINER_CREDENTIALS_RELATIVE_URI", ".creds.example/x")];
    let led = ContainerEndpoint::configured(vars(LEADING)).unwrap_err();
    assert_eq!(led.reason(), CredentialsKind::NotAllowed);
}

#[test]
fn a_container_s_endpoint_is_asked_with_its_token_and_held_to_its_address() {
    let endpoint = ContainerEndpoint::new(ECS).unwrap();
    let plain = endpoint.request(None).unwrap();
    assert_eq!(plain.method, Method::Get);
    assert_eq!(plain.url.expose().as_str(), ECS);
    assert!(plain.headers.get("authorization").is_none());
    assert_eq!(
        plain.addresses,
        Some(vec!["169.254.170.2".parse().unwrap()])
    );
    assert_eq!(plain.most, Some(MOST_ANSWER_BYTES));
    let token = Secret::named("AWS_CONTAINER_AUTHORIZATION_TOKEN", "the token");
    let asked = endpoint.request(Some(&token)).unwrap();
    let carried = asked.headers.get("authorization").unwrap();
    assert_eq!(carried.expose().as_str(), "the token");
    assert!(!format!("{asked:?}").contains("the token"));
    let local = ContainerEndpoint::new("http://localhost:8080/x").unwrap();
    assert_eq!(local.request(None).unwrap().addresses, None);
    let broken = Secret::new("the\r\ntoken");
    let refused = endpoint.request(Some(&broken)).unwrap_err();
    assert_eq!(refused.reason(), CredentialsKind::Unreadable);
}

#[test]
fn a_container_s_answer_is_read_into_dated_credentials() {
    let read = container_answer(answer(200, ANSWERED)).unwrap();
    let expected = (
        "the id".into(),
        "the secret".into(),
        Some("the token".into()),
        Some(at(LATER)),
    );
    assert_eq!(shown(&read), expected);
    let lasting = r#"{"AccessKeyId":"the id","SecretAccessKey":"the secret","Token":null}"#;
    let read = container_answer(answer(200, lasting)).unwrap();
    assert_eq!(
        shown(&read),
        ("the id".into(), "the secret".into(), None, None)
    );
    for (status, kind) in [
        (403, CredentialsKind::Refused),
        (404, CredentialsKind::Refused),
        (500, CredentialsKind::Unavailable),
    ] {
        let refused = container_answer(answer(status, ANSWERED)).unwrap_err();
        assert_eq!(refused.reason(), kind, "{status}");
    }
    for body in [
        "",
        "[]",
        "not json",
        r#"{"AccessKeyId":"the id","AccessKeyId":"other","SecretAccessKey":"s"}"#,
        r#"{"SecretAccessKey":"the secret"}"#,
        r#"{"AccessKeyId":"the id"}"#,
        r#"{"AccessKeyId":"","SecretAccessKey":"the secret"}"#,
        r#"{"AccessKeyId":"the id","SecretAccessKey":""}"#,
        r#"{"AccessKeyId":7,"SecretAccessKey":"the secret"}"#,
        r#"{"AccessKeyId":"the id","SecretAccessKey":"the secret","Token":1}"#,
        r#"{"AccessKeyId":"the id","SecretAccessKey":"the secret","Expiration":"soon"}"#,
    ] {
        let refused = container_answer(answer(200, body)).unwrap_err();
        assert_eq!(refused.reason(), CredentialsKind::Malformed, "{body}");
        assert!(!refused.to_string().contains("the id"));
    }
    let dropped = Response {
        body: None,
        ..answer(200, "")
    };
    let refused = container_answer(dropped).unwrap_err();
    assert_eq!(refused.reason(), CredentialsKind::Malformed);
}

#[test]
fn a_container_asks_with_the_token_where_there_is_one() {
    let endpoint = || ContainerEndpoint::new(ECS).unwrap();
    let http = ScriptedHttp::default()
        .answering(Method::Get, ECS, answer(200, ANSWERED))
        .answering(Method::Get, ECS, answer(200, ANSWERED));
    let tokened = FakeSecrets::default().with("AWS_CONTAINER_AUTHORIZATION_TOKEN", "the token");
    let container = Container::new(endpoint(), tokened, &http);
    let read = answered(container.credentials()).unwrap().unwrap();
    assert_eq!(read.until(), Some(at(LATER)));
    let untokened = Container::new(endpoint(), FakeSecrets::default(), &http);
    answered(untokened.credentials()).unwrap().unwrap();
    http.finish().unwrap();
    let sent = http.sent();
    let token = sent[0].headers.get("authorization").unwrap();
    assert_eq!(token.expose().as_str(), "the token");
    assert!(sent[1].headers.get("authorization").is_none());
    let clashing = FakeSecrets::default().failing(SecretError::Clashing {
        name: "AWS_CONTAINER_AUTHORIZATION_TOKEN".to_owned(),
    });
    let unasked = ScriptedHttp::default();
    let container = Container::new(endpoint(), clashing, &unasked);
    let refused = answered(container.credentials()).unwrap().unwrap_err();
    assert_eq!(refused.reason(), CredentialsKind::Unreadable);
    unasked.finish().unwrap();
    let printed = format!("{container:?}");
    assert_eq!(printed, format!("Container {{ endpoint: {ECS:?}, .. }}"));
}

const STS_URL: &str = "https://sts.eu-west-1.amazonaws.com/";

const ROLE: &str = "arn:aws:iam::123456789012:role/app";

const STS_ANSWER: &str = "<AssumeRoleWithWebIdentityResponse xmlns=\"https://sts.amazonaws.com/doc/2011-06-15/\"><AssumeRoleWithWebIdentityResult><AssumedRoleUser><Arn>arn:aws:sts::123456789012:assumed-role/app/web-identity-token</Arn></AssumedRoleUser><Credentials><SessionToken>the token</SessionToken><SecretAccessKey>the secret</SecretAccessKey><Expiration>2026-12-30T13:00:00Z</Expiration><AccessKeyId>the id</AccessKeyId></Credentials></AssumeRoleWithWebIdentityResult></AssumeRoleWithWebIdentityResponse>";

fn sts_error(code: &str) -> String {
    format!(
        "<ErrorResponse><Error><Type>Sender</Type><Code>{code}</Code><Message>the token</Message></Error></ErrorResponse>"
    )
}

#[test]
fn a_role_is_asked_for_with_the_token_in_a_sealed_form() {
    let endpoint = Endpoint::regional(STS, "eu-west-1").unwrap();
    let asked = AssumeRoleWithWebIdentity::new(ROLE, "my session");
    assert_eq!(asked.role_arn(), ROLE);
    assert_eq!(asked.session_name(), "my session");
    let token = Secret::named("AWS_WEB_IDENTITY_TOKEN", "a.b+c/d=");
    let request = asked.request(&endpoint, &token);
    assert_eq!(request.method, Method::Post);
    assert_eq!(request.url.expose().as_str(), STS_URL);
    let kind = request.headers.get("content-type").unwrap();
    let form = "application/x-www-form-urlencoded; charset=utf-8";
    assert_eq!(kind.expose().as_str(), form);
    let body = String::from_utf8(request.body.clone()).unwrap();
    assert_eq!(
        body,
        "Action=AssumeRoleWithWebIdentity&RoleArn=arn%3Aaws%3Aiam%3A%3A123456789012%3Arole%2Fapp&RoleSessionName=my%20session&Version=2011-06-15&WebIdentityToken=a.b%2Bc%2Fd%3D"
    );
    assert!(request.sealed && request.repeatable);
    assert_eq!(request.most, Some(MOST_ANSWER_BYTES));
    assert!(!format!("{request:?}").contains("a.b"));
    // A token bound to hosts holds the request to them.
    let bound = token.only_to(["sts.example"]).unwrap();
    let request = asked.request(&endpoint, &bound);
    assert!(request.misdirected().is_some());
}

#[test]
fn sts_s_answer_is_read_into_dated_credentials() {
    let read = web_identity_answer(answer(200, STS_ANSWER)).unwrap();
    let expected = (
        "the id".into(),
        "the secret".into(),
        Some("the token".into()),
        Some(at(LATER)),
    );
    assert_eq!(shown(&read), expected);
    for (status, body, kind, detail) in [
        (
            400,
            sts_error("InvalidIdentityToken"),
            CredentialsKind::Refused,
            "the source answered 400, InvalidIdentityToken",
        ),
        (
            400,
            sts_error("IDPCommunicationError"),
            CredentialsKind::Unavailable,
            "the source answered 400, IDPCommunicationError",
        ),
        (
            403,
            sts_error("Not-a-code"),
            CredentialsKind::Refused,
            "the source answered 403",
        ),
        (
            503,
            "<html>the token</html>".to_owned(),
            CredentialsKind::Unavailable,
            "the source answered 503",
        ),
        (
            403,
            "<Code>Hidden</Code>".to_owned(),
            CredentialsKind::Refused,
            "the source answered 403",
        ),
    ] {
        let refused = web_identity_answer(answer(status, &body)).unwrap_err();
        assert_eq!(
            (refused.reason(), refused.detail()),
            (kind, detail),
            "{body}"
        );
    }
    let without = |name: &str| {
        let (open, close) = (format!("<{name}>"), format!("</{name}>"));
        let start = STS_ANSWER.find(&open).unwrap();
        let end = STS_ANSWER.find(&close).unwrap() + close.len();
        format!("{}{}", &STS_ANSWER[..start], &STS_ANSWER[end..])
    };
    let mut malformed: Vec<String> = [
        "AccessKeyId",
        "SecretAccessKey",
        "SessionToken",
        "Expiration",
        "Credentials",
    ]
    .into_iter()
    .map(without)
    .collect();
    malformed.extend([
        String::new(),
        "<AssumeRoleWithWebIdentityResult>".to_owned(),
        STS_ANSWER.replace("the id", ""),
        STS_ANSWER.replace("the secret", "a&amp;b"),
        STS_ANSWER.replace("the token", "a<b"),
        STS_ANSWER.replace("2026-12-30T13:00:00Z", "soon"),
    ]);
    for body in malformed {
        let refused = web_identity_answer(answer(200, &body)).unwrap_err();
        assert_eq!(refused.reason(), CredentialsKind::Malformed, "{body}");
    }
    let mut bytes = STS_ANSWER.as_bytes().to_vec();
    bytes.push(0xff);
    let unreadable = Response::new(200, Headers::new(), bytes);
    let refused = web_identity_answer(unreadable).unwrap_err();
    assert_eq!(refused.reason(), CredentialsKind::Malformed);
    let dropped = Response {
        body: None,
        ..answer(200, "")
    };
    let refused = web_identity_answer(dropped).unwrap_err();
    assert_eq!(refused.reason(), CredentialsKind::Malformed);
}

#[test]
fn a_web_identity_is_configured_as_the_sdks_read_one() {
    const SET: &[(&str, &str)] = &[
        ("AWS_WEB_IDENTITY_TOKEN_FILE", "/var/run/secrets/token"),
        ("AWS_ROLE_ARN", ROLE),
        ("AWS_REGION", "eu-west-1"),
    ];
    const NAMED: &[(&str, &str)] = &[
        ("AWS_WEB_IDENTITY_TOKEN_FILE", "/var/run/secrets/token"),
        ("AWS_ROLE_ARN", ROLE),
        ("AWS_ROLE_SESSION_NAME", "ci"),
        ("AWS_ENDPOINT_URL_STS", "http://localhost:4566"),
        ("AWS_REGION", "eu-west-1"),
    ];
    const GLOBAL: &[(&str, &str)] = &[
        ("AWS_WEB_IDENTITY_TOKEN_FILE", "/var/run/secrets/token"),
        ("AWS_ROLE_ARN", ROLE),
        ("AWS_ROLE_SESSION_NAME", ""),
    ];
    let configured = |set| WebIdentity::configured(vars(set), FakeSecrets::default(), ());
    let regional = configured(SET).unwrap();
    assert_eq!(
        regional.asked,
        AssumeRoleWithWebIdentity::new(ROLE, SESSION_NAME)
    );
    assert_eq!(
        regional.endpoint.url(),
        "https://sts.eu-west-1.amazonaws.com"
    );
    let printed = format!("{regional:?}");
    let expected = format!(
        "WebIdentity {{ role_arn: {ROLE:?}, endpoint: \"https://sts.eu-west-1.amazonaws.com\", .. }}"
    );
    assert_eq!(printed, expected);
    let named = configured(NAMED).unwrap();
    assert_eq!(named.asked.session_name(), "ci");
    assert_eq!(named.endpoint.url(), "http://localhost:4566");
    let global = configured(GLOBAL).unwrap();
    assert_eq!(global.asked.session_name(), SESSION_NAME);
    assert_eq!(global.endpoint.url(), "https://sts.us-east-1.amazonaws.com");
}

#[test]
fn a_web_identity_without_its_variables_or_with_a_wrong_one_is_refused() {
    const NO_FILE: &[(&str, &str)] = &[("AWS_ROLE_ARN", ROLE)];
    const NO_ROLE: &[(&str, &str)] = &[
        ("AWS_WEB_IDENTITY_TOKEN_FILE", "/var/run/secrets/token"),
        ("AWS_ROLE_ARN", ""),
    ];
    const ELSEWHERE: &[(&str, &str)] = &[
        ("AWS_WEB_IDENTITY_TOKEN_FILE", "/var/run/secrets/token"),
        ("AWS_ROLE_ARN", ROLE),
        ("AWS_ENDPOINT_URL", "http://sts.example"),
    ];
    const UNNAMED: &[(&str, &str)] = &[
        ("AWS_WEB_IDENTITY_TOKEN_FILE", "/var/run/secrets/token"),
        ("AWS_ROLE_ARN", ROLE),
        ("AWS_REGION", "EU"),
    ];
    let configured = |set| WebIdentity::configured(vars(set), FakeSecrets::default(), ());
    let (url, name) = (
        crate::Error::Url.to_string(),
        crate::Error::Name.to_string(),
    );
    for (set, kind, detail) in [
        (
            NO_FILE,
            CredentialsKind::Unset,
            "AWS_WEB_IDENTITY_TOKEN_FILE is not set",
        ),
        (NO_ROLE, CredentialsKind::Unset, "AWS_ROLE_ARN is not set"),
        (ELSEWHERE, CredentialsKind::NotAllowed, url.as_str()),
        (UNNAMED, CredentialsKind::NotAllowed, name.as_str()),
    ] {
        let refused = configured(set).unwrap_err();
        assert_eq!((refused.reason(), refused.detail()), (kind, detail));
    }
}

#[test]
fn a_web_identity_reads_its_token_each_time_and_asks_sts() {
    let endpoint = Endpoint::regional(STS, "eu-west-1").unwrap();
    let asked = AssumeRoleWithWebIdentity::new(ROLE, SESSION_NAME);
    let http = ScriptedHttp::default().answering(Method::Post, STS_URL, answer(200, STS_ANSWER));
    let secrets = FakeSecrets::default().with("AWS_WEB_IDENTITY_TOKEN", "the jwt");
    let identity = WebIdentity::new(asked.clone(), endpoint.clone(), secrets, &http);
    let read = answered(identity.credentials()).unwrap().unwrap();
    assert_eq!(read.until(), Some(at(LATER)));
    http.finish().unwrap();
    let body = String::from_utf8(http.sent()[0].body.clone()).unwrap();
    assert!(body.ends_with("&WebIdentityToken=the%20jwt"), "{body}");
    let unasked = ScriptedHttp::default();
    let tokenless = WebIdentity::new(asked, endpoint, FakeSecrets::default(), &unasked);
    let refused = answered(tokenless.credentials()).unwrap().unwrap_err();
    assert_eq!(refused.reason(), CredentialsKind::Unset);
    unasked.finish().unwrap();
}

#[test]
fn the_provider_the_variables_name_is_chosen_as_the_sdks_choose() {
    const KEYS: &[(&str, &str)] = &[
        ("AWS_ACCESS_KEY_ID", "the id"),
        ("AWS_WEB_IDENTITY_TOKEN_FILE", "/token"),
        ("AWS_ROLE_ARN", ROLE),
        ("AWS_CONTAINER_CREDENTIALS_RELATIVE_URI", "/x"),
    ];
    const FILED: &[(&str, &str)] = &[
        ("AWS_ACCESS_KEY_ID", ""),
        ("AWS_ACCESS_KEY_ID_FILE", "/run/secrets/id"),
        ("AWS_CONTAINER_CREDENTIALS_RELATIVE_URI", "/x"),
    ];
    const IDENTITY: &[(&str, &str)] = &[
        ("AWS_ACCESS_KEY_ID", ""),
        ("AWS_WEB_IDENTITY_TOKEN_FILE", "/token"),
        ("AWS_ROLE_ARN", ROLE),
        ("AWS_CONTAINER_CREDENTIALS_RELATIVE_URI", "/x"),
    ];
    const RELATIVE: &[(&str, &str)] = &[
        ("AWS_WEB_IDENTITY_TOKEN_FILE", ""),
        (
            "AWS_CONTAINER_CREDENTIALS_RELATIVE_URI",
            "/v2/credentials/task",
        ),
    ];
    const FULL: &[(&str, &str)] = &[(
        "AWS_CONTAINER_CREDENTIALS_FULL_URI",
        "http://169.254.170.2/v2/credentials/task",
    )];
    const NO_ROLE: &[(&str, &str)] = &[("AWS_WEB_IDENTITY_TOKEN_FILE", "/token")];
    const ELSEWHERE: &[(&str, &str)] = &[(
        "AWS_CONTAINER_CREDENTIALS_FULL_URI",
        "http://creds.example/x",
    )];
    let secrets = FakeSecrets::default()
        .with("AWS_ACCESS_KEY_ID", "the id")
        .with("AWS_SECRET_ACCESS_KEY", "the secret")
        .with("AWS_WEB_IDENTITY_TOKEN", "the jwt");
    let http = ScriptedHttp::default()
        .answering(
            Method::Post,
            "https://sts.us-east-1.amazonaws.com/",
            answer(200, STS_ANSWER),
        )
        .answering(Method::Get, ECS, answer(200, ANSWERED))
        .answering(Method::Get, ECS, answer(200, ANSWERED));
    let chosen = |set| Configured::read(vars(set), secrets.clone(), &http);
    for (set, printed, until) in [
        (KEYS, "Environment { .. }".to_owned(), None),
        (FILED, "Environment { .. }".to_owned(), None),
        (
            IDENTITY,
            format!(
                "WebIdentity {{ role_arn: {ROLE:?}, endpoint: \"https://sts.us-east-1.amazonaws.com\", .. }}"
            ),
            Some(at(LATER)),
        ),
        (
            RELATIVE,
            format!("Container {{ endpoint: {ECS:?}, .. }}"),
            Some(at(LATER)),
        ),
        (
            FULL,
            format!("Container {{ endpoint: {ECS:?}, .. }}"),
            Some(at(LATER)),
        ),
    ] {
        let provider = chosen(set).unwrap();
        assert_eq!(format!("{provider:?}"), printed);
        let read = answered(provider.credentials()).unwrap().unwrap();
        assert_eq!(read.until(), until, "{printed}");
    }
    http.finish().unwrap();
    for (set, kind) in [
        (NO_ROLE, CredentialsKind::Unset),
        (ELSEWHERE, CredentialsKind::NotAllowed),
    ] {
        assert_eq!(chosen(set).unwrap_err().reason(), kind);
    }
    let none = chosen(&[]).unwrap_err();
    assert_eq!(none.reason(), CredentialsKind::Unset);
    assert_eq!(
        none.detail(),
        "none of AWS_ACCESS_KEY_ID, AWS_WEB_IDENTITY_TOKEN_FILE, AWS_CONTAINER_CREDENTIALS_RELATIVE_URI and AWS_CONTAINER_CREDENTIALS_FULL_URI is set"
    );
}
