use lunarlight_testkit::exchange::{Driven, driven, response};

use lunarlight_http::Validators;

use super::*;
use crate::alert::AlertTool;
use crate::api::{Api, Limits};
use crate::error::Kind;
use crate::state::Which;
use crate::testing::{github, shown};

/// A GitHub issue numbered `number`, last changed `updated`, or a pull
/// request where `pull`.
fn issue(number: u64, updated: &str, pull: bool) -> String {
    let pull = if pull { r#","pull_request":{}"# } else { "" };
    format!(
        r#"{{"number":{number},"title":"t","html_url":"https://github.com/a/b/issues/{number}","state":"open","created_at":"2026-01-01T00:00:00Z","updated_at":"{updated}"{pull}}}"#
    )
}

fn issues(listed: &[String]) -> String {
    format!("[{}]", listed.join(","))
}

/// The page of `listed` issues, linking to the page numbered `next` where
/// there is one, and to the first page alone where there is none, as
/// GitHub's last page does.
fn page(listed: &[String], next: Option<u32>) -> Response {
    let link = match next {
        Some(next) => {
            format!(r#"<https://api.github.com/repos/a/b/issues?page={next}>; rel="next""#)
        }
        None => r#"<https://api.github.com/repos/a/b/issues?page=1>; rel="first""#.to_owned(),
    };
    response(200, &[("Link", link.as_str())], issues(listed))
}

fn at(text: &str) -> jiff::Timestamp {
    text.parse().unwrap()
}

/// A cursor whose poll read up to `mark`, and the ids `seen`.
fn read_to(mark: &str, seen: &[&str]) -> Cursor {
    let seen = seen.iter().map(|id| (*id).to_owned()).collect();
    Cursor::new(Validators::given(Some("\"1\""), None), Some(at(mark)), seen)
}

fn url(request: &Request) -> String {
    request.url.expose().to_string()
}

/// What `poll` finds in `answers`, and the URL of each page it asks for.
fn polled<T: Pollable>(
    mut poll: Poll<T>,
    answers: Vec<Response>,
) -> (Option<Polled<T>>, Vec<String>) {
    let ran = driven(&mut poll, &mut answers.into_iter());
    read_through(ran)
}

/// What a poll driven over its answers found, and the URL of each page it
/// asked for.
fn read_through<T>(ran: Driven<Option<T>, Error>) -> (Option<T>, Vec<String>) {
    let asked: Vec<String> = ran.sent.iter().map(url).collect();
    match ran.came {
        Some(came) => (came.unwrap(), asked),
        None => panic!("the poll asked for more pages than were given: {asked:?}"),
    }
}

fn numbers(found: &Polled<Issue>) -> Vec<u64> {
    found.items().iter().map(Issue::number).collect()
}

#[test]
fn a_first_poll_reads_the_first_page_alone_and_keeps_where_it_stopped() {
    let mut poll = github(Limits::default())
        .issues(Which::All)
        .read_back(Cursor::default(), 4);
    let first = poll.start();
    assert_eq!(first.headers.get("If-None-Match"), None);
    let listed = [
        issue(3, "2026-01-03T00:00:00Z", false),
        issue(2, "2026-01-02T00:00:00Z", true),
    ];
    let answer = response(200, &[("ETag", "\"7\"")], issues(&listed));
    let Step::Done(Some(found)) = poll.answer(answer).unwrap() else {
        panic!("a first poll reads one page");
    };
    // The pull request is weighed, and not found.
    assert_eq!(numbers(&found), [3]);
    assert!(found.changed());
    assert!(!found.cut());
    let cursor = found.cursor();
    assert_eq!(cursor.validators().etag(), Some("\"7\""));
    assert_eq!(cursor.mark(), Some(at("2026-01-03T00:00:00Z")));
    assert_eq!(cursor.seen(), ["3", "2"]);
}

#[test]
fn an_issue_poll_asks_for_what_changed_since_the_mark_and_reads_to_the_end() {
    let poll = github(Limits::default())
        .issues(Which::All)
        .read_back(read_to("2026-01-02T00:00:00Z", &["2"]), 4);
    let first = [
        issue(5, "2026-01-05T00:00:00Z", false),
        issue(4, "2026-01-04T00:00:00Z", false),
    ];
    // The issue that moved to the second page while they were read is found
    // once, and the one the poll before had read is not found; the read
    // goes on past it to the listing's end.
    let second = [
        issue(4, "2026-01-04T00:00:00Z", false),
        issue(2, "2026-01-02T00:00:00Z", false),
    ];
    let third = [issue(3, "2026-01-03T00:00:00Z", false)];
    let pages = vec![
        page(&first, Some(2)),
        page(&second, Some(3)),
        page(&third, None),
    ];
    let (found, asked) = polled(poll, pages);
    let found = found.unwrap();
    assert_eq!(numbers(&found), [5, 4, 3]);
    assert!(!found.cut());
    assert_eq!(found.cursor().seen(), ["5", "4", "2", "3"]);
    assert_eq!(found.into_items().len(), 3);
    assert_eq!(
        asked,
        [
            "https://api.github.com/repos/a/b/issues?state=all&sort=updated&direction=desc&per_page=100&since=2026-01-02T00:00:00Z",
            "https://api.github.com/repos/a/b/issues?page=2",
            "https://api.github.com/repos/a/b/issues?page=3"
        ]
    );
}

#[test]
fn forgejo_s_issues_made_long_ago_and_changed_since_are_found_past_what_was_read() {
    let repository = Api::codeberg().repository("a/b").unwrap();
    let poll = repository
        .issues(Which::All)
        .read_back(read_to("2026-01-02T00:00:00Z", &["9"]), 4);
    let made = |number: u64, updated: &str| {
        format!(
            r#"{{"number":{number},"title":"t","html_url":"https://codeberg.org/a/b/issues/{number}","state":"open","created_at":"2025-01-01T00:00:00Z","updated_at":"{updated}"}}"#
        )
    };
    // Forgejo lists the newest made first: the issue read at the mark comes
    // before an old one changed since, which a page of its own lists.
    let first = format!(
        "[{},{}]",
        made(10, "2026-01-03T00:00:00Z"),
        made(9, "2026-01-02T00:00:00Z")
    );
    let second = format!("[{}]", made(1, "2026-01-04T00:00:00Z"));
    let answers = vec![
        response(200, &[], first),
        response(200, &[], second),
        response(200, &[], "[]"),
    ];
    let (found, asked) = polled(poll, answers);
    let found = found.unwrap();
    assert_eq!(numbers(&found), [10, 1]);
    assert!(!found.cut());
    assert_eq!(found.cursor().mark(), Some(at("2026-01-04T00:00:00Z")));
    assert_eq!(
        asked[0],
        "https://codeberg.org/api/v1/repos/a/b/issues?state=all&type=issues&limit=50&since=2026-01-02T00:00:00Z"
    );
    assert_eq!(asked.len(), 3);
}

#[test]
fn a_forgejo_issue_poll_asks_with_no_validators() {
    let repository = Api::codeberg().repository("a/b").unwrap();
    let mut since = repository
        .issues(Which::All)
        .read_back(read_to("2026-01-02T00:00:00Z", &["9"]), 4);
    assert_eq!(since.start().headers.get("If-None-Match"), None);
    // A first poll has no mark to ask since, and asks with none all the
    // same: its first page unchanged says nothing of the pages past it.
    let unmarked = Cursor::new(Validators::given(Some("\"1\""), None), None, Vec::new());
    let mut first = repository.issues(Which::All).read_back(unmarked, 4);
    assert_eq!(first.start().headers.get("If-None-Match"), None);
    // A listing not held to what changed since the mark is asked with them.
    let mut pulls = repository
        .pulls(Which::All)
        .read_back(read_to("2026-01-02T00:00:00Z", &["9"]), 4);
    assert!(pulls.start().headers.get("If-None-Match").is_some());
}

#[test]
fn a_first_forgejo_issue_poll_is_read_whole_and_marks_the_newest_change() {
    let repository = Api::codeberg().repository("a/b").unwrap();
    let poll = repository
        .issues(Which::All)
        .read_back(Cursor::default(), 4);
    let made = |number: u64, updated: &str| {
        format!(
            r#"{{"number":{number},"title":"t","html_url":"https://codeberg.org/a/b/issues/{number}","state":"open","created_at":"2025-01-01T00:00:00Z","updated_at":"{updated}"}}"#
        )
    };
    // The first page holds the issues made last; one made before them and
    // changed since is on the second.
    let first = format!(
        "[{},{}]",
        made(10, "2026-01-03T00:00:00Z"),
        made(9, "2026-01-02T00:00:00Z")
    );
    let second = format!("[{}]", made(1, "2026-01-04T00:00:00Z"));
    let answers = vec![
        response(200, &[("ETag", "\"2\"")], first),
        response(200, &[], second),
        response(200, &[], "[]"),
    ];
    let (found, asked) = polled(poll, answers);
    let found = found.unwrap();
    assert_eq!(numbers(&found), [10, 9, 1]);
    assert!(!found.cut());
    let cursor = found.cursor();
    assert_eq!(cursor.mark(), Some(at("2026-01-04T00:00:00Z")));
    assert_eq!(cursor.seen(), ["1", "10", "9"]);
    assert_eq!(cursor.validators().etag(), Some("\"2\""));
    assert_eq!(
        asked,
        [
            "https://codeberg.org/api/v1/repos/a/b/issues?state=all&type=issues&limit=50",
            "https://codeberg.org/api/v1/repos/a/b/issues?state=all&type=issues&limit=50&page=2",
            "https://codeberg.org/api/v1/repos/a/b/issues?state=all&type=issues&limit=50&page=3"
        ]
    );
    // GitHub lists issues by when each last changed, so its first poll
    // reads the first page alone, whatever page it names next.
    let github = github(Limits::default())
        .issues(Which::All)
        .read_back(Cursor::default(), 4);
    let listed = [issue(3, "2026-01-03T00:00:00Z", false)];
    let (found, asked) = polled(github, vec![page(&listed, Some(2))]);
    assert_eq!(numbers(&found.unwrap()), [3]);
    assert_eq!(asked.len(), 1);
}

#[test]
fn a_listing_with_no_way_to_ask_since_the_mark_is_asked_as_it_is() {
    let poll = github(Limits::default())
        .pulls(Which::All)
        .read_back(read_to("2026-01-02T00:00:00Z", &[]), 4);
    let mut poll = poll;
    let first = url(&poll.start());
    assert!(!first.contains("since"), "{first}");
}

#[test]
fn the_first_page_is_asked_only_for_a_change_and_an_answer_of_none_finds_nothing() {
    let before = read_to("2026-01-02T00:00:00Z", &["2"]);
    let mut poll = github(Limits::default())
        .issues(Which::All)
        .read_back(before.clone(), 4);
    let first = poll.start();
    let etag = first.headers.get("If-None-Match").unwrap();
    assert_eq!(etag.expose().as_str(), "\"1\"");
    let Step::Done(Some(found)) = poll.answer(response(304, &[], "")).unwrap() else {
        panic!("an answer that nothing changed ends the poll");
    };
    assert_eq!(found.items().len(), 0);
    assert!(!found.changed());
    assert!(!found.cut());
    assert_eq!(found.cursor(), &before);
}

#[test]
fn a_304_to_a_first_page_asked_with_no_validators_is_refused() {
    let forgejo = Api::codeberg().repository("a/b").unwrap();
    for mut poll in [
        // A first poll holds none.
        github(Limits::default())
            .issues(Which::All)
            .read_back(Cursor::default(), 4),
        // Forgejo's issues are asked with none, whatever the cursor holds.
        forgejo
            .issues(Which::All)
            .read_back(read_to("2026-01-02T00:00:00Z", &["2"]), 4),
    ] {
        assert!(poll.start().headers.get("If-None-Match").is_none());
        let refused = poll.answer(response(304, &[], "")).unwrap_err();
        assert_eq!(refused.reason(), Kind::Answered);
        assert_eq!(refused.status(), Some(304));
    }
}

#[test]
fn a_repository_that_is_not_there_finds_nothing_and_a_later_page_not_there_is_refused() {
    let list = github(Limits::default()).issues(Which::All);
    let (found, _) = polled(
        list.read_back(Cursor::default(), 4),
        vec![response(404, &[], "{}")],
    );
    assert_eq!(found, None);
    let mut poll = github(Limits::default())
        .issues(Which::All)
        .read_back(read_to("2026-01-02T00:00:00Z", &[]), 4);
    poll.start();
    let first = [issue(5, "2026-01-05T00:00:00Z", false)];
    assert!(matches!(
        poll.answer(page(&first, Some(2))).unwrap(),
        Step::Send(_)
    ));
    // Only the first page answers that nothing changed.
    for later in [404, 304] {
        let mut again = github(Limits::default())
            .issues(Which::All)
            .read_back(read_to("2026-01-02T00:00:00Z", &[]), 4);
        again.start();
        again.answer(page(&first, Some(2))).unwrap();
        let refused = again.answer(response(later, &[], "")).unwrap_err();
        assert_ne!(refused.reason(), Kind::Elsewhere, "{later}");
    }
}

#[test]
fn a_poll_stops_at_its_most_pages_and_is_cut() {
    let poll = github(Limits::default())
        .issues(Which::All)
        .read_back(read_to("2026-01-01T00:00:00Z", &[]), 2);
    let pages = vec![
        page(&[issue(5, "2026-01-05T00:00:00Z", false)], Some(2)),
        page(&[issue(4, "2026-01-04T00:00:00Z", false)], Some(3)),
    ];
    let (found, asked) = polled(poll, pages);
    let found = found.unwrap();
    assert_eq!(numbers(&found), [5, 4]);
    assert!(found.cut());
    assert_eq!(asked.len(), 2);
    // It reads one page where it is asked for none.
    let poll = github(Limits::default())
        .issues(Which::All)
        .read_back(read_to("2026-01-01T00:00:00Z", &[]), 0);
    let pages = vec![page(&[issue(5, "2026-01-05T00:00:00Z", false)], Some(2))];
    let (found, asked) = polled(poll, pages);
    assert!(found.unwrap().cut());
    assert_eq!(asked.len(), 1);
}

#[test]
fn a_poll_that_stops_outside_the_api_is_cut_there() {
    let poll = github(Limits::default().stop_outside())
        .issues(Which::All)
        .read_back(read_to("2026-01-01T00:00:00Z", &[]), 4);
    let outside = r#"<https://elsewhere.example/repos/a/b/issues?page=2>; rel="next""#;
    let first = response(
        200,
        &[("Link", outside)],
        issues(&[issue(5, "2026-01-05T00:00:00Z", false)]),
    );
    let (found, asked) = polled(poll, vec![first]);
    let found = found.unwrap();
    assert_eq!(numbers(&found), [5]);
    assert!(found.cut());
    assert_eq!(asked.len(), 1);
}

#[test]
fn a_page_of_what_the_listing_leaves_out_is_weighed_all_the_same() {
    let poll = github(Limits::default())
        .issues(Which::All)
        .read_back(read_to("2026-01-02T00:00:00Z", &[]), 4);
    let first = [issue(5, "2026-01-05T00:00:00Z", true)];
    let (found, asked) = polled(poll, vec![page(&first, None)]);
    let found = found.unwrap();
    assert_eq!(found.items().len(), 0);
    assert_eq!(found.cursor().mark(), Some(at("2026-01-05T00:00:00Z")));
    assert_eq!(found.cursor().seen(), ["5"]);
    assert_eq!(asked.len(), 1);
}

#[test]
fn a_page_that_lists_nothing_ends_the_read_whatever_its_link_says() {
    let poll = github(Limits::default())
        .issues(Which::All)
        .read_back(read_to("2026-01-02T00:00:00Z", &[]), 4);
    let (found, asked) = polled(poll, vec![page(&[], Some(2))]);
    let found = found.unwrap();
    assert!(!found.cut());
    assert_eq!(found.items().len(), 0);
    assert_eq!(asked.len(), 1);
}

#[test]
fn the_next_cursor_remembers_as_many_ids_as_a_page_lists() {
    let poll = github(Limits::default().page(2))
        .issues(Which::All)
        .read_back(read_to("2026-01-01T00:00:00Z", &[]), 4);
    let listed = [
        issue(4, "2026-01-04T00:00:00Z", false),
        issue(3, "2026-01-03T00:00:00Z", false),
        issue(2, "2026-01-02T00:00:00Z", false),
    ];
    let (found, _) = polled(poll, vec![page(&listed, None)]);
    assert_eq!(found.unwrap().cursor().seen(), ["4", "3"]);
}

#[test]
fn a_read_of_github_s_tags_remembers_every_name_it_may_list() {
    let poll = github(Limits::default().page(2))
        .tags()
        .read_back(Cursor::new(Validators::default(), None, Vec::new()), 2);
    let tag = |name: &str| format!(r#"{{"name":"{name}","commit":{{"sha":"c"}}}}"#);
    let next = r#"<https://api.github.com/repos/a/b/tags?page=2>; rel="next""#;
    let answers = vec![
        response(
            200,
            &[("Link", next)],
            format!("[{},{}]", tag("v1"), tag("v2")),
        ),
        response(200, &[], format!("[{},{}]", tag("v3"), tag("v4"))),
    ];
    let (found, asked) = polled(poll, answers);
    assert_eq!(asked.len(), 2);
    assert_eq!(found.unwrap().cursor().seen(), ["v1", "v2", "v3", "v4"]);
}

#[test]
fn starting_again_reads_from_the_first_page_afresh() {
    let mut poll = github(Limits::default())
        .issues(Which::All)
        .read_back(read_to("2026-01-02T00:00:00Z", &[]), 4);
    poll.start();
    let first = [issue(5, "2026-01-05T00:00:00Z", false)];
    poll.answer(page(&first, Some(2))).unwrap();
    let again = url(&poll.start());
    assert!(again.ends_with("&since=2026-01-02T00:00:00Z"), "{again}");
    let listed = [
        issue(3, "2026-01-03T00:00:00Z", false),
        issue(1, "2026-01-01T00:00:00Z", false),
    ];
    let Step::Done(Some(found)) = poll.answer(page(&listed, None)).unwrap() else {
        panic!("the listing ends");
    };
    assert_eq!(numbers(&found), [3]);
    assert!(!found.cut());
}

#[test]
fn commits_are_read_back_by_their_sha_and_releases_by_when_they_were_published() {
    let commit = |sha: &str| {
        format!(
            r#"{{"sha":"{sha}","html_url":"https://github.com/a/b/commit/{sha}","commit":{{"message":"m","author":{{"name":"n","email":"e","date":"2020-01-01T00:00:00Z"}}}},"parents":[]}}"#
        )
    };
    let before = Cursor::new(Validators::none(), None, vec!["b".to_owned()]);
    let poll = github(Limits::default())
        .commits(None)
        .unwrap()
        .read_back(before, 4);
    let listed = format!("[{},{}]", commit("c"), commit("b"));
    let (found, _) = polled(poll, vec![response(200, &[], &listed)]);
    let found = found.unwrap();
    let shas: Vec<&str> = found.items().iter().map(Commit::sha).collect();
    assert_eq!(shas, ["c"]);
    assert_eq!(found.cursor().mark(), None);
    // A draft made before the mark and published since is read as new.
    let release = |tag: &str, published: &str| {
        format!(
            r#"{{"tag_name":"{tag}","html_url":"https://github.com/a/b/releases/{tag}","created_at":"2026-01-01T00:00:00Z","published_at":{published}}}"#
        )
    };
    let poll = github(Limits::default())
        .releases()
        .read_back(read_to("2026-01-02T00:00:00Z", &[]), 4);
    let listed = format!(
        "[{},{}]",
        release("v2", r#""2026-01-03T00:00:00Z""#),
        release("v1", "null")
    );
    let (found, _) = polled(poll, vec![response(200, &[], &listed)]);
    let found = found.unwrap();
    let tags: Vec<&str> = found.items().iter().map(Release::tag).collect();
    assert_eq!(tags, ["v2"]);
}

/// A GitHub commit `sha` whose parents are `parents`.
fn commit(sha: &str, parents: &[&str]) -> String {
    let parents: Vec<String> = parents
        .iter()
        .map(|parent| format!(r#"{{"sha":"{parent}"}}"#))
        .collect();
    format!(
        r#"{{"sha":"{sha}","html_url":"https://github.com/a/b/commit/{sha}","commit":{{"message":"m"}},"parents":[{}]}}"#,
        parents.join(",")
    )
}

/// What a poll of the commits after one that read `seen` finds in the
/// page that lists `listed`, which names a next page.
fn commits_polled(seen: &[&str], listed: &[String]) -> Polled<Commit> {
    let seen = seen.iter().map(|sha| (*sha).to_owned()).collect();
    let poll = github(Limits::default())
        .commits(None)
        .unwrap()
        .read_back(Cursor::new(Validators::none(), None, seen), 4);
    let link = r#"<https://api.github.com/repos/a/b/commits?page=2>; rel="next""#;
    let answer = response(200, &[("Link", link)], format!("[{}]", listed.join(",")));
    polled(poll, vec![answer]).0.unwrap()
}

#[test]
fn a_read_of_commits_is_cut_where_a_commit_found_names_a_parent_it_did_not_reach() {
    // A merge of a branch dated before the head read: its commits are
    // listed past the head, on a page the read stops before.
    let found = commits_polled(&["h"], &[commit("m", &["h", "f"]), commit("h", &["g"])]);
    let shas: Vec<&str> = found.items().iter().map(Commit::sha).collect();
    assert_eq!(shas, ["m"]);
    assert!(found.cut());
    // A parent the read listed, or had read before, is reached.
    let found = commits_polled(
        &["h", "g"],
        &[
            commit("m", &["h", "f"]),
            commit("f", &["g"]),
            commit("h", &["g"]),
        ],
    );
    assert!(!found.cut());
    // A commit the poll before had read follows what it follows.
    let found = commits_polled(&["h"], &[commit("n", &["h"]), commit("h", &["g"])]);
    assert!(!found.cut());
}

#[test]
fn a_first_read_of_commits_has_nothing_to_reach_and_is_not_cut() {
    let found = commits_polled(&[], &[commit("h", &["g"])]);
    assert_eq!(found.items().len(), 1);
    assert!(!found.cut());
}

#[test]
fn pull_requests_are_read_back_by_when_they_last_changed() {
    let pull = |number: u64, updated: &str| {
        format!(
            r#"{{"number":{number},"title":"t","html_url":"https://github.com/a/b/pull/{number}","state":"open","created_at":"2026-01-01T00:00:00Z","updated_at":"{updated}","base":{{"ref":"main"}},"head":{{"ref":"x","sha":"s"}}}}"#
        )
    };
    let pulls = github(Limits::default())
        .pulls(Which::All)
        .read_back(read_to("2026-01-02T00:00:00Z", &["1"]), 4);
    let listed = format!(
        "[{},{}]",
        pull(2, "2026-01-03T00:00:00Z"),
        pull(1, "2026-01-02T00:00:00Z")
    );
    let (found, _) = polled(pulls, vec![response(200, &[], &listed)]);
    let found = found.unwrap();
    let numbers: Vec<u64> = found.items().iter().map(PullRequest::number).collect();
    assert_eq!(numbers, [2]);
}

/// What `poll` finds in `answers` where it hands back every item, and the
/// URL of each page it asks for.
fn every<T: Pollable>(
    poll: Poll<T>,
    answers: Vec<Response>,
) -> (Option<Polled<Judged<T>>>, Vec<String>) {
    let mut poll = poll.every();
    read_through(driven(&mut poll, &mut answers.into_iter()))
}

#[test]
fn a_poll_of_every_item_hands_each_back_judged_and_reads_as_the_poll_of_the_fresh() {
    let poll = || {
        github(Limits::default())
            .issues(Which::All)
            .read_back(read_to("2026-01-02T00:00:00Z", &["2"]), 4)
    };
    let pages = || {
        let first = [
            issue(5, "2026-01-05T00:00:00Z", false),
            issue(6, "2026-01-04T00:00:00Z", true),
            issue(4, "2026-01-04T00:00:00Z", false),
        ];
        let second = [
            issue(4, "2026-01-04T00:00:00Z", false),
            issue(2, "2026-01-02T00:00:00Z", false),
        ];
        let third = [issue(3, "2026-01-03T00:00:00Z", false)];
        vec![
            page(&first, Some(2)),
            page(&second, Some(3)),
            page(&third, None),
        ]
    };
    let (judged, asked) = every(poll(), pages());
    let judged = judged.unwrap();
    // Each as often as it was listed, the one moved between pages twice and
    // fresh both times; the one read before is not fresh, and the pull
    // request is weighed and not handed back.
    let told: Vec<(u64, bool)> = judged
        .items()
        .iter()
        .map(|judged| (judged.item().number(), judged.fresh()))
        .collect();
    assert_eq!(
        told,
        [(5, true), (4, true), (4, true), (2, false), (3, true)]
    );
    let (fresh, asked_fresh) = polled(poll(), pages());
    let fresh = fresh.unwrap();
    assert_eq!(asked, asked_fresh);
    assert_eq!(judged.cursor(), fresh.cursor());
    assert_eq!((judged.cut(), judged.changed()), (false, true));
    let kept: Vec<Issue> = judged
        .into_items()
        .into_iter()
        .map(Judged::into_item)
        .collect();
    assert_eq!(
        kept.iter().map(Issue::number).collect::<Vec<_>>(),
        [5, 4, 4, 2, 3]
    );
    assert_eq!(numbers(&fresh), [5, 4, 3]);
}

#[test]
fn a_poll_of_every_item_finds_nothing_where_nothing_is_there_and_keeps_the_cursor_unchanged() {
    let before = read_to("2026-01-02T00:00:00Z", &["2"]);
    let poll = || {
        github(Limits::default())
            .issues(Which::All)
            .read_back(before.clone(), 4)
    };
    let (found, _) = every(poll(), vec![response(404, &[], "{}")]);
    assert_eq!(found, None);
    let (found, asked) = every(poll(), vec![response(304, &[], "")]);
    let found = found.unwrap();
    assert_eq!(found.items(), []);
    assert!(!found.changed());
    assert_eq!(found.cursor(), &before);
    assert!(
        asked[0].ends_with("&since=2026-01-02T00:00:00Z"),
        "{asked:?}"
    );
    // Started again, it reads afresh.
    let mut again = poll().every();
    again.start();
    let first = [issue(5, "2026-01-05T00:00:00Z", false)];
    assert!(matches!(
        again.answer(page(&first, Some(2))),
        Ok(Step::Send(_))
    ));
    let first = again.start();
    assert_eq!(
        first
            .headers
            .get("If-None-Match")
            .unwrap()
            .expose()
            .as_str(),
        "\"1\""
    );
    let Ok(Step::Done(Some(found))) = again.answer(page(&first_page(), None)) else {
        panic!("a page with no next one ends the read");
    };
    assert_eq!(found.items().len(), 1);
    assert!(!found.items()[0].fresh());
}

/// A first page that lists the issue read before alone.
fn first_page() -> [String; 1] {
    [issue(2, "2026-01-02T00:00:00Z", false)]
}

#[test]
fn a_poll_of_every_commit_is_cut_by_the_parents_of_the_fresh_alone() {
    let link = r#"<https://api.github.com/repos/a/b/commits?page=2>; rel="next""#;
    let poll = |seen: &[&str]| {
        let seen = seen.iter().map(|sha| (*sha).to_owned()).collect();
        github(Limits::default())
            .commits(None)
            .unwrap()
            .read_back(Cursor::new(Validators::none(), None, seen), 4)
    };
    let answer =
        |listed: &[String]| response(200, &[("Link", link)], format!("[{}]", listed.join(",")));
    // The head read before names a parent the read did not reach; it was
    // read, so nothing it follows says the read fell short.
    let listed = [commit("n", &["h"]), commit("h", &["g"])];
    let (found, _) = every(poll(&["h"]), vec![answer(&listed)]);
    let found = found.unwrap();
    let told: Vec<(&str, bool)> = found
        .items()
        .iter()
        .map(|judged| (judged.item().sha(), judged.fresh()))
        .collect();
    assert_eq!(told, [("n", true), ("h", false)]);
    assert!(!found.cut());
    // A fresh merge that names a parent the read did not reach cuts it.
    let listed = [commit("m", &["h", "f"]), commit("h", &["g"])];
    let (found, _) = every(poll(&["h"]), vec![answer(&listed)]);
    assert!(found.unwrap().cut());
}

/// A GitHub event numbered `id`, made `at`.
fn event(id: u64, at: &str) -> String {
    format!(r#"{{"id":"{id}","type":"PushEvent","created_at":"{at}"}}"#)
}

#[test]
fn an_owner_s_activity_is_read_back_by_its_id_and_one_listed_late_is_found() {
    let owner = Api::github().organization("acme").unwrap();
    let seen = vec!["10".to_owned(), "9".to_owned()];
    let before = Cursor::new(Validators::given(Some("\"1\""), None), None, seen);
    let mut poll = owner.activity().unwrap().read_back(before, 4);
    let first = poll.start();
    assert_eq!(
        url(&first),
        "https://api.github.com/orgs/acme/events?per_page=100"
    );
    let etag = first.headers.get("If-None-Match").unwrap();
    assert_eq!(etag.expose().as_str(), "\"1\"");
    // GitHub listed event 11 late: it was made before the events read
    // around it, and is found by its id all the same.
    let listed = format!(
        "[{},{},{},{}]",
        event(12, "2026-01-05T00:00:00Z"),
        event(10, "2026-01-04T00:00:00Z"),
        event(11, "2026-01-01T00:00:00Z"),
        event(9, "2026-01-03T00:00:00Z"),
    );
    let answer = response(200, &[("ETag", "\"2\"")], &listed);
    let Step::Done(Some(found)) = poll.answer(answer).unwrap() else {
        panic!("the read stops at a page with an event read before");
    };
    let ids: Vec<u64> = found.items().iter().map(Activity::id).collect();
    assert_eq!(ids, [12, 11]);
    assert!(!found.cut());
    let cursor = found.cursor();
    assert_eq!(cursor.mark(), None);
    assert_eq!(cursor.seen(), ["12", "10", "11", "9"]);
    assert_eq!(cursor.validators().etag(), Some("\"2\""));
}

/// A GitHub code scanning alert numbered `number`, last changed `updated`.
fn alert(number: u64, updated: &str) -> String {
    format!(
        r#"{{"number":{number},"state":"open","html_url":"https://github.com/a/b/security/code-scanning/{number}","created_at":"2026-01-01T00:00:00Z","updated_at":"{updated}"}}"#
    )
}

#[test]
fn github_s_alerts_are_asked_by_when_each_last_changed_and_read_back_to_the_mark() {
    let alerts = github(Limits::default())
        .alerts(Some(AlertTool::CodeScanning), Which::All)
        .unwrap();
    let mut poll = alerts.read_back(read_to("2026-01-03T00:00:00Z", &["3"]), 4);
    let first = poll.start();
    assert_eq!(
        url(&first),
        "https://api.github.com/repos/a/b/code-scanning/alerts?per_page=100&sort=updated&direction=desc"
    );
    assert!(first.headers.get("If-None-Match").is_some());
    let listed = format!(
        "[{},{},{}]",
        alert(5, "2026-01-05T00:00:00Z"),
        alert(3, "2026-01-03T00:00:00Z"),
        alert(2, "2026-01-02T00:00:00Z"),
    );
    let Step::Done(Some(found)) = poll.answer(response(200, &[], &listed)).unwrap() else {
        panic!("the read stops at an alert read before");
    };
    let numbers: Vec<u64> = found.items().iter().map(Alert::number).collect();
    assert_eq!(numbers, [5]);
    assert_eq!(found.cursor().mark(), Some(at("2026-01-05T00:00:00Z")));
    assert_eq!(found.cursor().seen(), ["5", "3", "2"]);
}

/// A GitLab vulnerability numbered `number`, detected on the first of
/// January and last changed `updated`.
fn vulnerability(number: u64, updated: &str) -> serde_json::Value {
    serde_json::json!({
        "id": format!("gid://gitlab/Vulnerability/{number}"), "state": "DETECTED",
        "detectedAt": "2026-01-01T00:00:00Z", "updatedAt": updated,
        "webUrl": format!("https://gitlab.com/g/p/-/security/vulnerabilities/{number}")
    })
}

/// A page of `nodes`, ending at the cursor `next` where there is a next.
fn vulnerabilities(nodes: &[serde_json::Value], next: Option<&str>) -> Response {
    let body = serde_json::json!({"data": {"project": {"vulnerabilities": {
        "nodes": nodes,
        "pageInfo": {"hasNextPage": next.is_some(), "endCursor": next}
    }}}});
    response(200, &[], body.to_string())
}

#[test]
fn gitlab_s_vulnerabilities_are_read_back_whole_by_their_cursors_with_no_validators() {
    let gitlab = Api::gitlab().repository("g/p").unwrap();
    let before = read_to("2026-01-03T00:00:00Z", &["3"]);
    let mut poll = gitlab
        .alerts(None, Which::All)
        .unwrap()
        .read_back(before, 4);
    let first = poll.start();
    assert_eq!(first.method.as_str(), "POST");
    assert_eq!(first.headers.get("If-None-Match"), None);
    assert!(shown(&first).1["variables"]["after"].is_null());
    // Vulnerability 1 was detected long ago and changed since: GitLab lists
    // it past those the poll before had read, and the read whole finds it.
    let first_page = vulnerabilities(
        &[
            vulnerability(5, "2026-01-05T00:00:00Z"),
            vulnerability(3, "2026-01-03T00:00:00Z"),
        ],
        Some("a"),
    );
    let Step::Send(next) = poll.answer(first_page).unwrap() else {
        panic!("a read whole reads on past what was read");
    };
    assert_eq!(shown(&next).1["variables"]["after"], "a");
    let last_page = vulnerabilities(
        &[
            vulnerability(2, "2026-01-02T00:00:00Z"),
            vulnerability(1, "2026-01-04T00:00:00Z"),
        ],
        None,
    );
    let Step::Done(Some(found)) = poll.answer(last_page).unwrap() else {
        panic!("the listing ends");
    };
    let numbers: Vec<u64> = found.items().iter().map(Alert::number).collect();
    assert_eq!(numbers, [5, 1]);
    assert!(!found.cut());
    assert_eq!(found.cursor().mark(), Some(at("2026-01-05T00:00:00Z")));
    // A project GitLab names no vulnerabilities of finds nothing.
    let mut poll = gitlab
        .alerts(None, Which::All)
        .unwrap()
        .read_back(Cursor::default(), 4);
    poll.start();
    let unlisted = response(200, &[], r#"{"data": {"project": null}}"#);
    assert!(matches!(poll.answer(unlisted).unwrap(), Step::Done(None)));
}
