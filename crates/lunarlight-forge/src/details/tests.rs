use super::*;
use crate::api::Api;
use crate::error::Kind;
use crate::testing::{answered, first};

const GITHUB: &str = r#"{
  "id": 1296269, "name": "app", "full_name": "acme/app",
  "html_url": "https://github.com/acme/app", "visibility": "internal", "private": true,
  "topics": ["rust", "forge"],
  "custom_properties": {"team": "core", "tier": ["a", "b"], "unset": null},
  "archived": false, "fork": true, "is_template": true, "default_branch": "main",
  "owner": {"login": "acme", "type": "Organization"},
  "allow_merge_commit": true, "allow_squash_merge": false, "allow_rebase_merge": true
}"#;

const GITLAB: &str = r#"{
  "id": 42, "name": "My App", "path": "app", "path_with_namespace": "group/app",
  "web_url": "https://gitlab.com/group/app", "visibility": "public",
  "topics": ["ops"], "archived": true, "forked_from_project": {"id": 1},
  "default_branch": "trunk", "namespace": {"kind": "user"},
  "merge_method": "rebase_merge", "squash_option": "default_on",
  "merge_trains_enabled": true, "merge_train_enforcement": "enforce_with_owner_override",
  "only_allow_merge_if_pipeline_succeeds": true
}"#;

const FORGEJO: &str = r#"{
  "id": 7, "name": "app", "full_name": "acme/app", "html_url": "https://codeberg.org/acme/app",
  "private": false, "internal": true, "topics": [], "archived": false, "fork": false,
  "template": true, "default_branch": "", "owner": {"login": "acme"},
  "allow_merge_commits": true, "allow_squash_merge": true, "allow_rebase": false,
  "allow_fast_forward_only_merge": true
}"#;

fn read(forge: Forge, body: &str) -> Details {
    one(forge, body.as_bytes()).unwrap().unwrap()
}

#[test]
fn github_s_repository_is_read_whole() {
    let details = read(Forge::GitHub, GITHUB);
    assert_eq!(details.id(), 1_296_269);
    assert_eq!((details.name(), details.path()), ("app", "acme/app"));
    assert_eq!(details.title(), "app");
    assert_eq!(details.url(), "https://github.com/acme/app");
    assert_eq!(details.visibility(), Visibility::Internal);
    assert_eq!(details.topics(), ["rust", "forge"]);
    assert_eq!(
        details.properties(),
        [
            ("team".to_owned(), vec!["core".to_owned()]),
            ("tier".to_owned(), vec!["a".to_owned(), "b".to_owned()]),
        ]
    );
    assert!(!details.archived() && details.fork() && details.template());
    assert_eq!(details.default_branch(), Some("main"));
    assert_eq!(details.owner_kind(), Some(OwnerKind::Organization));
    let merge = details.merge();
    assert_eq!(
        (
            merge.merge(),
            merge.squash(),
            merge.rebase(),
            merge.fast_forward()
        ),
        (Some(true), Some(false), Some(true), None)
    );
    assert_eq!(merge.squash_option(), None);
    assert_eq!(details.merge_trains(), None);
    assert_eq!(details.pipeline_must_succeed(), None);
}

#[test]
fn gitlab_s_project_is_read_whole() {
    let details = read(Forge::GitLab, GITLAB);
    assert_eq!((details.id(), details.name()), (42, "app"));
    assert_eq!(details.title(), "My App");
    assert_eq!(details.path(), "group/app");
    assert_eq!(details.visibility(), Visibility::Public);
    assert!(details.archived() && details.fork() && !details.template());
    assert_eq!(details.default_branch(), Some("trunk"));
    assert_eq!(details.owner_kind(), Some(OwnerKind::User));
    assert_eq!(details.properties(), []);
    let merge = details.merge();
    assert_eq!(
        (
            merge.merge(),
            merge.squash(),
            merge.rebase(),
            merge.fast_forward()
        ),
        (Some(false), Some(true), Some(true), Some(false))
    );
    assert_eq!(merge.squash_option(), Some(SquashOption::DefaultOn));
    let trains = details.merge_trains().unwrap();
    assert!(trains.enabled() && trains.enforced());
    assert_eq!(details.pipeline_must_succeed(), Some(true));
}

#[test]
fn gitlab_says_nothing_of_a_method_it_names_otherwise() {
    let bare = r#"{"id": 1, "path": "a", "path_with_namespace": "g/a", "web_url": "u",
        "merge_method": "octopus", "squash_option": "sometimes", "namespace": {"kind": "group"},
        "merge_trains_enabled": false, "merge_train_enforcement": "allow_bypass"}"#;
    let details = read(Forge::GitLab, bare);
    assert_eq!(details.merge(), &MergeMethods::default());
    // A project named by its path alone shows that.
    assert_eq!(details.title(), "a");
    assert_eq!(details.visibility(), Visibility::Private);
    assert_eq!(details.owner_kind(), Some(OwnerKind::Organization));
    let trains = details.merge_trains().unwrap();
    assert!(!trains.enabled() && !trains.enforced());
    assert_eq!(details.default_branch(), None);
    let squashless = r#"{"id": 1, "path": "a", "path_with_namespace": "g/a", "web_url": "u",
        "merge_method": "ff", "squash_option": "never", "namespace": {"kind": "elsewhere"}}"#;
    let details = read(Forge::GitLab, squashless);
    assert_eq!(details.merge().squash(), Some(false));
    assert_eq!(details.merge().fast_forward(), Some(true));
    assert_eq!(details.owner_kind(), None);
}

#[test]
fn forgejo_s_repository_is_read_by_its_flags() {
    let details = read(Forge::Forgejo, FORGEJO);
    assert_eq!(details.visibility(), Visibility::Internal);
    assert!(details.template());
    assert_eq!(details.default_branch(), None);
    assert_eq!(details.owner_kind(), None);
    let merge = details.merge();
    assert_eq!(
        (
            merge.merge(),
            merge.squash(),
            merge.rebase(),
            merge.fast_forward()
        ),
        (Some(true), Some(true), Some(false), Some(true))
    );
    let flagged = r#"{"id": 1, "name": "a", "full_name": "o/a", "html_url": "u",
        "owner": {"type": "Bot"}}"#;
    let details = read(Forge::GitHub, flagged);
    assert_eq!(details.visibility(), Visibility::Private);
    assert_eq!(details.owner_kind(), None);
    assert!(!details.template());
    let public = r#"{"id": 1, "name": "a", "full_name": "o/a", "html_url": "u",
        "private": false, "owner": {"type": "User"}}"#;
    let details = read(Forge::GitHub, public);
    assert_eq!(details.visibility(), Visibility::Public);
    assert_eq!(details.owner_kind(), Some(OwnerKind::User));
}

#[test]
fn each_option_is_named_as_gitlab_writes_it() {
    let names: Vec<&str> = SquashOption::ALL.iter().map(|o| o.name()).collect();
    assert_eq!(names, ["never", "always", "default_on", "default_off"]);
    for option in SquashOption::ALL {
        assert_eq!(SquashOption::named(option.name()), Some(option));
    }
    assert_eq!(SquashOption::named("Never"), None);
    assert_eq!(
        SquashOption::nearest("default_onn"),
        Some(SquashOption::DefaultOn)
    );
}

#[test]
fn a_repository_is_read_where_its_api_names_it() {
    let github = Api::github().repository("acme/app").unwrap();
    assert_eq!(
        first(github.details()).url.expose().as_str(),
        "https://api.github.com/repos/acme/app"
    );
    let gitlab = Api::gitlab().repository("group/app").unwrap();
    assert_eq!(
        first(gitlab.details()).url.expose().as_str(),
        "https://gitlab.com/api/v4/projects/group%2Fapp"
    );
    assert_eq!(answered(gitlab.details(), 404, "").unwrap(), None);
    let refused = answered(github.details(), 200, "[]").unwrap_err();
    assert_eq!(refused.reason(), Kind::Malformed);
}
