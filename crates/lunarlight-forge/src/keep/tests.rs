use super::*;
use crate::api::Api;
use crate::testing::{asked, first, shown};

/// A GitHub comment of `id` by `login` saying `body`, as JSON.
fn hub(id: u64, login: &str, body: &str) -> String {
    serde_json::json!({
        "id": id, "body": body, "user": { "login": login },
        "created_at": "2026-01-01T00:00:00Z",
    })
    .to_string()
}

#[test]
fn a_comment_carrying_the_marker_is_edited_in_place() {
    let github = Api::github().repository("a/b").unwrap();
    let page = format!(
        "[{},{}]",
        hub(1, "x", "hi"),
        hub(2, "bot", "old\n\n<!-- report -->")
    );
    let edited = hub(2, "bot", "new\n\n<!-- report -->");
    let keep = github.keep_comment(On::Pull(7), "report", "new").unwrap();
    let (urls, found) = asked(keep, &[(200, &page), (200, &edited)]);
    assert_eq!(
        urls,
        [
            "GET https://api.github.com/repos/a/b/issues/7/comments?per_page=100",
            "PATCH https://api.github.com/repos/a/b/issues/comments/2",
        ]
    );
    let kept = found.unwrap().unwrap();
    assert_eq!((kept.name(), kept.comment().id()), ("edited", 2));
    let (_, body) = shown(&{
        let mut keep = github.keep_comment(On::Pull(7), "report", "new").unwrap();
        keep.start();
        lunarlight_testkit::exchange::sent(
            keep.answer(lunarlight_testkit::exchange::response(
                200,
                &[],
                page.as_str(),
            ))
            .unwrap(),
        )
        .unwrap()
    });
    assert_eq!(
        body,
        serde_json::json!({ "body": "new\n\n<!-- report -->" })
    );
}

#[test]
fn a_comment_holding_the_text_already_is_left_and_none_is_made() {
    let github = Api::github().repository("a/b").unwrap();
    let page = format!("[{}]", hub(3, "bot", "same\n\n<!-- report -->"));
    let keep = github.keep_comment(On::Issue(1), "report", "same").unwrap();
    let (urls, found) = asked(keep, &[(200, &page)]);
    assert_eq!(urls.len(), 1);
    let kept = found.unwrap().unwrap();
    assert_eq!((kept.name(), kept.into_comment().id()), ("unchanged", 3));
    let keep = github
        .keep_comment(On::Issue(1), "report", "other")
        .unwrap()
        .by("bot");
    let page = format!("[{}]", hub(4, "someone", "x\n\n<!-- report -->"));
    let (urls, found) = asked(keep, &[(200, &page), (201, &hub(5, "bot", "other"))]);
    assert_eq!(
        urls[1],
        "POST https://api.github.com/repos/a/b/issues/1/comments"
    );
    assert_eq!(found.unwrap().unwrap().name(), "made");
    let keep = github
        .keep_comment(On::Issue(1), "report", "other")
        .unwrap()
        .by("bot");
    let page = r#"[{"id":6,"body":"<!-- report -->","created_at":"2026-01-01T00:00:00Z"}]"#;
    let (urls, _) = asked(keep, &[(200, page), (201, &hub(7, "bot", "other"))]);
    assert!(urls[1].starts_with("POST "));
}

#[test]
fn gitlab_keeps_a_note_and_passes_over_the_system_s() {
    let gitlab = Api::gitlab().repository("a/b").unwrap();
    let page = r#"[
        {"id":1,"body":"x <!-- r -->","system":true,"created_at":"2026-01-01T00:00:00Z"},
        {"id":2,"body":"y\n\n<!-- r -->","author":{"username":"bot"},"created_at":"2026-01-01T00:00:00Z"}]"#;
    let note = r#"{"id":2,"body":"z\n\n<!-- r -->","created_at":"2026-01-01T00:00:00Z"}"#;
    let (urls, found) = asked(
        gitlab.keep_comment(On::Pull(3), "r", "z").unwrap(),
        &[(200, page), (200, note)],
    );
    assert_eq!(
        urls,
        [
            "GET https://gitlab.com/api/v4/projects/a%2Fb/merge_requests/3/notes?sort=asc&order_by=created_at&per_page=100",
            "PUT https://gitlab.com/api/v4/projects/a%2Fb/merge_requests/3/notes/2",
        ]
    );
    assert_eq!(found.unwrap().unwrap().name(), "edited");
    let system =
        r#"[{"id":1,"body":"<!-- r -->","system":true,"created_at":"2026-01-01T00:00:00Z"}]"#;
    let (urls, found) = asked(
        gitlab.keep_comment(On::Issue(3), "r", "z").unwrap(),
        &[(200, system), (201, note)],
    );
    assert_eq!(
        urls[1],
        "POST https://gitlab.com/api/v4/projects/a%2Fb/issues/3/notes"
    );
    assert_eq!(found.unwrap().unwrap().name(), "made");
    let (_, found) = asked(
        gitlab.keep_comment(On::Issue(3), "r", "z").unwrap(),
        &[(200, "[]"), (201, note)],
    );
    assert!(urls[0].ends_with("/issues/3/notes?sort=asc&order_by=created_at&per_page=100"));
    assert_eq!(found.unwrap().unwrap().comment().url(), None);
}

#[test]
fn forgejo_lists_every_comment_in_one_page() {
    let forgejo = Api::codeberg().repository("a/b").unwrap();
    let page = format!("[{}]", hub(1, "x", "x"));
    let (urls, found) = asked(
        forgejo.keep_comment(On::Issue(2), "r", "t").unwrap(),
        &[(200, &page), (201, &hub(9, "bot", "t\n\n<!-- r -->"))],
    );
    assert_eq!(
        urls,
        [
            "GET https://codeberg.org/api/v1/repos/a/b/issues/2/comments",
            "POST https://codeberg.org/api/v1/repos/a/b/issues/2/comments",
        ]
    );
    assert_eq!(found.unwrap().unwrap().comment().id(), 9);
    let page = format!("[{}]", hub(4, "x", "old <!-- r -->"));
    let (urls, _) = asked(
        forgejo.keep_comment(On::Pull(2), "r", "t").unwrap(),
        &[(200, &page), (200, &hub(4, "x", "t"))],
    );
    assert_eq!(
        urls[1],
        "PATCH https://codeberg.org/api/v1/repos/a/b/issues/comments/4"
    );
}

#[test]
fn what_is_kept_is_refused_where_it_is_not_there_or_not_written() {
    let github = Api::github().repository("a/b").unwrap();
    let (_, gone) = asked(
        github.keep_comment(On::Issue(1), "r", "t").unwrap(),
        &[(404, "")],
    );
    assert_eq!(gone.unwrap(), None);
    let (_, refused) = asked(
        github.keep_comment(On::Issue(1), "r", "t").unwrap(),
        &[(200, "[]"), (403, "")],
    );
    assert_eq!(refused.unwrap_err().reason(), Kind::Forbidden);
    let (_, refused) = asked(
        github.keep_comment(On::Issue(1), "r", "t").unwrap(),
        &[(200, "[]"), (201, "{}")],
    );
    assert_eq!(refused.unwrap_err().reason(), Kind::Malformed);
}

#[test]
fn a_marker_is_one_that_an_html_comment_holds_whole() {
    let github = Api::github().repository("a/b").unwrap();
    for marker in [
        "",
        " ",
        "a--b",
        "-a",
        "a-",
        "a<b",
        "a>b",
        "a\nb",
        "a\rb",
        &"m".repeat(1025),
    ] {
        let refused = github.keep_comment(On::Issue(1), marker, "t").unwrap_err();
        assert_eq!(refused.reason(), Kind::BadName, "{marker:?}");
    }
    assert!(
        github
            .keep_comment(On::Issue(1), &"m".repeat(1024), "t")
            .is_ok()
    );
    assert!(
        github
            .keep_comment(On::Issue(1), "lunar-report v1", "t")
            .is_ok()
    );
    let blank = github.keep_comment(On::Issue(1), "r", " \n").unwrap_err();
    assert_eq!(blank.reason(), Kind::Empty);
    let large = github
        .keep_comment(On::Pull(crate::MOST_NUMBER + 1), "r", "t")
        .unwrap_err();
    assert_eq!(large.reason(), Kind::BadName);
    let (url, _) = shown(&first(github.keep_comment(On::Issue(5), "r", "t").unwrap()));
    assert_eq!(
        url,
        "https://api.github.com/repos/a/b/issues/5/comments?per_page=100"
    );
}
