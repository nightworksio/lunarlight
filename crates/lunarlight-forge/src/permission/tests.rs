use super::*;
use crate::testing::{answered, first};

fn github() -> Repository {
    Api::github().repository("a/b").unwrap()
}

fn gitlab() -> Repository {
    Api::gitlab().repository("g/p").unwrap()
}

fn forgejo() -> Repository {
    Api::codeberg().repository("a/b").unwrap()
}

fn url<F: lunarlight_http::Flow>(flow: F) -> String {
    first(flow).url.expose().to_string()
}

#[test]
fn levels_are_named_and_ordered_the_least_first() {
    let names: Vec<&str> = AccessLevel::ALL.iter().map(|level| level.name()).collect();
    assert_eq!(
        names,
        ["none", "read", "triage", "write", "maintain", "admin"]
    );
    assert!(AccessLevel::ALL.windows(2).all(|pair| pair[0] < pair[1]));
    for (level, read) in [
        (0, AccessLevel::None),
        (5, AccessLevel::None),
        (9, AccessLevel::None),
        (10, AccessLevel::Read),
        (15, AccessLevel::Read),
        (20, AccessLevel::Triage),
        (30, AccessLevel::Write),
        (40, AccessLevel::Maintain),
        (50, AccessLevel::Admin),
        (60, AccessLevel::Admin),
    ] {
        assert_eq!(AccessLevel::of_gitlab(level), read, "{level}");
    }
    for (said, read) in [
        ("admin", AccessLevel::Admin),
        ("Owner", AccessLevel::Admin),
        ("maintain", AccessLevel::Maintain),
        ("write", AccessLevel::Write),
        ("push", AccessLevel::Write),
        ("triage", AccessLevel::Triage),
        ("READ", AccessLevel::Read),
        ("pull", AccessLevel::Read),
        ("none", AccessLevel::None),
        ("security-manager", AccessLevel::None),
    ] {
        assert_eq!(AccessLevel::named(said), read, "{said}");
    }
}

#[test]
fn a_permission_is_asked_by_login_and_on_gitlab_by_id() {
    assert_eq!(
        url(github().permission("octo[bot]").unwrap()),
        "https://api.github.com/repos/a/b/collaborators/octo%5Bbot%5D/permission"
    );
    assert_eq!(
        url(forgejo().permission("a").unwrap()),
        "https://codeberg.org/api/v1/repos/a/b/collaborators/a/permission"
    );
    assert_eq!(
        url(gitlab().member_access(42).unwrap()),
        "https://gitlab.com/api/v4/projects/g%2Fp/members/all/42"
    );
    assert_eq!(
        gitlab().permission("a").unwrap_err().reason(),
        Kind::Unsupported
    );
    for repository in [github(), forgejo()] {
        assert_eq!(
            repository.member_access(1).unwrap_err().reason(),
            Kind::Unsupported
        );
        assert_eq!(
            repository.permission("a/b").unwrap_err().reason(),
            Kind::BadName
        );
    }
    let past = gitlab().member_access(crate::MOST_NUMBER + 1).unwrap_err();
    assert_eq!(past.reason(), Kind::BadName);
    assert_eq!(
        url(github().own_access()),
        "https://api.github.com/repos/a/b"
    );
}

#[test]
fn a_permission_is_read_as_each_forge_writes_it() {
    let read = |repository: Repository, body: &str| {
        answered(repository.permission("a").unwrap(), 200, body)
    };
    let custom = r#"{"permission": "write", "role_name": "releaser",
        "user": {"login": "a", "permissions": {"admin": false, "maintain": true, "push": true, "triage": true, "pull": true}}}"#;
    let found = read(github(), custom).unwrap().unwrap();
    assert_eq!(
        (found.level(), found.said()),
        (AccessLevel::Maintain, "releaser")
    );
    let bare = read(github(), r#"{"permission": "admin"}"#)
        .unwrap()
        .unwrap();
    assert_eq!((bare.level(), bare.said()), (AccessLevel::Admin, "admin"));
    let forgejo_read = read(
        forgejo(),
        r#"{"permission": "owner", "role_name": "owner", "user": {"permissions": {"pull": true}}}"#,
    );
    assert_eq!(forgejo_read.unwrap().unwrap().level(), AccessLevel::Admin);
    assert_eq!(read(github(), "{}").unwrap_err().reason(), Kind::Malformed);
    assert_eq!(read(github(), "[]").unwrap_err().reason(), Kind::Malformed);
    assert_eq!(
        answered(github().permission("gone").unwrap(), 404, "{}").unwrap(),
        None
    );
    let member = answered(
        gitlab().member_access(1).unwrap(),
        200,
        r#"{"id": 1, "username": "a", "access_level": 40}"#,
    );
    let member = member.unwrap().unwrap();
    assert_eq!(
        (member.level(), member.said()),
        (AccessLevel::Maintain, "40")
    );
    let refused = answered(
        gitlab().member_access(1).unwrap(),
        200,
        r#"{"access_level": -1}"#,
    );
    assert_eq!(refused.unwrap_err().reason(), Kind::Malformed);
}

#[test]
fn a_token_s_own_access_is_read_from_the_repository() {
    let read = |repository: Repository, body: &str| {
        answered(repository.own_access(), 200, body)
            .unwrap()
            .unwrap()
    };
    let hub = r#"{"permissions": {"admin": false, "maintain": false, "push": true, "triage": true, "pull": true}}"#;
    assert_eq!(read(github(), hub), AccessLevel::Write);
    assert_eq!(read(github(), r#"{"id": 1}"#), AccessLevel::None);
    let jo = r#"{"permissions": {"admin": true, "push": true, "pull": true}}"#;
    assert_eq!(read(forgejo(), jo), AccessLevel::Admin);
    let lab = r#"{"permissions": {"project_access": {"access_level": 20}, "group_access": {"access_level": 40}}}"#;
    assert_eq!(read(gitlab(), lab), AccessLevel::Maintain);
    let unset = r#"{"permissions": {"project_access": null, "group_access": null}}"#;
    assert_eq!(read(gitlab(), unset), AccessLevel::None);
    let refused = answered(github().own_access(), 200, r#"{"permissions": []}"#);
    assert_eq!(refused.unwrap_err().reason(), Kind::Malformed);
}

#[test]
fn an_account_s_id_is_read_by_its_login() {
    let gitlab = Api::gitlab();
    assert_eq!(
        url(gitlab.user_id("Some.One").unwrap()),
        "https://gitlab.com/api/v4/users?username=Some.One"
    );
    assert_eq!(
        url(Api::github().user_id("octocat").unwrap()),
        "https://api.github.com/users/octocat"
    );
    let found = answered(
        gitlab.user_id("a").unwrap(),
        200,
        r#"[{"id": 7, "username": "A"}]"#,
    );
    assert_eq!(found.unwrap(), Some(7));
    assert_eq!(
        answered(gitlab.user_id("a").unwrap(), 200, "[]").unwrap(),
        None
    );
    let hub = answered(Api::github().user_id("a").unwrap(), 200, r#"{"id": 9}"#);
    assert_eq!(hub.unwrap(), Some(9));
    for refused in ["", "..", "a/b", "a b"] {
        assert_eq!(gitlab.user_id(refused).unwrap_err().reason(), Kind::BadName);
    }
}

#[test]
fn a_gitlab_token_reads_its_scopes_and_the_day_it_expires() {
    let api = Api::gitlab();
    assert_eq!(
        first(api.token_self().unwrap()).url.expose().as_str(),
        "https://gitlab.com/api/v4/personal_access_tokens/self"
    );
    let read = answered(
        api.token_self().unwrap(),
        200,
        r#"{"id": 4, "name": "ci", "revoked": false, "scopes": ["api", "read_repository"],
            "active": true, "expires_at": "2027-01-31"}"#,
    );
    let read = read.unwrap().unwrap();
    assert_eq!(read.name(), "ci");
    assert_eq!(read.scopes(), ["api", "read_repository"]);
    assert_eq!(read.expires(), Some(jiff::civil::date(2027, 1, 31)));
    assert_eq!((read.active(), read.user_id()), (Some(true), None));
    assert_eq!(read.granular_scopes(), [] as [GranularScope; 0]);
    let lasting = answered(
        api.token_self().unwrap(),
        200,
        r#"{"name": "ci", "scopes": [], "expires_at": null}"#,
    );
    assert_eq!(lasting.unwrap().unwrap().expires(), None);
    assert_eq!(
        answered(api.token_self().unwrap(), 404, "{}").unwrap(),
        None
    );
    for refused in [
        r#"{"name": "ci", "scopes": [], "expires_at": "soon"}"#,
        r#"{"name": "ci", "scopes": [], "expires_at": "2027-01-31T00:00:00Z"}"#,
        r#"{"name": "ci", "scopes": [], "expires_at": "2027-02-30"}"#,
        r#"{"name": "ci", "expires_at": null}"#,
    ] {
        let error = answered(api.token_self().unwrap(), 200, refused).unwrap_err();
        assert_eq!(error.reason(), Kind::Malformed, "{refused}");
    }
    for other in [Api::github(), Api::codeberg()] {
        assert_eq!(other.token_self().unwrap_err().reason(), Kind::Unsupported);
    }
}

#[test]
fn a_gitlab_token_reads_whose_it_is_and_what_its_granular_scopes_reach() {
    let read = |body: &str| answered(Api::gitlab().token_self().unwrap(), 200, body);
    let found = read(
        r#"{"name": "ci", "user_id": 7, "active": false, "scopes": ["granular"], "granular_scopes": [
            {"access": "selected_memberships", "permissions": ["read_job"], "project_id": 6, "group_id": null},
            {"access": "selected_memberships", "permissions": [], "project_id": null, "group_id": 5},
            {"access": "user", "permissions": ["read_user"]}
        ]}"#,
    )
    .unwrap()
    .unwrap();
    assert_eq!((found.user_id(), found.active()), (Some(7), Some(false)));
    let [project, group, user] = found.granular_scopes() else {
        panic!("three scopes");
    };
    assert_eq!(project.access(), "selected_memberships");
    assert_eq!(project.permissions(), ["read_job"]);
    assert_eq!((project.project(), project.group()), (Some(6), None));
    assert_eq!((group.project(), group.group()), (None, Some(5)));
    assert_eq!(user.access(), "user");
    assert_eq!((user.project(), user.group()), (None, None));
    let unsaid = read(r#"{"name": "ci", "scopes": [], "granular_scopes": null}"#)
        .unwrap()
        .unwrap();
    assert_eq!((unsaid.active(), unsaid.user_id()), (None, None));
    assert_eq!(unsaid.granular_scopes(), [] as [GranularScope; 0]);
    for refused in [
        r#"{"name": "ci", "scopes": [], "user_id": -1}"#,
        r#"{"name": "ci", "scopes": [], "active": "yes"}"#,
        r#"{"name": "ci", "scopes": [], "granular_scopes": [{"permissions": []}]}"#,
        r#"{"name": "ci", "scopes": [], "granular_scopes": [{"access": "user"}]}"#,
    ] {
        assert_eq!(
            read(refused).unwrap_err().reason(),
            Kind::Malformed,
            "{refused}"
        );
    }
}
