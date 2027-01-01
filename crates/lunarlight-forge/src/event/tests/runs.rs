//! A workflow's run, as each forge describes one and says it stopped.

use super::*;

fn run_of(event: Event) -> WorkflowRun {
    match event {
        Event::WorkflowRun(run) => run,
        other => panic!("not a run: {other:?}"),
    }
}

#[test]
fn a_run_says_when_it_stopped_once_it_has() {
    let at = "2026-01-01T00:05:00Z";
    let of = |forge, name: &str, status: &str| {
        let body = match forge {
            Forge::GitLab => json!({
                "object_attributes": { "id": 1, "status": status, "finished_at": at },
                "project": { "path_with_namespace": "g/a" },
            }),
            Forge::Forgejo if name != "workflow_run" => json!({
                "run": {
                    "id": 1, "status": status, "stopped": at, "updated": "2026-01-01T00:06:00Z",
                    "repository": { "full_name": "acme/app" },
                },
            }),
            _ => json!({
                "workflow_run": {
                    "id": 1, "status": status, "completed_at": at,
                    "conclusion": (status == "completed").then_some("success"),
                },
                "repository": { "full_name": "acme/app" },
            }),
        };
        run_of(read(forge, name, &body))
    };
    for (forge, name, stopped, running) in [
        (Forge::GitLab, "Pipeline Hook", "failed", "running"),
        (Forge::Forgejo, "action_run_failure", "failure", "running"),
        (Forge::Forgejo, "workflow_run", "completed", "in_progress"),
    ] {
        let run = of(forge, name, stopped);
        assert_eq!(run.stopped().map(|at| at.to_string()).as_deref(), Some(at));
        assert_eq!(of(forge, name, running).stopped(), None, "{name}");
    }
}

#[test]
fn a_run_is_read_as_each_forge_describes_one() {
    let hub = |forge: Forge, status: &str, conclusion: Option<&str>| {
        let body = json!({
            "action": "completed",
            "workflow_run": {
                "id": 30433, "name": null, "run_number": 562, "run_attempt": 2,
                "event": "push", "status": status, "conclusion": conclusion,
                "head_branch": "main", "head_sha": SHA,
                "html_url": "https://x.example/runs/30433", "display_title": "Fix",
            },
            "workflow": { "name": "CI" },
            "repository": { "full_name": "acme/app" },
        });
        run_of(read(forge, "workflow_run", &body))
    };
    let run = hub(Forge::GitHub, "completed", Some("failure"));
    assert_eq!(
        (run.repository(), run.id(), run.number(), run.attempt()),
        ("acme/app", 30433, Some(562), Some(2))
    );
    assert_eq!(
        (run.workflow(), run.event(), run.reference(), run.sha()),
        (Some("CI"), Some("push"), Some("main"), Some(SHA))
    );
    assert_eq!((run.state(), run.said()), (CheckState::Failed, "failure"));
    assert_eq!(
        (run.url(), run.title()),
        (Some("https://x.example/runs/30433"), Some("Fix"))
    );
    let queued = hub(Forge::Forgejo, "queued", None);
    assert_eq!(
        (queued.state(), queued.said()),
        (CheckState::Pending, "queued")
    );
    let pipeline = |status: &str| {
        let body = json!({
            "object_attributes": {
                "id": 31, "iid": 3, "name": "Pipeline for branch: main", "ref": "main",
                "sha": SHA, "status": status, "source": "merge_request_event",
                "url": "https://gitlab.example/g/a/-/pipelines/31",
            },
            "project": { "path_with_namespace": "g/a" },
        });
        run_of(read(Forge::GitLab, "Pipeline Hook", &body))
    };
    for (status, state) in [
        ("success", CheckState::Passed),
        ("skipped", CheckState::Passed),
        ("failed", CheckState::Failed),
        ("canceled", CheckState::Failed),
        ("manual", CheckState::Pending),
        ("running", CheckState::Pending),
    ] {
        let run = pipeline(status);
        assert_eq!((run.state(), run.said()), (state, status));
        assert_eq!(
            (run.number(), run.attempt(), run.title()),
            (Some(3), None, None)
        );
        assert_eq!(run.event(), Some("merge_request_event"));
    }
    let forgejo = |name: &str, status: &str| {
        let body = json!({
            "action": "run_completed",
            "run": {
                "id": 30433, "index_in_repo": 562, "workflow_id": "testing.yml",
                "title": "Update README.md", "status": status, "event": "push",
                "prettyref": "forgejo", "commit_sha": SHA,
                "html_url": "https://codeberg.org/forgejo/forgejo/actions/runs/562",
                "repository": { "full_name": "forgejo/forgejo" },
            },
        });
        run_of(read(Forge::Forgejo, name, &body))
    };
    for (status, state) in [
        ("success", CheckState::Passed),
        ("skipped", CheckState::Passed),
        ("failure", CheckState::Failed),
        ("cancelled", CheckState::Failed),
        ("running", CheckState::Pending),
        ("blocked", CheckState::Pending),
    ] {
        let run = forgejo("workflow_run_x", status);
        assert_eq!((run.state(), run.said()), (state, status));
        assert_eq!(
            (run.repository(), run.number(), run.workflow()),
            ("forgejo/forgejo", Some(562), Some("testing.yml"))
        );
        assert_eq!(
            (run.reference(), run.title()),
            (Some("forgejo"), Some("Update README.md"))
        );
    }
    assert_eq!(forgejo("action_run_failure", "failure").attempt(), None);
}
