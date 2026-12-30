use super::*;
use crate::api::Api;
use crate::state::State;
use crate::testing::{first, shown};

/// A GitHub pull request read alone, from a fork, with what GitHub says of
/// it beside its fields.
const GITHUB_PULL: &str = r#"{
  "number": 7, "title": "t", "body": null, "state": "open",
  "html_url": "https://github.com/a/b/pull/7", "node_id": "PR_kwDO",
  "user": {"login": "dev", "id": 11, "type": "User"},
  "created_at": "2026-01-01T00:00:00Z", "updated_at": null,
  "base": {"ref": "main", "sha": "aaa", "repo": {"id": 101, "full_name": "a/b",
    "visibility": "internal", "private": true}},
  "head": {"ref": "fix", "sha": "bbb", "repo": {"id": 102, "full_name": "Fork/B"}},
  "requested_reviewers": [{"login": "lead", "id": 12, "type": "User"}],
  "milestone": {"title": "v2"}, "author_association": "CONTRIBUTOR",
  "mergeable": true, "mergeable_state": "clean",
  "auto_merge": {"merge_method": "squash"}
}"#;

/// A GitLab merge request read in detail.
const GITLAB_PULL: &str = r#"{
  "iid": 4, "title": "t", "state": "locked", "web_url": "u",
  "created_at": "2026-01-01T00:00:00Z",
  "author": {"id": 21, "username": "dev"},
  "reviewers": [{"id": 22, "username": "lead"}], "milestone": {"title": "v3"},
  "detailed_merge_status": "ci_must_pass", "has_conflicts": false,
  "merge_when_pipeline_succeeds": true,
  "head_pipeline": {"id": 900, "sha": "ccc", "status": "running"},
  "diverged_commits_count": 3, "project_id": 31,
  "source_project_id": 30, "target_project_id": 31
}"#;

fn read(forge: Forge, body: &str) -> PullRequest {
    one(forge, body.as_bytes()).unwrap().unwrap()
}

#[test]
fn github_s_pull_request_says_its_node_its_repositories_and_its_merge() {
    let pull = read(Forge::GitHub, GITHUB_PULL);
    assert_eq!(pull.node_id(), Some("PR_kwDO"));
    assert_eq!(pull.head_repository(), Some("Fork/B"));
    assert_eq!(pull.fork(), Some(true));
    assert_eq!(pull.author().and_then(Account::id), Some(11));
    let reviewers: Vec<_> = pull
        .reviewers()
        .unwrap()
        .iter()
        .map(Account::login)
        .collect();
    assert_eq!(reviewers, ["lead"]);
    assert_eq!(pull.reviewers().unwrap()[0].id(), Some(12));
    assert_eq!(pull.milestone(), Some("v2"));
    assert_eq!(pull.association(), Some("CONTRIBUTOR"));
    assert_eq!(pull.mergeable(), Some(true));
    assert_eq!(pull.merge_state(), Some("clean"));
    assert_eq!(pull.auto_merge(), Some(true));
    assert_eq!(pull.repository_id(), Some(101));
    // GitHub's own word is read before the flag it keeps beside it.
    assert_eq!(pull.base_visibility(), Some(Visibility::Internal));
    assert_eq!((pull.source_project(), pull.target_project()), (None, None));
    assert_eq!((pull.conflicts(), pull.diverged()), (None, None));
    assert_eq!((pull.head_pipeline(), pull.merge_base()), (None, None));
    assert!(!pull.locked());
}

#[test]
fn a_fork_is_told_by_its_repository_s_path_in_any_case() {
    let same = GITHUB_PULL.replace("Fork/B", "A/B");
    assert_eq!(read(Forge::GitHub, &same).fork(), Some(false));
    let gone = GITHUB_PULL.replace(r#", "repo": {"id": 102, "full_name": "Fork/B"}"#, "");
    let pull = read(Forge::GitHub, &gone);
    assert_eq!((pull.fork(), pull.head_repository()), (None, None));
    let unnamed = GITHUB_PULL.replace(r#""full_name": "a/b","#, "");
    assert_eq!(read(Forge::GitHub, &unnamed).fork(), None);
}

#[test]
fn auto_merge_is_told_from_a_forge_that_does_not_name_it() {
    let off = GITHUB_PULL.replace(r#"{"merge_method": "squash"}"#, "null");
    assert_eq!(read(Forge::GitHub, &off).auto_merge(), Some(false));
    let unnamed = GITHUB_PULL.replace(
        r#""mergeable_state": "clean",
  "auto_merge": {"merge_method": "squash"}"#,
        r#""mergeable_state": "clean""#,
    );
    assert_ne!(unnamed, GITHUB_PULL);
    assert_eq!(read(Forge::GitHub, &unnamed).auto_merge(), None);
}

#[test]
fn the_base_s_visibility_is_read_from_github_s_word_or_forgejo_s_flags() {
    let visibility = |repo: &str| {
        let body = GITHUB_PULL.replace(
            r#"{"id": 101, "full_name": "a/b",
    "visibility": "internal", "private": true}"#,
            repo,
        );
        read(Forge::Forgejo, &body).base_visibility()
    };
    assert_eq!(
        visibility(r#"{"private": false}"#),
        Some(Visibility::Public)
    );
    assert_eq!(
        visibility(r#"{"private": false, "internal": true}"#),
        Some(Visibility::Internal)
    );
    assert_eq!(
        visibility(r#"{"private": true}"#),
        Some(Visibility::Private)
    );
    assert_eq!(
        visibility(r#"{"visibility": "PUBLIC"}"#),
        Some(Visibility::Public)
    );
    assert_eq!(visibility("{}"), None);
    assert_eq!(visibility("null"), None);
}

#[test]
fn forgejo_s_pull_request_says_its_merge_base_and_its_reviewers_as_null() {
    let body = r#"{"number": 1, "title": "t", "html_url": "u", "state": "open",
      "created_at": "2026-01-01T00:00:00Z", "requested_reviewers": null,
      "merge_base": "ddd", "mergeable": false}"#;
    let pull = read(Forge::Forgejo, body);
    assert_eq!(pull.merge_base(), Some("ddd"));
    assert_eq!(pull.mergeable(), Some(false));
    assert_eq!(pull.reviewers(), None);
    assert_eq!(pull.auto_merge(), None);
}

#[test]
fn gitlab_s_merge_request_says_its_projects_its_pipeline_and_its_merge() {
    let pull = read(Forge::GitLab, GITLAB_PULL);
    // Locked is the moment it is merged: it is open until it is.
    assert_eq!(pull.state(), State::Open);
    assert!(pull.locked());
    assert_eq!(pull.author().and_then(Account::id), Some(21));
    assert_eq!(pull.reviewers().unwrap()[0].login(), "lead");
    assert_eq!(pull.milestone(), Some("v3"));
    assert_eq!(pull.merge_state(), Some("ci_must_pass"));
    assert_eq!(pull.conflicts(), Some(false));
    assert_eq!(pull.auto_merge(), Some(true));
    let pipeline = pull.head_pipeline().unwrap();
    assert_eq!(
        (pipeline.id(), pipeline.sha(), pipeline.status()),
        (900, "ccc", "running")
    );
    assert_eq!(pull.diverged(), Some(3));
    assert_eq!(pull.repository_id(), Some(31));
    assert_eq!(
        (pull.source_project(), pull.target_project()),
        (Some(30), Some(31))
    );
    assert_eq!(pull.fork(), Some(true));
    assert_eq!((pull.node_id(), pull.base_visibility()), (None, None));
    let opened = GITLAB_PULL.replace(r#""locked""#, r#""opened""#);
    assert!(!read(Forge::GitLab, &opened).locked());
}

#[test]
fn gitlab_s_project_is_its_target_s_where_it_names_no_other() {
    let body = GITLAB_PULL
        .replace(r#""project_id": 31,"#, "")
        .replace(r#""source_project_id": 30"#, r#""source_project_id": 31"#);
    let pull = read(Forge::GitLab, &body);
    assert_eq!(pull.repository_id(), Some(31));
    assert_eq!(pull.fork(), Some(false));
    let unnamed = r#"{"iid": 4, "title": "t", "state": "opened", "web_url": "u",
      "created_at": "2026-01-01T00:00:00Z"}"#;
    let pull = read(Forge::GitLab, unnamed);
    assert_eq!((pull.repository_id(), pull.fork()), (None, None));
    assert_eq!(pull.reviewers(), None);
}

#[cfg(feature = "events")]
#[test]
fn a_webhook_s_merge_request_says_whether_it_is_locked_alone() {
    assert!(Detail::lab("locked", None, None).locked);
    assert_eq!(Detail::lab("opened", None, None), Box::default());
}

#[test]
fn a_pull_request_is_read_in_detail_where_gitlab_counts_its_divergence() {
    let url = |api: Api| {
        let repository = api.repository("a/b").unwrap();
        shown(&first(repository.pull_detailed(5).unwrap())).0
    };
    assert_eq!(
        url(Api::gitlab()),
        "https://gitlab.com/api/v4/projects/a%2Fb/merge_requests/5?include_diverged_commits_count=true"
    );
    assert_eq!(
        url(Api::github()),
        "https://api.github.com/repos/a/b/pulls/5"
    );
    assert_eq!(
        url(Api::codeberg()),
        "https://codeberg.org/api/v1/repos/a/b/pulls/5"
    );
    let github = Api::github().repository("a/b").unwrap();
    let past = github.pull_detailed(crate::MOST_NUMBER + 1).unwrap_err();
    assert_eq!(past.reason(), crate::Kind::BadName);
}
