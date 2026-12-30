//! A report as SARIF 2.1.0, for code scanning.

use std::collections::HashMap;
use std::fmt;

use lunarlight_encoding::percent::{Kept, encode};
use serde::Serialize;
use serde_json::value::RawValue;

use super::fingerprint::fingerprints;
use super::message;
use crate::messages;
use crate::report::{Checked, Report};
use crate::status::Status;

/// The schema a log names, the one OASIS publishes for SARIF 2.1.0.
const SCHEMA: &str =
    "https://docs.oasis-open.org/sarif/sarif/v2.1.0/errata01/os/schemas/sarif-schema-2.1.0.json";

/// The base every file of a log is written from: the root of what the
/// doctor looks at, which a reader of the log knows and the log does not
/// say.
const ROOT: &str = "%SRCROOT%";

/// A report as one SARIF 2.1.0 log, for code scanning (GitHub's, or any
/// other tool's that reads SARIF).
///
/// ```text
/// {"$schema":"https://docs.oasis-open.org/sarif/…","version":"2.1.0","runs":[{"tool":{"driver":{"name":"acme doctor","rules":[…]}},…,"results":[…]}]}
/// ```
///
/// The log is one run of a tool named after the doctor. Each check's id is
/// a rule, described by its title, in the order the checks first appear,
/// so the log names every check that ran. Each check that did not simply
/// hold is a result of its rule, and a check that holds is none, as no
/// annotation is written for it ([`Github`](crate::Github)): a result is
/// what code scanning shows as an alert, and closes once it is gone.
///
/// | Status | `kind` | `level` |
/// |--------|--------|---------|
/// | `fail` | `fail` | `error` |
/// | `warn` | `fail` | `warning` |
/// | `skip` | `open` | `none` |
///
/// A skipped check is `open`, which SARIF defines as a rule that ran
/// without enough to decide whether there is a problem, and is not taken
/// for a pass.
///
/// A result's message is the finding's `what`, `means` and `todo` and then
/// each piece of evidence, one to a line, as an annotation says them, with
/// each credential redacted. A finding that points at a file has its
/// location there, written from the root as `%SRCROOT%`, with the line and
/// the column where it knows them; a column is counted in characters, as
/// the run's `columnKind` says. A finding that points at no file, or at one
/// not written from the root
/// ([`Location::is_within_root`](crate::Location::is_within_root)), has no
/// location, which SARIF allows and GitHub's code scanning refuses: a
/// doctor that uploads there names a file for them with
/// [`unplaced_at`](Self::unplaced_at).
///
/// Each result's `partialFingerprints.primaryLocationLineHash` is the
/// finding's fingerprint, the one code scanning reads, so an alert follows
/// its finding when lines are added above it. It is the SHA-256 of the
/// doctor's name, the check's id, its file, its `what` and how many checks
/// that say the same with that id and file come before it, and is the
/// same as the finding's fingerprint in [`CodeQuality`](crate::CodeQuality).
///
/// # No text of the report is a link
///
/// A SARIF viewer reads `[text](target)` in a message as a link, so in a
/// message `[`, `]` and `\` are written behind a backslash, as SARIF says
/// a literal one is. The file is written as a URI reference, each byte
/// outside the letters, the digits, `-`, `.`, `_`, `~` and `/` written as
/// `%` and two hex digits, so a name holding `:`, `?` or `#` reads as the
/// path it is.
///
/// # A log for an editor
///
/// A log that CI uploads names no root: the service it goes to knows where
/// the repository is. A log kept on one machine, for an editor's SARIF
/// viewer, names the directory every file is written from as a `file://`
/// URI ([`rooted_at`](Self::rooted_at)), and the viewer opens each file
/// there. That URI names a machine and often a person, so a log that is
/// published names none.
///
/// # The application's own object
///
/// Where the report keeps an application's own object
/// ([`Report::set_extension`]), the run carries it in its property bag, as
/// `properties.extension`, written as the application wrote it. A property
/// bag is where SARIF lets a producer add what the format does not name,
/// and the object is a member of it, not the bag itself, so none of its
/// keys can be read as the bag's own `tags`.
///
/// Written with `{}` the log is one line, and with `{:#}` it is indented.
#[derive(Debug, Clone, Copy)]
pub struct Sarif<'a> {
    report: &'a Report,
    unplaced: Option<&'a str>,
    root: Option<&'a str>,
}

impl<'a> Sarif<'a> {
    pub(crate) const fn of(report: &'a Report) -> Self {
        Self {
            report,
            unplaced: None,
            root: None,
        }
    }

    /// The log with each finding that points at no file located at the
    /// whole of `file`, such as the doctor's config, for a reader that
    /// takes no result without a location.
    #[must_use]
    pub const fn unplaced_at(self, file: &'a str) -> Self {
        Self {
            unplaced: Some(file),
            ..self
        }
    }

    /// The log for an editor on this machine, which names `directory`, the
    /// absolute directory every file is written from, as the `file://` URI
    /// of `%SRCROOT%`.
    ///
    /// The directory is written with `/` or `\` between its parts, so a
    /// Windows path such as `C:\work\acme` is `file:///C:/work/acme/`.
    /// Each part is written as a file is, a drive's `:` kept, and the URI
    /// ends in `/`, so every file resolves inside it.
    #[must_use]
    pub const fn rooted_at(self, directory: &'a str) -> Self {
        Self {
            root: Some(directory),
            ..self
        }
    }

    /// The log placed as both say, each where a caller has one: `unplaced`
    /// as [`unplaced_at`](Self::unplaced_at) and `root` as
    /// [`rooted_at`](Self::rooted_at).
    #[must_use]
    pub const fn located(self, unplaced: Option<&'a str>, root: Option<&'a str>) -> Self {
        Self {
            unplaced,
            root,
            ..self
        }
    }
}

impl fmt::Display for Sarif<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Writing a log made of strings, numbers, lists and JSON already
        // read to a `String` has nothing in it that can fail, so the error
        // is mapped rather than given a variant no caller could ever see.
        let log = Log::of(self.report, self.unplaced, self.root);
        let written = if f.alternate() {
            serde_json::to_string_pretty(&log)
        } else {
            serde_json::to_string(&log)
        };
        f.write_str(&written.map_err(|_| fmt::Error)?)
    }
}

/// The log, in the order SARIF's examples write its keys.
#[derive(Serialize)]
struct Log<'a> {
    #[serde(rename = "$schema")]
    schema: &'static str,
    version: &'static str,
    runs: [Run<'a>; 1],
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Run<'a> {
    tool: Tool<'a>,
    original_uri_base_ids: Bases,
    column_kind: &'static str,
    results: Vec<Outcome<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    properties: Option<Properties<'a>>,
}

/// The run's property bag, which holds the application's own object.
#[derive(Serialize)]
struct Properties<'a> {
    extension: &'a RawValue,
}

#[derive(Serialize)]
struct Tool<'a> {
    driver: Driver<'a>,
}

#[derive(Serialize)]
struct Driver<'a> {
    name: &'a str,
    rules: Vec<Rule<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Rule<'a> {
    id: &'a str,
    short_description: Text,
}

#[derive(Serialize)]
struct Text {
    text: String,
}

#[derive(Serialize)]
struct Bases {
    #[serde(rename = "%SRCROOT%")]
    root: Base,
}

#[derive(Serialize)]
struct Base {
    #[serde(skip_serializing_if = "Option::is_none")]
    uri: Option<String>,
    description: Text,
}

/// One result, named for what it is so as not to be taken for `Result`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Outcome<'a> {
    rule_id: &'a str,
    rule_index: usize,
    kind: &'static str,
    level: &'static str,
    message: Text,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    locations: Vec<Place>,
    partial_fingerprints: Fingerprints,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Fingerprints {
    primary_location_line_hash: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Place {
    physical_location: Physical,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Physical {
    artifact_location: Artifact,
    #[serde(skip_serializing_if = "Option::is_none")]
    region: Option<Region>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Artifact {
    uri: String,
    uri_base_id: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Region {
    start_line: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    start_column: Option<u32>,
}

impl<'a> Log<'a> {
    fn of(report: &'a Report, unplaced: Option<&'a str>, root: Option<&str>) -> Self {
        let mut rules: Vec<Rule<'a>> = Vec::new();
        let mut indexes: HashMap<&str, usize> = HashMap::new();
        let mut results = Vec::new();
        for (checked, fingerprint) in report.checks().iter().zip(fingerprints(report)) {
            let index = *indexes.entry(checked.id()).or_insert_with(|| {
                rules.push(Rule {
                    id: checked.id(),
                    short_description: Text {
                        text: checked.title().to_owned(),
                    },
                });
                rules.len().saturating_sub(1)
            });
            if let Some((kind, level)) = graded(checked.finding().status()) {
                results.push(Outcome {
                    rule_id: checked.id(),
                    rule_index: index,
                    kind,
                    level,
                    message: Text {
                        text: unlinked(&message(checked)),
                    },
                    locations: place(checked, unplaced).into_iter().collect(),
                    partial_fingerprints: Fingerprints {
                        primary_location_line_hash: fingerprint,
                    },
                });
            }
        }
        Self {
            schema: SCHEMA,
            version: "2.1.0",
            runs: [Run {
                tool: Tool {
                    driver: Driver {
                        name: report.name(),
                        rules,
                    },
                },
                original_uri_base_ids: Bases {
                    root: Base {
                        uri: root.map(rooted),
                        description: Text {
                            text: messages::root().to_string(),
                        },
                    },
                },
                column_kind: "unicodeCodePoints",
                results,
                properties: report
                    .raw_extension()
                    .map(|extension| Properties { extension }),
            }],
        }
    }
}

/// The `kind` and the `level` of the result of a check of `status`, where
/// it is one.
const fn graded(status: Status) -> Option<(&'static str, &'static str)> {
    match status {
        Status::Fail => Some(("fail", "error")),
        Status::Warn => Some(("fail", "warning")),
        Status::Skip => Some(("open", "none")),
        Status::Ok => None,
    }
}

/// Where the result of `checked` is: where its finding points, or the
/// whole of `unplaced`, or nowhere.
fn place(checked: &Checked, unplaced: Option<&str>) -> Option<Place> {
    let location = super::placed(checked);
    let file = location.map(crate::location::Location::file).or(unplaced)?;
    let region = location.and_then(|location| {
        location.line().map(|line| Region {
            start_line: line,
            start_column: location.column(),
        })
    });
    Some(Place {
        physical_location: Physical {
            artifact_location: Artifact {
                uri: uri(file),
                uri_base_id: ROOT,
            },
            region,
        },
    })
}

/// `file` as a URI reference: every byte outside the unreserved
/// characters of RFC 3986 and `/` as `%` and two upper-case hex digits.
fn uri(file: &str) -> String {
    encode(file.as_bytes(), Kept::UNRESERVED.with(b"/"))
}

/// The absolute `directory`, written with `/` or `\`, as the `file://` URI
/// a file is resolved against: each part as a file is written, with a
/// drive's `:` kept, and a `/` at the end.
fn rooted(directory: &str) -> String {
    let path = directory.replace('\\', "/");
    let path = path.trim_matches('/');
    if path.is_empty() {
        return String::from("file:///");
    }
    format!(
        "file:///{}/",
        encode(path.as_bytes(), Kept::UNRESERVED.with(b"/:"))
    )
}

/// `message` as a SARIF message's plain text, in which `[text](target)`
/// would be a link: each `\`, `[` and `]` behind a backslash.
fn unlinked(message: &str) -> String {
    let mut text = String::with_capacity(message.len());
    for character in message.chars() {
        // `[`, `\` and `]` follow each other in ASCII.
        if matches!(character, '['..=']') {
            text.push('\\');
        }
        text.push(character);
    }
    text
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;
    use crate::finding::Finding;
    use crate::location::Location;
    use lunarlight_testkit::fits;

    use crate::render::testing::{SPECIMEN_KEY, specimen};
    use lunarlight_secret::Secret;

    fn read(sarif: Sarif<'_>) -> Value {
        serde_json::from_str(&sarif.to_string()).unwrap()
    }

    #[test]
    fn a_log_is_one_run_of_the_doctor_with_a_rule_for_each_check() {
        let log = read(specimen().sarif());
        assert_eq!(log["$schema"], SCHEMA);
        assert_eq!(log["version"], "2.1.0");
        let run = &log["runs"][0];
        assert_eq!(log["runs"].as_array().unwrap().len(), 1);
        assert_eq!(run["tool"]["driver"]["name"], "acme doctor");
        assert_eq!(
            run["tool"]["driver"]["rules"],
            json!([
                { "id": "config", "shortDescription": { "text": "The config file" } },
                { "id": "cache.attempts", "shortDescription": { "text": "The cache's write attempts" } },
                { "id": "cache.kind", "shortDescription": { "text": "The cache" } },
                { "id": "cache.key", "shortDescription": { "text": "The cache's key" } },
            ])
        );
        assert_eq!(
            run["originalUriBaseIds"],
            json!({ "%SRCROOT%": { "description": { "text": "The root of what the doctor looks at, which every file is written from." } } })
        );
        assert_eq!(run["columnKind"], "unicodeCodePoints");
    }

    #[test]
    fn each_check_that_did_not_simply_hold_is_a_result() {
        let report = specimen();
        let log = read(report.sarif());
        let printed = fingerprints(&report);
        assert_eq!(
            log["runs"][0]["results"],
            json!([
                {
                    "ruleId": "cache.attempts",
                    "ruleIndex": 1,
                    "kind": "fail",
                    "level": "warning",
                    "message": { "text": "cache.attempts is set above its default.\nA write that keeps failing is tried more times.\nSet it back where nothing needs it.\ncache.attempts: 12" },
                    "locations": [{ "physicalLocation": {
                        "artifactLocation": { "uri": "app.toml", "uriBaseId": "%SRCROOT%" },
                        "region": { "startLine": 12, "startColumn": 1 },
                    } }],
                    "partialFingerprints": { "primaryLocationLineHash": printed[1] },
                },
                {
                    "ruleId": "cache.kind",
                    "ruleIndex": 2,
                    "kind": "fail",
                    "level": "error",
                    "message": { "text": "The cache is kept in memcached, which this host has no client for.\nNothing is cached, so every answer is worked out again.\nSet \\[cache\\] kind to redis or memory.\ncache.kind: memcached\ncache.url: memcached://\\[REDACTED:CACHE_PASSWORD\\]@cache.example\nCACHE_TOKEN: \\[REDACTED\\]" },
                    "locations": [{ "physicalLocation": {
                        "artifactLocation": { "uri": "app.toml", "uriBaseId": "%SRCROOT%" },
                        "region": { "startLine": 9 },
                    } }],
                    "partialFingerprints": { "primaryLocationLineHash": printed[2] },
                },
                {
                    "ruleId": "cache.key",
                    "ruleIndex": 3,
                    "kind": "open",
                    "level": "none",
                    "message": { "text": "CACHE_KEY is not set here, so nothing that reads it was checked.\nRun the doctor where it is set." },
                    "partialFingerprints": { "primaryLocationLineHash": printed[3] },
                },
            ])
        );
    }

    #[test]
    fn a_log_is_one_line_with_its_keys_in_one_order() {
        let mut report = Report::new("doctor");
        report.push(
            "a",
            "A",
            Finding::fail("what", "means", "todo").at(Location::in_file("a.toml")),
        );
        let fingerprint = fingerprints(&report).remove(0);
        assert_eq!(
            report.sarif().to_string(),
            format!(
                concat!(
                    r#"{{"$schema":"{}","version":"2.1.0","runs":[{{"tool":{{"driver":{{"name":"doctor","rules":["#,
                    r#"{{"id":"a","shortDescription":{{"text":"A"}}}}]}}}},"originalUriBaseIds":{{"%SRCROOT%":"#,
                    r#"{{"description":{{"text":"The root of what the doctor looks at, which every file is written from."}}}}}},"#,
                    r#""columnKind":"unicodeCodePoints","results":[{{"ruleId":"a","ruleIndex":0,"kind":"fail","#,
                    r#""level":"error","message":{{"text":"what\nmeans\ntodo"}},"locations":[{{"physicalLocation":"#,
                    r#"{{"artifactLocation":{{"uri":"a.toml","uriBaseId":"%SRCROOT%"}}}}}}],"#,
                    r#""partialFingerprints":{{"primaryLocationLineHash":"{}"}}}}]}}]}}"#,
                ),
                SCHEMA, fingerprint
            )
        );
        let indented = format!("{:#}", report.sarif());
        assert!(indented.starts_with("{\n  \"$schema\""));
        assert_eq!(
            serde_json::from_str::<Value>(&indented).unwrap(),
            read(report.sarif())
        );
    }

    #[test]
    fn a_rule_is_described_by_the_title_its_id_first_had() {
        let mut report = Report::new("doctor");
        report.push("a", "First", Finding::ok("fine"));
        report.push("b", "B", Finding::skip("why"));
        report.push("a", "Second", Finding::warn("what", "means", "todo"));
        let log = read(report.sarif());
        assert_eq!(
            log["runs"][0]["tool"]["driver"]["rules"],
            json!([
                { "id": "a", "shortDescription": { "text": "First" } },
                { "id": "b", "shortDescription": { "text": "B" } },
            ])
        );
        let results = &log["runs"][0]["results"];
        assert_eq!(results[0]["ruleIndex"], 1);
        assert_eq!(results[1]["ruleId"], "a");
        assert_eq!(results[1]["ruleIndex"], 0);
    }

    #[test]
    fn a_finding_that_points_at_no_file_is_placed_where_the_caller_says() {
        let mut report = Report::new("doctor");
        report.push("a", "A", Finding::fail("what", "means", "todo"));
        report.push(
            "b",
            "B",
            Finding::skip("why").at(Location::at_line("b.toml", 2)),
        );
        let log = read(report.sarif().unplaced_at("doctor.toml"));
        let located = report.sarif().located(Some("doctor.toml"), None);
        assert_eq!(read(located), log);
        let results = &log["runs"][0]["results"];
        assert_eq!(
            results[0]["locations"],
            json!([{ "physicalLocation": { "artifactLocation": { "uri": "doctor.toml", "uriBaseId": "%SRCROOT%" } } }])
        );
        assert_eq!(
            results[1]["locations"][0]["physicalLocation"]["artifactLocation"]["uri"],
            "b.toml"
        );
        assert!(
            read(report.sarif())["runs"][0]["results"][0]
                .get("locations")
                .is_none()
        );
    }

    #[test]
    fn a_report_that_holds_has_its_rules_and_no_result() {
        let mut report = Report::new("doctor");
        assert_eq!(read(report.sarif())["runs"][0]["results"], json!([]));
        assert_eq!(
            read(report.sarif())["runs"][0]["tool"]["driver"]["rules"],
            json!([])
        );
        report.push("a", "A", Finding::ok("fine").at(Location::in_file("a")));
        let log = read(report.sarif());
        assert_eq!(log["runs"][0]["results"], json!([]));
        assert_eq!(log["runs"][0]["tool"]["driver"]["rules"][0]["id"], "a");
    }

    #[test]
    fn no_credential_is_in_the_log() {
        let mut report = specimen();
        report.push(
            "key",
            "A key",
            Finding::fail("held", "means", "todo").shown("key", Secret::new(SPECIMEN_KEY)),
        );
        let log = report.sarif().to_string();
        assert!(!log.contains(SPECIMEN_KEY));
        assert!(!format!("{:#}", report.sarif()).contains(SPECIMEN_KEY));
        assert!(
            log.contains(r#""text":"held\nmeans\ntodo\nkey: \\[REDACTED\\]""#),
            "{log}"
        );
    }

    #[test]
    fn no_text_of_the_report_is_a_link() {
        assert_eq!(
            unlinked(r"[click](https://evil.example) \[1\] \ ]["),
            r"\[click\](https://evil.example) \\\[1\\\] \\ \]\["
        );
        assert_eq!(unlinked("plain (text) é"), "plain (text) é");
    }

    #[test]
    fn a_file_is_written_as_the_path_it_is() {
        assert_eq!(uri("config/app-1_a.b~c.toml"), "config/app-1_a.b~c.toml");
        assert_eq!(
            uri("a b/c:d?e#f%g\\h[é].toml"),
            "a%20b/c%3Ad%3Fe%23f%25g%5Ch%5B%C3%A9%5D.toml"
        );
        assert_eq!(uri(""), "");
    }

    #[test]
    fn a_log_for_an_editor_names_its_root_as_a_file_uri() {
        let mut report = Report::new("doctor");
        report.push(
            "a",
            "A",
            Finding::fail("what", "means", "todo").at(Location::in_file("a.toml")),
        );
        let log = read(report.sarif().rooted_at("/home/someone/acme"));
        let located = report.sarif().located(None, Some("/home/someone/acme"));
        assert_eq!(read(located), log);
        assert_eq!(
            log["runs"][0]["originalUriBaseIds"]["%SRCROOT%"],
            json!({
                "uri": "file:///home/someone/acme/",
                "description": { "text": "The root of what the doctor looks at, which every file is written from." },
            })
        );
        assert_eq!(
            log["runs"][0]["results"],
            read(report.sarif())["runs"][0]["results"]
        );
        assert!(
            read(report.sarif())["runs"][0]["originalUriBaseIds"]["%SRCROOT%"]
                .get("uri")
                .is_none()
        );
    }

    #[test]
    fn a_root_is_written_as_a_file_uri_on_every_system() {
        assert_eq!(rooted("/home/someone/acme"), "file:///home/someone/acme/");
        assert_eq!(rooted("/home/someone/acme/"), "file:///home/someone/acme/");
        assert_eq!(rooted(r"C:\work\acme"), "file:///C:/work/acme/");
        assert_eq!(rooted(r"\\server\share"), "file:///server/share/");
        assert_eq!(
            rooted("/home/some one/#a%b?/é"),
            "file:///home/some%20one/%23a%25b%3F/%C3%A9/"
        );
        assert_eq!(rooted("/"), "file:///");
        assert_eq!(rooted(""), "file:///");
        assert_eq!(uri("C:/a"), "C%3A/a");
    }

    #[test]
    fn a_writer_that_fails_stops_the_log_with_its_error() {
        let report = specimen();
        let whole = report.sarif().to_string().len();
        assert!(!fits(&report.sarif(), whole - 1));
        assert!(fits(&report.sarif(), whole));
    }

    #[test]
    fn an_application_s_object_is_a_member_of_the_run_s_property_bag() {
        let mut report = specimen();
        assert_eq!(read(report.sarif())["runs"][0].get("properties"), None);
        report
            .set_extension(r#"{ "tags": "not the bag's", "peers": [1.0] }"#)
            .unwrap();
        let line = report.sarif().to_string();
        assert!(
            line.ends_with(
                r#","properties":{"extension":{"tags":"not the bag's","peers":[1.0]}}}]}"#
            ),
            "{line}"
        );
        assert_eq!(
            read(report.sarif())["runs"][0]["properties"],
            json!({ "extension": { "tags": "not the bag's", "peers": [1.0] } })
        );
        let indented: Value = serde_json::from_str(&format!("{:#}", report.sarif())).unwrap();
        assert_eq!(indented, read(report.sarif()));
    }
}
