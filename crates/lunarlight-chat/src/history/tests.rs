use lunarlight_http::IdempotencyKey;
use lunarlight_testkit::exchange::{header, response as answer};
use serde_json::{Value as Json, json};

use super::*;
use crate::Post;
use crate::testing::{discord, mastodon, matrix, no_lists, secret, slack};

fn account(vendor: Vendor, id: &str) -> Account {
    Account::kept(vendor, id).unwrap()
}

fn post() -> Post {
    Post::new("Release 2", "Now ready")
        .unwrap()
        .link("https://example.org/r/2")
        .unwrap()
        .key(&IdempotencyKey::new("k").unwrap())
        .marker("release-2")
        .unwrap()
}

/// The body of the first message `target` writes of `post`.
fn first(target: &Target, post: &Post) -> Json {
    let thread = target.cut(post).unwrap();
    serde_json::from_slice(&target.request(&thread, 0, &[]).unwrap().body).unwrap()
}

#[test]
fn a_marker_and_a_marking_name_are_written_as_each_place_holds_them() {
    for marker in [
        "a",
        "release-2",
        "x_1",
        "m".repeat(MOST_MARKER_BYTES).as_str(),
    ] {
        assert!(marker_value(marker), "{marker}");
    }
    for marker in [
        "",
        "A",
        "a b",
        "a.b",
        "a#b",
        "é",
        "m".repeat(MOST_MARKER_BYTES + 1).as_str(),
    ] {
        assert!(!marker_value(marker), "{marker}");
        assert_eq!(
            Post::new("t", "")
                .unwrap()
                .marker(marker)
                .unwrap_err()
                .reason(),
            Kind::BadMarker
        );
    }
    for name in ["lunarlight", "org.example.app", "a_b2", "a"] {
        assert!(marking_name(name), "{name}");
    }
    for name in [
        "",
        "1a",
        "a.",
        "a-b",
        "A",
        "a_",
        "n".repeat(MOST_MARKING_BYTES + 1).as_str(),
    ] {
        assert!(!marking_name(name), "{name}");
        assert_eq!(slack().marking(name).unwrap_err().reason(), Kind::BadMarker);
    }
    assert_eq!(slack().marking_name(), MARKING);
    assert_eq!(
        slack().marking("org.example").unwrap().marking_name(),
        "org.example"
    );
}

#[test]
fn each_target_that_reads_its_history_writes_the_marker_where_it_keeps_it() {
    let marking = |target: Target| target.marking("org.example").unwrap();
    let slack = marking(slack());
    let written = first(&slack, &post());
    assert_eq!(
        written["metadata"],
        json!({ "event_type": "org_example", "event_payload": { "marker": "release-2" } })
    );
    assert!(slack.cut(&post()).unwrap().marked());
    let matrix = marking(matrix());
    assert_eq!(first(&matrix, &post())["org.example.marker"], "release-2");
    let discord = marking(discord());
    assert_eq!(
        first(&discord, &post())["embeds"][0]["url"],
        "https://example.org/r/2#org.example-release-2"
    );
    let mastodon = marking(mastodon());
    let status = first(&mastodon, &post());
    assert!(
        status["status"]
            .as_str()
            .unwrap()
            .ends_with("https://example.org/r/2#org.example-release-2"),
        "{status}"
    );
    // A later message carries none.
    let long = Post::new("t", "one\n\ntwo")
        .unwrap()
        .key(&IdempotencyKey::new("k").unwrap())
        .marker("m")
        .unwrap();
    // Matrix counts a text with its HTML, so 20 bytes keep one paragraph.
    let narrow = matrix.limits(crate::Limits::new().first(20).rest(20));
    let thread = narrow.cut(&long).unwrap();
    assert_eq!(thread.len(), 2);
    let posted = [Posted::kept(Vendor::Matrix, "$a:m").unwrap()];
    let later: Json =
        serde_json::from_slice(&narrow.request(&thread, 1, &posted).unwrap().body).unwrap();
    assert_eq!(later.get("org.example.marker"), None);
}

#[test]
fn a_marker_is_not_written_where_it_is_not_read_back() {
    let unlinked = Post::new("t", "x").unwrap().marker("m").unwrap();
    let fragment = Post::new("t", "x")
        .unwrap()
        .link("https://example.org/#top")
        .unwrap()
        .marker("m")
        .unwrap();
    for (target, post) in [
        (discord(), &unlinked),
        (discord(), &fragment),
        (mastodon(), &unlinked),
        (
            Target::slack_webhook(secret("https://hooks.slack.com/x")).unwrap(),
            &post(),
        ),
        (
            Target::discord_webhook(secret("https://discord.com/api/webhooks/1/x")).unwrap(),
            &post(),
        ),
        (
            Target::teams_bot("https://smba.example", secret("t"), "a").unwrap(),
            &post(),
        ),
    ] {
        let thread = target.cut(post).unwrap();
        assert!(!thread.marked(), "{:?}", target.vendor());
        let body = String::from_utf8(target.request(&thread, 0, &[]).unwrap().body).unwrap();
        assert!(!body.contains("lunarlight-m"), "{body}");
        assert!(!body.contains("metadata"), "{body}");
    }
    let hook = Target::discord_webhook(secret("https://discord.com/api/webhooks/1/x")).unwrap();
    assert_eq!(
        first(&hook, &post())["embeds"][0]["url"],
        "https://example.org/r/2"
    );
}

#[test]
fn whoami_asks_each_vendor_who_the_token_is() {
    for (target, url) in [
        (slack(), "https://slack.com/api/auth.test"),
        (discord(), "https://discord.com/api/v10/users/@me"),
        (
            matrix(),
            "https://m.example/_matrix/client/v3/account/whoami",
        ),
        (
            mastodon(),
            "https://social.example/api/v1/accounts/verify_credentials",
        ),
    ] {
        let request = target.whoami().unwrap();
        assert_eq!(request.method, Method::Get);
        assert_eq!(request.url.expose().as_str(), url);
        assert_eq!(request.body, b"");
        assert!(header(&request, "authorization").is_some());
        assert!(!format!("{request:?}").contains("hidden"));
    }
    let hook = Target::slack_webhook(secret("https://hooks.slack.com/x")).unwrap();
    assert_eq!(hook.whoami().unwrap_err().reason(), Kind::Unsupported);
}

#[test]
fn whoami_s_answer_names_the_account() {
    for (target, body, id) in [
        (
            slack(),
            r#"{"ok":true,"user_id":"U1","bot_id":"B0123"}"#,
            "B0123",
        ),
        (
            discord(),
            r#"{"id":"80351110224678912","bot":true}"#,
            "80351110224678912",
        ),
        (
            matrix(),
            r#"{"user_id":"@bot:m.example"}"#,
            "@bot:m.example",
        ),
        (mastodon(), r#"{"id":"14715","username":"bot"}"#, "14715"),
    ] {
        let account = target.read_whoami(&answer(200, &[], body)).unwrap();
        assert_eq!(
            (account.vendor(), account.id()),
            (target.vendor(), Some(id))
        );
    }
    for (target, unnamed) in [
        (matrix(), "{}"),
        (discord(), r#"{"id":7}"#),
        (mastodon(), "<html>"),
    ] {
        let error = target.read_whoami(&answer(200, &[], unnamed)).unwrap_err();
        assert_eq!((error.reason(), error.status()), (Kind::BadId, Some(200)));
    }
    assert_eq!(
        slack()
            .read_whoami(&answer(200, &[], r#"{"ok":false,"error":"invalid_auth"}"#))
            .unwrap_err()
            .reason(),
        Kind::AuthFailed
    );
    assert_eq!(
        Account::kept(Vendor::Slack, "a b").unwrap_err().reason(),
        Kind::BadId
    );
    // Whether the token is an Enterprise Grid install is read where Slack
    // says it as a flag, and nowhere else.
    for (said, install) in [("true", Some(true)), (r#""yes""#, None)] {
        let body = format!(r#"{{"ok":true,"bot_id":"B0123","is_enterprise_install":{said}}}"#);
        let account = slack().read_whoami(&answer(200, &[], body)).unwrap();
        assert_eq!(account.enterprise_install(), install, "{said}");
    }
}

#[test]
fn a_slack_token_of_no_bot_names_its_scopes_and_finds_nothing() {
    let target = slack();
    for body in [
        r#"{"ok":true,"user_id":"U1","is_enterprise_install":true}"#,
        r#"{"ok":true,"user_id":"U1","bot_id":null,"is_enterprise_install":true}"#,
    ] {
        let account = target
            .read_whoami(&answer(200, &[("X-OAuth-Scopes", "chat:write")], body))
            .unwrap();
        assert_eq!((account.vendor(), account.id()), (Vendor::Slack, None));
        assert_eq!(account.scopes(), Some(["chat:write".to_owned()].as_slice()));
        assert_eq!(account.enterprise_install(), Some(true));
        // Its messages are none it could tell, so none is asked for.
        let page = answer(
            200,
            &[],
            r#"{"ok":true,"messages":[{"ts":"1.2","text":"a member's own"}]}"#,
        );
        for refused in [
            target.history(&account, None).unwrap_err(),
            target.read_history(&account, &page).unwrap_err(),
        ] {
            assert_eq!(
                (refused.reason(), refused.vendor()),
                (Kind::BadId, Some(Vendor::Slack))
            );
        }
        assert!(!account.is(None), "no id is no account's");
    }
    // An id not written as one, and an answer too long to read, name none.
    let mut unread = answer(200, &[], "");
    unread.body = None;
    for unnamed in [answer(200, &[], r#"{"ok":true,"bot_id":"B 1"}"#), unread] {
        let error = target.read_whoami(&unnamed).unwrap_err();
        assert_eq!(error.reason(), Kind::BadId);
    }
}

#[test]
fn an_account_is_named_by_no_step_of_a_path() {
    for vendor in [
        Vendor::Slack,
        Vendor::Discord,
        Vendor::Matrix,
        Vendor::Mastodon,
    ] {
        for dots in ["", ".", ".."] {
            let error = Account::kept(vendor, dots).unwrap_err();
            assert_eq!(error.reason(), Kind::BadId, "{vendor:?} {dots:?}");
        }
        assert_eq!(account(vendor, "...").id(), Some("..."));
    }
}

#[test]
fn an_account_is_the_one_its_id_names() {
    let account = Account::kept(Vendor::Slack, "B1").unwrap();
    assert!(account.is(Some("B1")));
    assert!(!account.is(Some("B2")));
    assert!(!account.is(None));
}

#[test]
fn each_page_of_history_is_asked_for_after_the_one_before() {
    let cursor = Cursor::new("dXNlcjpVMDYxTkZUVDI=");
    for (target, account, urls) in [
        (
            slack(),
            account(Vendor::Slack, "B1"),
            [
                "https://slack.com/api/conversations.history?channel=C0123&limit=100&include_all_metadata=true",
                "https://slack.com/api/conversations.history?channel=C0123&limit=100&include_all_metadata=true&cursor=dXNlcjpVMDYxTkZUVDI%3D",
            ],
        ),
        (
            discord(),
            account(Vendor::Discord, "9"),
            [
                "https://discord.com/api/v10/channels/222/messages?limit=100",
                "https://discord.com/api/v10/channels/222/messages?limit=100&before=dXNlcjpVMDYxTkZUVDI%3D",
            ],
        ),
        (
            matrix(),
            account(Vendor::Matrix, "@bot:m.example"),
            [
                "https://m.example/_matrix/client/v3/rooms/%21room%3Am.example/messages?dir=b&limit=15",
                "https://m.example/_matrix/client/v3/rooms/%21room%3Am.example/messages?dir=b&limit=15&from=dXNlcjpVMDYxTkZUVDI%3D",
            ],
        ),
        (
            mastodon(),
            account(Vendor::Mastodon, "14715"),
            [
                "https://social.example/api/v1/accounts/14715/statuses?limit=40&exclude_reblogs=true",
                "https://social.example/api/v1/accounts/14715/statuses?limit=40&exclude_reblogs=true&max_id=dXNlcjpVMDYxTkZUVDI%3D",
            ],
        ),
    ] {
        for (cursor, url) in [None, Some(&cursor)].into_iter().zip(urls) {
            let request = target.history(&account, cursor).unwrap();
            assert_eq!(request.method, Method::Get);
            assert_eq!(request.url.expose().as_str(), url);
            assert_eq!(request.most, Some(MOST_PAGE_BYTES));
        }
    }
    assert_eq!(
        slack()
            .history(&account(Vendor::Discord, "9"), None)
            .unwrap_err()
            .reason(),
        Kind::BadId
    );
}

#[test]
fn a_slack_page_finds_the_bot_s_own_messages_and_their_markers() {
    let body = json!({
        "ok": true,
        "messages": [
            {
                "type": "message", "ts": "3.000", "bot_id": "B1", "thread_ts": "1.000",
                "text": "a reply"
            },
            { "type": "message", "ts": "2.000", "user": "U9", "text": "someone else's" },
            {
                "type": "message", "ts": "1.000", "bot_id": "B1", "text": "Release",
                "pinned_to": ["C0123"],
                "metadata": { "event_type": "lunarlight", "event_payload": { "marker": "release-2" } }
            },
            {
                "type": "message", "ts": "0.500", "bot_id": "B1",
                "metadata": { "event_type": "another_app", "event_payload": { "marker": "release-2" } }
            },
        ],
        "has_more": true,
        "response_metadata": { "next_cursor": "bmV4dA==" }
    });
    let page = slack()
        .read_history(
            &account(Vendor::Slack, "B1"),
            &answer(200, &[], body.to_string()),
        )
        .unwrap();
    let found: Vec<_> = page
        .found()
        .iter()
        .map(|found| {
            (
                found.posted().id(),
                found.marker(),
                found.pinned(),
                found.replies_to(),
            )
        })
        .collect();
    assert_eq!(
        found,
        [
            (Some("3.000"), None, Some(false), Some("1.000")),
            (Some("1.000"), Some("release-2"), Some(true), None),
            (Some("0.500"), None, Some(false), None),
        ]
    );
    assert_eq!(
        page.marked("release-2").map(|found| found.posted().id()),
        Some(Some("1.000"))
    );
    // A reply is kept in its root's thread, where a note about it goes.
    assert_eq!(
        page.found()
            .iter()
            .map(|found| found.posted().thread())
            .collect::<Vec<_>>(),
        [Some("1.000"), None, None]
    );
    assert_eq!(page.next(), Some(&Cursor::new("bmV4dA==")));
    let last = json!({ "ok": true, "messages": [], "response_metadata": { "next_cursor": "" } });
    let page = slack()
        .read_history(
            &account(Vendor::Slack, "B1"),
            &answer(200, &[], last.to_string()),
        )
        .unwrap();
    assert_eq!(page, Page::default());
}

#[test]
fn a_discord_page_finds_the_bot_s_messages_by_their_embed_s_link() {
    let mut messages = vec![
        json!({
            "id": "300", "author": { "id": "9" }, "pinned": true,
            "embeds": [{ "title": "t", "url": "https://example.org/r/2#lunarlight-release-2" }]
        }),
        json!({ "id": "299", "author": { "id": "8" }, "pinned": false }),
        json!({
            "id": "298", "author": { "id": "9" }, "pinned": false,
            "embeds": [{ "url": "https://example.org/#lunarlightx-other" }]
        }),
    ];
    let target = discord();
    let read = |messages: &[Json]| {
        target
            .read_history(
                &account(Vendor::Discord, "9"),
                &answer(200, &[], Json::Array(messages.to_vec()).to_string()),
            )
            .unwrap()
    };
    let page = read(&messages);
    let found: Vec<_> = page
        .found()
        .iter()
        .map(|found| (found.posted().id(), found.marker(), found.pinned()))
        .collect();
    assert_eq!(
        found,
        [
            (Some("300"), Some("release-2"), Some(true)),
            (Some("298"), None, Some(false)),
        ]
    );
    assert_eq!(page.next(), None);
    messages.resize(
        PAGE_MESSAGES,
        json!({ "id": "100", "author": { "id": "8" } }),
    );
    assert_eq!(read(&messages).next(), Some(&Cursor::new("100")));
}

#[test]
fn a_matrix_page_finds_the_user_s_messages_passing_over_edits_and_redactions() {
    let body = json!({
        "chunk": [
            {
                "type": "m.room.message", "event_id": "$edit:m", "sender": "@bot:m.example",
                "content": { "body": "* x", "m.relates_to": { "rel_type": "m.replace", "event_id": "$root:m" } }
            },
            {
                "type": "m.room.message", "event_id": "$reply:m", "sender": "@bot:m.example",
                "content": { "body": "two", "m.relates_to": { "rel_type": "m.thread", "event_id": "$root:m" } }
            },
            { "type": "m.room.message", "event_id": "$gone:m", "sender": "@bot:m.example", "content": {} },
            { "type": "m.room.member", "event_id": "$join:m", "sender": "@bot:m.example", "content": { "body": "x" } },
            { "type": "m.room.message", "event_id": "$other:m", "sender": "@ann:m.example", "content": { "body": "hi" } },
            {
                "type": "m.room.message", "event_id": "$root:m", "sender": "@bot:m.example",
                "content": { "body": "Release", "lunarlight.marker": "release-2" }
            },
        ],
        "start": "t1", "end": "t2"
    });
    let page = matrix()
        .read_history(
            &account(Vendor::Matrix, "@bot:m.example"),
            &answer(200, &[], body.to_string()),
        )
        .unwrap();
    let found: Vec<_> = page
        .found()
        .iter()
        .map(|found| {
            (
                found.posted().id(),
                found.marker(),
                found.pinned(),
                found.replies_to(),
            )
        })
        .collect();
    assert_eq!(
        found,
        [
            (Some("$reply:m"), None, None, Some("$root:m")),
            (Some("$root:m"), Some("release-2"), None, None),
        ]
    );
    assert_eq!(
        page.found()[1].posted().permalink(),
        Some("https://matrix.to/#/%21room%3Am.example/%24root%3Am")
    );
    assert_eq!(page.next(), Some(&Cursor::new("t2")));
}

#[test]
fn a_matrix_page_names_the_next_for_as_long_as_the_homeserver_names_an_end() {
    let next = |page: Json| {
        matrix()
            .read_history(
                &account(Vendor::Matrix, "@bot:m.example"),
                &answer(200, &[], page.to_string()),
            )
            .unwrap()
            .next()
            .cloned()
    };
    let other = json!({
        "type": "m.room.message", "event_id": "$other:m", "sender": "@ann:m.example",
        "content": { "body": "hi" }
    });
    for (page, named) in [
        // A page of no events is not the room's last while it names an end.
        (
            json!({ "chunk": [], "start": "t2", "end": "t3" }),
            Some("t3"),
        ),
        (json!({ "chunk": [], "end": "t3" }), Some("t3")),
        (
            json!({ "chunk": [other], "start": "t2", "end": "t3" }),
            Some("t3"),
        ),
        // The room's last page names none.
        (json!({ "chunk": [], "start": "t2" }), None),
        (json!({ "chunk": [other], "start": "t2" }), None),
        (json!({ "chunk": [], "start": "t2", "end": "" }), None),
        (json!({ "chunk": [], "start": "t2", "end": 7 }), None),
        // A page that ends where it starts would be answered alike again.
        (json!({ "chunk": [], "start": "t2", "end": "t2" }), None),
        (
            json!({ "chunk": [other], "start": "t2", "end": "t2" }),
            None,
        ),
    ] {
        assert_eq!(next(page.clone()), named.map(Cursor::new), "{page}");
    }
}

#[test]
fn a_mastodon_page_finds_the_account_s_statuses_by_a_link_in_their_content() {
    let statuses = json!([
        {
            "id": "103", "account": { "id": "14715" }, "pinned": false, "in_reply_to_id": "102",
            "url": "https://social.example/@bot/103", "content": "<p>more</p>"
        },
        {
            "id": "102", "account": { "id": "14715" }, "pinned": true, "in_reply_to_id": null,
            "url": "https://social.example/@bot/102",
            "content": "<p>Release 2</p><p><a href=\"https://example.org/r/2#lunarlight-release-2\" rel=\"nofollow noopener\" target=\"_blank\">example.org/r/2</a></p>"
        }
    ]);
    let page = mastodon()
        .read_history(
            &account(Vendor::Mastodon, "14715"),
            &answer(200, &[], statuses.to_string()),
        )
        .unwrap();
    let found: Vec<_> = page
        .found()
        .iter()
        .map(|found| {
            (
                found.posted().id(),
                found.posted().permalink(),
                found.marker(),
                found.pinned(),
                found.replies_to(),
            )
        })
        .collect();
    assert_eq!(
        found,
        [
            (
                Some("103"),
                Some("https://social.example/@bot/103"),
                None,
                Some(false),
                Some("102")
            ),
            (
                Some("102"),
                Some("https://social.example/@bot/102"),
                Some("release-2"),
                Some(true),
                None
            ),
        ]
    );
    assert_eq!(page.next(), None);
    // A status whose pin is no flag is not said to be pinned or not.
    let unsure = json!([{ "id": "101", "account": { "id": "14715" }, "pinned": "yes" }]);
    let page = mastodon()
        .read_history(
            &account(Vendor::Mastodon, "14715"),
            &answer(200, &[], unsure.to_string()),
        )
        .unwrap();
    let pinned: Vec<_> = page.found().iter().map(Found::pinned).collect();
    assert_eq!(pinned, [None]);
    // A status of another account is none of this one's.
    let theirs = json!([{ "id": "100", "account": { "id": "999" }, "pinned": false }]);
    let page = mastodon()
        .read_history(
            &account(Vendor::Mastodon, "14715"),
            &answer(200, &[], theirs.to_string()),
        )
        .unwrap();
    assert_eq!(page.found().len(), 0);
    // A page as full as Mastodon fills one goes on after its oldest status.
    let full: Vec<Json> = (0..PAGE_STATUSES)
        .map(|at| json!({ "id": (200 - at).to_string(), "account": { "id": "999" } }))
        .collect();
    let page = mastodon()
        .read_history(
            &account(Vendor::Mastodon, "14715"),
            &answer(200, &[], Json::Array(full).to_string()),
        )
        .unwrap();
    assert_eq!(page.next(), Some(&Cursor::new("161")));
}

#[test]
fn a_page_that_is_not_read_is_refused_and_a_refusal_read_as_one() {
    let slack_account = account(Vendor::Slack, "B1");
    for body in [
        "not json",
        r#"{"ok":true,"messages":[],"messages":[]}"#,
        "{}",
    ] {
        let error = slack()
            .read_history(&slack_account, &answer(200, &[], body))
            .unwrap_err();
        assert!(matches!(error.reason(), Kind::Refused), "{body}: {error:?}");
    }
    let error = slack()
        .read_history(
            &slack_account,
            &answer(200, &[], r#"{"ok":false,"error":"channel_not_found"}"#),
        )
        .unwrap_err();
    assert_eq!(
        (error.reason(), error.code()),
        (Kind::Gone, Some("channel_not_found"))
    );
    let error = discord()
        .read_history(
            &account(Vendor::Discord, "9"),
            &answer(
                429,
                &[("Retry-After", "2")],
                r#"{"retry_after":1.5,"code":0}"#,
            ),
        )
        .unwrap_err();
    assert_eq!(error.reason(), Kind::RateLimited);
    let error = discord()
        .read_history(&account(Vendor::Discord, "9"), &answer(200, &[], "{}"))
        .unwrap_err();
    assert_eq!((error.reason(), error.status()), (Kind::Refused, Some(200)));
    let long = vec![b' '; MOST_PAGE_BYTES + 1];
    let error = discord()
        .read_history(&account(Vendor::Discord, "9"), &answer(200, &[], long))
        .unwrap_err();
    assert_eq!(error.reason(), Kind::Refused);
    let apprise = Target::apprise("https://a.example", secret("k")).unwrap();
    assert_eq!(
        apprise
            .history(&account(Vendor::Apprise, "x"), None)
            .unwrap_err()
            .reason(),
        Kind::Unsupported
    );
    let unread = apprise.read_history(&account(Vendor::Apprise, "x"), &answer(200, &[], "{}"));
    assert_eq!(unread.unwrap_err().reason(), Kind::Unsupported);
    let theirs = slack().read_history(&account(Vendor::Discord, "9"), &answer(200, &[], "{}"));
    assert_eq!(theirs.unwrap_err().reason(), Kind::BadId);
    let listless = mastodon().read_history(
        &account(Vendor::Mastodon, "14715"),
        &answer(200, &[], r#"{"id":"1"}"#),
    );
    assert_eq!(listless.unwrap_err().reason(), Kind::Refused);
}

#[test]
fn a_route_is_read_beside_its_marker_and_never_alone() {
    let discord_page = |url: &str| {
        format!(
            r#"[{{"id":"10","author":{{"id":"9"}},"embeds":[{{"url":"https://example.org/r#{url}"}}]}}]"#
        )
    };
    for (fragment, marked) in [
        (
            "lunarlight-stable.release-2",
            Some(("release-2", Some("stable"))),
        ),
        ("lunarlight-release-2", Some(("release-2", None))),
        ("lunarlight-Stable.release-2", None),
        ("lunarlight-stable.release.2", None),
        ("lunarlight-.release-2", None),
        ("lunarlight-stable.", None),
        ("other-stable.release-2", None),
    ] {
        let page = discord()
            .read_history(
                &account(Vendor::Discord, "9"),
                &answer(200, &[], discord_page(fragment)),
            )
            .unwrap();
        let found = &page.found()[0];
        assert_eq!(
            found.marker().map(|marker| (marker, found.route())),
            marked,
            "{fragment}"
        );
    }
    for (payload, marked) in [
        (
            r#"{"marker":"release-2","route":"stable"}"#,
            Some(("release-2", Some("stable"))),
        ),
        (
            r#"{"marker":"release-2","route":"Not a route"}"#,
            Some(("release-2", None)),
        ),
        (r#"{"route":"stable"}"#, None),
    ] {
        let body = format!(
            r#"{{"ok":true,"messages":[{{"bot_id":"B1","ts":"1.2","metadata":{{"event_type":"lunarlight","event_payload":{payload}}}}}]}}"#
        );
        let page = slack()
            .read_history(&account(Vendor::Slack, "B1"), &answer(200, &[], &body))
            .unwrap();
        let found = &page.found()[0];
        assert_eq!(
            found.marker().map(|marker| (marker, found.route())),
            marked,
            "{payload}"
        );
    }
    let body = r#"{"chunk":[{"type":"m.room.message","event_id":"$a","sender":"@bot:m.example","content":{"body":"x","lunarlight.marker":"release-2","lunarlight.route":"stable"}}],"end":"t"}"#;
    let page = matrix()
        .read_history(
            &account(Vendor::Matrix, "@bot:m.example"),
            &answer(200, &[], body),
        )
        .unwrap();
    assert_eq!(page.found()[0].route(), Some("stable"));
}

#[test]
fn a_slack_message_is_pinned_only_where_it_is_pinned_to_the_target_s_channel() {
    for (pinned_to, pinned) in [
        (r#"["C0123"]"#, true),
        (r#"["C9","C0123"]"#, true),
        (r#"["C9"]"#, false),
        ("[]", false),
        ("[7]", false),
    ] {
        let body = format!(
            r#"{{"ok":true,"messages":[{{"bot_id":"B1","ts":"1.2","pinned_to":{pinned_to}}}]}}"#
        );
        let page = slack()
            .read_history(&account(Vendor::Slack, "B1"), &answer(200, &[], body))
            .unwrap();
        assert_eq!(page.found()[0].pinned(), Some(pinned), "{pinned_to}");
    }
}

#[test]
fn a_discord_message_says_whether_it_is_crossposted_a_system_one_and_its_thread() {
    let body = json!([
        {
            "id": "30", "type": 0, "author": { "id": "9" }, "flags": 3,
            "timestamp": "2021-01-01T00:00:00+00:00",
            "thread": { "id": "30", "thread_metadata": { "archived": true, "locked": false } },
        },
        {
            "id": "29", "type": 6, "author": { "id": "9" }, "flags": 2,
            "thread": { "id": "29", "thread_metadata": { "locked": true, "create_timestamp": "2022-02-02T02:02:02Z" } },
        },
        { "id": "28", "type": 19, "author": { "id": "9" }, "thread": { "id": "x" } },
        { "id": "27", "type": "0", "author": { "id": "9" }, "flags": -1 },
    ]);
    let page = discord()
        .read_history(
            &account(Vendor::Discord, "9"),
            &answer(200, &[], body.to_string()),
        )
        .unwrap();
    let read: Vec<_> = page
        .found()
        .iter()
        .map(|found| (found.crossposted(), found.system(), found.thread().cloned()))
        .collect();
    let thread = |id: &str, opened: Option<&str>, archived, locked| FoundThread {
        id: id.to_owned(),
        opened: opened.map(|opened| opened.parse().unwrap()),
        archived,
        locked,
    };
    assert_eq!(
        read,
        [
            (
                Some(true),
                false,
                Some(thread("30", Some("2021-01-01T00:00:00Z"), true, false))
            ),
            (
                Some(false),
                true,
                Some(thread("29", Some("2022-02-02T02:02:02Z"), false, true))
            ),
            (None, false, None),
            (None, false, None),
        ]
    );
    let opened = page.found()[0].thread().unwrap();
    assert_eq!(
        (opened.id(), opened.archived(), opened.locked()),
        ("30", true, false)
    );
    assert_eq!(
        opened.opened(),
        Some("2021-01-01T00:00:00Z".parse().unwrap())
    );
}

#[test]
fn a_slack_message_of_a_subtype_slack_writes_is_a_system_one() {
    for (subtype, system) in [
        (None, false),
        (Some("bot_message"), false),
        (Some("thread_broadcast"), false),
        (Some("pinned_item"), true),
        (Some("channel_join"), true),
    ] {
        let message = match subtype {
            Some(subtype) => json!({ "bot_id": "B1", "ts": "1.2", "subtype": subtype }),
            None => json!({ "bot_id": "B1", "ts": "1.2" }),
        };
        let body = json!({ "ok": true, "messages": [message] }).to_string();
        let page = slack()
            .read_history(&account(Vendor::Slack, "B1"), &answer(200, &[], body))
            .unwrap();
        let found = &page.found()[0];
        assert_eq!(found.system(), system, "{subtype:?}");
        assert_eq!((found.crossposted(), found.thread()), (None, None));
    }
}

#[test]
fn a_matrix_page_asks_for_as_many_events_as_are_read_at_their_longest() {
    // An event, its newest edit, and the latest of its thread with that
    // one's newest edit, each as long as an event may be.
    let longest: usize = 4 * 65_536;
    assert_eq!(PAGE_EVENTS * longest + longest, MOST_PAGE_BYTES);
    let asked = matrix()
        .history(&account(Vendor::Matrix, "@bot:m.example"), None)
        .unwrap();
    assert_eq!(
        asked.url.expose().rsplit_once('?').map(|(_, query)| query),
        Some("dir=b&limit=15")
    );
    assert_eq!(asked.most, Some(MOST_PAGE_BYTES));
}

#[test]
fn a_page_whose_messages_are_no_list_is_refused_not_read_as_empty() {
    let slack_message = json!({ "ts": "1.2", "bot_id": "B1", "text": "x" });
    let matrix_event = json!({
        "type": "m.room.message", "event_id": "$root:m", "sender": "@bot:m.example",
        "content": { "body": "x" }
    });
    let discord_message = json!({ "id": "300", "author": { "id": "9" } });
    let status = json!({ "id": "1", "account": { "id": "14715" }, "content": "x" });
    for (target, id, page) in [
        (
            slack(),
            "B1",
            json!({ "ok": true, "messages": [slack_message] }),
        ),
        (
            matrix(),
            "@bot:m.example",
            json!({ "chunk": [matrix_event], "start": "t1" }),
        ),
        (discord(), "9", json!([discord_message])),
        (mastodon(), "14715", json!([status])),
    ] {
        let vendor = target.vendor();
        let account = account(vendor, id);
        let read = |body: &Json| target.read_history(&account, &answer(200, &[], body.to_string()));
        assert!(read(&page).is_ok(), "{page}");
        let (path, element) = match &page {
            Json::Array(list) => (None, list[0].clone()),
            _ if vendor == Vendor::Slack => (Some("messages"), page["messages"][0].clone()),
            _ => (Some("chunk"), page["chunk"][0].clone()),
        };
        for garbled in no_lists(&element) {
            let body = match path {
                None => garbled,
                Some(name) => {
                    let mut body = page.clone();
                    body[name] = garbled;
                    body
                }
            };
            let error = read(&body).unwrap_err();
            assert_eq!(
                (error.reason(), error.status()),
                (Kind::Refused, Some(200)),
                "{body}"
            );
        }
    }
}

#[test]
fn a_slack_message_pinned_to_no_list_says_nothing_of_where_it_is_pinned() {
    for garbled in no_lists(&json!("C0123")) {
        let body = json!({
            "ok": true, "messages": [{ "bot_id": "B1", "ts": "1.2", "pinned_to": garbled }]
        });
        let page = slack()
            .read_history(
                &account(Vendor::Slack, "B1"),
                &answer(200, &[], body.to_string()),
            )
            .unwrap();
        assert_eq!(page.found()[0].pinned(), None, "{body}");
    }
}

#[test]
fn a_discord_message_whose_embeds_are_no_list_carries_no_marker() {
    let embed = json!({ "url": "https://example.org/r/2#lunarlight-release-2" });
    for garbled in no_lists(&embed) {
        let body = json!([{ "id": "300", "author": { "id": "9" }, "embeds": garbled }]);
        let page = discord()
            .read_history(
                &account(Vendor::Discord, "9"),
                &answer(200, &[], body.to_string()),
            )
            .unwrap();
        assert_eq!(page.found()[0].marker(), None, "{body}");
    }
}

mod linked;
