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
fn a_link_that_claims_a_post_is_the_callers_to_vouch_for() {
    let bare = Statuses::new();
    let text = format!("see https://a.example/#{}-k", crate::MARKING);
    let said = |status: &WrittenStatus<'_>| {
        let posted = sent(&mastodon().status_written(status, None).unwrap()).2;
        let edited = sent(&mastodon().status_rewritten(&kept("1"), status).unwrap()).2;
        assert_eq!(posted["status"], edited["status"]);
        posted["status"].as_str().unwrap().to_owned()
    };
    let status = WrittenStatus::new(&text, &bare);
    assert_eq!(
        said(&status),
        format!("see https://a.example/#{}~k", crate::MARKING)
    );
    assert_eq!(said(&status.vouching_for_its_links()), text);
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
