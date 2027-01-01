use lunarlight_http::IdempotencyKey;
use serde_json::json;

use super::*;
use crate::testing::{discord, mastodon, sent};
use crate::{Kind, Limits, Vendor, Visibility};

fn kept(id: &str) -> Posted {
    Posted::kept(Vendor::Mastodon, id).unwrap()
}

/// How a status is shown by its caller, and not by the target.
fn shown() -> Statuses {
    Statuses::new()
        .visibility(Visibility::Private)
        .language("nl")
        .unwrap()
        .warning_written(" two  spaces ")
}

#[test]
fn a_written_status_is_posted_as_it_is_with_what_its_caller_says_of_it() {
    let (shown, before) = (shown(), kept("41"));
    let key = IdempotencyKey::new("Mine:1/a b").unwrap();
    let status = WrittenStatus::new("*one* \n two", &shown).replying_to(&before);
    assert_eq!(status.text(), "*one* \n two");
    let request = mastodon().status_written(&status, Some(&key)).unwrap();
    let (method, url, body) = sent(&request);
    assert_eq!(
        (method, url.as_str()),
        (Method::Post, "https://social.example/api/v1/statuses")
    );
    assert_eq!(
        body,
        json!({
            "status": "*one* \n two", "language": "nl", "spoiler_text": " two  spaces ",
            "visibility": "private", "in_reply_to_id": "41"
        })
    );
    assert!(request.repeatable);
    let keys = request.headers.all("idempotency-key");
    let keys: Vec<String> = keys.map(|key| key.expose().to_string()).collect();
    assert_eq!(keys, ["Mine:1/a b"]);
}

#[test]
fn a_written_status_of_its_text_alone_says_nothing_it_was_not_given() {
    let bare = Statuses::new();
    let request = mastodon()
        .status_written(&WrittenStatus::new("one", &bare), None)
        .unwrap();
    assert_eq!(
        sent(&request).2,
        json!({ "status": "one", "visibility": "public" })
    );
    assert!(!request.repeatable, "a status sent twice is posted twice");
}

#[test]
fn a_written_edit_says_a_warning_only_where_there_is_one() {
    let (bare, shown, before) = (Statuses::new(), shown(), kept("41"));
    let edited = |status: &WrittenStatus<'_>| {
        sent(&mastodon().status_rewritten(&kept("42"), status).unwrap())
    };
    let (method, url, body) = edited(&WrittenStatus::new("one", &bare).replying_to(&before));
    assert_eq!(
        (method, url.as_str()),
        (Method::Put, "https://social.example/api/v1/statuses/42")
    );
    assert_eq!(body, json!({ "status": "one" }));
    assert_eq!(
        edited(&WrittenStatus::new("one", &shown)).2,
        json!({ "status": "one", "language": "nl", "spoiler_text": " two  spaces " })
    );
}

#[test]
fn the_last_link_alone_is_the_callers_to_vouch_for() {
    let bare = Statuses::new();
    let said = |status: &WrittenStatus<'_>| {
        let posted = mastodon().status_written(status, None);
        let edited = mastodon().status_rewritten(&kept("1"), status);
        let of = |made: Result<Request, Error>| {
            made.map(|request| sent(&request).2["status"].as_str().unwrap().to_owned())
                .map_err(|error| error.reason())
        };
        let (posted, edited) = (of(posted), of(edited));
        assert_eq!(posted, edited);
        posted
    };
    let theirs = "\u{201c}see https://a.example/#lunarlight-a\u{201d}\n\n ";
    let harmless = "\u{201c}see https://a.example/#lunarlight~a\u{201d}\n\n ";
    for own in [
        "https://own.example/2?a=b#lunarlight-k",
        "http://own.example/#lunarlight-eu.k-2",
    ] {
        let text = format!("{theirs}{own}");
        let status = WrittenStatus::new(&text, &bare);
        let all = text.replace("lunarlight-", "lunarlight~");
        assert_eq!(said(&status), Ok(all));
        let vouched = said(&status.vouching_for_its_last_link());
        assert_eq!(vouched, Ok(format!("{harmless}{own}")));
        let alone = WrittenStatus::new(own, &bare).vouching_for_its_last_link();
        assert_eq!(said(&alone), Ok(own.to_owned()));
    }
    for end in [
        "",
        "https://own.example/2",
        "https://own.example/#other-k",
        "https://own.example/#lunarlight-K",
        "https://own.example/#lunarlight-k ",
        "https://own.example/#lunarlight-k @ann@a.example",
        "https://own.example/#lunarlight-k.",
        "(https://own.example/#lunarlight-k",
        "own.example/#lunarlight-k",
        "#lunarlight-k",
        "https://a.example/#lunarlight-a#lunarlight-k",
    ] {
        let text = format!("{theirs}{end}");
        let status = WrittenStatus::new(&text, &bare).vouching_for_its_last_link();
        assert_eq!(said(&status), Err(Kind::BadMarker), "{end}");
    }
}

#[test]
fn an_unusual_id_is_replied_to_in_the_body_and_goes_into_no_path() {
    let bare = Statuses::new();
    let status = WrittenStatus::new("one", &bare);
    let long = "!".repeat(crate::MOST_ID_BYTES);
    for id in ["../accounts?a=b", "a\"\n\u{202e}b", "..", long.as_str()] {
        let before = Posted::kept_unusual(id).unwrap();
        assert_eq!((before.id(), before.unusual_id()), (None, Some(id)));
        let request = mastodon()
            .status_written(&status.replying_to(&before), None)
            .unwrap();
        let (_, url, body) = sent(&request);
        assert_eq!(url, "https://social.example/api/v1/statuses");
        assert_eq!(body["in_reply_to_id"], id);
        for refused in [
            mastodon().status_rewritten(&before, &status),
            mastodon().delete(&before),
        ] {
            assert_eq!(refused.unwrap_err().reason(), Kind::BadId, "{id}");
        }
    }
    // One in Mastodon's own shape is the status kept under it.
    assert_eq!(Posted::kept_unusual("41").unwrap(), kept("41"));
    for id in ["", &format!("{long}!")] {
        let refused = Posted::kept_unusual(id).unwrap_err();
        assert_eq!(refused.reason(), Kind::BadId);
    }
}

#[test]
fn a_written_status_is_held_to_the_bound_its_target_sets_and_no_other() {
    let bare = Statuses::new();
    let long = "a".repeat(5_000);
    let long = WrittenStatus::new(&long, &bare);
    assert!(mastodon().status_written(&long, None).is_ok());
    let bounded = mastodon().limits(Limits::new().message(12));
    let warned = Statuses::new().warning_written("ab");
    let posted = |text: &str| {
        let status = WrittenStatus::new(text, &warned);
        let posted = bounded.status_written(&status, None).map(drop);
        let edited = bounded.status_rewritten(&kept("1"), &status).map(drop);
        let of = |error: Error| (error.reason(), error.sizes());
        assert_eq!(posted.clone().map_err(of), edited.map_err(of));
        posted.map_err(of)
    };
    // Counted with its warning, as the server counts one.
    assert_eq!(posted(&"a".repeat(10)), Ok(()));
    assert_eq!(
        posted(&"a".repeat(11)),
        Err((Kind::TooNarrow, Some((13, 12))))
    );
}

#[test]
fn a_written_status_is_a_mastodon_account_s_alone() {
    let bare = Statuses::new();
    let status = WrittenStatus::new("one", &bare);
    let refused = discord().status_written(&status, None).unwrap_err();
    assert_eq!(refused.reason(), Kind::Unsupported);
    let other = Posted::kept(Vendor::Discord, "42").unwrap();
    let refused = discord().status_rewritten(&other, &status).unwrap_err();
    assert_eq!(refused.reason(), Kind::Unsupported);
    let replying = status.replying_to(&other);
    let refused = mastodon().status_written(&replying, None).unwrap_err();
    assert_eq!(refused.reason(), Kind::BadId);
    let refused = mastodon().status_rewritten(&other, &status).unwrap_err();
    assert_eq!(refused.reason(), Kind::BadId);
}

#[test]
fn a_warning_written_of_no_character_is_none() {
    assert_eq!(Statuses::new().warning_written("").content_warning(), None);
    assert_eq!(
        Statuses::new().warning_written(" ").content_warning(),
        Some(" ")
    );
}
