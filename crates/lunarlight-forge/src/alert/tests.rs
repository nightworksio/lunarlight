use lunarlight_http::{Flow, Step};
use lunarlight_testkit::exchange::response;
use serde_json::{Value, json};

use super::*;
use crate::api::{Api, Limits};
use crate::testing::{asked, first, only, shown, split};

const CODE_ALERT: &str = r#"{
  "number": 4, "state": "dismissed", "html_url": "https://github.com/a/b/security/code-scanning/4",
  "created_at": "2026-01-01T00:00:00Z", "updated_at": "2026-01-03T00:00:00Z",
  "dismissed_at": "2026-01-02T00:00:00Z", "fixed_at": null,
  "rule": {"id": "js/xss", "severity": "error", "security_severity_level": "high", "description": "Cross-site scripting"},
  "most_recent_instance": {"ref": "refs/heads/main", "location": {"path": "src/app.js", "start_line": 3}}
}"#;

const DEPENDABOT_ALERT: &str = r#"{
  "number": 2, "state": "auto_dismissed", "html_url": "https://github.com/a/b/security/dependabot/2",
  "created_at": "2026-01-01T00:00:00Z", "auto_dismissed_at": "2026-01-04T00:00:00Z",
  "dependency": {"package": {"ecosystem": "npm", "name": "lodash"}, "manifest_path": "package-lock.json", "scope": "runtime"},
  "security_advisory": {"ghsa_id": "GHSA-xxxx-yyyy-zzzz", "summary": "Prototype pollution", "severity": "moderate"}
}"#;

const SECRET_ALERT: &str = r#"{
  "number": 9, "state": "resolved", "resolution": "revoked",
  "html_url": "https://github.com/a/b/security/secret-scanning/9",
  "created_at": "2026-01-01T00:00:00Z", "resolved_at": "2026-01-05T00:00:00Z",
  "secret_type": "github_personal_access_token",
  "secret_type_display_name": "GitHub Personal Access Token",
  "secret": "ghp_never_read_never_shown"
}"#;

fn read(tool: AlertTool, body: &str) -> Alert {
    only(page(tool, format!("[{body}]").as_bytes()))
}

#[test]
fn an_alert_is_weighed_by_its_number_and_when_it_last_changed_or_was_raised() {
    let body = format!("[{CODE_ALERT},{DEPENDABOT_ALERT}]");
    let (alerts, listed, stamps) = split(page(AlertTool::CodeScanning, body.as_bytes()).unwrap());
    assert_eq!((alerts.len(), listed), (2, 2));
    assert_eq!(
        stamps,
        [
            ("4".to_owned(), Some("2026-01-03T00:00:00Z".to_owned())),
            ("2".to_owned(), Some("2026-01-01T00:00:00Z".to_owned())),
        ]
    );
}

#[test]
fn each_github_alert_is_read_as_its_tool_describes_it() {
    let alert = read(AlertTool::CodeScanning, CODE_ALERT);
    assert_eq!((alert.tool(), alert.number()), (AlertTool::CodeScanning, 4));
    assert_eq!(
        (alert.state(), alert.said()),
        (AlertState::Dismissed, "dismissed")
    );
    assert_eq!(alert.severity(), Some(Severity::High));
    assert_eq!(
        (alert.rule(), alert.summary()),
        (Some("js/xss"), Some("Cross-site scripting"))
    );
    assert_eq!((alert.package(), alert.ecosystem()), (None, None));
    assert_eq!(
        (alert.path(), alert.resolution()),
        (Some("src/app.js"), None)
    );
    assert_eq!(
        alert.url(),
        "https://github.com/a/b/security/code-scanning/4"
    );
    assert_eq!(alert.created().to_string(), "2026-01-01T00:00:00Z");
    assert_eq!(
        alert.updated().map(|at| at.to_string()).as_deref(),
        Some("2026-01-03T00:00:00Z")
    );
    assert_eq!(
        alert.closed().map(|at| at.to_string()).as_deref(),
        Some("2026-01-02T00:00:00Z")
    );
    let unsecured = CODE_ALERT.replace(r#""security_severity_level": "high", "#, "");
    assert_eq!(
        read(AlertTool::CodeScanning, &unsecured).severity(),
        Some(Severity::Error)
    );
    let ruleless =
        r#"{"number": 1, "state": "open", "html_url": "u", "created_at": "2026-01-01T00:00:00Z"}"#;
    let alert = read(AlertTool::CodeScanning, ruleless);
    assert_eq!(
        (alert.rule(), alert.severity(), alert.path()),
        (None, None, None)
    );
    assert_eq!(
        (alert.state(), alert.closed(), alert.updated()),
        (AlertState::Open, None, None)
    );
    let alert = read(AlertTool::DependencyScanning, DEPENDABOT_ALERT);
    assert_eq!(
        (alert.state(), alert.severity()),
        (AlertState::Dismissed, Some(Severity::Medium))
    );
    assert_eq!(alert.rule(), Some("GHSA-xxxx-yyyy-zzzz"));
    assert_eq!(alert.summary(), Some("Prototype pollution"));
    assert_eq!(
        (alert.package(), alert.ecosystem()),
        (Some("lodash"), Some("npm"))
    );
    assert_eq!(alert.path(), Some("package-lock.json"));
    assert_eq!(
        alert.closed().map(|at| at.to_string()).as_deref(),
        Some("2026-01-04T00:00:00Z")
    );
    let unpackaged = r#"{"number": 1, "state": "fixed", "html_url": "u", "created_at": "2026-01-01T00:00:00Z", "dependency": {"manifest_path": "Cargo.lock"}}"#;
    let alert = read(AlertTool::DependencyScanning, unpackaged);
    assert_eq!(
        (alert.state(), alert.package(), alert.path()),
        (AlertState::Fixed, None, Some("Cargo.lock"))
    );
    assert_eq!((alert.rule(), alert.summary()), (None, None));
    let alert = read(AlertTool::SecretScanning, SECRET_ALERT);
    assert_eq!(
        (alert.state(), alert.resolution()),
        (AlertState::Fixed, Some("revoked"))
    );
    assert_eq!(alert.rule(), Some("github_personal_access_token"));
    assert_eq!(alert.summary(), Some("GitHub Personal Access Token"));
    assert_eq!(alert.severity(), None);
    assert!(!format!("{alert:?}").contains("ghp_never_read"));
    let wrong = SECRET_ALERT.replace("revoked", "false_positive");
    assert_eq!(
        read(AlertTool::SecretScanning, &wrong).state(),
        AlertState::Dismissed
    );
    let unresolved = SECRET_ALERT.replace(r#""resolution": "revoked","#, "");
    assert_eq!(
        read(AlertTool::SecretScanning, &unresolved).state(),
        AlertState::Dismissed
    );
    let strange = SECRET_ALERT.replace("\"resolved\"", "\"archived\"");
    assert_eq!(
        read(AlertTool::SecretScanning, &strange).state(),
        AlertState::Other
    );
    assert_eq!(read(AlertTool::SecretScanning, &strange).said(), "archived");
}

#[test]
fn every_severity_is_read_in_any_case() {
    for severity in Severity::ALL {
        assert_eq!(Severity::named(severity.name()), Some(severity));
        assert_eq!(
            Severity::named(&severity.name().to_uppercase()),
            Some(severity)
        );
    }
    assert_eq!(Severity::named("moderate"), Some(Severity::Medium));
    assert_eq!(Severity::named("Moderate"), Some(Severity::Medium));
    assert_eq!(Severity::named("severe"), None);
    let names = |names: &[&str]| names.join(" ");
    let severities: Vec<&str> = Severity::ALL
        .iter()
        .map(|severity| severity.name())
        .collect();
    assert_eq!(
        names(&severities),
        "critical high medium low info unknown error warning note"
    );
    let tools: Vec<&str> = AlertTool::ALL.iter().map(|tool| tool.name()).collect();
    assert_eq!(
        names(&tools),
        "code_scanning dependency_scanning secret_scanning container_scanning dast fuzzing other"
    );
    let states: Vec<&str> = AlertState::ALL.iter().map(|state| state.name()).collect();
    assert_eq!(names(&states), "open fixed dismissed other");
}

#[test]
fn a_github_alert_that_is_not_as_described_is_refused() {
    let stateless = CODE_ALERT.replace("\"state\":", "\"was\":");
    assert_ne!(stateless, CODE_ALERT);
    for body in [
        // Its webhook alone may leave it out.
        stateless,
        CODE_ALERT.replace("\"number\": 4,", ""),
        CODE_ALERT.replace("2026-01-01T00:00:00Z", "then"),
        CODE_ALERT.replace("2026-01-02T00:00:00Z", "then"),
        CODE_ALERT.replace("2026-01-03T00:00:00Z", "then"),
        CODE_ALERT.replace(
            r#""html_url": "https://github.com/a/b/security/code-scanning/4","#,
            "",
        ),
    ] {
        let refused = page(AlertTool::CodeScanning, format!("[{body}]").as_bytes()).unwrap_err();
        assert_eq!(refused.reason(), Kind::Malformed, "{body}");
    }
}

#[test]
fn github_lists_one_tool_s_alerts_at_a_time() {
    let github = Api::github().repository("a/b").unwrap();
    let url = |alerts: List<Alert>| shown(&first(alerts)).0;
    assert_eq!(
        url(github
            .alerts(Some(AlertTool::CodeScanning), Which::Open)
            .unwrap()),
        "https://api.github.com/repos/a/b/code-scanning/alerts?per_page=100&state=open"
    );
    assert_eq!(
        url(github
            .alerts(Some(AlertTool::DependencyScanning), Which::All)
            .unwrap()),
        "https://api.github.com/repos/a/b/dependabot/alerts?per_page=100"
    );
    assert_eq!(
        url(github
            .alerts(Some(AlertTool::SecretScanning), Which::All)
            .unwrap()),
        "https://api.github.com/repos/a/b/secret-scanning/alerts?per_page=100&hide_secret=true"
    );
    for (tool, body) in [
        (AlertTool::CodeScanning, CODE_ALERT),
        (AlertTool::DependencyScanning, DEPENDABOT_ALERT),
        (AlertTool::SecretScanning, SECRET_ALERT),
    ] {
        let (_, found) = asked(
            github.alerts(Some(tool), Which::All).unwrap(),
            &[(200, &format!("[{body}]"))],
        );
        assert_eq!(found.unwrap().unwrap().items()[0].tool(), tool);
    }
    let (_, found) = asked(
        github
            .alerts(Some(AlertTool::CodeScanning), Which::All)
            .unwrap(),
        &[(404, "{}")],
    );
    assert_eq!(found.unwrap(), None);
    for unlisted in [
        None,
        Some(AlertTool::Dast),
        Some(AlertTool::ContainerScanning),
        Some(AlertTool::Fuzzing),
        Some(AlertTool::Other),
    ] {
        assert_eq!(
            github.alerts(unlisted, Which::All).unwrap_err().reason(),
            Kind::Unsupported
        );
    }
    let forgejo = Api::codeberg().repository("a/b").unwrap();
    let raised = forgejo.alerts(Some(AlertTool::CodeScanning), Which::All);
    assert_eq!(raised.unwrap_err().reason(), Kind::Unsupported);
}

fn vulnerability(id: &str, state: &str, report: &str) -> Value {
    json!({
        "id": id, "title": "Prototype pollution in lodash", "state": state,
        "severity": "HIGH", "reportType": report,
        "detectedAt": "2026-01-01T00:00:00Z", "resolvedAt": null, "dismissedAt": null,
        "updatedAt": "2026-01-02T00:00:00Z",
        "webUrl": "https://gitlab.com/g/p/-/security/vulnerabilities/31",
        "primaryIdentifier": {"name": "CVE-2026-0001"},
        "location": {"file": "package-lock.json", "dependency": {"package": {"name": "lodash"}, "version": "4.0.0"}}
    })
}

fn vulnerabilities(nodes: &[Value], next: Option<&str>) -> String {
    json!({"data": {"project": {"vulnerabilities": {
        "nodes": nodes,
        "pageInfo": {"hasNextPage": next.is_some(), "endCursor": next}
    }}}})
    .to_string()
}

#[test]
fn gitlab_lists_its_vulnerabilities_through_its_graphql_api() {
    let gitlab = Api::gitlab().repository("g/p").unwrap();
    let request = first(
        gitlab
            .alerts(Some(AlertTool::DependencyScanning), Which::Open)
            .unwrap(),
    );
    let (url, body) = shown(&request);
    assert_eq!(
        (request.method.as_str(), url.as_str()),
        ("POST", "https://gitlab.com/api/graphql")
    );
    assert_eq!(body["query"], gitlab::QUERY);
    assert_eq!(
        body["variables"],
        json!({"path": "g/p", "first": 100, "after": null, "state": ["DETECTED", "CONFIRMED"], "reportType": ["DEPENDENCY_SCANNING"]})
    );
    let every = shown(&first(gitlab.alerts(None, Which::All).unwrap())).1;
    assert_eq!(
        every["variables"],
        json!({"path": "g/p", "first": 100, "after": null, "state": null, "reportType": null})
    );
    let first_page = vulnerabilities(
        &[vulnerability(
            "gid://gitlab/Vulnerability/31",
            "DETECTED",
            "DEPENDENCY_SCANNING",
        )],
        Some("Mw"),
    );
    let last_page = vulnerabilities(
        &[vulnerability(
            "gid://gitlab/Vulnerability/30",
            "RESOLVED",
            "SAST",
        )],
        None,
    );
    let mut flow = gitlab.alerts(None, Which::All).unwrap();
    flow.start();
    let Step::Send(next) = flow.answer(response(200, &[], &first_page)).unwrap() else {
        panic!("the next page is not asked for");
    };
    assert_eq!(shown(&next).1["variables"]["after"], "Mw");
    let Step::Done(Some(found)) = flow.answer(response(200, &[], &last_page)).unwrap() else {
        panic!("the listing does not end");
    };
    assert!(found.whole());
    let [open, fixed] = found.items() else {
        panic!("two are not found");
    };
    assert_eq!(
        (open.tool(), open.number(), open.state()),
        (AlertTool::DependencyScanning, 31, AlertState::Open)
    );
    assert_eq!(
        (open.said(), open.severity()),
        ("DETECTED", Some(Severity::High))
    );
    assert_eq!(
        (open.rule(), open.summary()),
        (Some("CVE-2026-0001"), Some("Prototype pollution in lodash"))
    );
    assert_eq!(
        (open.package(), open.path()),
        (Some("lodash"), Some("package-lock.json"))
    );
    assert_eq!(
        (open.ecosystem(), open.resolution(), open.closed()),
        (None, None, None)
    );
    assert_eq!(
        open.url(),
        "https://gitlab.com/g/p/-/security/vulnerabilities/31"
    );
    assert_eq!(open.created().to_string(), "2026-01-01T00:00:00Z");
    assert_eq!(
        (fixed.tool(), fixed.state()),
        (AlertTool::CodeScanning, AlertState::Fixed)
    );
    assert!(shown(&flow.start()).1["variables"]["after"].is_null());
}

#[test]
fn each_of_gitlab_s_states_reports_and_locations_is_read() {
    for (state, read) in [
        ("DETECTED", AlertState::Open),
        ("CONFIRMED", AlertState::Open),
        ("RESOLVED", AlertState::Fixed),
        ("DISMISSED", AlertState::Dismissed),
        ("ARCHIVED", AlertState::Other),
    ] {
        let node = vulnerability("gid://gitlab/Vulnerability/1", state, "SAST");
        let alert: gitlab::Node = serde_json::from_value(node).unwrap();
        assert_eq!(alert.read().unwrap().state(), read, "{state}");
    }
    for tool in AlertTool::ALL {
        for report in tool.report_types() {
            assert_eq!(AlertTool::reported(report), tool, "{report}");
        }
    }
    assert_eq!(AlertTool::reported("NEW_SCANNER"), AlertTool::Other);
    let mut node = vulnerability(
        "gid://gitlab/Vulnerability/1",
        "DISMISSED",
        "CONTAINER_SCANNING",
    );
    node["location"] =
        json!({"image": "registry.example/app:1", "dependency": {"package": {"name": "openssl"}}});
    node["dismissedAt"] = json!("2026-01-03T00:00:00Z");
    node["reportType"] = Value::Null;
    node["severity"] = Value::Null;
    let alert = serde_json::from_value::<gitlab::Node>(node)
        .unwrap()
        .read()
        .unwrap();
    assert_eq!((alert.tool(), alert.severity()), (AlertTool::Other, None));
    assert_eq!(
        (alert.path(), alert.package()),
        (Some("registry.example/app:1"), Some("openssl"))
    );
    assert_eq!(
        alert.closed().map(|at| at.to_string()).as_deref(),
        Some("2026-01-03T00:00:00Z")
    );
    let mut node = vulnerability("gid://gitlab/Vulnerability/1", "RESOLVED", "DAST");
    node["location"] = json!({"path": "/login?next=x"});
    node["resolvedAt"] = json!("2026-01-04T00:00:00Z");
    node["primaryIdentifier"] = Value::Null;
    let alert = serde_json::from_value::<gitlab::Node>(node)
        .unwrap()
        .read()
        .unwrap();
    assert_eq!(
        (alert.path(), alert.package(), alert.rule()),
        (Some("/login?next=x"), None, None)
    );
    let mut node = vulnerability("gid://gitlab/Vulnerability/1", "DETECTED", "GENERIC");
    node["location"] = Value::Null;
    let alert = serde_json::from_value::<gitlab::Node>(node)
        .unwrap()
        .read()
        .unwrap();
    assert_eq!((alert.path(), alert.package()), (None, None));
}

#[test]
fn a_gitlab_vulnerability_that_is_not_as_described_is_refused() {
    let refused = |node: Value| {
        let body = vulnerabilities(&[node], None);
        let (_, found) = asked(
            Api::gitlab()
                .repository("g/p")
                .unwrap()
                .alerts(None, Which::All)
                .unwrap(),
            &[(200, &body)],
        );
        found.unwrap_err().reason()
    };
    for id in [
        "gid://gitlab/Vulnerability/",
        "gid://gitlab/Vulnerability/x1",
        "gid://gitlab/Vulnerability/+1",
        "gid://gitlab/Issue/1",
        "31",
        "gid://gitlab/Vulnerability/9007199254740992",
        "gid://gitlab/Vulnerability/99999999999999999999",
    ] {
        assert_eq!(
            refused(vulnerability(id, "DETECTED", "SAST")),
            Kind::Malformed,
            "{id}"
        );
    }
    let most = vulnerability(
        "gid://gitlab/Vulnerability/9007199254740991",
        "DETECTED",
        "SAST",
    );
    let alert = serde_json::from_value::<gitlab::Node>(most)
        .unwrap()
        .read()
        .unwrap();
    assert_eq!(alert.number(), crate::MOST_NUMBER);
    for (field, value) in [
        ("webUrl", Value::Null),
        ("detectedAt", json!("then")),
        ("updatedAt", json!("then")),
        ("resolvedAt", json!("then")),
    ] {
        let mut node = vulnerability("gid://gitlab/Vulnerability/1", "DETECTED", "SAST");
        node[field] = value;
        assert_eq!(refused(node), Kind::Malformed, "{field}");
    }
}

#[test]
fn gitlab_s_answer_ends_or_refuses_the_listing_as_it_says() {
    let gitlab = Api::gitlab().repository("g/p").unwrap();
    let listing = || gitlab.alerts(None, Which::All).unwrap();
    for nothing in [
        r#"{"data": {"project": null}}"#,
        r#"{"data": {"project": {"vulnerabilities": null}}}"#,
        r#"{"data": null}"#,
    ] {
        let (_, found) = asked(listing(), &[(200, nothing)]);
        assert_eq!(found.unwrap(), None, "{nothing}");
    }
    let errors =
        r#"{"data": null, "errors": [{"message": "Field 'vulnerabilities' doesn't exist"}]}"#;
    let (_, found) = asked(listing(), &[(200, errors)]);
    assert_eq!(found.unwrap_err().reason(), Kind::Declined);
    let cursorless = r#"{"data": {"project": {"vulnerabilities": {"nodes": [], "pageInfo": {"hasNextPage": true, "endCursor": null}}}}}"#;
    let (_, found) = asked(listing(), &[(200, cursorless)]);
    assert_eq!(found.unwrap_err().reason(), Kind::Malformed);
    let (_, found) = asked(listing(), &[(401, "{}")]);
    assert_eq!(found.unwrap_err().reason(), Kind::Unauthorized);
    let (_, found) = asked(listing(), &[(200, &vulnerabilities(&[], None))]);
    let found = found.unwrap().unwrap();
    assert!(found.items().is_empty() && found.whole());
}

#[test]
fn gitlab_s_listing_stops_at_its_limits() {
    let node = |n: u32| {
        vulnerability(
            &format!("gid://gitlab/Vulnerability/{n}"),
            "DETECTED",
            "SAST",
        )
    };
    let paged = Api::gitlab()
        .limits(Limits::default().pages(2))
        .repository("g/p")
        .unwrap();
    let (urls, found) = asked(
        paged.alerts(None, Which::All).unwrap(),
        &[
            (200, &vulnerabilities(&[node(1)], Some("a"))),
            (200, &vulnerabilities(&[node(2)], Some("b"))),
        ],
    );
    assert_eq!(urls.len(), 2);
    let found = found.unwrap().unwrap();
    assert_eq!((found.items().len(), found.whole()), (2, false));
    let counted = Api::gitlab()
        .limits(Limits::default().items(2))
        .repository("g/p")
        .unwrap();
    let (urls, found) = asked(
        counted.alerts(None, Which::All).unwrap(),
        &[(
            200,
            &vulnerabilities(&[node(1), node(2), node(3)], Some("a")),
        )],
    );
    assert_eq!(urls.len(), 1);
    let found = found.unwrap().unwrap();
    assert_eq!((found.items().len(), found.whole()), (2, false));
    let (_, found) = asked(
        counted.alerts(None, Which::All).unwrap(),
        &[(200, &vulnerabilities(&[node(1), node(2), node(3)], None))],
    );
    assert!(!found.unwrap().unwrap().whole());
    let (_, found) = asked(
        counted.alerts(None, Which::All).unwrap(),
        &[(200, &vulnerabilities(&[node(1), node(2)], None))],
    );
    assert!(found.unwrap().unwrap().whole());
}

#[test]
fn a_gitlab_project_named_by_its_number_is_not_asked() {
    let numbered = Api::gitlab().project(7).unwrap();
    assert_eq!(
        numbered.alerts(None, Which::All).unwrap_err().reason(),
        Kind::Unsupported
    );
}

#[test]
fn an_alert_names_its_repository_and_when_it_was_confirmed_where_the_forge_does() {
    let alert = read(AlertTool::CodeScanning, CODE_ALERT);
    assert_eq!((alert.repository(), alert.confirmed()), (None, None));
    let named = CODE_ALERT.replace(
        r#""number": 4,"#,
        r#""number": 4, "repository": {"id": 1, "full_name": "acme/app"},"#,
    );
    assert_eq!(
        read(AlertTool::CodeScanning, &named).repository(),
        Some("acme/app")
    );
    let mut node = vulnerability("gid://gitlab/Vulnerability/1", "CONFIRMED", "SAST");
    node["confirmedAt"] = json!("2026-01-01T12:00:00Z");
    node["project"] = json!({"fullPath": "g/sub/p"});
    let alert = serde_json::from_value::<gitlab::Node>(node)
        .unwrap()
        .read()
        .unwrap();
    assert_eq!(alert.repository(), Some("g/sub/p"));
    assert_eq!(
        alert.confirmed().map(|at| at.to_string()).as_deref(),
        Some("2026-01-01T12:00:00Z")
    );
    let mut node = vulnerability("gid://gitlab/Vulnerability/1", "CONFIRMED", "SAST");
    node["confirmedAt"] = json!("then");
    let refused = serde_json::from_value::<gitlab::Node>(node)
        .unwrap()
        .read()
        .unwrap_err();
    assert_eq!(refused.reason(), Kind::Malformed);
}

#[test]
fn an_organization_s_alerts_are_listed_one_tool_at_a_time_on_github() {
    let organization = Api::github().organization("acme").unwrap();
    let url = |tool, which| shown(&first(organization.alerts(Some(tool), which).unwrap())).0;
    assert_eq!(
        url(AlertTool::CodeScanning, Which::Open),
        "https://api.github.com/orgs/acme/code-scanning/alerts?per_page=100&state=open"
    );
    assert_eq!(
        url(AlertTool::SecretScanning, Which::All),
        "https://api.github.com/orgs/acme/secret-scanning/alerts?per_page=100&hide_secret=true"
    );
    let named = DEPENDABOT_ALERT.replace(
        r#""number": 2,"#,
        r#""number": 2, "repository": {"full_name": "acme/app"},"#,
    );
    let (_, found) = asked(
        organization
            .alerts(Some(AlertTool::DependencyScanning), Which::All)
            .unwrap(),
        &[(200, &format!("[{named}]"))],
    );
    let listed = found.unwrap().unwrap();
    assert_eq!(listed.items()[0].repository(), Some("acme/app"));
    for refused in [
        organization.alerts(None, Which::All),
        organization.alerts(Some(AlertTool::Dast), Which::All),
        Api::github()
            .user("octocat")
            .unwrap()
            .alerts(Some(AlertTool::CodeScanning), Which::All),
        Api::gitlab().user("root").unwrap().alerts(None, Which::All),
        Api::codeberg()
            .organization("acme")
            .unwrap()
            .alerts(None, Which::All),
    ] {
        assert_eq!(refused.unwrap_err().reason(), Kind::Unsupported);
    }
}

#[test]
fn a_gitlab_group_s_vulnerabilities_are_asked_with_their_projects() {
    let group = Api::gitlab().organization("g/sub").unwrap();
    let request = first(group.alerts(Some(AlertTool::Dast), Which::Open).unwrap());
    let (url, body) = shown(&request);
    assert_eq!(url, "https://gitlab.com/api/graphql");
    assert_eq!(body["query"], gitlab::GROUP_QUERY);
    assert!(gitlab::GROUP_QUERY.contains("group(fullPath: $path)"));
    assert!(gitlab::GROUP_QUERY.contains("webUrl project { fullPath } primaryIdentifier"));
    assert!(gitlab::QUERY.contains("project(fullPath: $path)"));
    assert!(gitlab::QUERY.contains("webUrl primaryIdentifier"));
    assert_eq!(
        body["variables"],
        json!({"path": "g/sub", "first": 100, "after": null, "state": ["DETECTED", "CONFIRMED"], "reportType": ["DAST"]})
    );
    let mut node = vulnerability("gid://gitlab/Vulnerability/31", "DETECTED", "DAST");
    node["project"] = json!({"fullPath": "g/sub/p"});
    let answer = json!({"data": {"group": {"vulnerabilities": {
        "nodes": [node], "pageInfo": {"hasNextPage": false, "endCursor": null}
    }}}})
    .to_string();
    let (_, found) = asked(group.alerts(None, Which::All).unwrap(), &[(200, &answer)]);
    let listed = found.unwrap().unwrap();
    assert_eq!(listed.items()[0].repository(), Some("g/sub/p"));
    let absent = json!({"data": {"group": null}}).to_string();
    let (_, found) = asked(group.alerts(None, Which::All).unwrap(), &[(200, &absent)]);
    assert_eq!(found.unwrap(), None);
}
