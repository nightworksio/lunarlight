//! What a caller's text links to, which may be another post's marked page, as
//! its words may be a stranger's: it names no message of the account's.

use super::*;
use crate::{Noting, Posted};

const THEIRS: &str = "https://example.org/r/1#lunarlight-release-1";
const OWN: &str = "https://example.org/r/2#lunarlight-release-2";
const PLAIN: &str = "https://example.org/r/2";

/// The marker a Mastodon status is found by whose content links to `links`.
fn of_status(links: &[&str]) -> Option<String> {
    let links = links
        .iter()
        .map(|link| format!("<p><a href=\"{link}\">a page</a></p>"));
    let content = links.collect::<Vec<_>>().concat();
    let statuses = json!([{ "id": "1", "account": { "id": "14715" }, "content": content }]);
    let page = mastodon()
        .read_history(
            &account(Vendor::Mastodon, "14715"),
            &answer(200, &[], statuses.to_string()),
        )
        .unwrap();
    page.found()[0].marker().map(ToOwned::to_owned)
}

/// The marker a Discord message is found by whose one embed is `embed`.
fn of_embed(embed: &Json) -> Option<String> {
    let messages = json!([{ "id": "1", "author": { "id": "7" }, "embeds": [embed] }]);
    let page = discord()
        .read_history(
            &account(Vendor::Discord, "7"),
            &answer(200, &[], messages.to_string()),
        )
        .unwrap();
    page.found()[0].marker().map(ToOwned::to_owned)
}

/// Every web address in `text`, up to the white space or the sign after it, as
/// a server links it.
fn addresses(text: &str) -> Vec<&str> {
    text.split(|sign: char| sign.is_whitespace() || "()<>".contains(sign))
        .filter(|word| word.starts_with("https://"))
        .collect()
}

/// A post that says `text` and ends with `footer`, leading nowhere and with no
/// marker.
fn unmarked(title: &str, text: &str, footer: &str) -> Post {
    Post::new(title, text)
        .unwrap()
        .footer(footer)
        .key(&IdempotencyKey::new("k").unwrap())
}

#[test]
fn a_status_s_marker_is_that_of_its_very_last_link() {
    assert_eq!(of_status(&[THEIRS, OWN]).as_deref(), Some("release-2"));
    assert_eq!(of_status(&[OWN]).as_deref(), Some("release-2"));
    for unmarked in [&[THEIRS, PLAIN][..], &[THEIRS, "https://e.org/#top"], &[]] {
        assert_eq!(of_status(unmarked), None, "{unmarked:?}");
    }
    let statuses = json!([
        { "id": "2", "account": { "id": "14715" }, "content": format!("<a href=\"{THEIRS}\"></a><a href=\"{OWN}\"></a>") },
        { "id": "1", "account": { "id": "14715" }, "content": format!("<a href=\"{THEIRS}\"></a>") },
    ]);
    let page = mastodon()
        .read_history(
            &account(Vendor::Mastodon, "14715"),
            &answer(200, &[], statuses.to_string()),
        )
        .unwrap();
    let id = |marker: &str| page.marked(marker).and_then(|found| found.posted().id());
    assert_eq!((id("release-1"), id("release-2")), (Some("1"), Some("2")));
    assert_eq!(id("release-3"), None);
}

#[test]
fn an_embed_discord_made_of_a_link_in_the_text_carries_no_marker() {
    let marked = Some("release-2".to_owned());
    assert_eq!(of_embed(&json!({ "url": OWN })), marked);
    assert_eq!(of_embed(&json!({ "type": "rich", "url": OWN })), marked);
    for made in ["link", "article", "image"] {
        assert_eq!(
            of_embed(&json!({ "type": made, "url": OWN })),
            None,
            "{made}"
        );
    }
}

#[test]
fn no_text_of_a_mastodon_post_claims_another_post() {
    let target = mastodon();
    let linked = format!("See <{THEIRS}>");
    let named = format!("See [it]({THEIRS}).");
    for (title, text, footer) in [
        (THEIRS, "x", ""),
        ("t", THEIRS, ""),
        ("t", &linked, ""),
        ("t", "x", &linked),
        ("t", &named, "y"),
        (THEIRS, &named, &named),
    ] {
        let post = unmarked(title, text, footer);
        // Alone, before a link of its own with no marker, and before one with.
        let status = first(&target, &post)["status"].as_str().unwrap().to_owned();
        let found = addresses(&status);
        assert!(!found.is_empty(), "{status}");
        for link in &found {
            assert_eq!(of_status(&[link]), None, "{status}");
        }
        let plain = first(&target, &post.clone().link(PLAIN).unwrap());
        assert_eq!(
            of_status(&addresses(plain["status"].as_str().unwrap())),
            None
        );
        let marked = post.link(PLAIN).unwrap().marker("release-2").unwrap();
        let marked = first(&target, &marked);
        let status = marked["status"].as_str().unwrap();
        assert!(status.ends_with(OWN), "{status}");
        assert_eq!(of_status(&addresses(status)).as_deref(), Some("release-2"));
    }
}

#[test]
fn a_link_a_post_leads_to_claims_no_marker_it_was_not_given() {
    let post = unmarked("t", "x", "").link(THEIRS).unwrap();
    let status = first(&mastodon(), &post);
    assert_eq!(
        of_status(&addresses(status["status"].as_str().unwrap())),
        None
    );
    let embed = first(&discord(), &post)["embeds"][0].clone();
    assert_eq!(embed["url"], "https://example.org/r/1#lunarlight~release-1");
    assert_eq!(of_embed(&embed), None);
    // A target that reads no link back leaves it as it is.
    let slack = first(&slack(), &post).to_string();
    assert!(slack.contains(THEIRS), "{slack}");
}

#[test]
fn nothing_said_after_a_post_claims_another() {
    let named = format!("See [it]({THEIRS})");
    let long = format!("{}\n\n{named}", "word ".repeat(1_200));
    let target = discord();
    let thread = target.cut(&unmarked("t", &long, &named)).unwrap();
    assert!(thread.len() > 1);
    let earlier: Vec<Posted> = (1..thread.len())
        .map(|id| Posted::kept(Vendor::Discord, &id.to_string()).unwrap())
        .collect();
    let requests: Vec<Request> = (0..thread.len())
        .map(|at| target.request(&thread, at, &earlier[..at]).unwrap())
        .collect();
    let noted = [mastodon(), target].map(|target| {
        let vendor = target.vendor();
        let message = Posted::kept(vendor, "1").unwrap();
        let noting = match vendor {
            Vendor::Mastodon => Noting::InThread,
            _ => Noting::Quoting,
        };
        target.note(&message, &named, noting, None).unwrap()
    });
    for request in requests.iter().chain(&noted) {
        let body = String::from_utf8_lossy(&request.body).into_owned();
        let sent: Json = serde_json::from_str(&body).unwrap();
        for said in ["content", "status"] {
            let text = sent[said].as_str().unwrap_or_default();
            for link in addresses(text) {
                assert_eq!(of_status(&[link]), None, "{text}");
            }
        }
    }
    // The first message's footer, the last's text, and each note.
    let said: String = requests
        .iter()
        .chain(&noted)
        .map(|each| String::from_utf8_lossy(&each.body))
        .collect();
    assert_eq!(said.matches("#lunarlight~release-1").count(), 4, "{said}");
    assert!(!said.contains(THEIRS), "{said}");
}
