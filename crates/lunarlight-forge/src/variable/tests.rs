use serde_json::json;

use super::*;
use crate::api::Api;
use crate::error::Kind;
use crate::repository::MOST_NAME;
use crate::testing::{answered, first, shown};

fn github() -> Repository {
    Api::github().repository("a/b").unwrap()
}

fn gitlab() -> Repository {
    Api::gitlab().repository("g/p").unwrap()
}

fn forgejo() -> Repository {
    Api::codeberg().repository("a/b").unwrap()
}

const GITHUB_VARIABLES: &str = r#"{"total_count": 1, "variables": [
  {"name": "REGION", "value": "eu", "created_at": "2026-01-01T00:00:00Z", "updated_at": "2026-02-01T00:00:00Z"}
]}"#;

#[test]
fn a_variable_is_read_as_each_forge_describes_it() {
    let (read, listed) = page(Forge::GitHub, GITHUB_VARIABLES.as_bytes()).unwrap();
    assert_eq!(listed, 1);
    let region = &read[0];
    assert_eq!((region.name(), region.value()), ("REGION", Some("eu")));
    assert_eq!(
        region.created().map(|at| at.to_string()).as_deref(),
        Some("2026-01-01T00:00:00Z")
    );
    assert_eq!(
        region.updated().map(|at| at.to_string()).as_deref(),
        Some("2026-02-01T00:00:00Z")
    );
    let gitlab = r#"[{"key": "REGION", "value": "eu", "masked": false}, {"key": "TOKEN", "value": null, "hidden": true}]"#;
    let (read, listed) = page(Forge::GitLab, gitlab.as_bytes()).unwrap();
    assert_eq!(listed, 2);
    assert_eq!((read[0].name(), read[0].value()), ("REGION", Some("eu")));
    assert_eq!((read[1].name(), read[1].value()), ("TOKEN", None));
    assert_eq!((read[0].created(), read[0].updated()), (None, None));
    let forgejo = r#"[{"owner_id": 0, "repo_id": 1, "name": "REGION", "data": "eu"}]"#;
    let (read, _) = page(Forge::Forgejo, forgejo.as_bytes()).unwrap();
    assert_eq!((read[0].name(), read[0].value()), ("REGION", Some("eu")));
    assert_eq!((read[0].created(), read[0].updated()), (None, None));
    let one_of = |forge, body: &str| one(forge, body.as_bytes()).unwrap().unwrap();
    let hub = r#"{"name": "REGION", "value": "eu"}"#;
    assert_eq!(one_of(Forge::GitHub, hub).value(), Some("eu"));
    assert_eq!(
        one_of(Forge::GitLab, r#"{"key": "REGION", "value": "eu"}"#).name(),
        "REGION"
    );
    assert_eq!(
        one_of(Forge::Forgejo, r#"{"name": "REGION", "data": "eu"}"#).value(),
        Some("eu")
    );
}

#[test]
fn a_variable_that_is_not_as_described_is_refused() {
    for (forge, body) in [
        (Forge::GitHub, r#"[{"name": "A", "value": "b"}]"#),
        (
            Forge::GitHub,
            r#"{"variables": [{"name": "A", "created_at": "then"}]}"#,
        ),
        (
            Forge::GitHub,
            r#"{"variables": [{"name": "A", "updated_at": "then"}]}"#,
        ),
        (Forge::GitLab, r#"[{"name": "A", "value": "b"}]"#),
        (Forge::Forgejo, r#"[{"key": "A", "data": "b"}]"#),
    ] {
        assert_eq!(
            page(forge, body.as_bytes()).unwrap_err().reason(),
            Kind::Malformed
        );
    }
    let unread = one(Forge::GitHub, br#"{"name": "A", "created_at": "then"}"#);
    assert_eq!(unread.unwrap_err().reason(), Kind::Malformed);
}

#[test]
fn a_variable_shows_its_value_by_its_length_alone() {
    let (read, _) = page(Forge::GitHub, GITHUB_VARIABLES.as_bytes()).unwrap();
    let shown = format!("{:?}", read[0]);
    assert!(!shown.contains("\"eu\""), "{shown}");
    assert!(shown.contains("value: Some(2)"), "{shown}");
    assert!(shown.contains("REGION"));
}

#[test]
fn each_forge_lists_and_reads_its_variables_where_it_keeps_them() {
    assert_eq!(
        shown(&first(github().variables())).0,
        "https://api.github.com/repos/a/b/actions/variables?per_page=100"
    );
    assert_eq!(
        shown(&first(gitlab().variables())).0,
        "https://gitlab.com/api/v4/projects/g%2Fp/variables?per_page=100"
    );
    assert_eq!(
        shown(&first(forgejo().variables())).0,
        "https://codeberg.org/api/v1/repos/a/b/actions/variables?limit=50"
    );
    assert_eq!(
        shown(&first(github().variable("A B").unwrap())).0,
        "https://api.github.com/repos/a/b/actions/variables/A%20B"
    );
    assert_eq!(
        shown(&first(gitlab().variable("REGION").unwrap())).0,
        "https://gitlab.com/api/v4/projects/g%2Fp/variables/REGION"
    );
    let found = answered(
        github().variable("REGION").unwrap(),
        200,
        r#"{"name": "REGION", "value": "eu"}"#,
    );
    assert_eq!(found.unwrap().unwrap().value(), Some("eu"));
    assert_eq!(
        answered(github().variable("REGION").unwrap(), 404, "{}").unwrap(),
        None
    );
    for named in ["", "..", &"a".repeat(MOST_NAME + 1)] {
        assert_eq!(
            github().variable(named).unwrap_err().reason(),
            Kind::BadName
        );
        assert_eq!(
            gitlab().create_variable(named, "v").unwrap_err().reason(),
            Kind::BadName
        );
        assert_eq!(
            github().create_variable(named, "v").unwrap_err().reason(),
            Kind::BadName
        );
        assert_eq!(
            forgejo().create_variable(named, "v").unwrap_err().reason(),
            Kind::BadName
        );
        assert_eq!(
            forgejo().update_variable(named, "v").unwrap_err().reason(),
            Kind::BadName
        );
        assert_eq!(
            gitlab().delete_variable(named).unwrap_err().reason(),
            Kind::BadName
        );
    }
}

/// The method, the URL and the body a write asks with.
fn written(flow: Acting) -> (String, String, serde_json::Value) {
    let request = first(flow);
    let (url, body) = shown(&request);
    (request.method.as_str().to_owned(), url, body)
}

#[test]
fn each_forge_writes_its_variables_its_own_way() {
    let hub = "https://api.github.com/repos/a/b/actions/variables";
    let lab = "https://gitlab.com/api/v4/projects/g%2Fp/variables";
    let jo = "https://codeberg.org/api/v1/repos/a/b/actions/variables";
    let writes = [
        (
            github().create_variable("REGION", "eu"),
            (
                "POST",
                hub.to_owned(),
                json!({ "name": "REGION", "value": "eu" }),
            ),
        ),
        (
            gitlab().create_variable("REGION", "eu"),
            (
                "POST",
                lab.to_owned(),
                json!({ "key": "REGION", "value": "eu" }),
            ),
        ),
        (
            forgejo().create_variable("REGION", "eu"),
            ("POST", format!("{jo}/REGION"), json!({ "value": "eu" })),
        ),
        (
            github().update_variable("REGION", "us"),
            ("PATCH", format!("{hub}/REGION"), json!({ "value": "us" })),
        ),
        (
            gitlab().update_variable("REGION", "us"),
            ("PUT", format!("{lab}/REGION"), json!({ "value": "us" })),
        ),
        (
            forgejo().update_variable("REGION", "us"),
            ("PUT", format!("{jo}/REGION"), json!({ "value": "us" })),
        ),
        (
            github().delete_variable("REGION"),
            ("DELETE", format!("{hub}/REGION"), serde_json::Value::Null),
        ),
        (
            gitlab().delete_variable("REGION"),
            ("DELETE", format!("{lab}/REGION"), serde_json::Value::Null),
        ),
    ];
    for (flow, (method, url, body)) in writes {
        assert_eq!(written(flow.unwrap()), (method.to_owned(), url, body));
    }
    let request = first(github().create_variable("REGION", "eu").unwrap());
    let shown = format!("{request:?}");
    assert!(!shown.contains("\"eu\""), "{shown}");
    assert_eq!(
        answered(github().update_variable("REGION", "us").unwrap(), 204, "").unwrap(),
        ()
    );
    let missing = answered(github().delete_variable("REGION").unwrap(), 404, "{}").unwrap_err();
    assert_eq!(missing.reason(), Kind::Missing);
    let there = answered(github().create_variable("REGION", "eu").unwrap(), 409, "{}").unwrap_err();
    assert_eq!(there.reason(), Kind::Answered);
}
