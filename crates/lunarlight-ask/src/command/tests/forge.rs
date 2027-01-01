//! A forge asked for everything a script asks of one.

use lunarlight_forge::MOST_ANSWER_BYTES;
use lunarlight_testkit::exchange::header;
use serde_json::json;

use super::*;

const REPOSITORY: &str = "https://api.github.com/repos/acme/app";
const SHA: &str = "82b3d5ae55f7080f1e6022629cdb57bfae7cccc7";
const AT: &str = "2026-12-01T00:00:00Z";

/// What the question `asked` answers, of a GitHub that answers `body` at
/// `path` below the repository and nothing else.
fn github(asked: &[&str], path: &str, body: &Value) -> Value {
    let http = answering(&format!("{REPOSITORY}{path}"), &body.to_string());
    let answer = ran(&http, &question(asked)).answer();
    http.finish().unwrap();
    answer
}

/// The question `asked`, its name and then its words and options, of the
/// repository on GitHub.
fn question<'a>(asked: &[&'a str]) -> Vec<&'a str> {
    let (name, rest) = asked.split_first().unwrap();
    [&["forge", *name, "github", "acme/app"][..], rest].concat()
}

fn release() -> Value {
    json!({
        "tag_name": "v1.4.0", "name": "1.4", "body": "Notes", "draft": false,
        "prerelease": true, "html_url": "https://github.com/acme/app/releases/1",
        "created_at": AT, "published_at": AT,
    })
}

fn commit() -> Value {
    json!({
        "sha": SHA,
        "html_url": "https://github.com/acme/app/commit/1",
        "commit": {
            "message": "Fix",
            "author": { "name": "A", "email": "a@a.example", "date": AT },
            "committer": { "name": "B", "email": "b@a.example", "date": "2026-12-02T00:00:00Z" },
            "verification": { "verified": true },
        },
        "author": { "login": "a" },
        "parents": [{ "sha": SHA }],
    })
}

fn issue() -> Value {
    json!({
        "number": 7, "title": "T", "body": "B", "html_url": "https://github.com/acme/app/issues/7",
        "state": "closed", "user": { "login": "a" }, "labels": [{ "name": "bug" }],
        "created_at": AT, "updated_at": AT, "closed_at": "2026-12-02T00:00:00Z",
    })
}

fn pull() -> Value {
    json!({
        "number": 8, "title": "T", "body": null, "html_url": "https://github.com/acme/app/pull/8",
        "state": "closed", "user": { "login": "a" }, "draft": true, "labels": [],
        "merged": true, "merged_at": "2026-12-03T00:00:00Z", "closed_at": "2026-12-04T00:00:00Z",
        "created_at": AT, "updated_at": "2026-12-05T00:00:00Z",
        "base": { "ref": "main", "sha": SHA }, "head": { "ref": "fix", "sha": SHA },
    })
}

#[test]
fn releases_are_listed_and_one_is_read() {
    let shown = json!({
        "tag": "v1.4.0", "name": "1.4", "body": "Notes", "draft": false, "pre_release": true,
        "url": "https://github.com/acme/app/releases/1", "created": AT, "published": AT,
    });
    assert_eq!(
        github(&["releases"], "/releases?per_page=100", &json!([release()])),
        json!({ "whole": true, "total": null, "items": [shown] })
    );
    let one = github(&["release", "v1.4.0"], "/releases/tags/v1.4.0", &release());
    assert_eq!(one, shown);
}

#[test]
fn tags_are_listed_and_one_is_followed_to_its_commit() {
    let listed = json!([{ "name": "v1", "commit": { "sha": SHA } }]);
    let answer = github(&["tags"], "/tags?per_page=100", &listed);
    let shown = json!({
        "name": "v1", "commit": SHA, "target": SHA, "unconfirmed": false, "message": null,
        "created": null, "committed": null,
    });
    assert_eq!(answer["items"], json!([shown]));

    let reference = json!({ "object": { "type": "commit", "sha": SHA } }).to_string();
    let committed = json!({ "committer": { "date": AT } }).to_string();
    let http = ScriptedHttp::default()
        .answering(
            Method::Get,
            format!("{REPOSITORY}/git/ref/tags/v1"),
            ok(&reference),
        )
        .answering(
            Method::Get,
            format!("{REPOSITORY}/git/commits/{SHA}"),
            ok(&committed),
        );
    let answer = ran(&http, &question(&["tag", "v1"])).answer();
    assert_eq!(
        (&answer["commit"], &answer["committed"]),
        (&SHA.into(), &AT.into())
    );
    http.finish().unwrap();
}

/// The address an author committed with is in no answer.
#[test]
fn commits_are_listed_and_one_is_read_without_an_address() {
    let shown = json!({
        "sha": SHA, "message": "Fix", "author": "A", "login": "a", "authored": AT,
        "committed": "2026-12-02T00:00:00Z", "parents": [SHA], "verified": true,
        "url": "https://github.com/acme/app/commit/1",
    });
    let path = "/commits?per_page=100&sha=main";
    let answer = github(&["commits", "--ref", "main"], path, &json!([commit()]));
    assert_eq!(answer["items"], json!([shown]));
    let path = format!("/commits/{SHA}");
    assert_eq!(github(&["commit", SHA], &path, &commit()), shown);
}

#[test]
fn issues_and_pull_requests_are_listed_and_one_is_read() {
    let query = "sort=updated&direction=desc&per_page=100";
    let shown = json!({
        "number": 7, "title": "T", "body": "B", "state": "closed", "author": "a",
        "labels": ["bug"], "url": "https://github.com/acme/app/issues/7", "created": AT,
        "updated": AT, "closed": "2026-12-02T00:00:00Z",
    });
    for (options, state) in [
        (&[][..], "open"),
        (&["--state", "open"][..], "open"),
        (&["--state", "all"][..], "all"),
    ] {
        let path = format!("/issues?state={state}&{query}");
        let asked = [&["issues"][..], options].concat();
        assert_eq!(
            github(&asked, &path, &json!([issue()]))["items"],
            json!([shown])
        );
    }
    assert_eq!(github(&["issue", "7"], "/issues/7", &issue()), shown);

    let shown = json!({
        "number": 8, "title": "T", "body": null, "state": "merged", "draft": true, "author": "a",
        "labels": [], "base": "main", "head": "fix", "head_sha": SHA,
        "url": "https://github.com/acme/app/pull/8", "created": AT,
        "updated": "2026-12-05T00:00:00Z", "merged": "2026-12-03T00:00:00Z",
        "closed": "2026-12-04T00:00:00Z",
    });
    let path = format!("/pulls?state=all&{query}");
    let answer = github(&["pulls", "--state", "all"], &path, &json!([pull()]));
    assert_eq!(answer["items"], json!([shown]));
    assert_eq!(github(&["pull", "8"], "/pulls/8", &pull()), shown);
}

#[test]
fn the_checks_of_a_commit_are_its_runs_and_its_statuses() {
    let runs = json!({ "check_runs": [{
        "id": 1, "name": "test", "status": "completed", "conclusion": "failure",
        "html_url": "https://ci.example/1",
    }] });
    let statuses = json!({ "statuses": [{ "id": 2, "context": "deploy", "state": "pending" }] });
    let at = format!("{REPOSITORY}/commits/{SHA}");
    let http = ScriptedHttp::default()
        .answering(
            Method::Get,
            format!("{at}/check-runs?per_page=100"),
            ok(&runs.to_string()),
        )
        .answering(
            Method::Get,
            format!("{at}/status?per_page=100"),
            ok(&statuses.to_string()),
        );
    assert_eq!(
        ran(&http, &question(&["checks", SHA])).answer()["items"],
        json!([
            {
                "name": "test", "kind": "run", "state": "failed", "said": "failure",
                "allowed_to_fail": false, "url": "https://ci.example/1",
            },
            {
                "name": "deploy", "kind": "status", "state": "pending", "said": "pending",
                "allowed_to_fail": false, "url": null,
            },
        ])
    );
    http.finish().unwrap();
}

#[test]
fn a_file_is_text_or_base64() {
    let file = |size: usize, content: &str| {
        json!({
            "type": "file", "sha": SHA, "size": size, "encoding": "base64", "content": content,
        })
    };
    let asked = ["file", "docs/a.txt", "--ref", "v1"];
    let path = "/contents/docs/a.txt?ref=v1";
    assert_eq!(
        github(&asked, path, &file(2, "aGk=")),
        json!({ "path": "docs/a.txt", "sha": SHA, "size": 2, "text": "hi", "base64": null })
    );
    let binary = github(&asked, path, &file(2, "//4="));
    assert_eq!(
        (&binary["text"], &binary["base64"]),
        (&Value::Null, &"//4=".into())
    );
}

#[test]
fn two_references_are_compared() {
    let body = json!({ "ahead_by": 2, "behind_by": 1 });
    assert_eq!(
        github(
            &["compare", "main", "fix"],
            "/compare/main...fix?per_page=1",
            &body
        ),
        json!({ "ahead": 2, "behind": 1, "status": "diverged" })
    );
}

/// A listing cut at the most items says so, and one read to its end does
/// too.
#[test]
fn a_listing_stops_at_the_most_items_and_says_whether_it_was_whole() {
    for (most, whole, count) in [("1", false, 1), ("2", true, 2)] {
        let body = json!([release(), release()]);
        let asked = ["releases", "--most", most];
        let answer = github(&asked, "/releases?per_page=100", &body);
        assert_eq!(answer["whole"], whole);
        assert_eq!(answer["items"].as_array().unwrap().len(), count);
    }
}

/// More items than a hundred of the forge's pages hold take more pages.
#[test]
fn the_most_items_are_read_over_as_many_pages_as_hold_them() {
    let arguments = |most: &str| {
        ["forge", "releases", "forgejo", "acme/app", "--most", most].map(str::to_owned)
    };
    for (most, pages) in [("10000", 200), ("5050", 101), ("1", 100)] {
        let call = Call::read(&arguments(most)).unwrap();
        let repository = crate::command::forge::repository(&call, None).unwrap();
        assert_eq!(repository.api().read_within().most_pages(), pages);
    }
}

/// A page of fewer, where a repository's releases are too long by the
/// hundred, and as many more of them.
#[test]
fn a_page_asks_for_as_many_items_as_it_is_told_to() {
    let asked = question(&["releases", "--page", "10"]);
    let http = answering(&format!("{REPOSITORY}/releases?per_page=10"), "[]");
    assert_eq!(ran(&http, &asked).answer()["whole"], true);
    http.finish().unwrap();
    for (options, pages) in [
        (&["--page", "1"][..], 1_000),
        (&["--page", "1", "--most", "2000"][..], 2_000),
        (&["--page", "100"][..], 100),
    ] {
        let named = ["forge", "releases", "github", "acme/app"];
        let arguments: Vec<String> = named
            .iter()
            .chain(options)
            .map(ToString::to_string)
            .collect();
        let call = Call::read(&arguments).unwrap();
        let repository = crate::command::forge::repository(&call, None).unwrap();
        assert_eq!(repository.api().read_within().most_pages(), pages);
    }
    let none = ScriptedHttp::default();
    let problem = ran(&none, &question(&["releases", "--page", "101"])).problem("ASK_USAGE");
    assert_eq!(problem["detail"], "`--page` is a number from 1 to 100.");
}

#[test]
fn a_credential_of_a_job_goes_as_the_forge_takes_one() {
    let releases = "https://gitlab.com/api/v4/projects/acme%2Fapp/releases?per_page=100";
    let http = answering(releases, "[]");
    let question = [
        "forge",
        "releases",
        "gitlab",
        "acme/app",
        "--token-env",
        "CI_JOB_TOKEN",
        "--job-token",
        "--agent",
        "my-script",
    ];
    ran_with(&http, &question, &[("CI_JOB_TOKEN", "let-me-in")], "").answer();
    let sent = http.sent();
    assert_eq!(header(&sent[0], "JOB-TOKEN").as_deref(), Some("let-me-in"));
    assert_eq!(header(&sent[0], "User-Agent").as_deref(), Some("my-script"));
    http.finish().unwrap();
}

#[test]
fn a_forge_that_refuses_is_told_by_why() {
    let url = format!("{REPOSITORY}/releases?per_page=100");
    for (status, headers, code) in [
        (404, &[][..], "ASK_MISSING"),
        (401, &[][..], "ASK_REFUSED"),
        (403, &[][..], "ASK_REFUSED"),
        (429, &[("Retry-After", "30")][..], "ASK_LIMITED"),
        (502, &[][..], "ASK_UNREACHED"),
        (418, &[][..], "ASK_UNREADABLE"),
    ] {
        let answer = response(status, headers, "{}");
        let http = ScriptedHttp::default().answering(Method::Get, url.as_str(), answer);
        let problem = ran(&http, &question(&["releases"])).problem(code);
        let wait = (status == 429).then_some(30);
        assert_eq!(problem.get("retry_after").and_then(Value::as_u64), wait);
        http.finish().unwrap();
    }
    let http = answering(&url, "{}");
    let problem = ran(&http, &question(&["releases"])).problem("ASK_UNREADABLE");
    assert_eq!(problem["kind"], "malformed");
    http.finish().unwrap();
}

#[test]
fn an_answer_longer_than_is_read_is_told() {
    let long = " ".repeat(MOST_ANSWER_BYTES + 1);
    let http = answering(&format!("{REPOSITORY}/releases?per_page=100"), &long);
    let problem = ran(&http, &question(&["releases"])).problem("ASK_TOO_LONG");
    assert_eq!(problem["kind"], "too_long");
    http.finish().unwrap();
}

#[test]
fn what_is_at_a_path_and_no_file_is_no_file() {
    let directory = json!([{ "type": "file", "sha": SHA, "size": 1 }]).to_string();
    let http = answering(&format!("{REPOSITORY}/contents/docs"), &directory);
    let problem = ran(&http, &question(&["file", "docs"])).problem("ASK_MISSING");
    assert_eq!(problem["kind"], "not_a_file");
    http.finish().unwrap();
}

#[test]
fn one_that_is_not_there_is_named_by_what_it_is() {
    for (asked, path, what) in [
        (&["release", "v9"][..], "/releases/tags/v9", "release"),
        (&["issue", "9"][..], "/issues/9", "issue"),
        (&["file", "a.txt"][..], "/contents/a.txt", "file"),
    ] {
        let gone = response(404, &[], "{}");
        let url = format!("{REPOSITORY}{path}");
        let http = ScriptedHttp::default().answering(Method::Get, url, gone);
        let problem = ran(&http, &question(asked)).problem("ASK_MISSING");
        assert_eq!(
            problem["detail"],
            format!("There is no such {what}, or the credential may not see it.")
        );
        http.finish().unwrap();
    }
}

#[test]
fn what_is_not_written_as_a_forge_reads_it_is_asked_of_nobody() {
    let http = ScriptedHttp::default();
    for (asked, kind) in [
        (&["releases", "gitea", "acme/app"][..], None),
        (&["releases", "github", "acme"][..], Some("bad_repository")),
        (
            &["release", "github", "acme/app", ".."][..],
            Some("bad_name"),
        ),
        (&["tag", "github", "acme/app", ".."][..], Some("bad_name")),
        (
            &["commit", "github", "acme/app", ".."][..],
            Some("bad_name"),
        ),
        (
            &["checks", "github", "acme/app", ".."][..],
            Some("bad_name"),
        ),
        (
            &["compare", "github", "acme/app", "main", ".."][..],
            Some("bad_name"),
        ),
        (
            &["file", "github", "acme/app", "a//b"][..],
            Some("bad_path"),
        ),
        (&["issue", "github", "acme/app", "seven"][..], None),
        (&["pull", "github", "acme/app", "+7"][..], None),
        (
            &["pulls", "github", "acme/app", "--state", "shut"][..],
            None,
        ),
    ] {
        let question = [&["forge"][..], asked].concat();
        let problem = ran(&http, &question).problem("ASK_USAGE");
        assert_eq!(
            problem.get("kind").and_then(Value::as_str),
            kind,
            "{question:?}"
        );
    }
    http.finish().unwrap();
}
