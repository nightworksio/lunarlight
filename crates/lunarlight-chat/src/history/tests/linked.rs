//! A Mastodon status whose text links to another post's page, marked as its
//! own link is.

use super::*;

/// The page of the statuses `contents` hold, newest first, each its id and
/// the address of each link in it.
fn linking(contents: &[(&str, &[&str])]) -> Page {
    let statuses: Vec<Json> = contents
        .iter()
        .map(|(id, links)| {
            let links = links
                .iter()
                .map(|link| format!("<a href=\"{link}\">a page</a>"));
            let content = links.collect::<Vec<_>>().join("<br />");
            json!({ "id": id, "account": { "id": "14715" }, "content": content })
        })
        .collect();
    mastodon()
        .read_history(
            &account(Vendor::Mastodon, "14715"),
            &answer(200, &[], Json::Array(statuses).to_string()),
        )
        .unwrap()
}

#[test]
fn a_status_is_found_by_every_marker_it_carries_and_its_own_is_the_last() {
    const TWO: &str = "https://example.org/r/2#lunarlight-ops.release-2";
    const THREE: &str = "https://example.org/r/3#lunarlight-release-3";
    let page = linking(&[("3", &[TWO, THREE, "https://example.org/r/4#notes"])]);
    let found = page.marked("release-3").unwrap();
    assert_eq!((found.marker(), found.route()), (Some("release-3"), None));
    assert_eq!(found.linked(), ["release-2"]);
    assert_eq!(page.marked("release-2"), Some(found));
    assert!(found.carries("release-2") && found.carries("release-3"));
    assert!(!found.carries("release-4") && !found.carries("ops"));
    assert_eq!(page.marked("release-4"), None);
    // The post a marker is its own of is found before a newer one that links
    // to it.
    let page = linking(&[("3", &[TWO, THREE]), ("2", &[TWO])]);
    let ids = ["release-3", "release-2"].map(|marker| page.marked(marker).unwrap().posted().id());
    assert_eq!(ids, [Some("3"), Some("2")]);
    assert_eq!(page.marked("release-2").unwrap().route(), Some("ops"));
}

#[test]
fn what_a_caller_writes_stands_before_the_link_that_carries_the_marker() {
    let target = mastodon();
    let theirs = "https://example.org/r/1#lunarlight-release-1";
    let post = Post::new("Release 2", &format!("After <{theirs}>"))
        .unwrap()
        .link("https://example.org/r/2")
        .unwrap()
        .key(&IdempotencyKey::new("k").unwrap())
        .marker("release-2")
        .unwrap()
        .footer(&format!("See <{theirs}>"));
    let body = first(&target, &post);
    let status = body["status"].as_str().unwrap();
    assert_eq!(status.matches(theirs).count(), 2, "{status}");
    assert!(
        status.ends_with("\n\nhttps://example.org/r/2#lunarlight-release-2"),
        "{status}"
    );
}
