use super::*;
use crate::api::Api;
use crate::testing::{first, shown, split};

const GITHUB_EVENT: &str = r#"{
  "id": "22249084947", "type": "CreateEvent", "public": true,
  "actor": {"id": 1, "login": "octocat"}, "repo": {"id": 3, "name": "acme/app", "url": "u"},
  "payload": {"ref": "v1.0", "ref_type": "tag", "master_branch": "main"},
  "created_at": "2026-01-01T00:00:00Z"
}"#;

const FORGEJO_ACTIVITY: &str = r#"{
  "id": 12, "op_type": "commit_repo", "act_user": {"login": "octo"},
  "repo": {"id": 3, "full_name": "acme/app"}, "repo_id": 3, "ref_name": "refs/heads/main",
  "content": "{}", "created": "2026-01-01T00:00:00Z", "is_private": false
}"#;

const GITLAB_EVENT: &str = r#"{
  "id": 7, "project_id": 15, "action_name": "pushed to", "target_type": null,
  "author": {"username": "root"},
  "push_data": {"action": "pushed", "ref_type": "branch", "ref": "main", "commit_count": 1},
  "created_at": "2026-01-01T00:00:00.000Z"
}"#;

fn listed(forge: Forge, body: &str) -> Activity {
    split(page(forge, format!("[{body}]").as_bytes()).unwrap())
        .0
        .remove(0)
}

#[test]
fn an_activity_is_weighed_by_its_id_alone() {
    for (forge, body, id) in [
        (Forge::GitHub, GITHUB_EVENT, "22249084947"),
        (Forge::Forgejo, FORGEJO_ACTIVITY, "12"),
        (Forge::GitLab, GITLAB_EVENT, "7"),
    ] {
        let (found, listed, stamps) = split(page(forge, format!("[{body}]").as_bytes()).unwrap());
        assert_eq!((found.len(), listed), (1, 1));
        assert_eq!(stamps, [(id.to_owned(), None)], "{forge}");
    }
}

#[test]
fn what_happened_is_read_as_each_forge_lists_it() {
    let event = listed(Forge::GitHub, GITHUB_EVENT);
    assert_eq!((event.id(), event.said()), (22_249_084_947, "CreateEvent"));
    assert_eq!(event.action(), None);
    assert_eq!(event.actor().map(Account::login), Some("octocat"));
    assert_eq!(
        (event.repository(), event.repository_id()),
        (Some("acme/app"), Some(3))
    );
    assert_eq!(
        (event.reference(), event.reference_kind()),
        (Some("v1.0"), Some("tag"))
    );
    assert_eq!(
        event.created().map(|at| at.to_string()).as_deref(),
        Some("2026-01-01T00:00:00Z")
    );
    let released = r#"{"id": "1", "type": "ReleaseEvent", "payload": {"action": "published"}}"#;
    let event = listed(Forge::GitHub, released);
    assert_eq!(event.action(), Some("published"));
    assert_eq!(
        (event.repository(), event.actor(), event.created()),
        (None, None, None)
    );
    let bare = r#"{"id": "1", "type": "WatchEvent"}"#;
    assert_eq!(listed(Forge::GitHub, bare).reference(), None);
    let event = listed(Forge::Forgejo, FORGEJO_ACTIVITY);
    assert_eq!((event.id(), event.said()), (12, "commit_repo"));
    assert_eq!(event.actor().map(Account::login), Some("octo"));
    assert_eq!(
        (event.repository(), event.repository_id()),
        (Some("acme/app"), Some(3))
    );
    assert_eq!(
        (event.reference(), event.reference_kind()),
        (Some("refs/heads/main"), None)
    );
    let unreferenced = FORGEJO_ACTIVITY.replace("refs/heads/main", "");
    assert_eq!(listed(Forge::Forgejo, &unreferenced).reference(), None);
    let event = listed(Forge::GitLab, GITLAB_EVENT);
    assert_eq!(
        (event.id(), event.said(), event.action()),
        (7, "pushed to", Some("pushed"))
    );
    assert_eq!(event.actor().map(Account::login), Some("root"));
    assert_eq!(
        (event.repository(), event.repository_id()),
        (None, Some(15))
    );
    assert_eq!(
        (event.reference(), event.reference_kind()),
        (Some("main"), Some("branch"))
    );
    let opened = r#"{"id": 8, "action_name": "opened", "project_id": null}"#;
    let event = listed(Forge::GitLab, opened);
    assert_eq!(
        (event.action(), event.repository_id(), event.reference()),
        (None, None, None)
    );
}

#[test]
fn what_is_not_as_described_is_refused() {
    for (forge, body) in [
        (
            Forge::GitHub,
            GITHUB_EVENT.replace("\"22249084947\"", "22249084947"),
        ),
        (Forge::GitHub, GITHUB_EVENT.replace("22249084947", "")),
        (Forge::GitHub, GITHUB_EVENT.replace("22249084947", "+1")),
        (
            Forge::GitHub,
            GITHUB_EVENT.replace("22249084947", "9007199254740992"),
        ),
        (
            Forge::GitHub,
            GITHUB_EVENT.replace("22249084947", "99999999999999999999"),
        ),
        (
            Forge::GitHub,
            GITHUB_EVENT.replace("2026-01-01T00:00:00Z", "then"),
        ),
        (
            Forge::Forgejo,
            FORGEJO_ACTIVITY.replace("2026-01-01T00:00:00Z", "then"),
        ),
        (
            Forge::Forgejo,
            FORGEJO_ACTIVITY.replace("\"repo_id\": 3", "\"repo_id\": -3"),
        ),
        (
            Forge::GitLab,
            GITLAB_EVENT.replace("2026-01-01T00:00:00.000Z", "then"),
        ),
        (Forge::GitLab, GITLAB_EVENT.replace("\"id\": 7,", "")),
    ] {
        let refused = page(forge, format!("[{body}]").as_bytes()).unwrap_err();
        assert_eq!(refused.reason(), Kind::Malformed, "{body}");
    }
    let most = GITHUB_EVENT.replace("22249084947", "9007199254740991");
    assert_eq!(listed(Forge::GitHub, &most).id(), MOST_NUMBER);
}

#[test]
fn each_forge_lists_an_owner_s_activity_where_it_keeps_it() {
    let url = |owner: Owner| shown(&first(owner.activity().unwrap())).0;
    assert_eq!(
        url(Api::github().organization("acme").unwrap()),
        "https://api.github.com/orgs/acme/events?per_page=100"
    );
    assert_eq!(
        url(Api::github().user("octo").unwrap()),
        "https://api.github.com/users/octo/events?per_page=100"
    );
    assert_eq!(
        url(Api::codeberg().organization("acme").unwrap()),
        "https://codeberg.org/api/v1/orgs/acme/activities/feeds?limit=50"
    );
    assert_eq!(
        url(Api::codeberg().user("octo").unwrap()),
        "https://codeberg.org/api/v1/users/octo/activities/feeds?limit=50"
    );
    assert_eq!(
        url(Api::gitlab().user("root").unwrap()),
        "https://gitlab.com/api/v4/users/root/events?per_page=100"
    );
    let group = Api::gitlab().organization("acme").unwrap();
    assert_eq!(group.activity().unwrap_err().reason(), Kind::Unsupported);
}
