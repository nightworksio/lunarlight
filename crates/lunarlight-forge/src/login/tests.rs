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
        (Api::codeberg(), (403, "{}"), Kind::Forbidden),
        (job(), (403, "{}"), Kind::Forbidden),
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

#[test]
fn an_account_is_read_by_its_login_or_its_number_where_each_forge_tells_one() {
    let (lab_list, search) = (format!("[{LAB}]"), format!(r#"{{"data": [{HUB}]}}"#));
    for (api, id, by_login, listed, by_id, one, name) in [
        (
            Api::github(),
            583_231,
            "https://api.github.com/users/Octocat",
            HUB,
            "https://api.github.com/user/583231",
            HUB,
            "The Octocat",
        ),
        (
            Api::codeberg(),
            583_231,
            "https://codeberg.org/api/v1/users/Octocat",
            HUB,
            "https://codeberg.org/api/v1/users/search?uid=583231",
            search.as_str(),
            "Mona Lisa",
        ),
        (
            Api::gitlab(),
            7,
            "https://gitlab.com/api/v4/users?username=Ana",
            lab_list.as_str(),
            "https://gitlab.com/api/v4/users/7",
            LAB,
            "Ana Vidal",
        ),
    ] {
        let login = if id == 7 { "Ana" } else { "Octocat" };
        let flow = api.account(login).unwrap();
        let (sent, found) = asked(flow, &[(200, listed)]);
        assert_eq!(sent, [format!("GET {by_login}")]);
        let found = found.unwrap().unwrap();
        assert_eq!(
            read(&found),
            (id, login.to_lowercase().as_str(), Some(name))
        );
        let (sent, again) = asked(api.account_by_id(id).unwrap(), &[(200, one)]);
        assert_eq!(sent, [format!("GET {by_id}")]);
        assert_eq!(again.unwrap(), Some(found));
        for flow in [api.account(login), api.account_by_id(id)] {
            let (_, gone) = asked(flow.unwrap(), &[(404, "{}")]);
            assert_eq!(gone.unwrap(), None);
        }
        let (_, refused) = asked(api.account(login).unwrap(), &[(403, "{}")]);
        assert_eq!(refused.unwrap_err().reason(), Kind::Forbidden);
        for bad in ["", "..", "a/b", "a b"] {
            let refused = api.account(bad).map(|_| ()).unwrap_err();
            assert_eq!(refused.reason(), Kind::BadName, "{bad}");
        }
        let past = api.account_by_id(crate::MOST_NUMBER + 1).map(|_| ());
        assert_eq!(past.unwrap_err().reason(), Kind::BadName);
    }
}

/// A forge that does not take the search as it was asked lists everybody,
/// and the first of them is nobody that was asked for.
#[test]
fn an_account_found_by_a_search_is_the_one_asked_for() {
    let others = r#"[{"id": 1, "username": "root"}, {"id": 7, "username": "ANA"}]"#;
    let (_, found) = asked(Api::gitlab().account("ana").unwrap(), &[(200, others)]);
    assert_eq!(found.unwrap().map(|found| found.id()), Some(7));
    let (_, none) = asked(Api::gitlab().account("eve").unwrap(), &[(200, others)]);
    assert_eq!(none.unwrap(), None);
    let all = r#"{"data": [{"id": 1, "login": "root"}, {"id": 7, "login": "ana"}]}"#;
    let (_, found) = asked(Api::codeberg().account_by_id(7).unwrap(), &[(200, all)]);
    assert_eq!(found.unwrap().map(|found| found.id()), Some(7));
    let (_, none) = asked(Api::codeberg().account_by_id(2).unwrap(), &[(200, all)]);
    assert_eq!(none.unwrap(), None);
    let long = format!(
        r#"[{{"id": 1, "username": "{}"}}]"#,
        "a".repeat(MOST_LOGIN + 1)
    );
    let (_, refused) = asked(Api::gitlab().account("eve").unwrap(), &[(200, &long)]);
    assert_eq!(refused.unwrap_err().reason(), Kind::TooLong);
}

/// What GitHub answers a job's `GITHUB_TOKEN`, by REST and by GraphQL.
const INTEGRATION: &str = r#"{"message":"Resource not accessible by integration"}"#;
const VIEWED: &str = r#"{"data":{"viewer":{"login":"github-actions[bot]","databaseId":41898282,"__typename":"User"}}}"#;

#[test]
fn an_installation_s_token_is_asked_of_github_s_graphql_api_once() {
    let server = Api::at(Forge::GitHub, "https://ghe.example/api/v3").unwrap();
    for (api, graphql) in [
        (Api::github(), "https://api.github.com/graphql"),
        (server, "https://ghe.example/api/graphql"),
    ] {
        let (sent, found) = asked(api.login(), &[(403, INTEGRATION), (200, VIEWED)]);
        assert_eq!(
            sent,
            [
                format!("GET {}/user", api.base()),
                format!("POST {graphql}")
            ]
        );
        let found = found.unwrap();
        assert_eq!(read(&found), (41_898_282, "github-actions[bot]", None));
    }
}

#[test]
fn a_token_both_apis_refuse_is_told_the_first_refusal() {
    let declined = r#"{"data":null,"errors":[{"type":"FORBIDDEN","message":"no"}]}"#;
    for second in [(200, declined), (403, "{}"), (200, r#"{"data":null}"#)] {
        let (sent, found) = asked(Api::github().login(), &[(403, INTEGRATION), second]);
        assert_eq!(sent.len(), 2);
        let refused = found.unwrap_err();
        assert_eq!(refused.reason(), Kind::Forbidden, "{second:?}");
        assert_eq!(refused.status(), Some(403), "{second:?}");
        assert!(
            refused.to_string().contains("not accessible"),
            "{second:?}: {refused}"
        );
    }
    let limited = r#"{"data":null,"errors":[{"type":"RATE_LIMITED","message":"slow"}]}"#;
    let long = format!(
        r#"{{"data":{{"viewer":{{"login":"{}","databaseId":1}}}}}}"#,
        "a".repeat(MOST_LOGIN.saturating_add(1))
    );
    for (second, kind) in [
        ((200, limited), Kind::RateLimited),
        ((500, "{}"), Kind::Answered),
        ((200, long.as_str()), Kind::TooLong),
        (
            (
                200,
                r#"{"data":{"viewer":{"login":"a","databaseId":null}}}"#,
            ),
            Kind::Malformed,
        ),
    ] {
        let (_, found) = asked(Api::github().login(), &[(403, INTEGRATION), second]);
        assert_eq!(found.unwrap_err().reason(), kind, "{second:?}");
    }
    // A limit is no refusal of the token, and nothing more is asked.
    let limit = r#"{"message":"You have exceeded a secondary rate limit"}"#;
    let (sent, found) = asked(Api::github().login(), &[(403, limit)]);
    assert_eq!(sent.len(), 1);
    assert_eq!(found.unwrap_err().reason(), Kind::RateLimited);
}
