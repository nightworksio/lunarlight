use lunarlight_testkit::exchange::response;

use super::*;
use crate::testing::{mastodon, slack};

fn read(body: &str) -> Result<StatusLimits, Error> {
    mastodon().read_status_limits(&response(200, &[], body))
}

#[test]
fn a_mastodon_server_is_asked_what_it_allows() {
    let request = mastodon().status_limits().unwrap();
    assert_eq!(
        request.url.expose().as_str(),
        "https://social.example/api/v2/instance"
    );
    assert_eq!(request.most, Some(MOST_ANSWER_BYTES));
    assert!(request.headers.get("Authorization").is_some());
    let unsupported = |error: Error| assert_eq!(error.reason(), Kind::Unsupported);
    unsupported(slack().status_limits().unwrap_err());
    let answer = response(200, &[], "{}");
    unsupported(slack().read_status_limits(&answer).unwrap_err());
}

#[test]
fn what_a_server_allows_is_read_where_it_says_both() {
    let allowed = read(
        r#"{"configuration":{"statuses":{"max_characters":5000,"characters_reserved_per_url":30}}}"#,
    )
    .unwrap();
    assert_eq!((allowed.characters(), allowed.url_length()), (5000, 30));
    let least =
        r#"{"configuration":{"statuses":{"max_characters":1,"characters_reserved_per_url":0}}}"#;
    let least = read(least).unwrap();
    assert_eq!((least.characters(), least.url_length()), (1, 0));
    for statuses in [
        r#"{"max_characters":0,"characters_reserved_per_url":23}"#,
        r#"{"max_characters":-1,"characters_reserved_per_url":23}"#,
        r#"{"max_characters":"500","characters_reserved_per_url":23}"#,
        r#"{"max_characters":500.5,"characters_reserved_per_url":23}"#,
        r#"{"max_characters":500}"#,
        r#"{"characters_reserved_per_url":23}"#,
    ] {
        let error = read(&format!(r#"{{"configuration":{{"statuses":{statuses}}}}}"#));
        let error = error.unwrap_err();
        assert_eq!(
            (error.reason(), error.status()),
            (Kind::Refused, Some(200)),
            "{statuses}"
        );
    }
    for body in ["{}", r#"{"configuration":{}}"#, "[]", "<html>"] {
        assert_eq!(read(body).unwrap_err().reason(), Kind::Refused, "{body}");
    }
    let old = response(404, &[], r#"{"error":"Not Found"}"#);
    let error = mastodon().read_status_limits(&old).unwrap_err();
    assert_eq!(error.status(), Some(404));
}

#[test]
fn a_mastodon_account_says_whether_it_approves_its_followers() {
    let locked = |body: &str| {
        let answer = response(200, &[], body);
        mastodon().read_whoami(&answer).unwrap().locked()
    };
    assert_eq!(locked(r#"{"id":"1","locked":true}"#), Some(true));
    assert_eq!(locked(r#"{"id":"1","locked":false}"#), Some(false));
    assert_eq!(locked(r#"{"id":"1"}"#), None);
    assert_eq!(locked(r#"{"id":"1","locked":"yes"}"#), None);
    assert_eq!(Account::kept(Vendor::Mastodon, "1").unwrap().locked(), None);
    // No other vendor's member of that name says so.
    let answer = response(200, &[], r#"{"user_id":"@bot:m.example","locked":true}"#);
    let account = crate::testing::matrix().read_whoami(&answer).unwrap();
    assert_eq!(account.locked(), None);
}
