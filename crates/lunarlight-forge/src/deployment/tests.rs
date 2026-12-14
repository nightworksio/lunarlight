use super::*;
use crate::api::Api;
use crate::testing::{first, shown};

const GITHUB_DEPLOYMENT: &str = r#"{
  "id": 41, "sha": "c0ffee", "ref": "main", "task": "deploy", "environment": "staging",
  "description": "", "creator": {"login": "octocat", "type": "User"},
  "created_at": "2026-01-01T00:00:00Z", "updated_at": "2026-01-01T00:01:00Z",
  "production_environment": false, "payload": {}
}"#;

const GITLAB_DEPLOYMENT: &str = r#"{
  "id": 42, "iid": 2, "ref": "main", "sha": "c0ffee", "status": "success",
  "created_at": "2026-01-01T00:00:00.000Z", "updated_at": "2026-01-01T00:01:00.000Z",
  "user": {"username": "root"},
  "environment": {"id": 9, "name": "production", "tier": "production", "external_url": "https://app.example"},
  "deployable": {"id": 7, "status": "success", "web_url": "https://gitlab.com/g/p/-/jobs/7"}
}"#;

const GITHUB_STATUS: &str = r#"{
  "id": 1, "state": "in_progress", "creator": {"login": "octocat"},
  "description": "Rolling out", "environment_url": "https://staging.example",
  "log_url": "", "target_url": "https://ci.example/1", "created_at": "2026-01-01T00:00:30Z"
}"#;

fn listed(forge: Forge, body: &str) -> Vec<Deployment> {
    page(forge, format!("[{body}]").as_bytes()).unwrap().0
}

#[test]
fn a_deployment_is_read_as_each_forge_describes_it() {
    let read = listed(Forge::GitHub, GITHUB_DEPLOYMENT);
    let deployment = &read[0];
    assert_eq!((deployment.id(), deployment.environment()), (41, "staging"));
    assert!(!deployment.production());
    assert_eq!(
        (deployment.reference(), deployment.sha()),
        (Some("main"), Some("c0ffee"))
    );
    assert_eq!(
        (deployment.task(), deployment.description()),
        (Some("deploy"), None)
    );
    assert_eq!(deployment.creator().map(Account::login), Some("octocat"));
    assert_eq!((deployment.state(), deployment.said()), (None, None));
    assert_eq!(
        (deployment.environment_url(), deployment.log_url()),
        (None, None)
    );
    assert_eq!(
        deployment.created().map(|at| at.to_string()).as_deref(),
        Some("2026-01-01T00:00:00Z")
    );
    assert_eq!(
        deployment.updated().map(|at| at.to_string()).as_deref(),
        Some("2026-01-01T00:01:00Z")
    );
    let unsaid = GITHUB_DEPLOYMENT
        .replace(r#""production_environment": false,"#, "")
        .replace("staging", "production");
    assert!(listed(Forge::GitHub, &unsaid)[0].production());
    let said = GITHUB_DEPLOYMENT.replace("false", "true");
    assert!(listed(Forge::GitHub, &said)[0].production());
    let named = GITHUB_DEPLOYMENT.replace(r#""production_environment": false,"#, "");
    assert!(!listed(Forge::GitHub, &named)[0].production());
    let read = listed(Forge::GitLab, GITLAB_DEPLOYMENT);
    let deployment = &read[0];
    assert_eq!(
        (deployment.id(), deployment.environment()),
        (42, "production")
    );
    assert!(deployment.production());
    assert_eq!(deployment.state(), Some(DeploymentState::Success));
    assert_eq!(deployment.said(), Some("success"));
    assert_eq!(deployment.creator().map(Account::login), Some("root"));
    assert_eq!(deployment.environment_url(), Some("https://app.example"));
    assert_eq!(
        deployment.log_url(),
        Some("https://gitlab.com/g/p/-/jobs/7")
    );
    assert_eq!((deployment.task(), deployment.description()), (None, None));
    let staged = GITLAB_DEPLOYMENT
        .replace(r#""tier": "production""#, r#""tier": "staging""#)
        .replace(r#""deployable": {"id": 7, "status": "success", "web_url": "https://gitlab.com/g/p/-/jobs/7"}"#, r#""deployable": null"#);
    let deployment = &listed(Forge::GitLab, &staged)[0];
    assert!(!deployment.production());
    assert_eq!(deployment.log_url(), None);
}

#[test]
fn each_forge_s_states_are_read_into_one() {
    for (forge, said, state) in [
        (Forge::GitHub, "queued", DeploymentState::Queued),
        (Forge::GitLab, "created", DeploymentState::Queued),
        (Forge::GitHub, "pending", DeploymentState::Pending),
        (Forge::GitHub, "waiting", DeploymentState::Waiting),
        (Forge::GitLab, "blocked", DeploymentState::Waiting),
        (Forge::GitHub, "in_progress", DeploymentState::InProgress),
        (Forge::GitLab, "running", DeploymentState::InProgress),
        (Forge::GitHub, "success", DeploymentState::Success),
        (Forge::GitLab, "success", DeploymentState::Success),
        (Forge::GitHub, "failure", DeploymentState::Failure),
        (Forge::GitLab, "failed", DeploymentState::Failure),
        (Forge::GitHub, "error", DeploymentState::Error),
        (Forge::GitHub, "inactive", DeploymentState::Inactive),
        (Forge::GitLab, "canceled", DeploymentState::Cancelled),
        (Forge::GitLab, "skipped", DeploymentState::Skipped),
        (Forge::GitLab, "pending", DeploymentState::Other),
        (Forge::GitLab, "failure", DeploymentState::Other),
        (Forge::GitHub, "running", DeploymentState::Other),
        (Forge::GitHub, "canceled", DeploymentState::Other),
        (Forge::GitHub, "created", DeploymentState::Other),
    ] {
        assert_eq!(
            DeploymentState::named(forge, said),
            state,
            "{forge:?} {said}"
        );
    }
    let names: Vec<&str> = DeploymentState::ALL
        .iter()
        .map(|state| state.name())
        .collect();
    assert_eq!(
        names,
        [
            "queued",
            "pending",
            "waiting",
            "in_progress",
            "success",
            "failure",
            "error",
            "inactive",
            "cancelled",
            "skipped",
            "other"
        ]
    );
}

#[test]
fn a_github_deployment_s_statuses_are_read() {
    let (read, listed) = statuses(Forge::GitHub, format!("[{GITHUB_STATUS}]").as_bytes()).unwrap();
    assert_eq!(listed, 1);
    let status = &read[0];
    assert_eq!(
        (status.id(), status.state()),
        (1, DeploymentState::InProgress)
    );
    assert_eq!(
        (status.said(), status.description()),
        ("in_progress", Some("Rolling out"))
    );
    assert_eq!(status.environment_url(), Some("https://staging.example"));
    assert_eq!(status.log_url(), Some("https://ci.example/1"));
    assert_eq!(status.creator().map(Account::login), Some("octocat"));
    assert_eq!(
        status.created().map(|at| at.to_string()).as_deref(),
        Some("2026-01-01T00:00:30Z")
    );
    let logged = GITHUB_STATUS.replace(r#""log_url": """#, r#""log_url": "https://log.example""#);
    let (read, _) = statuses(Forge::GitHub, format!("[{logged}]").as_bytes()).unwrap();
    assert_eq!(read[0].log_url(), Some("https://log.example"));
    let bare = r#"[{"id": 2, "state": "success"}]"#;
    let (read, _) = statuses(Forge::GitHub, bare.as_bytes()).unwrap();
    assert_eq!(
        (read[0].log_url(), read[0].creator(), read[0].created()),
        (None, None, None)
    );
    let late = GITHUB_STATUS.replace("2026-01-01T00:00:30Z", "then");
    let refused = statuses(Forge::GitHub, format!("[{late}]").as_bytes()).unwrap_err();
    assert_eq!(refused.reason(), Kind::Malformed);
}

#[test]
fn a_deployment_that_is_not_as_described_is_refused() {
    for (forge, body) in [
        (
            Forge::GitHub,
            GITHUB_DEPLOYMENT.replace("2026-01-01T00:00:00Z", "then"),
        ),
        (
            Forge::GitHub,
            GITHUB_DEPLOYMENT.replace("2026-01-01T00:01:00Z", "then"),
        ),
        (
            Forge::GitHub,
            GITHUB_DEPLOYMENT.replace(r#""environment": "staging","#, ""),
        ),
        (
            Forge::GitLab,
            GITLAB_DEPLOYMENT.replace("2026-01-01T00:00:00.000Z", "then"),
        ),
        (
            Forge::GitLab,
            GITLAB_DEPLOYMENT.replace("2026-01-01T00:01:00.000Z", "then"),
        ),
        (
            Forge::GitLab,
            GITLAB_DEPLOYMENT.replace(r#""status": "success","#, ""),
        ),
    ] {
        let refused = page(forge, format!("[{body}]").as_bytes()).unwrap_err();
        assert_eq!(refused.reason(), Kind::Malformed, "{body}");
    }
}

#[test]
fn each_forge_lists_its_deployments_where_it_has_them() {
    let github = Api::github().repository("a/b").unwrap();
    let gitlab = Api::gitlab().repository("g/p").unwrap();
    let forgejo = Api::codeberg().repository("a/b").unwrap();
    let url = |flow| shown(&first(flow)).0;
    assert_eq!(
        url(github.deployments(None).unwrap()),
        "https://api.github.com/repos/a/b/deployments?per_page=100"
    );
    assert_eq!(
        url(github.deployments(Some("eu west")).unwrap()),
        "https://api.github.com/repos/a/b/deployments?per_page=100&environment=eu+west"
    );
    assert_eq!(
        url(gitlab.deployments(Some("production")).unwrap()),
        "https://gitlab.com/api/v4/projects/g%2Fp/deployments?order_by=id&sort=desc&per_page=100&environment=production"
    );
    assert_eq!(
        shown(&first(github.deployment_statuses(41).unwrap())).0,
        "https://api.github.com/repos/a/b/deployments/41/statuses?per_page=100"
    );
    assert_eq!(
        forgejo.deployments(None).unwrap_err().reason(),
        Kind::Unsupported
    );
    assert_eq!(
        gitlab.deployment_statuses(41).unwrap_err().reason(),
        Kind::Unsupported
    );
    assert_eq!(
        forgejo.deployment_statuses(41).unwrap_err().reason(),
        Kind::Unsupported
    );
    assert_eq!(
        github.deployments(Some("")).unwrap_err().reason(),
        Kind::BadName
    );
    let past = crate::MOST_NUMBER + 1;
    assert_eq!(
        github.deployment_statuses(past).unwrap_err().reason(),
        Kind::BadName
    );
    assert_eq!(
        gitlab.deployment_statuses(past).unwrap_err().reason(),
        Kind::BadName
    );
}
