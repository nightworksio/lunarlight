use serde_json::{Value as Json, json};

use crate::testing::{bodies, secret};
use crate::{Limits, Post, Target, Tone};

fn written(target: &Target, post: &Post) -> Vec<Json> {
    let thread = target.cut(post).unwrap();
    let requests: Vec<_> = (0..thread.len())
        .map(|index| target.request(&thread, index, &[]).unwrap())
        .collect();
    bodies(&requests)
}

fn post() -> Post {
    Post::new("Release 2", "It *is* out.\n\nRead on.")
        .unwrap()
        .link("https://example.org/2")
        .unwrap()
}

#[test]
fn an_apprise_notice_is_markdown_for_the_services_its_tags_pick() {
    let target = Target::apprise("https://a.example", secret("k")).unwrap();
    assert_eq!(
        written(&target, &Post::new("Release 2", "Out.").unwrap()),
        [json!({ "title": "Release 2", "body": r"Out\.", "format": "markdown" })]
    );
    let target = target
        .tone(Tone::Success)
        .unwrap()
        .tags(&["dev", "ops"])
        .unwrap()
        .limits(Limits::new().first(14).rest(14));
    let sent = written(&target, &post());
    assert_eq!(sent.len(), 2);
    assert_eq!(sent[0]["type"], "success");
    assert_eq!(sent[0]["tag"], "dev,ops");
    assert_eq!(sent[1]["tag"], "dev,ops");
    assert_eq!(sent[1].get("title"), None);
}

#[test]
fn a_plain_webhook_is_told_what_the_post_has_and_nothing_else() {
    let target = Target::json_webhook(secret("https://h.example/x")).unwrap();
    assert_eq!(
        written(&target, &Post::new("Release 2", "Out.").unwrap()),
        [json!({ "title": "Release 2", "text": "Out." })]
    );
    let whole = post()
        .time("2026-12-01T10:00:00Z".parse().unwrap())
        .marker("m-1")
        .unwrap()
        .route("r")
        .unwrap()
        .footer("Bye.");
    assert_eq!(
        written(&target, &whole),
        [json!({
            "title": "Release 2",
            "text": "It is out.\n\nRead on.\n\nBye.",
            "link": "https://example.org/2",
            "time": "2026-12-01T10:00:00Z",
            "marker": "m-1",
            "route": "r",
        })]
    );
}

#[test]
fn a_later_message_to_a_plain_webhook_is_its_text_alone() {
    let target = Target::json_webhook(secret("https://h.example/x"))
        .unwrap()
        .limits(Limits::new().first(12).rest(12));
    let sent = written(&target, &post());
    assert_eq!(sent[1], json!({ "text": "Read on." }));
}
