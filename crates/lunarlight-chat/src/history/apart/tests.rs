use lunarlight_testkit::exchange::response;
use serde_json::{Value as Json, json};

use super::*;
use crate::Target;
use crate::history::{Account, Cursor};
use crate::testing::{UNREADABLE, matrix, matrix_text, nested, secret, slack};

fn read(target: &Target, account: &Account, body: &str) -> Option<Page> {
    target.read_history(account, &response(200, &[], body)).ok()
}

/// A Matrix page of `events`, each as it is written.
fn room(events: &[&str]) -> String {
    format!(
        r#"{{"start":"t1","chunk":[{}],"state":[{}],"end":"t2"}}"#,
        events.join(","),
        nested(5_000)
    )
}

#[test]
fn an_event_that_cannot_be_read_hides_no_message_of_a_matrix_page() {
    let own = Account::kept(Vendor::Matrix, "@bot:example.org").unwrap();
    let event = |id: &str| matrix_text(id, "@bot:example.org", "posted").to_string();
    let (first, second) = (event("$1"), event("$2"));
    let deep = nested(5_000);
    for unread in UNREADABLE.into_iter().chain([deep.as_str()]) {
        for events in [
            [unread, &first, &second],
            [&first, unread, &second],
            [&first, &second, unread],
        ] {
            let page = read(&matrix(), &own, &room(&events)).unwrap();
            let ids: Vec<_> = page
                .found()
                .iter()
                .map(|found| found.posted().id())
                .collect();
            assert_eq!(ids, [Some("$1"), Some("$2")]);
            assert_eq!(page.unreadable(), 1);
            assert_eq!(page.next().map(Cursor::as_str), Some("t2"));
        }
    }
    let page = read(&matrix(), &own, &room(&[&first, &second])).unwrap();
    assert_eq!((page.found().len(), page.unreadable()), (2, 0));
    // What is around the events is read as strictly as any answer.
    for body in [
        r#"{"chunk":[{}],"chunk":[]}"#,
        r#"{"chunk":[{}],"end":}"#,
        r#"{"chunk":{"a":{}}}"#,
    ] {
        assert_eq!(read(&matrix(), &own, body), None, "{body}");
    }
}

#[test]
fn a_notice_that_cannot_be_read_hides_no_notice_of_a_gotify_page() {
    let server = Target::gotify("https://push.example", secret("app"))
        .and_then(|server| server.reading_with(secret("client")))
        .unwrap();
    let notice = |id: u64, extras: &str| {
        format!(r#"{{"id":{id},"appid":5,"message":"x","extras":{extras}}}"#)
    };
    let paging = r#"{"size":3,"since":2,"limit":50,"next":"/message?limit=50&since=2"}"#;
    let body = format!(
        r#"{{"paging":{paging},"messages":[{},{},{}]}}"#,
        notice(4, "{}"),
        notice(3, &nested(5_000)),
        notice(2, "null"),
    );
    let page = read(&server, &Account::of_server(), &body).unwrap();
    let ids: Vec<_> = page
        .found()
        .iter()
        .map(|found| found.posted().id())
        .collect();
    assert_eq!(ids, [Some("4"), Some("2")]);
    assert_eq!(page.unreadable(), 1);
    assert_eq!(page.next().map(Cursor::as_str), Some("2"));
}

#[test]
fn a_page_whose_vendor_writes_each_message_itself_is_read_as_it_is() {
    for vendor in [Vendor::Slack, Vendor::Discord, Vendor::Mastodon] {
        assert!(matches!(apart(vendor, b"["), Some(Cow::Borrowed(b"["))));
    }
    let account = Account::kept(Vendor::Slack, "B1").unwrap();
    let body: Json = json!({ "ok": true, "messages": [{ "ts": "1.1", "bot_id": "B1" }] });
    let page = read(&slack(), &account, &body.to_string()).unwrap();
    assert_eq!((page.found().len(), page.unreadable()), (1, 0));
}
