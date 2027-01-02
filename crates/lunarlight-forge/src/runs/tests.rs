use super::*;
use crate::api::Api;
use crate::testing::{answered, asked, first, shown};

fn github() -> Repository {
    Api::github().repository("a/b").unwrap()
}

fn gitlab() -> Repository {
    Api::gitlab().project(7).unwrap()
}

fn forgejo() -> Repository {
    Api::codeberg().repository("a/b").unwrap()
}

fn url<F: lunarlight_http::Flow>(flow: F) -> String {
    shown(&first(flow)).0
}

#[test]
fn a_run_s_state_is_read_as_its_forge_names_it() {
    for (forge, said, allowed, state) in [
        (Forge::Forgejo, "success", false, CheckState::Passed),
        (Forge::Forgejo, "skipped", false, CheckState::Passed),
        (Forge::Forgejo, "failure", false, CheckState::Failed),
        (Forge::Forgejo, "cancelled", false, CheckState::Failed),
        (Forge::Forgejo, "running", false, CheckState::Pending),
        (Forge::Forgejo, "blocked", false, CheckState::Pending),
        (Forge::Forgejo, "warning", false, CheckState::Pending),
        (Forge::GitLab, "canceled", false, CheckState::Failed),
        (Forge::GitLab, "manual", true, CheckState::Passed),
        (Forge::GitLab, "canceling", false, CheckState::Pending),
    ] {
        assert_eq!(ran_state(forge, said, allowed), state, "{forge:?} {said}");
    }
}

#[test]
fn runs_are_asked_for_as_each_forge_names_what_is_asked() {
    let query = RunQuery::new()
        .status("in_progress")
        .event("push")
        .branch("feature/a")
        .head_sha("c1");
    assert_eq!(
        url(github().runs(&query).unwrap()),
        "https://api.github.com/repos/a/b/actions/runs?per_page=100&status=in_progress&event=push&branch=feature%2Fa&head_sha=c1"
    );
    assert_eq!(
        url(gitlab().runs(&query).unwrap()),
        "https://gitlab.com/api/v4/projects/7/pipelines?per_page=100&order_by=id&sort=desc&status=in_progress&source=push&ref=feature%2Fa&sha=c1"
    );
    let changed = RunQuery::new().last_changed_first();
    assert_eq!(
        url(gitlab().runs(&changed).unwrap()),
        "https://gitlab.com/api/v4/projects/7/pipelines?per_page=100&order_by=updated_at&sort=desc"
    );
    for elsewhere in [github(), forgejo()] {
        let refused = elsewhere.runs(&changed).unwrap_err();
        assert_eq!(refused.reason(), Kind::Unsupported);
    }
    assert_eq!(
        url(forgejo().runs(&query).unwrap()),
        "https://codeberg.org/api/v1/repos/a/b/actions/runs?limit=50&status=in_progress&event=push&ref=refs%2Fheads%2Ffeature%2Fa&head_sha=c1"
    );
    assert_eq!(
        url(github().runs(&RunQuery::new()).unwrap()),
        "https://api.github.com/repos/a/b/actions/runs?per_page=100"
    );
    let empty = github().runs(&RunQuery::new().branch("")).unwrap_err();
    assert_eq!(empty.reason(), Kind::BadName);
    assert_eq!(
        url(forgejo().tasks().unwrap()),
        "https://codeberg.org/api/v1/repos/a/b/actions/tasks?limit=50"
    );
    for refused in [github().tasks(), gitlab().tasks()] {
        assert_eq!(refused.unwrap_err().reason(), Kind::Unsupported);
    }
    assert_eq!(
        url(github().run(5).unwrap()),
        "https://api.github.com/repos/a/b/actions/runs/5"
    );
    assert_eq!(
        url(gitlab().run(5).unwrap()),
        "https://gitlab.com/api/v4/projects/7/pipelines/5"
    );
    assert_eq!(
        url(forgejo().run(5).unwrap()),
        "https://codeberg.org/api/v1/repos/a/b/actions/runs/5"
    );
    let past = github().run(crate::MOST_NUMBER + 1).unwrap_err();
    assert_eq!(past.reason(), Kind::BadName);
}

#[test]
fn a_run_is_read_as_each_forge_describes_it() {
    let hub = r#"{"id": 30, "name": "CI", "run_number": 4, "run_attempt": 2, "event": "push",
        "status": "completed", "conclusion": "failure", "head_branch": "main", "head_sha": "c1",
        "html_url": "u", "display_title": "Fix", "actor": {"login": "ada", "type": "User"},
        "created_at": "2026-01-01T00:00:00Z", "updated_at": "2026-01-01T00:05:00Z"}"#;
    let run = answered(github().run(30).unwrap(), 200, hub)
        .unwrap()
        .unwrap();
    assert_eq!(
        (
            run.id(),
            run.number(),
            run.attempt(),
            run.workflow(),
            run.title()
        ),
        (30, Some(4), Some(2), Some("CI"), Some("Fix"))
    );
    assert_eq!(
        (run.event(), run.reference(), run.sha(), run.url()),
        (Some("push"), Some("main"), Some("c1"), Some("u"))
    );
    assert_eq!((run.state(), run.said()), (CheckState::Failed, "failure"));
    assert_eq!(run.actor().map(Account::login), Some("ada"));
    assert_eq!(
        run.updated().map(|at| at.to_string()).as_deref(),
        Some("2026-01-01T00:05:00Z")
    );
    assert_eq!(run.stopped(), None);
    let lab = r#"{"id": 9, "iid": 3, "ref": "main", "sha": "c2", "status": "running",
        "source": "merge_request_event", "web_url": "w", "user": {"username": "bob"},
        "created_at": "2026-01-01T00:00:00Z", "updated_at": "2026-01-01T00:01:00Z",
        "finished_at": "2026-01-01T00:02:00Z"}"#;
    let run = answered(gitlab().run(9).unwrap(), 200, lab)
        .unwrap()
        .unwrap();
    assert_eq!(
        (run.number(), run.event(), run.state(), run.said()),
        (
            Some(3),
            Some("merge_request_event"),
            CheckState::Pending,
            "running"
        )
    );
    assert_eq!(run.actor().map(Account::login), Some("bob"));
    // A time of stopping is read once the run is no longer pending.
    assert_eq!(run.stopped(), None);
    let done = lab.replace("running", "success");
    let run = answered(gitlab().run(9).unwrap(), 200, &done)
        .unwrap()
        .unwrap();
    assert_eq!(
        run.stopped().map(|at| at.to_string()).as_deref(),
        Some("2026-01-01T00:02:00Z")
    );
    let jo = r#"{"id": 2, "index_in_repo": 8, "workflow_id": "ci.yml", "title": "T",
        "status": "cancelled", "event": "push", "prettyref": "main", "commit_sha": "c3",
        "html_url": "h", "trigger_user": {"login": "cy"}, "created": "2026-01-01T00:00:00Z",
        "updated": "2026-01-01T00:03:00Z", "stopped": "2026-01-01T00:03:00Z"}"#;
    let run = answered(forgejo().run(2).unwrap(), 200, jo)
        .unwrap()
        .unwrap();
    assert_eq!(
        (run.number(), run.workflow(), run.state(), run.said()),
        (Some(8), Some("ci.yml"), CheckState::Failed, "cancelled")
    );
    assert!(run.stopped().is_some());
    let waiting = jo.replace("cancelled", "waiting").replace(
        "\"stopped\": \"2026-01-01T00:03:00Z\"",
        "\"stopped\": \"1970-01-01T00:00:00Z\"",
    );
    let run = answered(forgejo().run(2).unwrap(), 200, &waiting)
        .unwrap()
        .unwrap();
    assert_eq!((run.state(), run.stopped()), (CheckState::Pending, None));
    assert_eq!(answered(forgejo().run(2).unwrap(), 404, "").unwrap(), None);
    let unread = answered(github().run(30).unwrap(), 200, r#"{"id": 1}"#).unwrap_err();
    assert_eq!(unread.reason(), Kind::Malformed);
    let untimed = hub.replace("2026-01-01T00:05:00Z", "later");
    let unread = answered(github().run(30).unwrap(), 200, &untimed).unwrap_err();
    assert_eq!(unread.reason(), Kind::Malformed);
}

#[test]
fn runs_and_tasks_are_listed_under_their_forge_s_member() {
    let listed = r#"{"total_count": 1, "workflow_runs": [{"id": 1, "status": "queued"}]}"#;
    let (_, found) = asked(github().runs(&RunQuery::new()).unwrap(), &[(200, listed)]);
    let found = found.unwrap().unwrap();
    assert_eq!(found.items()[0].state(), CheckState::Pending);
    let (_, found) = asked(
        gitlab().runs(&RunQuery::new()).unwrap(),
        &[(200, r#"[{"id": 2, "status": "success"}]"#)],
    );
    assert_eq!(
        found.unwrap().unwrap().items()[0].state(),
        CheckState::Passed
    );
    let tasks = r#"{"total_count": 1, "workflow_runs": [{"id": 3, "run_number": 5,
        "workflow_id": "ci.yml", "display_title": "T", "event": "push", "head_branch": "main",
        "head_sha": "c", "status": "running", "url": "u", "name": "build",
        "created_at": "2026-01-01T00:00:00Z", "updated_at": "2026-01-01T00:00:00Z"}]}"#;
    let (urls, found) = asked(
        forgejo().tasks().unwrap(),
        &[(200, tasks), (200, r#"{"workflow_runs": []}"#)],
    );
    assert_eq!(urls.len(), 2);
    let found = found.unwrap().unwrap();
    let task = &found.items()[0];
    assert_eq!(
        (
            task.id(),
            task.number(),
            task.workflow(),
            task.reference(),
            task.state()
        ),
        (
            3,
            Some(5),
            Some("ci.yml"),
            Some("main"),
            CheckState::Pending
        )
    );
    let (_, gone) = asked(forgejo().runs(&RunQuery::new()).unwrap(), &[(404, "")]);
    assert_eq!(gone.unwrap(), None);
}

#[test]
fn a_run_s_jobs_are_asked_for_as_each_forge_filters_them() {
    let failed = JobQuery::new().failed();
    let every = JobQuery::new().retried();
    assert_eq!(
        url(github().jobs(5, &JobQuery::new()).unwrap()),
        "https://api.github.com/repos/a/b/actions/runs/5/jobs?per_page=100&filter=latest"
    );
    assert_eq!(
        url(github().jobs(5, &every).unwrap()),
        "https://api.github.com/repos/a/b/actions/runs/5/jobs?per_page=100&filter=all"
    );
    assert_eq!(
        url(gitlab().jobs(5, &failed.retried()).unwrap()),
        "https://gitlab.com/api/v4/projects/7/pipelines/5/jobs?per_page=100&scope%5B%5D=failed&scope%5B%5D=canceled&include_retried=true"
    );
    assert_eq!(
        url(forgejo().jobs(5, &failed).unwrap()),
        "https://codeberg.org/api/v1/repos/a/b/actions/runs/5/jobs"
    );
    assert_eq!(
        forgejo().jobs(5, &every).unwrap_err().reason(),
        Kind::Unsupported
    );
    let past = github().jobs(crate::MOST_NUMBER + 1, &failed).unwrap_err();
    assert_eq!(past.reason(), Kind::BadName);
    assert_eq!(
        url(gitlab().job(9).unwrap()),
        "https://gitlab.com/api/v4/projects/7/jobs/9"
    );
    assert_eq!(
        url(forgejo().job(9).unwrap()),
        "https://codeberg.org/api/v1/repos/a/b/actions/jobs/9"
    );
    let past = github().job(crate::MOST_NUMBER + 1).unwrap_err();
    assert_eq!(past.reason(), Kind::BadName);
}

#[test]
fn a_run_s_jobs_are_read_and_its_failed_ones_kept() {
    let hub = r#"{"total_count": 2, "jobs": [
        {"id": 1, "run_id": 5, "run_attempt": 2, "head_sha": "c", "name": "test",
         "status": "completed", "conclusion": "failure", "html_url": "u"},
        {"id": 2, "name": "lint", "status": "completed", "conclusion": "success"}]}"#;
    let (_, found) = asked(
        github().jobs(5, &JobQuery::new().failed()).unwrap(),
        &[(200, hub)],
    );
    let found = found.unwrap().unwrap();
    let job = &found.items()[0];
    assert_eq!(found.items().len(), 1);
    assert_eq!(
        (
            job.id(),
            job.name(),
            job.state(),
            job.said(),
            job.run(),
            job.sha()
        ),
        (1, "test", CheckState::Failed, "failure", Some(5), Some("c"))
    );
    assert_eq!(
        (job.attempt(), job.url(), job.retried()),
        (Some(2), Some("u"), false)
    );
    let lab = r#"[{"id": 3, "name": "test", "status": "manual", "allow_failure": true,
        "retried": true, "pipeline": {"id": 5, "sha": "c"}, "web_url": "w"}]"#;
    let job = answered(gitlab().job(3).unwrap(), 200, &lab[1..lab.len() - 1])
        .unwrap()
        .unwrap();
    assert_eq!(
        (
            job.state(),
            job.allowed_to_fail(),
            job.retried(),
            job.run(),
            job.sha()
        ),
        (CheckState::Passed, true, true, Some(5), Some("c"))
    );
    let jo = r#"[{"id": 4, "name": "build", "status": "failure", "run_id": 5, "attempt": 1,
        "html_url": "h"}, {"id": 6, "name": "lint", "status": "success"}]"#;
    let (urls, found) = asked(forgejo().jobs(5, &JobQuery::new()).unwrap(), &[(200, jo)]);
    assert_eq!(urls.len(), 1);
    let found = found.unwrap().unwrap();
    assert!(found.whole());
    assert_eq!(found.items().len(), 2);
    let (_, found) = asked(
        forgejo().jobs(5, &JobQuery::new().failed()).unwrap(),
        &[(200, jo)],
    );
    let found = found.unwrap().unwrap();
    assert_eq!(found.items().iter().map(Job::id).collect::<Vec<_>>(), [4]);
    assert_eq!(found.items()[0].attempt(), Some(1));
}

#[test]
fn a_commit_s_check_suites_are_github_s_alone() {
    let suites = r#"{"total_count": 2, "check_suites": [
        {"id": 1, "head_branch": "main", "head_sha": "c", "status": "completed",
         "conclusion": "success", "app": {"slug": "github-actions", "name": "GitHub Actions"},
         "created_at": "2026-01-01T00:00:00Z", "updated_at": "2026-01-01T00:01:00Z"},
        {"id": 2, "head_sha": "c", "status": null, "conclusion": null, "app": null}]}"#;
    let (urls, found) = asked(github().check_suites("main").unwrap(), &[(200, suites)]);
    assert_eq!(
        urls,
        ["GET https://api.github.com/repos/a/b/commits/main/check-suites?per_page=100"]
    );
    let found = found.unwrap().unwrap();
    let [actions, unstarted] = found.items() else {
        panic!("two suites");
    };
    assert_eq!(
        (
            actions.id(),
            actions.app(),
            actions.app_name(),
            actions.reference(),
            actions.sha()
        ),
        (
            1,
            Some("github-actions"),
            Some("GitHub Actions"),
            Some("main"),
            "c"
        )
    );
    assert_eq!(
        (actions.state(), actions.said()),
        (CheckState::Passed, "success")
    );
    assert!(actions.created().is_some() && actions.updated().is_some());
    assert_eq!(
        (unstarted.state(), unstarted.said(), unstarted.app()),
        (CheckState::Pending, "queued", None)
    );
    for refused in [gitlab().check_suites("c"), forgejo().check_suites("c")] {
        assert_eq!(refused.unwrap_err().reason(), Kind::Unsupported);
    }
    assert_eq!(
        github().check_suites("").unwrap_err().reason(),
        Kind::BadName
    );
}

#[test]
fn a_commit_s_statuses_are_every_one_its_forge_keeps() {
    assert_eq!(
        url(gitlab().statuses("c").unwrap()),
        "https://gitlab.com/api/v4/projects/7/repository/commits/c/statuses?all=true&per_page=100"
    );
    assert_eq!(
        url(forgejo().statuses("main").unwrap()),
        "https://codeberg.org/api/v1/repos/a/b/commits/main/statuses?limit=50"
    );
    let hub = r#"[{"id": 1, "context": "ci", "state": "failure", "description": "d",
        "target_url": "t", "creator": {"login": "bot[bot]"}, "created_at": "2026-01-01T00:00:00Z",
        "updated_at": "2026-01-01T00:00:00Z"}]"#;
    let (urls, found) = asked(github().statuses("main").unwrap(), &[(200, hub)]);
    assert_eq!(
        urls,
        ["GET https://api.github.com/repos/a/b/commits/main/statuses?per_page=100"]
    );
    let found = found.unwrap().unwrap();
    let status = &found.items()[0];
    assert_eq!(
        (status.id(), status.context(), status.state(), status.said()),
        (1, "ci", CheckState::Failed, "failure")
    );
    assert_eq!(
        (status.description(), status.url(), status.sha()),
        (Some("d"), Some("t"), None)
    );
    assert_eq!(status.creator().map(Account::bot), Some(true));
    let jo = r#"[{"id": 2, "context": "ci", "status": "warning"}]"#;
    let (_, found) = asked(
        forgejo().statuses("main").unwrap(),
        &[(200, jo), (200, "[]")],
    );
    assert_eq!(
        found.unwrap().unwrap().items()[0].state(),
        CheckState::Passed
    );
    let lab = r#"[{"id": 3, "name": "test", "status": "manual", "sha": "c", "allow_failure": true,
        "author": {"username": "ada"}, "created_at": "2026-01-01T00:00:00Z",
        "started_at": "2026-01-01T00:01:00Z", "finished_at": null}]"#;
    let (_, found) = asked(gitlab().statuses("c").unwrap(), &[(200, lab)]);
    let found = found.unwrap().unwrap();
    let status = &found.items()[0];
    assert_eq!(
        (
            status.context(),
            status.state(),
            status.sha(),
            status.allowed_to_fail()
        ),
        ("test", CheckState::Passed, Some("c"), true)
    );
    assert_eq!(
        status.updated().map(|at| at.to_string()).as_deref(),
        Some("2026-01-01T00:01:00Z")
    );
    assert_eq!(status.creator().map(Account::login), Some("ada"));
    assert_eq!(gitlab().statuses("..").unwrap_err().reason(), Kind::BadName);
}
