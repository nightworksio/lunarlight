use lunarlight_http::Request;

use super::*;
use crate::testing::{secret, slack};
use crate::{Post, Thread};

fn ntfy() -> Target {
    Target::ntfy("https://ntfy.example", secret("alerts"), None).unwrap()
}

fn apprise() -> Target {
    Target::apprise("https://apprise.example/", secret("a-key_1")).unwrap()
}

fn sent(target: &Target) -> Request {
    let thread: Thread = target.cut(&Post::new("t", "x").unwrap()).unwrap();
    target.request(&thread, 0, &[]).unwrap()
}

fn authorization(target: &Target) -> Option<String> {
    let request = sent(target);
    let value = request.headers.get("Authorization")?;
    Some(value.expose().as_str().to_owned())
}

#[test]
fn a_topic_and_an_apprise_api_are_logged_in_to() {
    for target in [ntfy(), apprise()] {
        assert_eq!(authorization(&target), None);
        let target = target.logged_in("ann", &secret("open sesame")).unwrap();
        assert_eq!(
            authorization(&target).as_deref(),
            Some("Basic YW5uOm9wZW4gc2VzYW1l")
        );
        let shown = format!("{target:?}{:?}", sent(&target));
        assert!(!shown.contains("sesame"), "{shown}");
        assert!(!shown.contains("YW5u"), "{shown}");
    }
}

#[test]
fn a_login_and_a_token_take_each_other_s_place() {
    let token = ntfy().signed(secret("tk_a")).unwrap();
    let login = token.clone().logged_in("ann", &secret("pw")).unwrap();
    assert_eq!(authorization(&login).as_deref(), Some("Basic YW5uOnB3"));
    assert_eq!(login.signed(secret("tk_a")).unwrap(), token);
}

#[test]
fn a_login_no_header_carries_or_no_vendor_takes_is_refused() {
    for (user, password) in [("a:b", "c"), ("a\n", "c"), ("a", "c\r")] {
        let refused = ntfy().logged_in(user, &secret(password));
        assert_eq!(refused.unwrap_err().reason(), Kind::BadToken);
    }
    let gotify = Target::gotify("https://g.example", secret("t")).unwrap();
    for target in [slack(), gotify] {
        let refused = target.logged_in("ann", &secret("pw"));
        assert_eq!(refused.unwrap_err().reason(), Kind::Unsupported);
    }
    let refused = apprise().signed(secret("t"));
    assert_eq!(refused.unwrap_err().reason(), Kind::Unsupported);
}

#[test]
fn an_apprise_key_is_named_as_apprise_names_one_and_held() {
    let request = sent(&apprise());
    assert_eq!(
        request.url.expose().as_str(),
        "https://apprise.example/notify/a-key_1"
    );
    assert!(!format!("{request:?}{request}").contains("a-key_1"));
    let longest = "k".repeat(MOST_APPRISE_KEY_BYTES);
    assert!(Target::apprise("https://a.example", secret(&longest)).is_ok());
    for key in ["", "a/b", "a.b", &format!("{longest}k")] {
        let refused = Target::apprise("https://a.example", secret(key));
        assert_eq!(refused.unwrap_err().reason(), Kind::BadPlace, "{key}");
    }
    let refused = Target::apprise("a.example", secret("k"));
    assert_eq!(refused.unwrap_err().reason(), Kind::BadUrl);
}

#[test]
fn an_ntfy_tag_is_one_ntfy_keeps_as_it_is_written() {
    let tagged = ntfy().tags(&["warning", "two words", "\u{e9}"]).unwrap();
    assert_eq!(tagged.notice_tags(), ["warning", "two words", "\u{e9}"]);
    assert_eq!(tagged.tags::<&str>(&[]).unwrap(), ntfy());
    for tag in ["", " a", "a ", "a,b", "a\nb"] {
        let refused = ntfy().tags(&["ok", tag]);
        assert_eq!(refused.unwrap_err().reason(), Kind::BadTag, "{tag:?}");
    }
    let half = "t".repeat(MOST_NTFY_TAGS_BYTES / 2);
    assert!(ntfy().tags(&[&half, &half]).is_ok());
    let refused = ntfy().tags(&[half.as_str(), half.as_str(), "t"]);
    assert_eq!(refused.unwrap_err().reason(), Kind::BadTag);
}

#[test]
fn an_apprise_tag_is_one_name_and_no_expression() {
    let tagged = apprise().tags(&["dev-ops", "1_a"]).unwrap();
    assert_eq!(tagged.notice_tags(), ["dev-ops", "1_a"]);
    for tag in ["", "a b", "a,b", "a+b", "1:a", "-a", "_a", "\u{e9}"] {
        let refused = apprise().tags(&[tag]);
        assert_eq!(refused.unwrap_err().reason(), Kind::BadTag, "{tag:?}");
    }
    assert!(apprise().tags(&["a"; MOST_APPRISE_TAGS]).is_ok());
    let refused = apprise().tags(&["a"; MOST_APPRISE_TAGS + 1]);
    assert_eq!(refused.unwrap_err().reason(), Kind::BadTag);
    let refused = slack().tags(&["a"]);
    assert_eq!(refused.unwrap_err().reason(), Kind::Unsupported);
}

#[test]
fn a_tone_is_apprise_s_alone() {
    assert_eq!(apprise().notice_tone(), None);
    for tone in Tone::ALL {
        assert_eq!(apprise().tone(tone).unwrap().notice_tone(), Some(tone));
    }
    assert_eq!(
        Tone::ALL.map(Tone::name),
        ["info", "success", "warning", "failure"]
    );
    let refused = ntfy().tone(Tone::Info);
    assert_eq!(refused.unwrap_err().reason(), Kind::Unsupported);
}

#[test]
fn a_plain_webhook_is_a_url_held_as_a_webhook_s_is() {
    let target = Target::json_webhook(secret("https://h.example/hooks/abc")).unwrap();
    assert!(target.is_webhook());
    let request = sent(&target);
    assert_eq!(request.url.expose().as_str(), "https://h.example/hooks/abc");
    assert!(!format!("{request:?}{request}").contains("abc"));
    let refused = Target::json_webhook(secret("http://h.example/x"));
    assert_eq!(refused.unwrap_err().reason(), Kind::BadUrl);
}

/// Each target that may be reached over plain `http` anywhere, at `at`, as
/// it is made by default and as the caller allows it.
fn each_way(at: &str) -> [[Result<Target, Error>; 2]; 5] {
    let key = || secret("alerts");
    [
        [
            Target::ntfy(at, key(), None),
            Target::ntfy_allowing_http(at, key(), None),
        ],
        [
            Target::gotify(at, key()),
            Target::gotify_allowing_http(at, key()),
        ],
        [
            Target::apprise(at, key()),
            Target::apprise_allowing_http(at, key()),
        ],
        [
            Target::apprise_at(secret(at)),
            Target::apprise_at_allowing_http(secret(at)),
        ],
        [
            Target::json_webhook(secret(at)),
            Target::json_webhook_allowing_http(secret(at)),
        ],
    ]
}

#[test]
fn plain_http_goes_to_another_machine_only_where_the_caller_allows_it() {
    for [held, allowed] in each_way("http://alerts.lan:2586") {
        assert_eq!(held.unwrap_err().reason(), Kind::BadUrl);
        let request = sent(&allowed.unwrap());
        assert!(
            request
                .url
                .expose()
                .as_str()
                .starts_with("http://alerts.lan:2586")
        );
    }
    for at in ["http://localhost:2586", "https://alerts.example"] {
        for [held, allowed] in each_way(at) {
            assert!(held.is_ok() && allowed.is_ok(), "{at}");
        }
    }
    // The scheme alone is looser.
    for at in [
        "http://ann:pw@alerts.lan",
        "http://alerts.lan/#a",
        "ftp://alerts.lan",
        "alerts.lan",
        "http://alerts lan",
    ] {
        for [_, allowed] in each_way(at) {
            assert_eq!(allowed.unwrap_err().reason(), Kind::BadUrl, "{at}");
        }
    }
}

#[test]
fn a_target_moved_or_addressed_is_reached_as_the_caller_allowed_it() {
    let plain = "http://alerts.lan";
    let key = || secret("alerts");
    for target in [
        Target::ntfy_allowing_http(plain, key(), None).unwrap(),
        Target::gotify_allowing_http(plain, key()).unwrap(),
        Target::apprise_allowing_http(plain, key()).unwrap(),
    ] {
        assert!(target.at("http://other.lan").is_ok());
    }
    for target in [ntfy(), apprise(), slack()] {
        let refused = target.at("http://other.lan").unwrap_err();
        assert_eq!(refused.reason(), Kind::BadUrl);
    }
    let hook = Target::json_webhook_allowing_http(secret("http://alerts.lan/in")).unwrap();
    assert!(hook.addressed(secret("http://other.lan/in")).is_ok());
    let hook = Target::json_webhook(secret("https://alerts.example/in")).unwrap();
    let refused = hook.addressed(secret("http://other.lan/in")).unwrap_err();
    assert_eq!(refused.reason(), Kind::BadUrl);
}
