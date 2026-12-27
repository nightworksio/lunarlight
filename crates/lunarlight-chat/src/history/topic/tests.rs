use lunarlight_http::Method;
use lunarlight_testkit::exchange::response;

use super::*;
use crate::Post;
use crate::testing::{secret, slack};

fn topic() -> Target {
    Target::ntfy("https://ntfy.example", secret("alerts"), None).unwrap()
}

fn read(body: &str) -> Result<Page, Error> {
    topic().read_history(&Account::of_topic(), &response(200, &[], body))
}

/// The ids of what `body` holds, as a page finds them.
fn ids(body: &str) -> Vec<String> {
    let page = read(body).unwrap();
    let id = |found: &Found| found.posted().id().unwrap().to_owned();
    page.found().iter().map(id).collect()
}

#[test]
fn a_topic_is_asked_for_whole_or_after_a_notice_and_never_shown() {
    let everyone = Account::of_topic();
    assert_eq!((everyone.vendor(), everyone.id()), (Vendor::Ntfy, None));
    let request = topic().history(&everyone, None).unwrap();
    assert_eq!(request.method, Method::Get);
    assert_eq!(
        request.url.expose().as_str(),
        "https://ntfy.example/alerts/json?poll=1&since=all"
    );
    assert_eq!(request.most, Some(MOST_TOPIC_BYTES));
    assert!(!format!("{request:?}{request}").contains("alerts"));
    let after = Cursor::new("sPs71M8A2T");
    let request = topic().history(&everyone, Some(&after)).unwrap();
    assert!(request.url.expose().ends_with("since=sPs71M8A2T"));
    // A cursor is a value and not a part of the query.
    let request = topic()
        .history(&everyone, Some(&Cursor::new("a&b")))
        .unwrap();
    assert!(request.url.expose().ends_with("since=a%26b"));
}

#[test]
fn a_topic_is_read_with_its_login() {
    let request = topic()
        .logged_in("ann", &secret("pw"))
        .unwrap()
        .history(&Account::of_topic(), None)
        .unwrap();
    let login = request.headers.get("Authorization").unwrap();
    assert_eq!(login.expose().as_str(), "Basic YW5uOnB3");
}

#[test]
fn notices_are_found_newest_first_each_with_its_marker() {
    let page = read(concat!(
        r#"{"id":"open1","time":1,"event":"open","topic":"alerts"}"#,
        "\n",
        r#"{"id":"a1","time":2,"event":"message","message":"x","click":"https://e.org/1#lunarlight-r.m-1"}"#,
        "\n\n",
        r#"{"id":"b2","time":3,"event":"message","message":"y"}"#,
        "\n",
    ))
    .unwrap();
    let found: Vec<_> = page
        .found()
        .iter()
        .map(|found| (found.posted().id(), found.marker(), found.route()))
        .collect();
    assert_eq!(
        found,
        [
            (Some("b2"), None, None),
            (Some("a1"), Some("m-1"), Some("r"))
        ]
    );
    assert_eq!(page.marked("m-1").unwrap().posted().id(), Some("a1"));
    assert_eq!(page.next(), None);
    assert!(!page.truncated());
}

#[test]
fn a_notice_deleted_since_is_not_found_and_one_posted_after_it_is() {
    let of = |id: &str, sequence: &str, event: &str| {
        format!(r#"{{"id":"{id}","sequence_id":"{sequence}","event":"{event}"}}"#)
    };
    let kept = r#"{"id":"a","event":"message"}"#;
    let gone = of("d", "a", "message_delete");
    assert_eq!(ids(&format!("{kept}\n{gone}")), Vec::<String>::new());
    let first = of("b", "s", "message");
    let again = of("c", "s", "message");
    let deleted = of("d", "s", "message_delete");
    assert_eq!(ids(&format!("{first}\n{deleted}\n{again}")), ["c"]);
    let cleared = of("d", "s", "message_clear");
    assert_eq!(ids(&format!("{first}\n{cleared}")), ["b"]);
}

#[test]
fn an_empty_topic_holds_nothing_and_an_id_not_ntfy_s_is_not_found() {
    assert_eq!(ids(""), Vec::<String>::new());
    assert_eq!(
        ids(r#"{"id":"a-b","event":"message"}"#),
        Vec::<String>::new()
    );
}

#[test]
fn a_topic_not_given_whole_says_so() {
    for (said, truncated) in [("1", true), ("0", false)] {
        let answer = response(200, &[("X-Messages-Truncated", said)], "");
        let page = topic().read_history(&Account::of_topic(), &answer);
        assert_eq!(page.unwrap().truncated(), truncated);
    }
}

#[test]
fn a_topic_not_read_is_refused_and_not_read_as_empty() {
    for body in [
        "<html>",
        r#"{"id":"a"}"#,
        r#"{"id":"a","id":"b","event":"message"}"#,
        "{\"id\":\"a\",\"event\":\"message\"}\n{\"id\"",
    ] {
        let refused = read(body).unwrap_err();
        assert_eq!(
            (refused.reason(), refused.status()),
            (Kind::Refused, Some(200))
        );
    }
    let blank = |bytes: usize| read(&" ".repeat(bytes)).map(|page| page.found().len());
    assert_eq!(blank(MOST_TOPIC_BYTES), Ok(0));
    assert_eq!(
        blank(MOST_TOPIC_BYTES + 1).unwrap_err().reason(),
        Kind::Refused
    );
    let forbidden = response(403, &[], r#"{"code":40301,"http":403,"error":"forbidden"}"#);
    let refused = topic().read_history(&Account::of_topic(), &forbidden);
    assert_eq!(refused.unwrap_err().reason(), Kind::AuthFailed);
}

#[test]
fn an_account_of_another_vendor_is_refused_and_a_topic_s_elsewhere() {
    let theirs = Account::kept(Vendor::Slack, "B1").unwrap();
    let refused = topic().history(&theirs, None);
    assert_eq!(refused.unwrap_err().reason(), Kind::BadId);
    let refused = topic().read_history(&theirs, &response(200, &[], ""));
    assert_eq!(refused.unwrap_err().reason(), Kind::BadId);
    let refused = slack().history(&Account::of_topic(), None);
    assert_eq!(refused.unwrap_err().reason(), Kind::BadId);
}

#[test]
fn a_marker_is_written_on_the_link_a_notice_opens() {
    let post = Post::new("t", "x").unwrap().marker("m-1").unwrap();
    assert!(!topic().cut(&post).unwrap().marked());
    let thread = topic().cut(&post.link("https://e.org/1").unwrap()).unwrap();
    assert!(thread.marked());
    let request = topic().request(&thread, 0, &[]).unwrap();
    let body: serde_json::Value = serde_json::from_slice(&request.body).unwrap();
    assert_eq!(body["click"], "https://e.org/1#lunarlight-m-1");
}
