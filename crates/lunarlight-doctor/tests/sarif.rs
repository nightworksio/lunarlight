//! The SARIF log, held to the schema OASIS publishes for SARIF 2.1.0.
//!
//! The schema is `tests/fixtures/sarif/sarif-schema-2.1.0.json`, copied
//! unchanged and under the notice beside it. It is built into this test,
//! with its formats asserted, so a file that is not a URI reference is
//! refused as a viewer would refuse it.

use lunarlight_doctor::{Finding, Location, Report};
use lunarlight_secret::{Secret, SecretText};
use serde_json::Value;

#[cfg(test)]
mod schema {
    //! The schema, and what it refuses.

    use boon::{Compiler, Schemas};
    use serde_json::Value;

    /// Where the schema says it is published, which is where it is found.
    pub(crate) const PUBLISHED: &str = "https://docs.oasis-open.org/sarif/sarif/v2.1.0/errata01/os/schemas/sarif-schema-2.1.0.json";

    /// The schema, as OASIS publishes it.
    pub(crate) const SCHEMA: &str = include_str!("fixtures/sarif/sarif-schema-2.1.0.json");

    /// What a log is refused for, or `None` where the schema takes it.
    pub(crate) fn refused(log: &str) -> Option<String> {
        let mut schemas = Schemas::new();
        let mut compiler = Compiler::new();
        compiler.enable_format_assertions();
        compiler
            .add_resource(PUBLISHED, serde_json::from_str(SCHEMA).unwrap())
            .unwrap();
        let schema = compiler.compile(PUBLISHED, &mut schemas).unwrap();
        let log: Value = serde_json::from_str(log).unwrap();
        schemas
            .validate(&log, schema)
            .err()
            .map(|error| format!("{error:#}"))
    }
}

use schema::{PUBLISHED, SCHEMA, refused};

/// A report with a check of every status, every shape of location, a file
/// that needs escaping, a check that answers twice, and a credential.
fn every_shape() -> Report {
    let mut report = Report::new("acme doctor");
    report.push(
        "config",
        "The config file",
        Finding::ok("It reads.").at(Location::in_file("app.toml")),
    );
    report.push(
        "cache.kind",
        "The cache",
        Finding::fail("It is [memcached](https://evil.example).", "means", "todo")
            .at(Location::at_column("config/app.toml", 9, 3))
            .shown(
                "cache.url",
                SecretText::plain("memcached://").and_secret(Secret::named("PASSWORD", "hunter2")),
            )
            .withheld("TOKEN"),
    );
    report.push(
        "cache.kind",
        "The cache",
        Finding::warn("what", "means", "todo").at(Location::at_line("a b/c:d?e#f%g\\é.toml", 2)),
    );
    report.push(
        "cache.key",
        "The cache's key",
        Finding::skip("Not set here.\r\nRun it where it is."),
    );
    report.push(
        "cache.whole",
        "A whole file",
        Finding::warn("what", "means", "todo").at(Location::in_file("")),
    );
    report
}

#[test]
fn the_schema_is_the_one_oasis_publishes() {
    let schema: Value = serde_json::from_str(SCHEMA).unwrap();
    assert_eq!(schema["id"], PUBLISHED);
    assert_eq!(schema["$schema"], "http://json-schema.org/draft-04/schema#");
    assert_eq!(schema["properties"]["version"]["enum"][0], "2.1.0");
}

#[test]
fn every_log_is_valid_sarif() {
    let report = every_shape();
    let mut extended = every_shape();
    extended
        .set_extension(r#"{"zone":"eu-west","tags":[1],"peers":{"b":true}}"#)
        .unwrap();
    for log in [
        extended.sarif().to_string(),
        report.sarif().to_string(),
        format!("{:#}", report.sarif()),
        report.sarif().unplaced_at("doctor.toml").to_string(),
        Report::new("doctor").sarif().to_string(),
    ] {
        assert_eq!(refused(&log), None, "{log}");
        assert!(!log.contains("hunter2"));
    }
}

#[test]
fn the_schema_refuses_what_is_not_sarif() {
    let log = every_shape().sarif().to_string();
    assert_eq!(refused(&log), None);
    for (from, to) in [
        (r#""version":"2.1.0""#, r#""version":"2.2.0""#),
        (r#""level":"error""#, r#""level":"fatal""#),
        (r#""kind":"open""#, r#""kind":"skipped""#),
        (r#""startLine":9"#, r#""startLine":0"#),
        (r#""uri":"a%20b/"#, r#""uri":"a b/"#),
        (
            r#""columnKind":"unicodeCodePoints""#,
            r#""columnKind":"chars""#,
        ),
    ] {
        assert!(log.contains(from), "{from}");
        assert!(refused(&log.replacen(from, to, 1)).is_some(), "{to}");
    }
}

#[test]
fn the_log_of_every_vector_is_valid_sarif() {
    let directory = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/doctor");
    let mut logs = 0;
    for (case, text) in lunarlight_testkit::vectors::read(directory).unwrap() {
        let vector: Value = serde_json::from_str(&text).unwrap();
        if let Some(log) = vector["expect"]["ok"]["sarif"].as_str() {
            logs += 1;
            assert_eq!(refused(log), None, "{case}");
        }
    }
    assert!(logs >= 8, "{logs}");
}
