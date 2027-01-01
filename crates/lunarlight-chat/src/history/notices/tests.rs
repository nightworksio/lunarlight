use lunarlight_http::Method;
use lunarlight_testkit::exchange::{header, response};
use serde_json::{Value as Json, json};

use super::*;
use crate::history::{MOST_PAGE_BYTES, Page};
use crate::testing::{bodies, no_lists, secret, slack};
use crate::{MOST_ID_BYTES, Post};

/// A server that posts alone.
fn posting() -> Target {
    Target::gotify("https://push.example/g/", secret("app-hidden")).unwrap()
}

/// A server whose notices are read back too.
fn server() -> Target {
    posting().reading_with(secret("client-hidden")).unwrap()
}

fn application(id: &str) -> Account {
    Account::kept(Vendor::Gotify, id).unwrap()
}

/// A notice as Gotify writes one.
fn notice(id: u64, app: u64, extras: &Json) -> Json {
    json!({
        "id": id, "appid": app, "message": "x", "title": "t", "priority": 5,
        "date": "2026-02-27T19:36:10.5045044+01:00", "extras": extras
    })
}

/// A page of `messages` that names `paging`.
fn page(messages: &Json, paging: &Json) -> String {
    json!({ "messages": messages, "paging": paging }).to_string()
}

fn read(account: &Account, body: String) -> Result<Page, Error> {
    server().read_history(account, &response(200, &[], body))
}

/// The ids of the notices `page` found.
fn ids(page: &Page) -> Vec<&str> {
    page.found()
        .iter()
        .filter_map(|found| found.posted().id())
        .collect()
}

#[test]
fn the_newest_notices_are_asked_of_the_server_or_of_one_application() {
    let whole = Account::of_server();
    assert_eq!((whole.vendor(), whole.id()), (Vendor::Gotify, None));
    let cursor = Cursor::new("25");
    let odd = Cursor::new("2&limit=9");
    for (account, cursor, url) in [
        (&whole, None, "https://push.example/g/message?limit=50"),
        (
            &whole,
            Some(&cursor),
            "https://push.example/g/message?limit=50&since=25",
        ),
        // A cursor is a value and not a part of the query.
        (
            &whole,
            Some(&odd),
            "https://push.example/g/message?limit=50&since=2%26limit%3D9",
        ),
        (
            &application("7"),
            None,
            "https://push.example/g/application/7/message?limit=50",
        ),
        (
            &application("7"),
            Some(&cursor),
            "https://push.example/g/application/7/message?limit=50&since=25",
        ),
    ] {
        let request = server().history(account, cursor).unwrap();
        assert_eq!(request.method, Method::Get);
        assert_eq!(request.url.expose().as_str(), url);
        assert_eq!(request.most, Some(MOST_PAGE_BYTES));
        assert_eq!(request.body, b"");
    }
}

#[test]
fn each_token_is_carried_by_what_it_is_for_and_neither_is_shown() {
    let target = server().identified("app/1");
    let asked = target.history(&Account::of_server(), None).unwrap();
    assert_eq!(
        header(&asked, "x-gotify-key").as_deref(),
        Some("client-hidden")
    );
    assert_eq!(header(&asked, "authorization"), None);
    assert_eq!(header(&asked, "user-agent").as_deref(), Some("app/1"));
    let thread = target.cut(&Post::new("t", "x").unwrap()).unwrap();
    let posted = target.request(&thread, 0, &[]).unwrap();
    assert_eq!(
        header(&posted, "x-gotify-key").as_deref(),
        Some("app-hidden")
    );
    let one = Posted::kept(Vendor::Gotify, "25").unwrap();
    let looked = target.message(&one).unwrap();
    assert_eq!(
        header(&looked, "x-gotify-key").as_deref(),
        Some("client-hidden")
    );
    let refused = target.read_history(
        &Account::of_server(),
        &response(401, &[], r#"{"error":"Unauthorized","errorCode":401}"#),
    );
    let refused = refused.unwrap_err();
    assert_eq!(refused.reason(), Kind::AuthFailed);
    let shown = format!(
        "{target:?}{asked:?}{asked}{posted:?}{posted}{looked:?}{looked}{refused:?}{refused}"
    );
    assert!(!shown.contains("hidden"), "{shown}");
    // An application given another token is read back as it was.
    let signed = target.signed(secret("another")).unwrap();
    let asked = signed.history(&Account::of_server(), None).unwrap();
    assert_eq!(
        header(&asked, "x-gotify-key").as_deref(),
        Some("client-hidden")
    );
}

#[test]
fn a_server_without_a_client_token_reads_nothing_back() {
    let one = Posted::kept(Vendor::Gotify, "25").unwrap();
    for account in [Account::of_server(), application("7")] {
        let refused = posting().history(&account, None).unwrap_err();
        assert_eq!(refused.reason(), Kind::Unsupported);
        let body = page(&json!([]), &json!({}));
        let refused = posting().read_history(&account, &response(200, &[], body));
        assert_eq!(refused.unwrap_err().reason(), Kind::Unsupported);
    }
    let refused = posting().message(&one).unwrap_err();
    assert_eq!(refused.reason(), Kind::Unsupported);
}

#[test]
fn a_client_token_is_gotify_s_alone_and_one_a_header_carries() {
    let refused = slack().reading_with(secret("c")).unwrap_err();
    assert_eq!(refused.reason(), Kind::Unsupported);
    for token in ["", "a\nb", " a"] {
        let refused = posting().reading_with(secret(token)).unwrap_err();
        assert_eq!(
            (refused.reason(), refused.vendor()),
            (Kind::BadToken, Some(Vendor::Gotify))
        );
    }
}

#[test]
fn an_account_of_another_vendor_or_of_no_number_is_refused() {
    for account in [
        Account::of_topic(),
        Account::kept(Vendor::Slack, "7").unwrap(),
        application("x"),
        application("7/message"),
        application("-7"),
    ] {
        let refused = server().history(&account, None).unwrap_err();
        assert_eq!(refused.reason(), Kind::BadId);
        let body = page(&json!([]), &json!({}));
        assert_eq!(read(&account, body).unwrap_err().reason(), Kind::BadId);
    }
    let refused = slack().history(&Account::of_server(), None).unwrap_err();
    assert_eq!(refused.reason(), Kind::BadId);
}

#[test]
fn notices_are_found_newest_first_with_their_application_and_their_marker() {
    let marked = json!({
        "client::display": { "contentType": "text/markdown" },
        "lunarlight::mark": { "marker": "m-1", "route": "r" }
    });
    let messages = json!([
        notice(27, 7, &marked),
        notice(26, 8, &json!({ "other::mark": { "marker": "m-2" } })),
        notice(25, 7, &Json::Null),
    ]);
    let body = page(
        &messages,
        &json!({ "size": 3, "since": 0, "limit": 50, "next": "" }),
    );
    let all = read(&Account::of_server(), body.clone()).unwrap();
    let told: Vec<_> = all
        .found()
        .iter()
        .map(|found| (found.app(), found.marker(), found.route()))
        .collect();
    assert_eq!(
        told,
        [
            (Some("7"), Some("m-1"), Some("r")),
            (Some("8"), None, None),
            (Some("7"), None, None)
        ]
    );
    assert_eq!(ids(&all), ["27", "26", "25"]);
    let found = all.marked("m-1").unwrap();
    assert_eq!(found.posted().id(), Some("27"));
    assert_eq!(found.posted().vendor(), Vendor::Gotify);
    assert!(!found.system());
    assert_eq!(all.next(), None);
    let one = read(&application("7"), body).unwrap();
    assert_eq!(ids(&one), ["27", "25"]);
}

#[test]
fn a_mark_not_written_as_one_marks_nothing() {
    for mark in [
        json!("m-1"),
        json!({ "marker": 1 }),
        json!({ "marker": "M" }),
        json!({ "route": "r" }),
    ] {
        let messages = json!([notice(1, 7, &json!({ "lunarlight::mark": mark }))]);
        let read = read(&Account::of_server(), page(&messages, &json!({}))).unwrap();
        let found = &read.found()[0];
        assert_eq!((found.marker(), found.route()), (None, None), "{mark}");
    }
}

#[test]
fn a_message_that_is_no_notice_is_not_found() {
    let messages = json!([
        { "id": "27", "appid": 7 },
        { "id": 27 },
        { "appid": 7 },
        { "id": -1, "appid": 7 },
        { "id": 1.5, "appid": 7 },
        7
    ]);
    let read = read(&Account::of_server(), page(&messages, &json!({}))).unwrap();
    assert_eq!(read.found().len(), 0);
}

#[test]
fn the_next_page_begins_where_this_one_says_it_ends() {
    let next = |paging: Json| {
        let read = read(&Account::of_server(), page(&json!([]), &paging)).unwrap();
        read.next().map(|next| next.as_str().to_owned())
    };
    assert_eq!(
        next(json!({ "since": 25, "next": "/message?limit=50&since=25" })).as_deref(),
        Some("25")
    );
    // What it names is never followed, wherever it leads.
    assert_eq!(
        next(json!({ "since": 25, "next": "https://elsewhere.example/" })).as_deref(),
        Some("25")
    );
    for last in [
        json!({ "since": 25 }),
        json!({ "since": 25, "next": "" }),
        json!({ "since": 25, "next": null }),
        json!({ "since": 0, "next": "/message?limit=50&since=0" }),
        json!({ "next": "/message?limit=50&since=25" }),
    ] {
        assert_eq!(next(last.clone()), None, "{last}");
    }
}

#[test]
fn a_page_not_read_is_refused_and_not_read_as_empty() {
    let element = notice(27, 7, &json!({}));
    let mut bodies: Vec<String> = no_lists(&element)
        .iter()
        .map(|none| page(none, &json!({})))
        .collect();
    bodies.extend([
        "<html>".to_owned(),
        "[]".to_owned(),
        json!({ "messages": [] }).to_string(),
        json!({ "paging": {} }).to_string(),
        r#"{"messages":[],"messages":[],"paging":{}}"#.to_owned(),
    ]);
    for body in bodies {
        let refused = read(&Account::of_server(), body.clone()).unwrap_err();
        assert_eq!(
            (refused.reason(), refused.status()),
            (Kind::Refused, Some(200)),
            "{body}"
        );
    }
}

#[test]
fn a_notice_is_read_back_by_its_id() {
    let most = u64::MAX - 1;
    for (id, since) in [
        ("25".to_owned(), 26),
        ("0".to_owned(), 1),
        (most.to_string(), u64::MAX),
    ] {
        let one = Posted::kept(Vendor::Gotify, &id).unwrap();
        let request = server().message(&one).unwrap();
        assert_eq!(
            request.url.expose().as_str(),
            format!("https://push.example/g/message?limit=1&since={since}")
        );
        assert_eq!(request.most, Some(MOST_PAGE_BYTES));
    }
    for past in [u64::MAX.to_string(), "9".repeat(MOST_ID_BYTES)] {
        let one = Posted::kept(Vendor::Gotify, &past).unwrap();
        let refused = server().message(&one).unwrap_err();
        assert_eq!(refused.reason(), Kind::BadId, "{past}");
    }
}

#[test]
fn a_notice_that_is_gone_is_answered_with_the_one_before_it_and_not_found() {
    let one = Posted::kept(Vendor::Gotify, "25").unwrap();
    let looked = |account: &Account, messages: &Json| {
        let body = page(messages, &json!({ "since": 0 }));
        let found = server().read_message(account, &one, &response(200, &[], body));
        found.unwrap().map(|found| found.posted().clone())
    };
    let there = json!([notice(25, 7, &json!({}))]);
    let before = json!([notice(24, 7, &json!({}))]);
    let whole = Account::of_server();
    assert_eq!(looked(&whole, &there).as_ref(), Some(&one));
    assert_eq!(looked(&application("7"), &there).as_ref(), Some(&one));
    assert_eq!(looked(&application("8"), &there), None);
    assert_eq!(looked(&whole, &before), None);
    assert_eq!(looked(&whole, &json!([])), None);
    // A server that has no such path has not said the notice is gone.
    let refused = server().read_message(&whole, &one, &response(404, &[], "{}"));
    assert_eq!(refused.unwrap_err().reason(), Kind::Refused);
}

#[test]
fn a_gotify_server_threads_and_pins_nothing() {
    let one = Posted::kept(Vendor::Gotify, "25").unwrap();
    let whole = Account::of_server();
    let answer = response(200, &[], page(&json!([]), &json!({})));
    for refused in [
        server().replies(&whole, &one, None).unwrap_err(),
        server().read_replies(&whole, &one, &answer).unwrap_err(),
        server().read_pinned_messages(&whole, &answer).unwrap_err(),
    ] {
        assert_eq!(refused.reason(), Kind::Unsupported);
    }
}

#[test]
fn a_first_notice_carries_its_marker_whether_or_not_it_has_a_link() {
    let post = Post::new("t", "one\n\ntwo").unwrap().marker("m-1").unwrap();
    let target = posting()
        .marking("org.example")
        .unwrap()
        .limits(crate::Limits::new().first(4).rest(4));
    let written = |post: &Post| {
        let thread = target.cut(post).unwrap();
        assert!(thread.marked());
        let requests: Vec<_> = (0..thread.len())
            .map(|index| target.request(&thread, index, &[]).unwrap())
            .collect();
        bodies(&requests)
    };
    let notices = written(&post);
    assert_eq!(notices.len(), 2);
    assert_eq!(
        notices[0]["extras"]["org.example::mark"],
        json!({ "marker": "m-1" })
    );
    assert_eq!(notices[1]["extras"].get("org.example::mark"), None);
    let linked = post.route("r").unwrap().link("https://e.org/#top").unwrap();
    let notices = written(&linked);
    assert_eq!(
        notices[0]["extras"]["org.example::mark"],
        json!({ "marker": "m-1", "route": "r" })
    );
    assert_eq!(
        notices[0]["extras"]["client::notification"]["click"]["url"],
        "https://e.org/#top"
    );
}
