use lunarlight_http::Flow;

use super::*;
use crate::api::Api;
use crate::testing::{asked, first, shown};
use crate::{Kind, Limits};

#[test]
fn a_check_run_and_a_status_are_read_into_one_state() {
    let run = |status, conclusion| run_state(status, conclusion);
    assert_eq!(run("completed", Some("success")), CheckState::Passed);
    assert_eq!(run("completed", Some("neutral")), CheckState::Passed);
    assert_eq!(run("completed", Some("skipped")), CheckState::Passed);
    assert_eq!(run("completed", Some("timed_out")), CheckState::Failed);
    assert_eq!(run("completed", None), CheckState::Failed);
    assert_eq!(run("in_progress", Some("success")), CheckState::Pending);
    for (forge, said, allowed, state) in [
        (Forge::GitHub, "success", false, CheckState::Passed),
        (Forge::GitHub, "failure", false, CheckState::Failed),
        (Forge::GitHub, "error", false, CheckState::Failed),
        (Forge::GitHub, "pending", false, CheckState::Pending),
        (Forge::GitHub, "skipped", false, CheckState::Pending),
        (Forge::Forgejo, "warning", false, CheckState::Passed),
        (Forge::GitHub, "warning", false, CheckState::Pending),
        (Forge::GitLab, "skipped", false, CheckState::Passed),
        (Forge::GitLab, "failed", true, CheckState::Failed),
        (Forge::GitLab, "canceled", false, CheckState::Failed),
        (Forge::GitLab, "manual", false, CheckState::Pending),
        (Forge::GitLab, "manual", true, CheckState::Passed),
        (Forge::GitLab, "running", false, CheckState::Pending),
        (Forge::GitLab, "failure", false, CheckState::Failed),
    ] {
        assert_eq!(
            status_state(forge, said, allowed),
            state,
            "{forge:?} {said}"
        );
    }
    let names: Vec<_> = CheckState::ALL.iter().map(|state| state.name()).collect();
    assert_eq!(names, ["pending", "passed", "failed"]);
    let names: Vec<_> = CheckKind::ALL.iter().map(|kind| kind.name()).collect();
    assert_eq!(names, ["run", "status"]);
}

#[test]
fn github_s_checks_are_its_runs_then_its_statuses() {
    let github = Api::github().repository("a/b").unwrap();
    let runs = r#"{"total_count":2,"check_runs":[
        {"name":"build","status":"completed","conclusion":"success","html_url":"u","output":{"title":"ok"}},
        {"name":"lint","status":"queued","conclusion":null}]}"#;
    let status = r#"{"state":"failure","statuses":[
        {"context":"ci/x","state":"failure","description":"bad","target_url":"t"}]}"#;
    let (urls, found) = asked(
        github.checks("main").unwrap(),
        &[(200, runs), (200, status)],
    );
    assert_eq!(
        urls,
        [
            "GET https://api.github.com/repos/a/b/commits/main/check-runs?per_page=100",
            "GET https://api.github.com/repos/a/b/commits/main/status?per_page=100",
        ]
    );
    let listed = found.unwrap().unwrap();
    assert!(listed.whole());
    let checks: Vec<_> = listed
        .items()
        .iter()
        .map(|c| {
            (
                c.name(),
                c.kind(),
                c.state(),
                c.said(),
                c.url(),
                c.description(),
            )
        })
        .collect();
    assert_eq!(
        checks,
        [
            (
                "build",
                CheckKind::Run,
                CheckState::Passed,
                "success",
                Some("u"),
                Some("ok")
            ),
            (
                "lint",
                CheckKind::Run,
                CheckState::Pending,
                "queued",
                None,
                None
            ),
            (
                "ci/x",
                CheckKind::Status,
                CheckState::Failed,
                "failure",
                Some("t"),
                Some("bad")
            ),
        ]
    );
    let (_, gone) = asked(github.checks("x").unwrap(), &[(404, "")]);
    assert_eq!(gone.unwrap(), None);
    let (_, none) = asked(
        github.checks("x").unwrap(),
        &[(200, r#"{"check_runs":[]}"#), (404, "")],
    );
    assert_eq!(none.unwrap().map(|listed| listed.items().len()), Some(0));
    assert_eq!(github.checks("").unwrap_err().reason(), Kind::BadName);
}

#[test]
fn a_check_listing_cut_short_is_not_whole() {
    let github = Api::github()
        .limits(Limits::default().page(1).pages(1))
        .repository("a/b")
        .unwrap();
    let runs = r#"{"check_runs":[{"name":"a","status":"completed","conclusion":"success"}]}"#;
    let (_, found) = asked(github.checks("main").unwrap(), &[(200, runs), (200, "{}")]);
    let listed = found.unwrap().unwrap();
    assert_eq!((listed.items().len(), listed.whole()), (1, false));
}

#[test]
fn gitlab_and_forgejo_list_statuses_alone() {
    let gitlab = Api::gitlab().repository("a/b").unwrap();
    let jobs = r#"[{"name":"test","status":"failed","allow_failure":true},
        {"name":"deploy","status":"manual","allow_failure":true,"target_url":"j"}]"#;
    let (urls, found) = asked(gitlab.checks("c1").unwrap(), &[(200, jobs)]);
    assert_eq!(
        urls,
        [
            "GET https://gitlab.com/api/v4/projects/a%2Fb/repository/commits/c1/statuses?per_page=100"
        ]
    );
    let listed = found.unwrap().unwrap();
    let checks: Vec<_> = listed
        .items()
        .iter()
        .map(|c| (c.name(), c.state(), c.allowed_to_fail(), c.url()))
        .collect();
    assert_eq!(
        checks,
        [
            ("test", CheckState::Failed, true, None),
            ("deploy", CheckState::Passed, true, Some("j")),
        ]
    );
    let forgejo = Api::codeberg().repository("a/b").unwrap();
    let combined = r#"{"state":"success","statuses":[{"context":"ci","status":"warning"}]}"#;
    let (urls, found) = asked(
        forgejo.checks("main").unwrap(),
        &[(200, combined), (200, "{}")],
    );
    assert_eq!(
        urls,
        [
            "GET https://codeberg.org/api/v1/repos/a/b/commits/main/status?limit=50",
            "GET https://codeberg.org/api/v1/repos/a/b/commits/main/status?limit=50&page=2",
        ]
    );
    let checks = found.unwrap().unwrap();
    assert_eq!(checks.items()[0].state(), CheckState::Passed);
    let (_, gone) = asked(forgejo.checks("x").unwrap(), &[(404, "")]);
    assert_eq!(gone.unwrap(), None);
}

#[test]
fn a_check_is_numbered_by_the_id_its_forge_gives_it() {
    let github = Api::github().repository("a/b").unwrap();
    let runs = r#"{"check_runs":[{"id":4,"name":"build","status":"queued"},
        {"name":"lint","status":"queued"}]}"#;
    let status = r#"{"statuses":[{"id":9,"context":"ci","state":"pending"}]}"#;
    let (_, found) = asked(github.checks("c1").unwrap(), &[(200, runs), (200, status)]);
    let ids: Vec<_> = found
        .unwrap()
        .unwrap()
        .items()
        .iter()
        .map(Check::id)
        .collect();
    assert_eq!(ids, [Some(4), None, Some(9)]);
    let past = format!(
        r#"{{"check_runs":[{{"id":{},"name":"a","status":"queued"}}]}}"#,
        crate::MOST_NUMBER + 1
    );
    let (_, refused) = asked(github.checks("c1").unwrap(), &[(200, &past)]);
    assert_eq!(refused.unwrap_err().reason(), Kind::Malformed);
}

#[test]
fn github_s_check_runs_are_listed_without_the_statuses() {
    let github = Api::github().repository("a/b").unwrap();
    let runs = r#"{"total_count":1,"check_runs":[{"id":4,"name":"build","status":"completed","conclusion":"success"}]}"#;
    let (urls, found) = asked(github.check_runs("feat/x").unwrap(), &[(200, runs)]);
    assert_eq!(
        urls,
        ["GET https://api.github.com/repos/a/b/commits/feat%2Fx/check-runs?per_page=100"]
    );
    let listed = found.unwrap().unwrap();
    assert!(listed.whole());
    assert_eq!(listed.items()[0].id(), Some(4));
    assert_eq!(listed.items()[0].state(), CheckState::Passed);
    let (_, gone) = asked(github.check_runs("c1").unwrap(), &[(404, "")]);
    assert_eq!(gone.unwrap(), None);
    assert_eq!(github.check_runs("..").unwrap_err().reason(), Kind::BadName);
    for other in [Api::gitlab(), Api::codeberg()] {
        let refused = other.repository("a/b").unwrap().check_runs("c1");
        assert_eq!(refused.unwrap_err().reason(), Kind::Unsupported);
    }
}

#[test]
fn a_gitlab_pipeline_s_own_checks_are_asked_by_its_id() {
    let gitlab = Api::gitlab().project(7).unwrap();
    let jobs = r#"[{"id":31,"name":"test","status":"success"}]"#;
    let (urls, found) = asked(gitlab.pipeline_checks("c1", 12).unwrap(), &[(200, jobs)]);
    assert_eq!(
        urls,
        [
            "GET https://gitlab.com/api/v4/projects/7/repository/commits/c1/statuses?pipeline_id=12&per_page=100"
        ]
    );
    let listed = found.unwrap().unwrap();
    assert_eq!(listed.items()[0].id(), Some(31));
    assert_eq!(listed.items()[0].state(), CheckState::Passed);
    let (_, gone) = asked(gitlab.pipeline_checks("c1", 12).unwrap(), &[(404, "")]);
    assert_eq!(gone.unwrap(), None);
    for refused in [
        Api::github()
            .repository("a/b")
            .unwrap()
            .pipeline_checks("c1", 1),
        Api::codeberg()
            .repository("a/b")
            .unwrap()
            .pipeline_checks("c1", 1),
    ] {
        assert_eq!(refused.unwrap_err().reason(), Kind::Unsupported);
    }
    let past = gitlab.pipeline_checks("c1", crate::MOST_NUMBER + 1);
    assert_eq!(past.unwrap_err().reason(), Kind::BadName);
    assert_eq!(
        gitlab.pipeline_checks("..", 1).unwrap_err().reason(),
        Kind::BadName
    );
}

#[test]
fn a_flow_of_checks_starts_over() {
    let mut flow = Api::github()
        .repository("a/b")
        .unwrap()
        .checks("main")
        .unwrap();
    flow.start();
    flow.answer(lunarlight_testkit::exchange::response(
        200,
        &[],
        r#"{"check_runs":[]}"#,
    ))
    .unwrap();
    let (url, _) = shown(&flow.start());
    assert!(url.ends_with("/check-runs?per_page=100"));
    let (url, _) = shown(&first(
        Api::codeberg()
            .repository("a/b")
            .unwrap()
            .checks("m")
            .unwrap(),
    ));
    assert!(url.ends_with("/status?limit=50"));
}

#[test]
fn github_requires_what_its_protection_and_its_rules_require() {
    let github = Api::github().repository("a/b").unwrap();
    let branch = r#"{"name":"main","protection":{"required_status_checks":
        {"contexts":["build","lint"],"checks":[{"context":"build"},{"context":"test"}]}}}"#;
    let rules = r#"[{"type":"pull_request","parameters":{}},
        {"type":"required_status_checks","parameters":{"required_status_checks":
            [{"context":"lint"},{"context":"audit"}]}}]"#;
    let (urls, found) = asked(
        github.required_checks("main").unwrap(),
        &[(200, branch), (200, rules)],
    );
    assert_eq!(
        urls,
        [
            "GET https://api.github.com/repos/a/b/branches/main",
            "GET https://api.github.com/repos/a/b/rules/branches/main?per_page=100",
        ]
    );
    let required = found.unwrap().unwrap();
    assert_eq!(required.checks(), ["build", "lint", "test", "audit"]);
    assert!(!required.pipeline());
    let plain = r#"{"name":"main","protection":{"enabled":false}}"#;
    let (_, found) = asked(
        github.required_checks("main").unwrap(),
        &[(200, plain), (404, "")],
    );
    assert_eq!(found.unwrap(), Some(Required::default()));
    let (_, gone) = asked(github.required_checks("gone").unwrap(), &[(404, "")]);
    assert_eq!(gone.unwrap(), None);
    let bad = r#"[{"type":"required_status_checks","parameters":{"required_status_checks":1}}]"#;
    let (_, refused) = asked(
        github.required_checks("main").unwrap(),
        &[(200, "{}"), (200, bad)],
    );
    assert_eq!(refused.unwrap_err().reason(), Kind::Malformed);
    let (_, refused) = asked(github.required_checks("main").unwrap(), &[(403, "")]);
    assert_eq!(refused.unwrap_err().reason(), Kind::Forbidden);
    assert_eq!(
        github.required_checks("..").unwrap_err().reason(),
        Kind::BadName
    );
}

#[test]
fn what_is_required_is_whole_unless_its_rules_were_cut() {
    let limits = crate::Limits::default().page(1);
    let rules = r#"[{"type":"required_status_checks","parameters":{"required_status_checks":
        [{"context":"audit"}]}}]"#;
    for (limits, whole) in [(limits.pages(1), false), (limits.pages(2), true)] {
        let github = Api::github().limits(limits).repository("a/b").unwrap();
        let (_, found) = asked(
            github.required_checks("main").unwrap(),
            &[(200, "{}"), (200, rules), (200, "[]")][..if whole { 3 } else { 2 }],
        );
        let required = found.unwrap().unwrap();
        assert_eq!((required.whole(), required.checks().len()), (whole, 1));
    }
    assert!(Required::default().whole());
}

#[test]
fn many_required_checks_are_read_in_time_linear_in_their_count() {
    let names = (0..50_000)
        .map(|n| format!("\"c{n}\""))
        .collect::<Vec<_>>()
        .join(",");
    let body =
        format!(r#"{{"enable_status_check":true,"status_check_contexts":[{names},{names}]}}"#);
    let forgejo = Api::codeberg().repository("a/b").unwrap();
    let (_, found) = asked(forgejo.required_checks("main").unwrap(), &[(200, &body)]);
    let checks = found.unwrap().unwrap();
    assert_eq!(checks.checks().len(), 50_000);
    assert_eq!(
        (
            checks.checks()[0].as_str(),
            checks.checks()[49_999].as_str()
        ),
        ("c0", "c49999")
    );
}

#[test]
fn a_flow_of_required_checks_starts_over() {
    let mut flow = Api::codeberg()
        .repository("a/b")
        .unwrap()
        .required_checks("main")
        .unwrap();
    let on = r#"{"enable_status_check":true,"status_check_contexts":["ci"]}"#;
    for _ in 0..2 {
        flow.start();
        let step = flow
            .answer(lunarlight_testkit::exchange::response(200, &[], on))
            .unwrap();
        let lunarlight_http::Step::Done(Some(required)) = step else {
            panic!("done")
        };
        assert_eq!(required.checks(), ["ci"]);
    }
}

#[test]
fn gitlab_requires_a_pipeline_and_forgejo_its_contexts() {
    let gitlab = Api::gitlab().repository("a/b").unwrap();
    let (urls, found) = asked(
        gitlab.required_checks("main").unwrap(),
        &[
            (200, r#"{"name":"main"}"#),
            (200, r#"{"only_allow_merge_if_pipeline_succeeds":true}"#),
        ],
    );
    assert_eq!(
        urls,
        [
            "GET https://gitlab.com/api/v4/projects/a%2Fb/repository/branches/main",
            "GET https://gitlab.com/api/v4/projects/a%2Fb",
        ]
    );
    let required = found.unwrap().unwrap();
    assert!(required.pipeline() && required.checks().is_empty());
    let forgejo = Api::codeberg().repository("a/b").unwrap();
    let on = r#"{"enable_status_check":true,"status_check_contexts":["ci/*","ci/*"]}"#;
    let (_, found) = asked(forgejo.required_checks("main").unwrap(), &[(200, on)]);
    assert_eq!(found.unwrap().unwrap().checks(), ["ci/*"]);
    let off = r#"{"enable_status_check":false,"status_check_contexts":["ci"]}"#;
    let (_, found) = asked(forgejo.required_checks("main").unwrap(), &[(200, off)]);
    assert_eq!(found.unwrap(), Some(Required::default()));
}

#[test]
fn a_branch_names_its_head_its_protection_and_its_merge_queue() {
    let github = Api::github().repository("a/b").unwrap();
    let branch = r#"{"name":"main","commit":{"sha":"c1"},"protected":true}"#;
    let rules = r#"[{"type":"required_status_checks"},
        {"type":"merge_queue","parameters":{"merge_method":"SQUASH","grouping_strategy":"ALLGREEN"}},
        {"type":"merge_queue","parameters":{"merge_method":"MERGE"}},
        {"type":"pull_request","parameters":[1]}]"#;
    let (_, found) = asked(
        github.required_checks("main").unwrap(),
        &[(200, branch), (200, rules)],
    );
    let required = found.unwrap().unwrap();
    assert_eq!(
        (
            required.head(),
            required.protected(),
            required.merge_queue(),
            required.merge_queue_method()
        ),
        (Some("c1"), true, true, Some(MergeMethod::Squash))
    );
    assert_eq!(required.checks(), [""; 0]);
    for (said, method) in [
        ("MERGE", Some(MergeMethod::Merge)),
        ("REBASE", Some(MergeMethod::Rebase)),
        ("FAST_FORWARD", None),
    ] {
        assert_eq!(queued_by(said), method, "{said}");
    }
    let unsaid = r#"[{"type":"merge_queue"}]"#;
    let (_, found) = asked(
        github.required_checks("main").unwrap(),
        &[(200, "{}"), (200, unsaid)],
    );
    let required = found.unwrap().unwrap();
    assert_eq!(
        (
            required.head(),
            required.protected(),
            required.merge_queue(),
            required.merge_queue_method()
        ),
        (None, false, true, None)
    );
    for refused in [
        r#"[{"type":"merge_queue","parameters":[]}]"#,
        r#"[{"type":"merge_queue","parameters":{"merge_method":1}}]"#,
        r#"[{"type":"required_status_checks","parameters":{}}]"#,
    ] {
        let (_, found) = asked(
            github.required_checks("main").unwrap(),
            &[(200, "{}"), (200, refused)],
        );
        assert_eq!(found.unwrap_err().reason(), Kind::Malformed, "{refused}");
    }
    let gitlab = Api::gitlab().repository("a/b").unwrap();
    let (_, found) = asked(
        gitlab.required_checks("main").unwrap(),
        &[
            (
                200,
                r#"{"name":"main","commit":{"id":"c2"},"protected":true}"#,
            ),
            (200, r#"{"merge_trains_enabled":true}"#),
        ],
    );
    let required = found.unwrap().unwrap();
    assert_eq!(
        (
            required.head(),
            required.protected(),
            required.merge_queue(),
            required.pipeline()
        ),
        (Some("c2"), true, true, false)
    );
    let (_, found) = asked(gitlab.required_checks("main").unwrap(), &[(200, "[]")]);
    assert_eq!(found.unwrap_err().reason(), Kind::Malformed);
    let forgejo = Api::codeberg().repository("a/b").unwrap();
    let (_, found) = asked(
        forgejo.required_checks("main").unwrap(),
        &[(200, r#"{"commit":{"id":"c3"},"protected":false}"#)],
    );
    let required = found.unwrap().unwrap();
    assert_eq!(
        (
            required.head(),
            required.protected(),
            required.merge_queue()
        ),
        (Some("c3"), false, false)
    );
}
