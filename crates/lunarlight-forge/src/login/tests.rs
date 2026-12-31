use lunarlight_secret::Secret;

use super::*;
use crate::api::Token;
use crate::testing::asked;

/// An account, as GitHub and Forgejo answer the token's own.
const HUB: &str = r#"{"id": 583231, "login": "octocat", "name": "The Octocat",
    "full_name": "Mona Lisa", "email": "public@example.com"}"#;

/// An account, as GitLab answers the token's own, its address confirmed.
const LAB: &str = r#"{"id": 7, "username": "ana", "name": "Ana Vidal",
    "email": "ana@example.com", "confirmed_at": "2024-01-02T03:04:05Z"}"#;

/// A job, as GitLab answers a job token's own.
const JOB: &str = r#"{"id": 8, "status": "running",
    "user": {"id": 7, "username": "ana", "name": "Ana Vidal"}}"#;

fn read(found: &Login) -> (u64, &str, Option<&str>) {
    (found.id(), found.login(), found.name())
}

fn job() -> Api {
    let token = Secret::new("not-a-real-token".to_owned());
    Api::gitlab().token(Token::Job(token)).unwrap()
}

#[test]
fn a_login_is_read_in_one_request_with_no_addresses() {
    for (api, name) in [
        (Api::github(), "The Octocat"),
        (Api::codeberg(), "Mona Lisa"),
    ] {
        let (sent, found) = asked(api.login(), &[(200, HUB)]);
        assert_eq!(sent, [format!("GET {}/user", api.base())]);
        assert_eq!(read(&found.unwrap()), (583_231, "octocat", Some(name)));
    }
    let api = Api::gitlab();
    let (sent, found) = asked(api.login(), &[(200, LAB)]);
    assert_eq!(sent, ["GET https://gitlab.com/api/v4/user"]);
    assert_eq!(read(&found.unwrap()), (7, "ana", Some("Ana Vidal")));
}

#[test]
fn a_gitlab_job_token_is_asked_for_its_job() {
    let (sent, found) = asked(job().login(), &[(200, JOB)]);
    assert_eq!(sent, ["GET https://gitlab.com/api/v4/job"]);
    assert_eq!(read(&found.unwrap()), (7, "ana", Some("Ana Vidal")));
    let request = job().login().start();
    assert!(request.headers.get("JOB-TOKEN").is_some());
    let token = Secret::new("not-a-real-token".to_owned());
    let hub = Api::github().token(Token::Job(token)).unwrap();
    let (sent, _) = asked(hub.login(), &[(200, HUB)]);
    assert_eq!(sent, ["GET https://api.github.com/user"]);
}

#[test]
fn what_is_no_login_is_refused() {
    let long = format!(
        r#"{{"id": 1, "login": "{}"}}"#,
        "a".repeat(MOST_LOGIN.saturating_add(1))
    );
    let named = format!(
        r#"{{"id": 1, "login": "a", "name": "{}"}}"#,
        "a".repeat(MOST_DISPLAY_NAME.saturating_add(1))
    );
    let job_long = format!(
        r#"{{"user": {{"id": 1, "username": "{}"}}}}"#,
        "a".repeat(MOST_LOGIN.saturating_add(1))
    );
    let job_named = format!(
        r#"{{"user": {{"id": 1, "username": "a", "name": "{}"}}}}"#,
        "a".repeat(MOST_DISPLAY_NAME.saturating_add(1))
    );
    for (api, answer, refused) in [
        (Api::github(), (403, "{}"), Kind::Forbidden),
        (Api::github(), (200, long.as_str()), Kind::TooLong),
        (Api::github(), (200, named.as_str()), Kind::TooLong),
        (
            Api::github(),
            (200, r#"{"id": -1, "login": "a"}"#),
            Kind::Malformed,
        ),
        (job(), (200, r#"{"id": 8}"#), Kind::Malformed),
        (job(), (200, job_long.as_str()), Kind::TooLong),
        (job(), (200, job_named.as_str()), Kind::TooLong),
    ] {
        let (_, found) = asked(api.login(), &[answer]);
        assert_eq!(found.unwrap_err().reason(), refused, "{answer:?}");
    }
    let (_, found) = asked(
        job().login(),
        &[(200, r#"{"user": {"id": 1, "username": "a"}}"#)],
    );
    assert_eq!(read(&found.unwrap()), (1, "a", None));
}

#[test]
fn a_login_and_a_name_as_long_as_may_be_are_read() {
    let (login, name) = ("a".repeat(MOST_LOGIN), "n".repeat(MOST_DISPLAY_NAME));
    let answer = format!(r#"{{"id": 1, "login": "{login}", "name": "{name}"}}"#);
    let (_, found) = asked(Api::github().login(), &[(200, answer.as_str())]);
    assert_eq!(
        read(&found.unwrap()),
        (1, login.as_str(), Some(name.as_str()))
    );
}
