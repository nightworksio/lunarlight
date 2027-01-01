use serde_json::json;

use super::*;
use crate::api::Api;
use crate::testing::{answered, first, shown};

fn repository(api: &Api) -> Repository {
    api.repository("a/b").unwrap()
}

fn secret() -> Secret<String> {
    Secret::new("s3cret".to_owned())
}

#[test]
fn hooks_are_listed_below_a_repository_or_an_organization() {
    let url = |list: List<Hook>| first(list).url.expose().to_string();
    assert_eq!(
        url(repository(&Api::github()).hooks()),
        "https://api.github.com/repos/a/b/hooks?per_page=100"
    );
    assert_eq!(
        url(repository(&Api::codeberg()).hooks()),
        "https://codeberg.org/api/v1/repos/a/b/hooks?limit=50"
    );
    assert_eq!(
        url(Api::gitlab().organization("g/s").unwrap().hooks().unwrap()),
        "https://gitlab.com/api/v4/groups/g%2Fs/hooks?per_page=100"
    );
    assert_eq!(
        url(Api::github().organization("acme").unwrap().hooks().unwrap()),
        "https://api.github.com/orgs/acme/hooks?per_page=100"
    );
    let integrations = repository(&Api::gitlab()).integrations().unwrap();
    assert_eq!(
        first(integrations).url.expose().as_str(),
        "https://gitlab.com/api/v4/projects/a%2Fb/integrations?per_page=100"
    );
    for api in [Api::github(), Api::gitlab(), Api::codeberg()] {
        let user = api.user("u").unwrap().hooks().unwrap_err();
        assert_eq!(user.reason(), Kind::Unsupported);
    }
    for api in [Api::github(), Api::codeberg()] {
        let error = repository(&api).integrations().unwrap_err();
        assert_eq!(error.reason(), Kind::Unsupported);
    }
}

#[test]
fn a_hook_is_read_with_where_it_delivers_held_as_a_secret() {
    let hub = r#"[{"type": "Repository", "id": 1, "name": "web", "active": true,
        "events": ["push", "release"], "config": {"url": "https://example.com/hook", "content_type": "json"},
        "url": "https://api.github.com/repos/a/b/hooks/1"}]"#;
    let (read, listed) = hooks(Forge::GitHub, hub.as_bytes()).unwrap();
    assert_eq!(listed, 1);
    let one = &read[0];
    assert_eq!(one.id(), 1);
    assert_eq!(
        one.url().map(|url| url.expose().as_str()),
        Some("https://example.com/hook")
    );
    assert_eq!(one.events(), ["push", "release"]);
    assert_eq!(one.active(), Some(true));
    assert!(!format!("{one:?}").contains("example.com"));
    let lab = r#"[{"id": 2, "url": "https://example.com/{token}", "push_events": false,
        "tag_push_events": true, "releases_events": true, "note_events": null,
        "alert_status": "temporarily_disabled", "enable_ssl_verification": true}]"#;
    let (read, _) = hooks(Forge::GitLab, lab.as_bytes()).unwrap();
    assert_eq!(read[0].events(), ["releases_events", "tag_push_events"]);
    assert_eq!(read[0].active(), Some(false));
    let (read, _) = hooks(
        Forge::GitLab,
        br#"[{"id": 3, "alert_status": "executable"}]"#,
    )
    .unwrap();
    assert_eq!((read[0].active(), read[0].url()), (Some(true), None));
    let (read, _) = hooks(Forge::GitLab, br#"[{"id": 3}]"#).unwrap();
    assert_eq!(read[0].active(), None);
    for (forge, refused) in [
        (Forge::GitLab, r#"[{"url": "x"}]"#),
        (Forge::GitLab, r#"[{"id": 1, "push_events": "yes"}]"#),
        (Forge::GitLab, "[1]"),
        (Forge::GitHub, r#"[{"id": "1"}]"#),
        (Forge::Forgejo, r#"{"id": 1}"#),
    ] {
        let error = hooks(forge, refused.as_bytes()).unwrap_err();
        assert_eq!(error.reason(), Kind::Malformed, "{refused}");
    }
}

#[test]
fn a_gitlab_hook_names_the_parts_of_its_url_it_masks() {
    let body = br#"[
        {"id": 1, "url": "https://x.example/{a}/{b}", "url_variables": [{"key": "a"}, {"key": "b"}]},
        {"id": 2, "url": "https://x.example/hook", "url_variables": []},
        {"id": 3, "url": "https://x.example/hook"}]"#;
    let (read, _) = hooks(Forge::GitLab, body).unwrap();
    assert_eq!(read[0].masked(), ["a", "b"]);
    assert_eq!(read[1].masked(), Vec::<String>::new());
    assert_eq!(read[2].masked(), Vec::<String>::new());
    assert_eq!((read[0].kind(), read[0].matrix()), (None, None));
    let unnamed = br#"[{"id": 1, "url_variables": [{"value": "x"}]}]"#;
    let error = hooks(Forge::GitLab, unnamed).unwrap_err();
    assert_eq!(error.reason(), Kind::Malformed);
}

#[test]
fn a_forgejo_hook_says_its_kind_its_address_and_its_matrix_room() {
    let one = |forge, body: &str| hooks(forge, format!("[{body}]").as_bytes());
    let read = |forge, body: &str| one(forge, body).unwrap().0.remove(0);
    let matrix = read(
        Forge::Forgejo,
        r#"{"id": 5, "type": "matrix", "url": "https://m.example/_matrix/x",
            "authorization_header": "Bearer fake", "metadata": {"message_type": 1,
            "homeserver_url": "https://m.example", "room_id": "!a:m.example"}}"#,
    );
    assert_eq!(matrix.kind(), Some("matrix"));
    let url = matrix.url().map(|url| url.expose().as_str());
    assert_eq!(url, Some("https://m.example/_matrix/x"));
    let room = matrix.matrix().unwrap();
    assert_eq!(room.homeserver(), "https://m.example");
    assert_eq!(room.room(), "!a:m.example");
    assert!(!format!("{matrix:?}").contains("Bearer"));
    for metadata in [
        "null",
        r#"{"homeserver_url": "https://m.example", "room_id": ""}"#,
        r#"{"homeserver_url": "", "room_id": "!a:m.example"}"#,
    ] {
        let body = format!(r#"{{"id": 5, "type": "matrix", "metadata": {metadata}}}"#);
        assert_eq!(read(Forge::Forgejo, &body).matrix(), None, "{metadata}");
    }
    let refused = one(
        Forge::Forgejo,
        r#"{"id": 5, "type": "matrix", "metadata": 1}"#,
    );
    assert_eq!(refused.unwrap_err().reason(), Kind::Malformed);
    // Another kind's metadata is its own, whatever it is.
    let slack = read(
        Forge::Forgejo,
        r#"{"id": 6, "type": "slack", "metadata": 1, "url": "https://b.example",
            "config": {"url": "https://a.example"}}"#,
    );
    assert_eq!((slack.kind(), slack.matrix()), (Some("slack"), None));
    let url = slack.url().map(|url| url.expose().as_str());
    assert_eq!(url, Some("https://a.example"));
    // GitHub's `url` is the hook's own in its API, and no address.
    let hub = read(
        Forge::GitHub,
        r#"{"id": 1, "type": "Repository", "url": "https://api.github.com/x", "config": {}}"#,
    );
    assert_eq!((hub.url(), hub.kind()), (None, None));
}

#[test]
fn an_integration_is_read_by_its_slug() {
    let body = r#"[{"id": 9, "title": "Slack notifications", "slug": "slack", "active": true,
        "push_events": true, "pipeline_events": false},
        {"title": "Jira", "slug": "jira", "active": false}]"#;
    let (read, listed) = integrations(Forge::GitLab, body.as_bytes()).unwrap();
    assert_eq!(listed, 2);
    assert_eq!(
        (read[0].id(), read[0].slug(), read[0].title()),
        (Some(9), "slack", "Slack notifications")
    );
    assert!(read[0].active());
    assert_eq!(read[0].events(), ["push_events"]);
    assert_eq!((read[1].id(), read[1].active()), (None, false));
    let refused = integrations(Forge::GitLab, br#"[{"slug": "x"}]"#).unwrap_err();
    assert_eq!(refused.reason(), Kind::Malformed);
}

#[test]
fn a_github_hook_s_configuration_is_read_by_its_id() {
    let github = repository(&Api::github());
    assert_eq!(
        first(github.hook_config(7).unwrap()).url.expose().as_str(),
        "https://api.github.com/repos/a/b/hooks/7/config"
    );
    let read = answered(
        github.hook_config(7).unwrap(),
        200,
        r#"{"content_type": "json", "insecure_ssl": "0", "url": "https://example.com/x", "secret": "********"}"#,
    );
    let read = read.unwrap().unwrap();
    assert_eq!(read.content_type(), Some("json"));
    assert_eq!(
        read.url().map(|url| url.expose().as_str()),
        Some("https://example.com/x")
    );
    assert!(!format!("{read:?}").contains("example.com"));
    assert_eq!(
        answered(github.hook_config(7).unwrap(), 404, "{}").unwrap(),
        None
    );
    for api in [Api::gitlab(), Api::codeberg()] {
        let error = repository(&api).hook_config(7).unwrap_err();
        assert_eq!(error.reason(), Kind::Unsupported);
    }
    let past = github.hook_config(crate::MOST_NUMBER + 1).unwrap_err();
    assert_eq!(past.reason(), Kind::BadName);
}

#[test]
fn a_hook_is_made_as_each_forge_takes_one_its_secret_sealed() {
    let new = NewHook::new(
        "https://example.com/hook",
        secret(),
        &[HookEvent::Release, HookEvent::Tag, HookEvent::Push],
    );
    let request = first(repository(&Api::github()).create_hook(&new).unwrap());
    assert!(request.sealed);
    assert_eq!(
        shown(&request),
        (
            "https://api.github.com/repos/a/b/hooks".to_owned(),
            json!({
                "name": "web", "active": true, "events": ["push", "release"],
                "config": {"url": "https://example.com/hook", "content_type": "json", "secret": "s3cret"},
            })
        )
    );
    let request = first(repository(&Api::codeberg()).create_hook(&new).unwrap());
    assert_eq!(shown(&request).1["type"], json!("gitea"));
    let request = first(repository(&Api::gitlab()).create_hook(&new).unwrap());
    assert_eq!(
        shown(&request).1,
        json!({
            "url": "https://example.com/hook", "token": "s3cret", "push_events": true,
            "tag_push_events": true, "releases_events": true, "pipeline_events": false,
            "vulnerability_events": false, "merge_requests_events": false,
            "issues_events": false, "confidential_issues_events": false,
            "milestone_events": false, "deployment_events": false,
        })
    );
    let shown_new = format!("{new:?}");
    assert!(!shown_new.contains("s3cret") && !shown_new.contains("example.com"));
    assert_eq!(new.url(), "https://example.com/hook");
    assert_eq!(new.secret().expose(), "s3cret");
    assert_eq!(new.events().len(), 3);
}

#[test]
fn every_event_is_sent_as_each_forge_names_it() {
    let names: Vec<&str> = HookEvent::ALL.iter().map(|event| event.name()).collect();
    assert_eq!(
        names,
        [
            "push",
            "tag",
            "release",
            "pipeline",
            "vulnerability",
            "merge_request",
            "issue",
            "confidential_issue",
            "milestone",
            "deployment"
        ]
    );
    let every = NewHook::new("https://example.com", secret(), &HookEvent::ALL);
    let github = repository(&Api::github());
    assert_eq!(
        github.create_hook(&every).unwrap_err().reason(),
        Kind::Unsupported
    );
    let without = [
        HookEvent::Pipeline,
        HookEvent::Vulnerability,
        HookEvent::Deployment,
        HookEvent::Milestone,
        HookEvent::MergeRequest,
        HookEvent::Issue,
    ];
    let request = first(
        github
            .create_hook(&NewHook::new("https://example.com", secret(), &without))
            .unwrap(),
    );
    assert_eq!(
        shown(&request).1["events"],
        json!([
            "workflow_run",
            "code_scanning_alert",
            "dependabot_alert",
            "secret_scanning_alert",
            "pull_request",
            "issues",
            "milestone",
            "deployment",
            "deployment_status"
        ])
    );
    let forgejo = repository(&Api::codeberg());
    for unsupported in [
        HookEvent::Pipeline,
        HookEvent::Vulnerability,
        HookEvent::ConfidentialIssue,
        HookEvent::Milestone,
        HookEvent::Deployment,
    ] {
        let new = NewHook::new("https://example.com", secret(), &[unsupported]);
        assert_eq!(
            forgejo.create_hook(&new).unwrap_err().reason(),
            Kind::Unsupported
        );
    }
    for empty in [
        NewHook::new("", secret(), &[HookEvent::Push]),
        NewHook::new(
            "https://example.com",
            Secret::new(String::new()),
            &[HookEvent::Push],
        ),
        NewHook::new("https://example.com", secret(), &[]),
    ] {
        let error = repository(&Api::gitlab()).create_hook(&empty).unwrap_err();
        assert_eq!(error.reason(), Kind::Empty);
    }
}

#[test]
fn a_hook_made_is_read_from_the_forge_s_answer() {
    let new = NewHook::new("https://example.com", secret(), &[HookEvent::Push]);
    let made = answered(
        repository(&Api::gitlab()).create_hook(&new).unwrap(),
        201,
        r#"{"id": 5, "url": "https://example.com", "push_events": true}"#,
    );
    assert_eq!(made.unwrap().events(), ["push_events"]);
    let made = answered(
        repository(&Api::github()).create_hook(&new).unwrap(),
        201,
        r#"{"id": 6, "active": true, "events": ["push"], "config": {"url": "https://example.com"}}"#,
    );
    assert_eq!(made.unwrap().id(), 6);
}

#[test]
fn a_new_hook_shows_its_events_and_neither_its_secret_nor_where_it_delivers() {
    let new = NewHook::new("https://example.com", secret(), &[HookEvent::Push]);
    assert_eq!(
        format!("{new:?}"),
        "NewHook { url: 19, secret: [REDACTED], events: [Push] }"
    );
}

/// The hook's secret is in the body, which is bytes: bound to hosts, it
/// holds the request by its name and hosts, kept beside the body.
#[test]
fn a_hook_s_secret_bound_to_hosts_holds_the_request_that_makes_the_hook() {
    let events = [HookEvent::Push];
    let secret: Secret<String> = Secret::named("HOOK_SECRET", "s3cret");
    let bound = secret.clone().only_to(["api.github.com"]).unwrap();
    let new = NewHook::new("https://example.com/hook", bound, &events);
    let request = first(repository(&Api::github()).create_hook(&new).unwrap());
    let names: Vec<_> = request
        .carries
        .iter()
        .map(lunarlight_secret::Carried::name)
        .collect();
    assert_eq!(names, [Some("HOOK_SECRET")]);
    assert_eq!(request.misdirected(), None);
    // Sent to another forge than it is bound to, it is not sent.
    let request = first(repository(&Api::gitlab()).create_hook(&new).unwrap());
    let refused = request.misdirected().unwrap();
    assert_eq!(refused.secret(), Some("HOOK_SECRET"));
    assert_eq!(refused.host(), Some("gitlab.com"));
    assert!(request.unsendable().is_some());
    // A secret bound to nothing holds the request to nothing.
    let free = NewHook::new("https://example.com/hook", secret, &events);
    let request = first(repository(&Api::gitlab()).create_hook(&free).unwrap());
    assert_eq!(request.carries, Vec::<lunarlight_secret::Carried>::new());
}
