use lunarlight_http::{Flow, Step};
use lunarlight_secret::withheld::Quoted;
use lunarlight_testkit::exchange::response;
use serde_json::json;

use super::*;
use crate::api::Api;
use crate::error::Kind;
use crate::repository::MOST_NAME;
use crate::testing::{answered, asked, first, shown};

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
    let (read, listed, total) = page(Forge::GitHub, GITHUB_VARIABLES.as_bytes()).unwrap();
    assert_eq!((listed, total), (1, Some(1)));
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
    let (read, listed, total) = page(Forge::GitLab, gitlab.as_bytes()).unwrap();
    assert_eq!((listed, total), (2, None));
    assert_eq!((read[0].name(), read[0].value()), ("REGION", Some("eu")));
    assert_eq!((read[1].name(), read[1].value()), ("TOKEN", None));
    assert_eq!((read[0].created(), read[0].updated()), (None, None));
    let forgejo = r#"[{"owner_id": 0, "repo_id": 1, "name": "REGION", "data": "eu"}]"#;
    let (read, _, _) = page(Forge::Forgejo, forgejo.as_bytes()).unwrap();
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
    let (read, _, _) = page(Forge::GitHub, GITHUB_VARIABLES.as_bytes()).unwrap();
    let shown = format!("{:?}", read[0]);
    assert!(!shown.contains("\"eu\""), "{shown}");
    assert!(shown.contains("value: Some(2)"), "{shown}");
    assert!(shown.contains("REGION"));
}

#[test]
fn each_forge_lists_and_reads_its_variables_where_it_keeps_them() {
    assert_eq!(
        shown(&first(github().variables())).0,
        "https://api.github.com/repos/a/b/actions/variables?per_page=30"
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
            gitlab()
                .create_variable(named, "v", VariableOptions::new())
                .unwrap_err()
                .reason(),
            Kind::BadName
        );
        assert_eq!(
            github()
                .create_variable(named, "v", VariableOptions::new())
                .unwrap_err()
                .reason(),
            Kind::BadName
        );
        assert_eq!(
            forgejo()
                .create_variable(named, "v", VariableOptions::new())
                .unwrap_err()
                .reason(),
            Kind::BadName
        );
        assert_eq!(
            forgejo()
                .update_variable(named, "v", VariableOptions::new())
                .unwrap_err()
                .reason(),
            Kind::BadName
        );
        assert_eq!(
            gitlab().delete_variable(named).unwrap_err().reason(),
            Kind::BadName
        );
    }
}

/// The method, the URL and the body a write asks with.
fn written<F: Flow>(flow: F) -> (String, String, serde_json::Value) {
    let request = first(flow);
    let (url, body) = shown(&request);
    (request.method.as_str().to_owned(), url, body)
}

#[test]
fn each_forge_writes_its_variables_its_own_way() {
    let hub = "https://api.github.com/repos/a/b/actions/variables";
    let lab = "https://gitlab.com/api/v4/projects/g%2Fp/variables";
    let jo = "https://codeberg.org/api/v1/repos/a/b/actions/variables";
    let made = [
        (
            github().create_variable("REGION", "eu", VariableOptions::new()),
            (
                "POST",
                hub.to_owned(),
                json!({ "name": "REGION", "value": "eu" }),
            ),
        ),
        (
            gitlab().create_variable("REGION", "eu", VariableOptions::new()),
            (
                "POST",
                lab.to_owned(),
                json!({ "key": "REGION", "value": "eu" }),
            ),
        ),
        (
            forgejo().create_variable("REGION", "eu", VariableOptions::new()),
            ("POST", format!("{jo}/REGION"), json!({ "value": "eu" })),
        ),
    ];
    for (flow, (method, url, body)) in made {
        assert_eq!(written(flow.unwrap()), (method.to_owned(), url, body));
    }
    let writes = [
        (
            github().update_variable("REGION", "us", VariableOptions::new()),
            ("PATCH", format!("{hub}/REGION"), json!({ "value": "us" })),
        ),
        (
            gitlab().update_variable("REGION", "us", VariableOptions::new()),
            ("PUT", format!("{lab}/REGION"), json!({ "value": "us" })),
        ),
        (
            forgejo().update_variable("REGION", "us", VariableOptions::new()),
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
    let request = first(
        github()
            .create_variable("REGION", "eu", VariableOptions::new())
            .unwrap(),
    );
    let shown = format!("{request:?}");
    assert!(!shown.contains("\"eu\""), "{shown}");
    assert_eq!(
        answered(
            github()
                .update_variable("REGION", "us", VariableOptions::new())
                .unwrap(),
            204,
            ""
        )
        .unwrap(),
        ()
    );
    let missing = answered(github().delete_variable("REGION").unwrap(), 404, "{}").unwrap_err();
    assert_eq!(missing.reason(), Kind::Missing);
}

/// A variable that is there is refused as a conflict: GitHub's and
/// Forgejo's by their `409`, GitLab's by what its `400` says.
#[test]
fn a_variable_made_again_is_a_conflict() {
    let there = answered(
        github()
            .create_variable("REGION", "eu", VariableOptions::new())
            .unwrap(),
        409,
        r#"{"message": "Already exists - Variable already exists"}"#,
    )
    .unwrap_err();
    assert_eq!(there.reason(), Kind::Conflict);
    assert_eq!(
        there.said().map(Quoted::as_str),
        Some("Already exists - Variable already exists")
    );
    let made = answered(
        gitlab()
            .create_variable("REGION", "eu", VariableOptions::new())
            .unwrap(),
        201,
        "{}",
    );
    assert_eq!(made.unwrap(), ());
    let refused = answered(
        gitlab()
            .create_variable("REGION", "eu", VariableOptions::new())
            .unwrap(),
        400,
        "{}",
    );
    assert_eq!(refused.unwrap_err().reason(), Kind::Answered);
    let taken = r#"{"message": {"key": ["REGION has already been taken"]}}"#;
    let refused = answered(
        gitlab()
            .create_variable("REGION", "eu", VariableOptions::new())
            .unwrap(),
        400,
        taken,
    );
    assert_eq!(refused.unwrap_err().reason(), Kind::Conflict);
    let refused = answered(
        forgejo()
            .create_variable("REGION", "eu", VariableOptions::new())
            .unwrap(),
        400,
        taken,
    );
    assert_eq!(refused.unwrap_err().reason(), Kind::Answered);
    let missing = answered(
        forgejo()
            .create_variable("REGION", "eu", VariableOptions::new())
            .unwrap(),
        404,
        "{}",
    );
    assert_eq!(missing.unwrap_err().reason(), Kind::Missing);
}

#[test]
fn github_lists_no_more_than_thirty_variables_on_a_page() {
    use crate::api::Limits;
    let small = Api::github()
        .limits(Limits::default().page(10))
        .repository("a/b")
        .unwrap();
    assert_eq!(
        shown(&first(small.variables())).0,
        "https://api.github.com/repos/a/b/actions/variables?per_page=10"
    );
    assert_eq!(GITHUB_VARIABLES_PAGE, 30);
}

#[test]
fn gitlab_keeps_a_variable_as_its_options_say() {
    let lab = "https://gitlab.com/api/v4/projects/g%2Fp/variables";
    let options = VariableOptions::new().masked().protected();
    assert!(options.is_masked() && options.is_protected() && !options.is_raw());
    let raw = VariableOptions::new().raw();
    assert!(raw.is_raw() && !raw.is_masked() && !raw.is_protected());
    assert_eq!(VariableOptions::default(), VariableOptions::new());
    assert_eq!(
        written(gitlab().create_variable("TOKEN", "t", options).unwrap()),
        (
            "POST".to_owned(),
            lab.to_owned(),
            json!({ "key": "TOKEN", "value": "t", "masked": true, "raw": false, "protected": true })
        )
    );
    assert_eq!(
        written(
            gitlab()
                .update_variable("TOKEN", "u", VariableOptions::new().raw())
                .unwrap()
        ),
        (
            "PUT".to_owned(),
            format!("{lab}/TOKEN"),
            json!({ "value": "u", "masked": false, "raw": true, "protected": false })
        )
    );
    assert_eq!(
        written(
            github()
                .create_variable("A", "b", VariableOptions::new())
                .unwrap()
        )
        .2,
        json!({ "name": "A", "value": "b" })
    );
    for repository in [github(), forgejo()] {
        assert_eq!(
            repository
                .create_variable("A", "b", options)
                .unwrap_err()
                .reason(),
            Kind::Unsupported
        );
        assert_eq!(
            repository
                .update_variable("A", "b", options)
                .unwrap_err()
                .reason(),
            Kind::Unsupported
        );
    }
}

#[test]
fn a_listing_of_variables_says_how_many_there_are_where_the_forge_does() {
    let (_, found) = asked(github().variables(), &[(200, GITHUB_VARIABLES)]);
    assert_eq!(found.unwrap().unwrap().total(), Some(1));
    let mut flow = gitlab().variables();
    let _ = flow.start();
    let counted = response(200, &[("X-Total", "7")], r#"[{"key": "A", "value": "b"}]"#);
    let Step::Done(found) = flow.answer(counted).unwrap() else {
        panic!("one page is the whole listing");
    };
    assert_eq!(found.unwrap().total(), Some(7));
    let (_, found) = asked(forgejo().variables(), &[(200, "[]")]);
    assert_eq!(found.unwrap().unwrap().total(), None);
}

#[test]
fn a_variable_held_as_a_lease_is_read_with_the_date_its_answer_names() {
    let mut flow = github().variable("LEASE").unwrap().dated();
    let _ = flow.start();
    let answer = response(
        200,
        &[("Date", "Sat, 03 Jan 2026 00:00:00 GMT")],
        r#"{"name": "LEASE", "value": "held"}"#,
    );
    let Step::Done(Some(dated)) = flow.answer(answer).unwrap() else {
        panic!("the variable is there");
    };
    assert_eq!(dated.item().value(), Some("held"));
    assert_eq!(
        dated.date().map(|at| at.to_string()).as_deref(),
        Some("2026-01-03T00:00:00Z")
    );
}
