use super::*;
use crate::testing::{Read, read};

fn versions(body: &str) -> Read {
    read(found(body.as_bytes()))
}

#[test]
fn a_scoped_package_is_asked_for_as_one_segment_after_its_at() {
    assert_eq!(path("left-pad"), "/left-pad");
    assert_eq!(path("@types/node"), "/@types%2Fnode");
    assert_eq!(
        page("@types/node", "1.0.0+b"),
        "https://www.npmjs.com/package/@types/node/v/1.0.0%2Bb"
    );
    assert_eq!(org_path("acme"), "/-/org/acme/package");
}

#[test]
fn a_published_version_carries_its_time_and_an_unpublished_one_is_gone() {
    let body = r#"{
        "versions": {"1.0.0": {"name": "a"}, "2.0.0": {}, "3.0.0": {}},
        "time": {
            "created": "2025-01-01T00:00:00Z",
            "modified": "2026-03-01T00:00:00Z",
            "1.0.0": "2026-01-01T00:00:00.000Z",
            "2.0.0": "2026-02-01T00:00:00Z",
            "0.9.0": "2025-06-01T00:00:00Z",
            "unpublished": {"time": "2026-03-01T00:00:00Z", "versions": ["0.9.0"]}
        }
    }"#;
    assert_eq!(
        versions(body),
        Ok(vec![
            ("1.0.0".to_owned(), Some("2026-01-01T00:00:00Z".to_owned())),
            ("2.0.0".to_owned(), Some("2026-02-01T00:00:00Z".to_owned())),
            ("3.0.0".to_owned(), None),
        ])
    );
    assert_eq!(versions("{}"), Ok(Vec::new()));
}

#[test]
fn a_packument_that_lists_its_versions_otherwise_is_refused() {
    for body in [
        r#"{"versions":["1.0.0"]}"#,
        r#"{"versions":{"1.0.0":{}},"time":{"1.0.0":"yesterday"}}"#,
        r#"{"versions":{"1.0.0":{}},"time":{"1.0.0":7}}"#,
        r#"{"time":[]}"#,
        "[]",
    ] {
        assert_eq!(versions(body), Err(Kind::Malformed), "{body}");
    }
    // The reader of `versions` says what it takes.
    let refused = serde_json::from_str::<Packument>(r#"{"versions":["1.0.0"]}"#)
        .err()
        .unwrap();
    assert!(
        refused
            .to_string()
            .contains("expected an object of versions"),
        "{refused}"
    );
}

#[test]
fn an_organization_lists_its_packages_by_name() {
    let body = br#"{"@acme/a": "write", "@acme/b": "read", "plain": "write"}"#;
    assert_eq!(org_packages(body).unwrap(), ["@acme/a", "@acme/b", "plain"]);
    assert_eq!(org_packages(b"[]").unwrap_err().reason(), Kind::Malformed);
}
