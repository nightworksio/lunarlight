use super::*;
use crate::api::Api;
use crate::testing::{answered, first};

fn github() -> Repository {
    Api::github().repository("a/b").unwrap()
}

#[test]
fn the_settings_are_asked_of_a_github_repository_or_organization() {
    let url = |request: lunarlight_http::Request| request.url.expose().to_string();
    assert_eq!(
        url(first(github().workflow_permissions().unwrap())),
        "https://api.github.com/repos/a/b/actions/permissions/workflow"
    );
    assert_eq!(
        url(first(github().actions_permissions().unwrap())),
        "https://api.github.com/repos/a/b/actions/permissions"
    );
    assert_eq!(
        url(first(github().selected_actions().unwrap())),
        "https://api.github.com/repos/a/b/actions/permissions/selected-actions"
    );
    let acme = Api::github().organization("acme").unwrap();
    assert_eq!(
        url(first(acme.actions_permissions().unwrap())),
        "https://api.github.com/orgs/acme/actions/permissions"
    );
    assert_eq!(
        url(first(acme.selected_actions().unwrap())),
        "https://api.github.com/orgs/acme/actions/permissions/selected-actions"
    );
    let user = Api::github().user("octocat").unwrap();
    assert_eq!(
        user.actions_permissions().unwrap_err().reason(),
        Kind::Unsupported
    );
    for api in [Api::gitlab(), Api::codeberg()] {
        let repository = api.repository("a/b").unwrap();
        assert_eq!(
            repository.workflow_permissions().unwrap_err().reason(),
            Kind::Unsupported
        );
        assert_eq!(
            repository.actions_permissions().unwrap_err().reason(),
            Kind::Unsupported
        );
        assert_eq!(
            repository.selected_actions().unwrap_err().reason(),
            Kind::Unsupported
        );
        let organization = api.organization("acme").unwrap();
        assert_eq!(
            organization.selected_actions().unwrap_err().reason(),
            Kind::Unsupported
        );
    }
}

#[test]
fn the_default_permissions_are_read_as_written() {
    let read = |body| answered(github().workflow_permissions().unwrap(), 200, body);
    let writes = read(
        r#"{"default_workflow_permissions": "write", "can_approve_pull_request_reviews": true}"#,
    );
    let writes = writes.unwrap().unwrap();
    assert!(writes.writes() && writes.approves());
    let reads = read(r#"{"default_workflow_permissions": "read"}"#)
        .unwrap()
        .unwrap();
    assert!(!reads.writes() && !reads.approves());
    let unknown = read(r#"{"default_workflow_permissions": "admin"}"#)
        .unwrap()
        .unwrap();
    assert!(!unknown.writes());
    assert_eq!(read("{}").unwrap_err().reason(), Kind::Malformed);
}

#[test]
fn the_actions_allowed_are_read_with_github_s_word_kept() {
    let read = |body: &str| answered(github().actions_permissions().unwrap(), 200, body);
    let repository =
        read(r#"{"enabled": true, "allowed_actions": "local_only", "sha_pinning_required": true}"#);
    let repository = repository.unwrap().unwrap();
    assert!(repository.enabled() && !repository.selected_repositories());
    assert_eq!(repository.allowed(), Some(AllowedActions::LocalOnly));
    assert_eq!(repository.said(), Some("local_only"));
    assert!(repository.sha_pinning_required());
    let off = read(r#"{"enabled": false}"#).unwrap().unwrap();
    assert!(!off.enabled());
    assert_eq!((off.allowed(), off.said()), (None, None));
    let newer = read(r#"{"enabled": true, "allowed_actions": "none_of_these"}"#);
    let newer = newer.unwrap().unwrap();
    assert_eq!(
        (newer.allowed(), newer.said()),
        (None, Some("none_of_these"))
    );
    for (said, enabled, selected) in [
        ("all", true, false),
        ("selected", true, true),
        ("none", false, false),
    ] {
        let body = format!(r#"{{"enabled_repositories": "{said}", "allowed_actions": "all"}}"#);
        let owner = read(&body).unwrap().unwrap();
        assert_eq!(
            (owner.enabled(), owner.selected_repositories()),
            (enabled, selected)
        );
        assert_eq!(owner.allowed(), Some(AllowedActions::All));
    }
    for refused in ["{}", r#"{"enabled": true, "enabled_repositories": "all"}"#] {
        assert_eq!(read(refused).unwrap_err().reason(), Kind::Malformed);
    }
    let names: Vec<&str> = AllowedActions::ALL.iter().map(|one| one.name()).collect();
    assert_eq!(names, ["all", "local_only", "selected"]);
}

#[test]
fn the_actions_selected_are_read_in_github_s_order() {
    let read = |body| answered(github().selected_actions().unwrap(), 200, body);
    let selected = read(
        r#"{"github_owned_allowed": true, "verified_allowed": false,
        "patterns_allowed": ["octo-org/*@v2", "!octo-org/bad@*"]}"#,
    );
    let selected = selected.unwrap().unwrap();
    assert!(selected.github_owned() && !selected.verified());
    assert_eq!(selected.patterns(), ["octo-org/*@v2", "!octo-org/bad@*"]);
    let empty = read("{}").unwrap().unwrap();
    assert!(!empty.github_owned() && empty.patterns().is_empty());
    assert_eq!(read("[]").unwrap_err().reason(), Kind::Malformed);
}
