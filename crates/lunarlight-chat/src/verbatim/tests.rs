use lunarlight_http::Request;
use lunarlight_secret::Secret;
use serde_json::{Value as Json, json};

use super::*;
use crate::testing::{bodies, secret};
use crate::{Limits, MOST_APPRISE_URLS, MOST_APPRISE_URLS_BYTES, Post, Tone};

fn target() -> Target {
    Target::apprise_at(secret("https://a.example/team/hidden?:x=body")).unwrap()
}

fn sent(target: &Target, post: &Post) -> Vec<Request> {
    let thread = target.cut(post).unwrap();
    (0..thread.len())
        .map(|index| target.request(&thread, index, &[]).unwrap())
        .collect()
}

fn written(target: &Target, post: &Post) -> Vec<Json> {
    bodies(&sent(target, post))
}

fn parts(text: &str, most: usize) -> Result<Vec<String>, Error> {
    let fits = |message: &Message, _| message.body().len() <= most;
    let cut = cut(text, Vendor::Apprise, fits)?;
    Ok(cut.iter().map(|part| part.body().to_owned()).collect())
}

#[test]
fn a_post_goes_out_as_it_stands_to_the_address_it_was_given() {
    let post = Post::new(
        "2 * 3 _x_",
        "a * b_c\n\n  <b>@all</b> `#1` [x](https://e.org)\n",
    )
    .unwrap()
    .link("https://e.org/a_b")
    .unwrap()
    .footer("*end*");
    let request = &sent(&target(), &post)[0];
    assert_eq!(
        request.url.expose().as_str(),
        "https://a.example/team/hidden?:x=body"
    );
    assert!(!format!("{request:?}{request}{:?}", target()).contains("hidden"));
    assert!(!request.sealed);
    assert_eq!(
        request.headers.get("Accept").unwrap().expose().as_str(),
        "application/json"
    );
    assert_eq!(
        written(&target(), &post),
        [json!({
            "title": "2 * 3 _x_",
            "body": "a * b_c\n\n  <b>@all</b> `#1` [x](https://e.org)\n\n\nhttps://e.org/a_b\n\n*end*",
        })]
    );
}

#[test]
fn a_post_of_no_text_says_its_title_as_it_stands() {
    let post = Post::new("2 * 3", "").unwrap();
    assert_eq!(
        written(&target(), &post),
        [json!({ "title": "2 * 3", "body": "2 * 3" })]
    );
}

#[test]
fn a_notice_names_its_type_its_tags_and_its_services_sealed() {
    let bound = secret("slack://hidden").only_to(["a.example"]).unwrap();
    let urls = [bound, secret("mailto://u:hidden@e.org?x=1,2")];
    let target = target()
        .tone(Tone::Failure)
        .unwrap()
        .tags(&["dev"])
        .unwrap()
        .to_services(&urls)
        .unwrap()
        .logged_in("ann", &secret("pw"))
        .unwrap();
    let post = Post::new("t", "x").unwrap();
    let request = &sent(&target, &post)[0];
    assert!(request.sealed);
    assert_eq!(request.carries.len(), 1);
    assert_eq!(request.misdirected(), None);
    let login = request.headers.get("Authorization").unwrap();
    assert_eq!(login.expose().as_str(), "Basic YW5uOnB3");
    let shown = format!("{target:?}{request:?}{request}{}", request.with_body());
    assert!(!shown.contains("hidden"), "{shown}");
    assert_eq!(
        written(&target, &post),
        [json!({
            "title": "t", "body": "x", "type": "failure", "tag": "dev",
            "urls": ["slack://hidden", "mailto://u:hidden@e.org?x=1,2"],
        })]
    );
    // None given in their place are none.
    let none = target.to_services(&[]).unwrap();
    assert_eq!(written(&none, &post)[0].get("urls"), None);
}

#[test]
fn a_service_s_secret_goes_to_no_server_it_is_not_bound_to() {
    let bound = secret("slack://a").only_to(["slack.com"]).unwrap();
    let target = target().to_services(&[bound]).unwrap();
    let request = &sent(&target, &Post::new("t", "x").unwrap())[0];
    assert!(request.misdirected().is_some());
}

#[test]
fn services_are_named_to_an_address_alone_and_within_their_bounds() {
    let kept = Target::apprise("https://a.example", secret("k")).unwrap();
    let plain = Target::json_webhook(secret("https://h.example/x")).unwrap();
    for other in [kept, plain] {
        let refused = other.to_services(&[secret("a://b")]).unwrap_err();
        assert_eq!(refused.reason(), Kind::Unsupported);
    }
    let refused = |urls: &[Secret<String>]| {
        let named = target().to_services(urls);
        named.err().map(|error| error.reason())
    };
    for url in ["", "a://b c", "a://b\n", "a://\u{7f}"] {
        assert_eq!(refused(&[secret(url)]), Some(Kind::BadPlace), "{url:?}");
    }
    assert_eq!(refused(&vec![secret("a"); MOST_APPRISE_URLS]), None);
    assert_eq!(
        refused(&vec![secret("a"); MOST_APPRISE_URLS + 1]),
        Some(Kind::BadPlace)
    );
    let half = secret(&"a".repeat(MOST_APPRISE_URLS_BYTES / 2));
    assert_eq!(refused(&[half.clone(), half.clone()]), None);
    assert_eq!(
        refused(&[half.clone(), half, secret("a")]),
        Some(Kind::BadPlace)
    );
}

#[test]
fn an_address_takes_a_login_and_no_token_and_is_held_as_a_webhook_s_is() {
    let refused = target().signed(secret("t")).unwrap_err();
    assert_eq!(refused.reason(), Kind::Unsupported);
    let refused = Target::apprise_at(secret("http://a.example/notify")).unwrap_err();
    assert_eq!(
        (refused.reason(), refused.vendor()),
        (Kind::BadUrl, Some(Vendor::Apprise))
    );
    assert!(target().is_webhook());
}

#[test]
fn a_text_is_cut_with_every_byte_of_it_kept() {
    let cut = |text: &str, most: usize| parts(text, most).unwrap();
    assert_eq!(cut("", 4), [""]);
    assert_eq!(cut("abcd", 4), ["abcd"]);
    assert_eq!(cut("ab\ncd ef gh", 9), ["ab\n", "cd ef gh"]);
    assert_eq!(cut("ab cd ef", 7), ["ab cd ", "ef"]);
    assert_eq!(cut("abcdef", 4), ["abcd", "ef"]);
    // No accent is taken from its letter.
    assert_eq!(cut("abe\u{301}", 4), ["ab", "e\u{301}"]);
    let text = "one two\u{a0}three\r\n\r\nfour  five";
    for most in 2..text.len() {
        assert_eq!(cut(text, most).concat(), text, "{most}");
    }
    let refused = parts("e\u{301}", 2).unwrap_err();
    assert_eq!(
        (refused.reason(), refused.vendor()),
        (Kind::TooNarrow, Some(Vendor::Apprise))
    );
}

#[test]
fn the_limits_cut_what_goes_out_as_it_stands() {
    let post = Post::new("t", "a_b *c*\nd").unwrap();
    let split = target().limits(Limits::new().first(8).rest(8).lenient());
    assert_eq!(
        written(&split, &post),
        [
            json!({ "title": "t", "body": "a_b *c*\n" }),
            json!({ "body": "d" })
        ]
    );
    let single = target().limits(Limits::new().first(7)).single();
    assert_eq!(
        written(&single, &post),
        [json!({ "title": "t", "body": "a_b \u{2026}" })]
    );
}
