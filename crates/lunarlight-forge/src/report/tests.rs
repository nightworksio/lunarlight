use std::error::Error as _;

use lunarlight_http::{Flow, HttpError, Method, Request, Step, UnansweredKind};
use lunarlight_said::Says as _;
use lunarlight_secret::SecretText;
use lunarlight_testkit::exchange::{driven, response};
use serde_json::{Value, json};

use super::*;
use crate::api::Api;
use crate::check::CheckState;
use crate::testing::{answered, first, shown};
use crate::{MOST_FILE_PATH, MOST_NUMBER};

/// The repository `a/b` on GitHub, GitLab and Codeberg.
fn repositories() -> [Repository; 3] {
    [
        Api::github().repository("a/b").unwrap(),
        Api::gitlab().repository("a/b").unwrap(),
        Api::codeberg().repository("a/b").unwrap(),
    ]
}

/// The repository `a/b` on GitHub.
fn github() -> Repository {
    Api::github().repository("a/b").unwrap()
}

/// A check run, as GitHub answers one made or changed.
const RUN: &str = r#"{"id":7,"name":"lint","head_sha":"abc","status":"completed",
    "conclusion":"failure","html_url":"https://github.example/a/b/runs/7",
    "details_url":"https://ci.example/7","external_id":""}"#;

#[test]
fn a_text_is_held_to_its_bytes_and_a_page_to_the_web() {
    assert_eq!(within("abc", 3).unwrap(), "abc");
    assert_eq!(within("", 0).unwrap(), "");
    assert_eq!(within("abcd", 3).unwrap_err().reason(), Kind::TooLong);
    // A limit is of bytes: two characters of two bytes each are four.
    assert_eq!(within("\u{e9}\u{e9}", 4).unwrap(), "\u{e9}\u{e9}");
    assert_eq!(
        within("\u{e9}\u{e9}", 3).unwrap_err().reason(),
        Kind::TooLong
    );
    assert_eq!(told("a", 1).unwrap(), "a");
    assert_eq!(told("", 1).unwrap_err().reason(), Kind::Empty);
    assert_eq!(told(" \n", 9).unwrap_err().reason(), Kind::Empty);
    assert_eq!(told("ab", 1).unwrap_err().reason(), Kind::TooLong);
    for url in ["https://a", "http://a", "https://ci.example/run/7?x=1"] {
        assert_eq!(page(url, 64).unwrap(), url);
    }
    for url in [
        "",
        "https://",
        "http://",
        "ftp://a",
        "HTTPS://a",
        "//a",
        "a",
        " https://a",
    ] {
        assert_eq!(page(url, 64).unwrap_err().reason(), Kind::BadUrl, "{url}");
    }
    assert_eq!(page("https://ab", 10).unwrap(), "https://ab");
    assert_eq!(page("https://abc", 10).unwrap_err().reason(), Kind::TooLong);
}

#[test]
fn a_state_is_written_as_each_forge_names_it_or_not_at_all() {
    let names: Vec<_> = StatusState::ALL.iter().map(|state| state.name()).collect();
    assert_eq!(
        names,
        [
            "pending",
            "running",
            "passed",
            "failed",
            "errored",
            "cancelled"
        ]
    );
    let said = |forge| StatusState::ALL.map(|state| state.said_on(forge));
    assert_eq!(
        said(Forge::GitHub),
        [
            Some("pending"),
            None,
            Some("success"),
            Some("failure"),
            Some("error"),
            None
        ]
    );
    assert_eq!(said(Forge::Forgejo), said(Forge::GitHub));
    assert_eq!(
        said(Forge::GitLab),
        [
            Some("pending"),
            Some("running"),
            Some("success"),
            Some("failed"),
            None,
            Some("canceled")
        ]
    );
    assert_eq!(MOST_GITLAB_STATUS_TEXT, 255);
    assert_eq!(most_status_text(Forge::GitLab), 255);
    assert_eq!(most_status_text(Forge::GitHub), MOST_NAME);
    assert_eq!(most_status_text(Forge::Forgejo), MOST_NAME);
}

#[test]
fn a_status_is_set_on_each_forge_its_own_way() {
    let status = NewStatus::new(StatusState::Failed)
        .context("ci/lint")
        .description("2 findings")
        .target_url("https://ci.example/7");
    let [github, gitlab, forgejo] = repositories();
    let hub = json!({
        "state": "failure", "context": "ci/lint", "description": "2 findings",
        "target_url": "https://ci.example/7",
    });
    let lab = json!({
        "state": "failed", "name": "ci/lint", "description": "2 findings",
        "target_url": "https://ci.example/7",
    });
    for (repository, url, body) in [
        (
            &github,
            "https://api.github.com/repos/a/b/statuses/abc",
            &hub,
        ),
        (
            &gitlab,
            "https://gitlab.com/api/v4/projects/a%2Fb/statuses/abc",
            &lab,
        ),
        (
            &forgejo,
            "https://codeberg.org/api/v1/repos/a/b/statuses/abc",
            &hub,
        ),
    ] {
        let request = first(repository.set_status("abc", &status).unwrap());
        assert_eq!(request.method, Method::Post);
        assert_eq!(shown(&request), (url.to_owned(), body.clone()));
    }
    // A status that says where the check stands and no more sends that alone.
    let bare = first(
        github
            .set_status("abc", &NewStatus::new(StatusState::Pending))
            .unwrap(),
    );
    assert_eq!(shown(&bare).1, json!({ "state": "pending" }));
    // A name in a path is one segment of it.
    let named = first(
        github
            .set_status("a/b", &NewStatus::new(StatusState::Passed))
            .unwrap(),
    );
    assert_eq!(
        shown(&named).0,
        "https://api.github.com/repos/a/b/statuses/a%2Fb"
    );
}

#[test]
fn a_status_no_forge_takes_is_refused_before_it_is_sent() {
    let [github, gitlab, forgejo] = repositories();
    let refused = |repository: &Repository, sha: &str, status: &NewStatus| {
        repository.set_status(sha, status).unwrap_err().reason()
    };
    let pending = NewStatus::new(StatusState::Pending);
    for sha in ["", ".", ".."] {
        assert_eq!(refused(&github, sha, &pending), Kind::BadName);
    }
    for (repository, state) in [
        (&github, StatusState::Running),
        (&github, StatusState::Cancelled),
        (&forgejo, StatusState::Running),
        (&forgejo, StatusState::Cancelled),
        (&gitlab, StatusState::Errored),
    ] {
        let status = NewStatus::new(state);
        assert_eq!(refused(repository, "abc", &status), Kind::Unsupported);
    }
    for (repository, state) in [
        (&gitlab, StatusState::Running),
        (&gitlab, StatusState::Cancelled),
        (&github, StatusState::Errored),
        (&forgejo, StatusState::Errored),
    ] {
        assert!(
            repository.set_status("abc", &NewStatus::new(state)).is_ok(),
            "{state:?}"
        );
    }
    assert_eq!(
        refused(&github, "abc", &pending.clone().context(" ")),
        Kind::Empty
    );
    let longest = "c".repeat(MOST_NAME);
    assert!(
        gitlab
            .set_status("abc", &pending.clone().context(&longest))
            .is_ok()
    );
    let long = format!("{longest}c");
    assert_eq!(
        refused(&gitlab, "abc", &pending.clone().context(&long)),
        Kind::TooLong
    );
    assert_eq!(
        refused(&github, "abc", &pending.clone().target_url("ci.example")),
        Kind::BadUrl
    );
    for (repository, most) in [(&github, MOST_NAME), (&gitlab, 255), (&forgejo, MOST_NAME)] {
        let at = "d".repeat(most);
        let over = format!("{at}d");
        let described =
            |text: &str| repository.set_status("abc", &pending.clone().description(text));
        assert!(described(&at).is_ok());
        assert_eq!(described(&over).unwrap_err().reason(), Kind::TooLong);
        let url = format!("https://{}", "u".repeat(most.saturating_sub(8)));
        let linked = |url: &str| repository.set_status("abc", &pending.clone().target_url(url));
        assert!(linked(&url).is_ok());
        assert_eq!(
            linked(&format!("{url}u")).unwrap_err().reason(),
            Kind::TooLong
        );
    }
    // An empty description is one a forge is asked to clear.
    let cleared = first(
        github
            .set_status("abc", &pending.clone().description(""))
            .unwrap(),
    );
    assert_eq!(
        shown(&cleared).1,
        json!({ "state": "pending", "description": "" })
    );
}

#[test]
fn a_status_set_is_read_as_the_forge_made_it() {
    let [github, gitlab, forgejo] = repositories();
    let status = NewStatus::new(StatusState::Passed);
    let hub = r#"{"id":9,"state":"success","context":"ci/lint","description":"ok",
        "target_url":"https://ci.example/7","creator":{"login":"bot"},
        "created_at":"2026-12-01T10:00:00Z","updated_at":"2026-12-01T10:00:00Z"}"#;
    let set = answered(github.set_status("abc", &status).unwrap(), 201, hub).unwrap();
    assert_eq!((set.id(), set.context()), (9, "ci/lint"));
    assert_eq!((set.state(), set.said()), (CheckState::Passed, "success"));
    assert_eq!(set.description(), Some("ok"));
    assert_eq!(set.url(), Some("https://ci.example/7"));
    let lab = r#"{"id":93,"name":"default","sha":"abc","status":"running",
        "description":null,"target_url":null,"allow_failure":false,
        "created_at":"2026-12-01T10:00:00Z","started_at":null,"finished_at":null}"#;
    let set = answered(gitlab.set_status("abc", &status).unwrap(), 201, lab).unwrap();
    assert_eq!((set.id(), set.context()), (93, "default"));
    assert_eq!((set.state(), set.said()), (CheckState::Pending, "running"));
    assert_eq!(set.sha(), Some("abc"));
    let written = r#"{"id":4,"status":"failure","context":"ci/lint","description":"",
        "target_url":"","creator":null,"created_at":"2026-12-01T10:00:00Z",
        "updated_at":"2026-12-01T10:00:00Z"}"#;
    let set = answered(forgejo.set_status("abc", &status).unwrap(), 201, written).unwrap();
    assert_eq!((set.state(), set.said()), (CheckState::Failed, "failure"));
    // The flow asks for the same request each time it is started.
    let mut flow = github.set_status("abc", &status).unwrap();
    assert_eq!(shown(&flow.start()), shown(&flow.start()));
}

#[test]
fn a_refusal_of_a_report_is_told_by_its_status() {
    let status = NewStatus::new(StatusState::Passed);
    let refused = |code: u16, body: &str| {
        let flow = github().set_status("abc", &status).unwrap();
        let error = answered(flow, code, body).unwrap_err();
        let said = error.said().map(|said| said.as_str().to_owned());
        (error.reason(), error.status(), said)
    };
    assert_eq!(
        refused(404, r#"{"message":"Not Found"}"#),
        (Kind::Missing, Some(404), Some("Not Found".to_owned()))
    );
    assert_eq!(refused(404, ""), (Kind::Missing, Some(404), None));
    assert_eq!(
        refused(
            403,
            r#"{"message":"Resource not accessible by integration"}"#
        ),
        (
            Kind::Forbidden,
            Some(403),
            Some("Resource not accessible by integration".to_owned())
        )
    );
    assert_eq!(refused(401, "{}"), (Kind::Unauthorized, Some(401), None));
    assert_eq!(
        refused(422, r#"{"message":"No commit found for SHA: abc"}"#),
        (
            Kind::Answered,
            Some(422),
            Some("No commit found for SHA: abc".to_owned())
        )
    );
    assert_eq!(refused(429, "{}"), (Kind::RateLimited, Some(429), None));
    assert_eq!(refused(201, "[]").0, Kind::Malformed);
    assert_eq!(refused(201, "{").0, Kind::Malformed);
    // An answer that is a success is read, whatever a `404` would be.
    let ok = response(200, &[], "{}");
    assert_eq!(reported(Forge::GitHub, &ok).unwrap(), b"{}");
}

#[test]
fn the_words_of_a_check_run_are_github_s() {
    let names: Vec<_> = Conclusion::ALL.iter().map(|c| c.name()).collect();
    assert_eq!(
        names,
        [
            "success",
            "failure",
            "neutral",
            "cancelled",
            "skipped",
            "timed_out",
            "action_required"
        ]
    );
    let levels: Vec<_> = AnnotationLevel::ALL.iter().map(|l| l.name()).collect();
    assert_eq!(levels, ["notice", "warning", "failure"]);
    let done = Progress::Completed(Conclusion::Neutral);
    assert_eq!(
        (Progress::Queued.status(), Progress::Queued.conclusion()),
        ("queued", None)
    );
    assert_eq!(
        (
            Progress::InProgress.status(),
            Progress::InProgress.conclusion()
        ),
        ("in_progress", None)
    );
    assert_eq!(
        (done.status(), done.conclusion()),
        ("completed", Some(Conclusion::Neutral))
    );
    assert_eq!(MOST_ANNOTATIONS, 50);
    assert_eq!((MOST_CHECK_SUMMARY, MOST_CHECK_TEXT), (65_535, 65_535));
    assert_eq!(
        (MOST_ANNOTATION_MESSAGE, MOST_ANNOTATION_DETAILS),
        (64_000, 64_000)
    );
    assert_eq!(MOST_ANNOTATION_TITLE, 255);
}

#[test]
fn a_check_run_is_made_on_its_commit() {
    let run = NewCheckRun::new("lint", "abc")
        .progress(Progress::Completed(Conclusion::Failure))
        .output(CheckOutput::new("2 findings", "## Lint").text("more"))
        .details_url("https://ci.example/7")
        .external_id("run-7");
    let request = first(github().create_check_run(&run).unwrap());
    assert_eq!(request.method, Method::Post);
    assert_eq!(
        shown(&request),
        (
            "https://api.github.com/repos/a/b/check-runs".to_owned(),
            json!({
                "name": "lint", "head_sha": "abc", "status": "completed",
                "conclusion": "failure", "details_url": "https://ci.example/7",
                "external_id": "run-7",
                "output": { "title": "2 findings", "summary": "## Lint", "text": "more" },
            })
        )
    );
    let bare = first(
        github()
            .create_check_run(&NewCheckRun::new("lint", "abc"))
            .unwrap(),
    );
    assert_eq!(shown(&bare).1, json!({ "name": "lint", "head_sha": "abc" }));
    let queued = NewCheckRun::new("lint", "abc")
        .progress(Progress::InProgress)
        .output(CheckOutput::new("t", "s"));
    assert_eq!(
        shown(&first(github().create_check_run(&queued).unwrap())).1,
        json!({
            "name": "lint", "head_sha": "abc", "status": "in_progress",
            "output": { "title": "t", "summary": "s" },
        })
    );
    let made = answered(github().create_check_run(&run).unwrap(), 201, RUN).unwrap();
    assert_eq!(
        (made.id(), made.name(), made.head_sha()),
        (7, "lint", "abc")
    );
    assert_eq!((made.state(), made.said()), (CheckState::Failed, "failure"));
    assert_eq!(made.url(), Some("https://github.example/a/b/runs/7"));
    assert_eq!(made.details_url(), Some("https://ci.example/7"));
    assert_eq!(made.external_id(), None);
    let waiting = r#"{"id":8,"name":"lint","head_sha":"abc","status":"queued",
        "conclusion":null,"external_id":"run-8"}"#;
    let made = answered(github().create_check_run(&run).unwrap(), 201, waiting).unwrap();
    assert_eq!((made.state(), made.said()), (CheckState::Pending, "queued"));
    assert_eq!((made.url(), made.details_url()), (None, None));
    assert_eq!(made.external_id(), Some("run-8"));
    let missing = answered(github().create_check_run(&run).unwrap(), 404, "{}").unwrap_err();
    assert_eq!(missing.reason(), Kind::Missing);
    let past = format!(
        r#"{{"id":{},"name":"a","head_sha":"b","status":"queued"}}"#,
        MOST_NUMBER + 1
    );
    let unread = answered(github().create_check_run(&run).unwrap(), 201, &past).unwrap_err();
    assert_eq!(unread.reason(), Kind::Malformed);
}

#[test]
fn a_check_run_github_would_refuse_is_refused_before_it_is_sent() {
    let [github, gitlab, forgejo] = repositories();
    let run = NewCheckRun::new("lint", "abc");
    for other in [&gitlab, &forgejo] {
        let refused = other.create_check_run(&run).unwrap_err();
        assert_eq!(refused.reason(), Kind::Unsupported);
        let refused = other
            .update_check_run(7, &CheckRunEdit::new().name("lint"))
            .unwrap_err();
        assert_eq!(refused.reason(), Kind::Unsupported);
    }
    let refused = |run: &NewCheckRun| github.create_check_run(run).unwrap_err().reason();
    assert_eq!(refused(&NewCheckRun::new("lint", "")), Kind::BadName);
    assert_eq!(refused(&NewCheckRun::new("lint", "..")), Kind::BadName);
    assert_eq!(refused(&NewCheckRun::new(" ", "abc")), Kind::Empty);
    let longest = "n".repeat(MOST_NAME);
    let long = format!("{longest}n");
    assert!(
        github
            .create_check_run(&NewCheckRun::new(&longest, "abc").external_id(&longest))
            .is_ok()
    );
    assert_eq!(refused(&NewCheckRun::new(&long, "abc")), Kind::TooLong);
    assert_eq!(refused(&run.clone().external_id(&long)), Kind::TooLong);
    assert_eq!(refused(&run.clone().details_url("ci")), Kind::BadUrl);
    let url = format!("https://{}", "u".repeat(MOST_NAME - 8));
    assert!(
        github
            .create_check_run(&run.clone().details_url(&url))
            .is_ok()
    );
    assert_eq!(
        refused(&run.clone().details_url(&format!("{url}u"))),
        Kind::TooLong
    );
    let shows = |output: CheckOutput| github.create_check_run(&run.clone().output(output));
    assert_eq!(
        shows(CheckOutput::new("", "s")).unwrap_err().reason(),
        Kind::Empty
    );
    assert_eq!(
        shows(CheckOutput::new("t", "\t")).unwrap_err().reason(),
        Kind::Empty
    );
    assert!(shows(CheckOutput::new(&longest, "s")).is_ok());
    assert_eq!(
        shows(CheckOutput::new(&long, "s")).unwrap_err().reason(),
        Kind::TooLong
    );
    let summary = "s".repeat(MOST_CHECK_SUMMARY);
    assert!(shows(CheckOutput::new("t", &summary)).is_ok());
    assert_eq!(
        shows(CheckOutput::new("t", &format!("{summary}s")))
            .unwrap_err()
            .reason(),
        Kind::TooLong
    );
    let text = "x".repeat(MOST_CHECK_TEXT);
    assert!(shows(CheckOutput::new("t", "s").text(&text)).is_ok());
    assert!(shows(CheckOutput::new("t", "s").text("")).is_ok());
    assert_eq!(
        shows(CheckOutput::new("t", "s").text(&format!("{text}x")))
            .unwrap_err()
            .reason(),
        Kind::TooLong
    );
}

/// The flow that adds `note` alone to the run 7, or why it is refused.
fn noted(note: Annotation) -> Result<Annotating, Error> {
    let edit = CheckRunEdit::new()
        .output(CheckOutput::new("t", "s"))
        .annotations([note]);
    github().update_check_run(7, &edit)
}

/// The one annotation the first request of `flow` carries.
fn note_sent(flow: Annotating) -> Value {
    let (_, body) = shown(&first(flow));
    body["output"]["annotations"][0].clone()
}

#[test]
fn an_annotation_is_written_as_github_takes_one() {
    let level = AnnotationLevel::Warning;
    let plain = Annotation::new("src/a.rs", 3, level, "unused");
    assert_eq!(plain.path(), "src/a.rs");
    assert_eq!(
        note_sent(noted(plain.clone()).unwrap()),
        json!({
            "path": "src/a.rs", "start_line": 3, "end_line": 3,
            "annotation_level": "warning", "message": "unused",
        })
    );
    let whole = plain.clone().columns(5, 9).title("lint").raw_details("raw");
    assert_eq!(
        note_sent(noted(whole).unwrap()),
        json!({
            "path": "src/a.rs", "start_line": 3, "end_line": 3, "start_column": 5,
            "end_column": 9, "annotation_level": "warning", "message": "unused",
            "title": "lint", "raw_details": "raw",
        })
    );
    let lines = Annotation::new("a", 3, AnnotationLevel::Failure, "m").through(8);
    assert_eq!(
        note_sent(noted(lines).unwrap()),
        json!({
            "path": "a", "start_line": 3, "end_line": 8,
            "annotation_level": "failure", "message": "m",
        })
    );
    let notice = Annotation::new("a", 1, AnnotationLevel::Notice, "m").columns(4, 4);
    assert_eq!(
        note_sent(noted(notice).unwrap()),
        json!({
            "path": "a", "start_line": 1, "end_line": 1, "start_column": 4,
            "end_column": 4, "annotation_level": "notice", "message": "m",
        })
    );
}

#[test]
fn an_annotation_github_would_refuse_is_refused_before_it_is_sent() {
    let level = AnnotationLevel::Notice;
    let refused = |note: Annotation| noted(note).unwrap_err().reason();
    let on = |line: u32| Annotation::new("a", line, level, "m");
    assert_eq!(refused(on(0)), Kind::BadName);
    assert_eq!(refused(on(3).through(2)), Kind::BadName);
    assert!(noted(on(3).through(3)).is_ok());
    assert!(noted(on(u32::MAX)).is_ok());
    assert_eq!(refused(on(3).through(4).columns(1, 2)), Kind::Unsupported);
    assert_eq!(refused(on(3).columns(0, 2)), Kind::BadName);
    assert_eq!(refused(on(3).columns(3, 2)), Kind::BadName);
    assert!(noted(on(3).columns(1, 1)).is_ok());
    for path in ["", "/a", "a/", "a//b", "a/../b", "a\0b"] {
        let note = Annotation::new(path, 1, level, "m");
        assert_eq!(refused(note), Kind::BadPath, "{path:?}");
    }
    let deepest = "p".repeat(MOST_FILE_PATH);
    assert!(noted(Annotation::new(&deepest, 1, level, "m")).is_ok());
    let deeper = format!("{deepest}p");
    assert_eq!(
        refused(Annotation::new(&deeper, 1, level, "m")),
        Kind::BadPath
    );
    assert_eq!(refused(Annotation::new("a", 1, level, " ")), Kind::Empty);
    let message = "m".repeat(MOST_ANNOTATION_MESSAGE);
    assert!(noted(Annotation::new("a", 1, level, &message)).is_ok());
    let long = format!("{message}m");
    assert_eq!(
        refused(Annotation::new("a", 1, level, &long)),
        Kind::TooLong
    );
    let title = "t".repeat(MOST_ANNOTATION_TITLE);
    assert!(noted(on(1).title(&title)).is_ok());
    assert_eq!(refused(on(1).title(&format!("{title}t"))), Kind::TooLong);
    let details = "d".repeat(MOST_ANNOTATION_DETAILS);
    assert!(noted(on(1).raw_details(&details)).is_ok());
    assert_eq!(
        refused(on(1).raw_details(&format!("{details}d"))),
        Kind::TooLong
    );
}

/// A change that concludes a run and adds `count` annotations, each on
/// the line of its place among them.
fn concluding(count: u32) -> CheckRunEdit {
    let notes = (1..=count).map(|line| Annotation::new("a", line, AnnotationLevel::Notice, "m"));
    CheckRunEdit::new()
        .progress(Progress::Completed(Conclusion::Success))
        .output(CheckOutput::new("t", "s").text("x"))
        .annotations(notes)
}

/// The lines of the annotations `request` carries, where it carries any,
/// and whether it concludes the run.
fn carried(request: &Request) -> (Option<Vec<u64>>, bool) {
    let (_, body) = shown(request);
    let lines = body["output"]["annotations"].as_array().map(|notes| {
        notes
            .iter()
            .map(|note| note["start_line"].as_u64().unwrap_or_default())
            .collect()
    });
    (lines, body.get("conclusion").is_some())
}

#[test]
fn annotations_are_sent_fifty_to_a_request_in_their_order() {
    for (count, sizes) in [
        (0_u32, vec![0_usize]),
        (1, vec![1]),
        (50, vec![50]),
        (51, vec![50, 1]),
        (100, vec![50, 50]),
        (101, vec![50, 50, 1]),
    ] {
        let mut flow = github().update_check_run(7, &concluding(count)).unwrap();
        let mut answers = sizes.iter().map(|_| response(200, &[], RUN));
        let ran = driven(&mut flow, &mut answers);
        assert_eq!(ran.came.unwrap().unwrap().id(), 7, "{count}");
        assert_eq!(ran.sent.len(), sizes.len(), "{count}");
        let mut lines = Vec::new();
        for (at, request) in ran.sent.iter().enumerate() {
            assert_eq!(request.method, Method::Patch);
            let (url, body) = shown(request);
            assert_eq!(url, "https://api.github.com/repos/a/b/check-runs/7");
            // Every request carries the output; the last alone concludes.
            assert_eq!(body["output"]["title"], "t");
            assert_eq!(body["output"]["summary"], "s");
            assert_eq!(body["output"]["text"], "x");
            let (notes, concludes) = carried(request);
            let last = at + 1 == sizes.len();
            assert_eq!(concludes, last, "{count} at {at}");
            assert_eq!(body.get("status").is_some(), last, "{count} at {at}");
            let notes = notes.unwrap_or_default();
            assert_eq!(Some(notes.len()), sizes.get(at).copied(), "{count} at {at}");
            lines.extend(notes);
        }
        let all: Vec<u64> = (1..=u64::from(count)).collect();
        assert_eq!(lines, all, "{count}");
        assert_eq!(flow.sent(), all.len());
    }
    // A change of no annotation names no list of them.
    let none = first(github().update_check_run(7, &concluding(0)).unwrap());
    assert_eq!(carried(&none), (None, true));
}

#[test]
fn a_change_of_a_check_run_names_something_and_an_output_for_its_annotations() {
    let refused = |edit: &CheckRunEdit| github().update_check_run(7, edit).unwrap_err().reason();
    assert_eq!(refused(&CheckRunEdit::new()), Kind::Empty);
    let note = Annotation::new("a", 1, AnnotationLevel::Notice, "m");
    let bare = CheckRunEdit::new().name("lint").annotations([note.clone()]);
    assert_eq!(refused(&bare), Kind::Empty);
    assert_eq!(
        refused(&CheckRunEdit::new().annotations([note])),
        Kind::Empty
    );
    assert_eq!(refused(&CheckRunEdit::new().name("")), Kind::Empty);
    let past = github()
        .update_check_run(MOST_NUMBER + 1, &CheckRunEdit::new().name("lint"))
        .unwrap_err();
    assert_eq!(past.reason(), Kind::BadName);
    assert!(
        github()
            .update_check_run(MOST_NUMBER, &CheckRunEdit::new().name("lint"))
            .is_ok()
    );
    let named = CheckRunEdit::new()
        .name("lint")
        .progress(Progress::Queued)
        .details_url("https://ci.example/7")
        .external_id("run-7");
    assert_eq!(
        shown(&first(github().update_check_run(7, &named).unwrap())).1,
        json!({
            "name": "lint", "status": "queued", "details_url": "https://ci.example/7",
            "external_id": "run-7",
        })
    );
    let shown_alone = CheckRunEdit::new().output(CheckOutput::new("t", "s"));
    assert_eq!(
        shown(&first(github().update_check_run(7, &shown_alone).unwrap())).1,
        json!({ "output": { "title": "t", "summary": "s" } })
    );
}

/// What a change of 101 annotations fails with where its requests are
/// answered with `statuses` in turn, each with `body`: its kind and how
/// many annotations were sent before it.
fn failed(statuses: &[u16], body: &str) -> (Kind, usize) {
    let mut flow = github().update_check_run(7, &concluding(101)).unwrap();
    let mut answers = statuses
        .iter()
        .map(|status| response(*status, &[], if *status == 200 { RUN } else { body }));
    let ran = driven(&mut flow, &mut answers);
    let error = ran.came.unwrap().unwrap_err();
    assert_eq!(flow.sent(), error.sent());
    (error.error().reason(), error.sent())
}

#[test]
fn a_change_that_fails_part_way_counts_the_annotations_sent() {
    assert_eq!(failed(&[422], "{}"), (Kind::Answered, 0));
    assert_eq!(failed(&[200, 404], "{}"), (Kind::Missing, 50));
    assert_eq!(failed(&[200, 200, 403], "{}"), (Kind::Forbidden, 100));
    assert_eq!(failed(&[200, 429], "{}"), (Kind::RateLimited, 50));
    // An answer too long to keep is a success all the same: GitHub took
    // the annotations of its request.
    let mut flow = github().update_check_run(7, &concluding(101)).unwrap();
    let mut answers = std::iter::once(response(200, &[], RUN).within(1));
    let cut = driven(&mut flow, &mut answers).came.unwrap().unwrap_err();
    assert_eq!((cut.error().reason(), cut.sent()), (Kind::TooLong, 50));
    // The last answer was a success, so every annotation was taken.
    let mut flow = github().update_check_run(7, &concluding(101)).unwrap();
    let mut answers = [RUN, RUN, "{"]
        .map(|body| response(200, &[], body))
        .into_iter();
    let unread = driven(&mut flow, &mut answers).came.unwrap().unwrap_err();
    assert_eq!(
        (unread.error().reason(), unread.sent()),
        (Kind::Malformed, 101)
    );
    assert_eq!(unread.kind(), "malformed");
    assert_eq!(
        unread.to_string(),
        format!(
            "{}, after 101 annotations were sent",
            Error::new(Kind::Malformed)
        )
    );
    assert_eq!(unread.said().id(), "forge.annotated.refused");
    assert_eq!(
        unread.source().map(ToString::to_string),
        Some(Error::new(Kind::Malformed).to_string())
    );
}

#[test]
fn nothing_answering_counts_the_annotations_sent_and_a_start_begins_again() {
    let broken = || {
        HttpError::new(
            UnansweredKind::Broken,
            &SecretText::plain("https://api.github.com"),
            "hung up",
        )
    };
    let mut flow = github().update_check_run(7, &concluding(101)).unwrap();
    let begun = flow.start();
    assert_eq!(flow.unanswered(broken()).sent(), 0);
    assert!(matches!(
        flow.answer(response(200, &[], RUN)),
        Ok(Step::Send(_))
    ));
    let unanswered = flow.unanswered(broken());
    assert_eq!(unanswered.sent(), 50);
    assert_eq!(unanswered.kind(), Error::unanswered(broken()).kind());
    let plain: AnnotateError = broken().into();
    assert_eq!((plain.sent(), plain.kind()), (0, unanswered.kind()));
    // Started again, it sends the first annotations again.
    let again = flow.start();
    assert_eq!(flow.sent(), 0);
    assert_eq!(shown(&again), shown(&begun));
    assert_eq!(carried(&again).0.map(|lines| lines.len()), Some(50));
}
