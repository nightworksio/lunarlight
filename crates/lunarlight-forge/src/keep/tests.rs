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
    let keep = github
        .keep_comment(On::Pull(7), "bot", "report", "new")
        .unwrap();
    let (urls, found) = asked(keep, &[(200, &page), (200, &edited)]);
    assert_eq!(
        urls,
        [
            "GET https://api.github.com/repos/a/b/issues/7/comments?per_page=100",
            "PATCH https://api.github.com/repos/a/b/issues/comments/2",
        ]
    );
    let kept = found.unwrap().unwrap();
    assert_eq!((kept.name(), kept.item().id()), ("edited", 2));
    let (_, body) = shown(&{
        let mut keep = github
            .keep_comment(On::Pull(7), "bot", "report", "new")
            .unwrap();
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
    let keep = github
        .keep_comment(On::Issue(1), "bot", "report", "same")
        .unwrap();
    let (urls, found) = asked(keep, &[(200, &page)]);
    assert_eq!(urls.len(), 1);
    let kept = found.unwrap().unwrap();
    assert_eq!((kept.name(), kept.into_item().id()), ("unchanged", 3));
    let keep = github
        .keep_comment(On::Issue(1), "bot", "report", "other")
        .unwrap();
    let page = format!("[{}]", hub(4, "someone", "x\n\n<!-- report -->"));
    let (urls, found) = asked(keep, &[(200, &page), (201, &hub(5, "bot", "other"))]);
    assert_eq!(
        urls[1],
        "POST https://api.github.com/repos/a/b/issues/1/comments"
    );
    assert_eq!(found.unwrap().unwrap().name(), "made");
    let keep = github
        .keep_comment(On::Issue(1), "bot", "report", "other")
        .unwrap();
    let page = r#"[{"id":6,"body":"<!-- report -->","created_at":"2026-01-01T00:00:00Z"}]"#;
    let (urls, _) = asked(keep, &[(200, page), (201, &hub(7, "bot", "other"))]);
    assert!(urls[1].starts_with("POST "));
}

#[test]
fn gitlab_keeps_a_note_and_passes_over_the_system_s() {
    let gitlab = Api::gitlab().repository("a/b").unwrap();
    let page = r#"[
        {"id":1,"body":"x <!-- r -->","author":{"username":"bot"},"system":true,"created_at":"2026-01-01T00:00:00Z"},
        {"id":2,"body":"y\n\n<!-- r -->","author":{"username":"bot"},"created_at":"2026-01-01T00:00:00Z"}]"#;
    let note = r#"{"id":2,"body":"z\n\n<!-- r -->","created_at":"2026-01-01T00:00:00Z"}"#;
    let (urls, found) = asked(
        gitlab.keep_comment(On::Pull(3), "bot", "r", "z").unwrap(),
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
    let system = r#"[{"id":1,"body":"<!-- r -->","author":{"username":"bot"},"system":true,"created_at":"2026-01-01T00:00:00Z"}]"#;
    let (urls, found) = asked(
        gitlab.keep_comment(On::Issue(3), "bot", "r", "z").unwrap(),
        &[(200, system), (201, note)],
    );
    assert_eq!(
        urls[1],
        "POST https://gitlab.com/api/v4/projects/a%2Fb/issues/3/notes"
    );
    assert_eq!(found.unwrap().unwrap().name(), "made");
    let (_, found) = asked(
        gitlab.keep_comment(On::Issue(3), "bot", "r", "z").unwrap(),
        &[(200, "[]"), (201, note)],
    );
    assert!(urls[0].ends_with("/issues/3/notes?sort=asc&order_by=created_at&per_page=100"));
    assert_eq!(found.unwrap().unwrap().item().url(), None);
}

#[test]
fn forgejo_lists_every_comment_in_one_page() {
    let forgejo = Api::codeberg().repository("a/b").unwrap();
    let page = format!("[{}]", hub(1, "x", "x"));
    let (urls, found) = asked(
        forgejo.keep_comment(On::Issue(2), "bot", "r", "t").unwrap(),
        &[(200, &page), (201, &hub(9, "bot", "t\n\n<!-- r -->"))],
    );
    assert_eq!(
        urls,
        [
            "GET https://codeberg.org/api/v1/repos/a/b/issues/2/comments",
            "POST https://codeberg.org/api/v1/repos/a/b/issues/2/comments",
        ]
    );
    assert_eq!(found.unwrap().unwrap().item().id(), 9);
    let page = format!("[{}]", hub(4, "x", "old <!-- r -->"));
    let (urls, _) = asked(
        forgejo.keep_comment(On::Pull(2), "x", "r", "t").unwrap(),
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
        github.keep_comment(On::Issue(1), "bot", "r", "t").unwrap(),
        &[(404, "")],
    );
    assert_eq!(gone.unwrap(), None);
    let (_, refused) = asked(
        github.keep_comment(On::Issue(1), "bot", "r", "t").unwrap(),
        &[(200, "[]"), (403, "")],
    );
    assert_eq!(refused.unwrap_err().reason(), Kind::Forbidden);
    let (_, refused) = asked(
        github.keep_comment(On::Issue(1), "bot", "r", "t").unwrap(),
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
        let refused = github
            .keep_comment(On::Issue(1), "bot", marker, "t")
            .unwrap_err();
        assert_eq!(refused.reason(), Kind::BadName, "{marker:?}");
    }
    assert!(
        github
            .keep_comment(On::Issue(1), "bot", &"m".repeat(1024), "t")
            .is_ok()
    );
    assert!(
        github
            .keep_comment(On::Issue(1), "bot", "lunar-report v1", "t")
            .is_ok()
    );
    let blank = github
        .keep_comment(On::Issue(1), "bot", "r", " \n")
        .unwrap_err();
    assert_eq!(blank.reason(), Kind::Empty);
    let large = github
        .keep_comment(On::Pull(crate::MOST_NUMBER + 1), "bot", "r", "t")
        .unwrap_err();
    assert_eq!(large.reason(), Kind::BadName);
    for author in ["", " ", "\t\n"] {
        let refused = github
            .keep_comment(On::Issue(1), author, "r", "t")
            .unwrap_err();
        assert_eq!(refused.reason(), Kind::BadName, "{author:?}");
    }
    let (url, _) = shown(&first(
        github.keep_comment(On::Issue(5), "bot", "r", "t").unwrap(),
    ));
    assert_eq!(
        url,
        "https://api.github.com/repos/a/b/issues/5/comments?per_page=100"
    );
}

/// A marker in a comment of anyone but the author is passed over, however
/// early it comes, and the author's own is edited.
#[test]
fn only_the_author_s_comment_is_taken_for_the_one_kept() {
    let github = Api::github().repository("a/b").unwrap();
    let page = format!(
        "[{},{},{}]",
        hub(1, "someone", "x\n\n<!-- report -->"),
        hub(2, "other", "y\n\n<!-- report -->"),
        hub(3, "bot", "z\n\n<!-- report -->")
    );
    let keep = github
        .keep_comment(On::Pull(7), "bot", "report", "new")
        .unwrap();
    let (urls, found) = asked(keep, &[(200, &page), (200, &hub(3, "bot", "new"))]);
    let shouted = github
        .keep_comment(On::Pull(7), "BoT", "report", "new")
        .unwrap();
    let (again, _) = asked(shouted, &[(200, &page), (200, &hub(3, "bot", "new"))]);
    assert_eq!(again[1], urls[1]);
    assert_eq!(
        urls[1],
        "PATCH https://api.github.com/repos/a/b/issues/comments/3"
    );
    assert_eq!(found.unwrap().unwrap().item().id(), 3);
}

/// A GitHub pull request of `number` from `head` into `base` by `login`
/// saying `body`, titled `title`, of the repository itself, as JSON.
fn pull(number: u64, login: &str, title: &str, base: &str, body: &str) -> serde_json::Value {
    serde_json::json!({
        "number": number, "title": title, "body": body, "state": "open",
        "html_url": "u", "created_at": "2026-01-01T00:00:00Z",
        "user": { "login": login },
        "base": { "ref": base, "repo": { "full_name": "a/b" } },
        "head": { "ref": "x", "repo": { "full_name": "a/b" } },
    })
}

#[test]
fn a_kept_comment_found_on_a_page_reads_no_page_after_it() {
    let github = crate::testing::github(crate::Limits::new().page(1));
    let page = format!("[{}]", hub(1, "bot", "old\n\n<!-- r -->"));
    let (urls, found) = asked(
        github
            .keep_comment(On::Issue(1), "bot", "r", "new")
            .unwrap(),
        &[(200, &page), (200, &hub(1, "bot", "new\n\n<!-- r -->"))],
    );
    assert_eq!(urls.len(), 2, "{urls:?}");
    assert_eq!(found.unwrap().unwrap().name(), "edited");
    let other = format!("[{}]", hub(1, "someone", "x"));
    let (urls, found) = asked(
        github
            .keep_comment(On::Issue(1), "bot", "r", "new")
            .unwrap(),
        &[(200, &other), (200, &page), (200, &hub(1, "bot", "new"))],
    );
    assert!(urls[1].ends_with("&page=2"), "{urls:?}");
    assert_eq!(found.unwrap().unwrap().name(), "edited");
}

#[test]
fn none_is_made_past_the_most_a_listing_reads() {
    let github = crate::testing::github(crate::Limits::new().page(1).pages(1));
    let page = format!("[{}]", hub(1, "someone", "x"));
    let (urls, found) = asked(
        github.keep_comment(On::Issue(1), "bot", "r", "t").unwrap(),
        &[(200, &page)],
    );
    assert_eq!(urls.len(), 1);
    assert_eq!(found.unwrap_err().reason(), Kind::TooLong);
}

#[test]
fn a_pull_request_of_a_branch_is_kept_as_a_comment_is() {
    let github = Api::github().repository("a/b").unwrap();
    let new = NewPull::new("Bump", "x", "main").body("Why");
    let written = "Why\n\n<!-- r -->";
    let keep = || github.keep_pull(&new, "bot", "r").unwrap();
    let ours = |title: &str, base: &str| {
        serde_json::json!([pull(3, "BOT", title, base, written)]).to_string()
    };
    let (urls, found) = asked(keep(), &[(200, &ours("Bump", "main"))]);
    assert_eq!(
        urls,
        [
            "GET https://api.github.com/repos/a/b/pulls?state=open&head=a:x&sort=updated&direction=desc&per_page=100"
        ]
    );
    let kept = found.unwrap().unwrap();
    assert_eq!((kept.name(), kept.item().number()), ("unchanged", 3));
    for (title, base) in [("Old", "main"), ("Bump", "dev")] {
        let edited = pull(3, "bot", "Bump", "main", written).to_string();
        let (urls, found) = asked(keep(), &[(200, &ours(title, base)), (200, &edited)]);
        assert_eq!(urls[1], "PATCH https://api.github.com/repos/a/b/pulls/3");
        assert_eq!(found.unwrap().unwrap().name(), "edited");
    }
    let mut flow = keep();
    flow.start();
    let edit = lunarlight_testkit::exchange::sent(
        flow.answer(lunarlight_testkit::exchange::response(
            200,
            &[],
            ours("Old", "dev").as_str(),
        ))
        .unwrap(),
    )
    .unwrap();
    assert_eq!(
        shown(&edit).1,
        serde_json::json!({ "title": "Bump", "body": written, "base": "main" })
    );
    let made = pull(4, "bot", "Bump", "main", written).to_string();
    let (urls, found) = asked(keep(), &[(200, "[]"), (201, &made)]);
    assert_eq!(urls[1], "POST https://api.github.com/repos/a/b/pulls");
    let kept = found.unwrap().unwrap();
    assert_eq!((kept.name(), kept.into_item().number()), ("made", 4));
}

/// A pull request of the branch that is not the account's, or carries no
/// marker, is left as it is, and none is made beside it.
#[test]
fn a_pull_request_beside_another_s_of_its_branch_is_a_conflict() {
    let github = Api::github().repository("a/b").unwrap();
    let new = NewPull::new("Bump", "x", "main").body("Why");
    for page in [
        serde_json::json!([pull(2, "someone", "Bump", "main", "Why\n\n<!-- r -->")]),
        serde_json::json!([pull(2, "bot", "Bump", "main", "Why")]),
    ] {
        let (urls, found) = asked(
            github.keep_pull(&new, "bot", "r").unwrap(),
            &[(200, &page.to_string())],
        );
        assert_eq!(urls.len(), 1);
        assert_eq!(found.unwrap_err().reason(), Kind::Conflict);
    }
}

#[test]
fn a_pull_request_is_kept_only_as_one_that_may_be_opened() {
    let github = Api::github().repository("a/b").unwrap();
    for new in [
        NewPull::new("Bump", "x", "main"),
        NewPull::new("Bump", "x", "main").body(" "),
        NewPull::new(" ", "x", "main").body("Why"),
        NewPull::new("Bump", "", "main").body("Why"),
        NewPull::new("Bump", "x", "\t").body("Why"),
    ] {
        let refused = github.keep_pull(&new, "bot", "r").unwrap_err();
        assert_eq!(refused.reason(), Kind::Empty, "{new:?}");
    }
    let new = NewPull::new("Bump", "x", "main").body("Why");
    for (author, marker) in [("", "r"), ("bot", "a--b")] {
        let refused = github.keep_pull(&new, author, marker).unwrap_err();
        assert_eq!(refused.reason(), Kind::BadName);
    }
    let long = NewPull::new("Bump", &"x".repeat(crate::MOST_NAME + 1), "main").body("Why");
    let refused = github.keep_pull(&long, "bot", "r").unwrap_err();
    assert_eq!(refused.reason(), Kind::BadName);
}
