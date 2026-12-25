use serde_json::Value as Json;

use super::*;
use crate::Post;
use crate::testing::{discord, mastodon, matrix, secret, slack};

const HOOK: &str = "https://discord.com/api/webhooks/1/hidden";

fn hook() -> Target {
    Target::discord_webhook(secret(HOOK)).unwrap()
}

fn marked(link: &str) -> Post {
    Post::new("t", "x")
        .unwrap()
        .link(link)
        .unwrap()
        .marker("m")
        .unwrap()
        .route("r")
        .unwrap()
}

/// The link the embed of `target`'s first message of `post` leads to.
fn link(target: &Target, post: &Post) -> Json {
    let thread = target.cut(post).unwrap();
    let request = target.request(&thread, 0, &[]).unwrap();
    let body: Json = serde_json::from_slice(&request.body).unwrap();
    body["embeds"][0]["url"].clone()
}

#[test]
fn a_discord_webhook_marks_its_link_only_where_it_is_asked_to() {
    let post = marked("https://example.org/r");
    let plain = hook();
    assert!(!plain.marks_links());
    let thread = plain.cut(&post).unwrap();
    assert!(!thread.marked() && !thread.routed());
    assert_eq!(link(&plain, &post), "https://example.org/r");
    let marking = hook().marking_links().unwrap();
    assert!(marking.marks_links());
    let thread = marking.cut(&post).unwrap();
    assert!(thread.marked() && thread.routed());
    assert_eq!(
        link(&marking, &post),
        "https://example.org/r#lunarlight-r.m"
    );
    // Under the name the target marks by, as a bot's is.
    let named = marking.clone().marking("mine").unwrap();
    assert_eq!(link(&named, &post), "https://example.org/r#mine-r.m");
    assert_eq!(
        link(&discord().marking("mine").unwrap(), &post),
        link(&named, &post)
    );
}

#[test]
fn a_link_s_own_fragment_is_kept_unless_the_webhook_replaces_it() {
    let marking = hook().marking_links().unwrap();
    let post = marked("https://example.org/r#part");
    assert!(!marking.cut(&post).unwrap().marked());
    assert_eq!(link(&marking, &post), "https://example.org/r#part");
    let replacing = marking.clone().replacing_fragments();
    assert!(replacing.cut(&post).unwrap().marked());
    assert_eq!(
        link(&replacing, &post),
        "https://example.org/r#lunarlight-r.m"
    );
    // A post that leads nowhere has no link to mark.
    let unlinked = Post::new("t", "x").unwrap().marker("m").unwrap();
    assert!(!marking.cut(&unlinked).unwrap().marked());
    // A webhook that replaces fragments and is not asked to mark marks none.
    let unasked = hook().replacing_fragments();
    assert!(!unasked.cut(&post).unwrap().marked());
}

#[test]
fn only_a_discord_webhook_is_asked_to_mark_its_links() {
    let slack_hook = Target::slack_webhook(secret("https://hooks.slack.com/x")).unwrap();
    let teams_hook = Target::teams_webhook(secret("https://h.example/x")).unwrap();
    for target in [
        discord(),
        slack(),
        matrix(),
        mastodon(),
        slack_hook,
        teams_hook,
    ] {
        assert!(!target.marks_links());
        let vendor = target.vendor();
        let error = target.marking_links().unwrap_err();
        assert_eq!(error.reason(), Kind::Unsupported, "{vendor}");
        assert_eq!(error.vendor(), Some(vendor));
    }
    let forum = hook().forum().unwrap().marking_links().unwrap();
    assert!(forum.marks_links() && forum.is_forum());
}
