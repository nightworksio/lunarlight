//! A doctor's report, from what its checks found as JSON, and its seven
//! renderings.
//!
//! ```text
//! { "name": "acme doctor",
//!   "checks": [ { "id": "cache.url", "title": "The cache's address",
//!                 "status": "warn", "what": "…", "means": "…", "todo": "…",
//!                 "location": { "file": "app.toml", "line": 9, "column": 1 },
//!                 "evidence": [ { "name": "cache.url",
//!                                 "value": [{ "plain": "redis://cache:" },
//!                                           { "secret": 0 }] } ],
//!                 "said": "{\"what\":{\"id\":\"acme.cache.plain\",\"arguments\":{}}}" } ],
//!   "extension": "{\"zone\":\"eu-west\"}" }
//! ```
//!
//! `status` is `ok`, `warn`, `fail` or `skip`. A `warn` or a `fail` says
//! what it `means` and what to do, `todo`, or says all three in the one
//! sentence of its `what` and leaves both out, as `Finding::said` makes
//! one; any finding may say either or neither. `location`,
//! and a location's `line` and `column`, may be `null` or left out: a line
//! of 0, or none, is the file as a whole, and a column of 0, or none, the
//! whole line. An evidence's `value` is `null` where it was never handed
//! over, and otherwise a text, plain or in pieces, where a credential is the
//! secret handle at its place among those the report is made with. No
//! rendering shows a secret's value: it is written as its redaction, and a
//! value that is a credential and nothing else is `null` in the JSON.
//! `said`, which may be `null` or left out, is the JSON text of the messages
//! the check's sentences are said by, each an `id` and its `arguments` under
//! the name of its sentence, `title`, `what`, `means` or `todo`. The JSON
//! writes them beside the sentences, for a reader that has their catalog.
//! `extension`, which may be `null` or left out, is the JSON text of the
//! application's own object, kept beside the checks, which the JSON and the
//! SARIF renderings write with the space between its tokens taken out.

use lunarlight_doctor::{Evidence, Finding, Location, Markdown, Status};
use serde::Deserialize;

use crate::failure::{Failure, read};
use crate::secret::{Secret, Written, text};

/// The most bytes a step's summary takes, which a summary is held to
/// unless a caller asks for less: 1 MiB, as a runner takes one.
pub const STEP_SUMMARY: usize = Markdown::STEP_SUMMARY;

/// A report as a host writes one.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Given {
    name: String,
    checks: Vec<Checked>,
    #[serde(default)]
    extension: Option<String>,
}

/// One check, and what it found.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Checked {
    id: String,
    title: String,
    status: Said,
    what: String,
    #[serde(default)]
    means: Option<String>,
    #[serde(default)]
    todo: Option<String>,
    #[serde(default)]
    location: Option<Place>,
    #[serde(default)]
    evidence: Vec<Seen>,
    #[serde(default)]
    said: Option<String>,
}

/// How a check came out, as every language spells it.
#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Said {
    Ok,
    Warn,
    Fail,
    Skip,
}

/// Where a finding points.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Place {
    file: String,
    #[serde(default)]
    line: Option<u32>,
    #[serde(default)]
    column: Option<u32>,
}

/// One thing a check saw: its name, and its value where it was handed over.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Seen {
    name: String,
    value: Option<Written>,
}

/// What a doctor found, made once and rendered as often as it is asked.
#[derive(Debug, Clone)]
pub struct Report(lunarlight_doctor::Report);

impl Report {
    /// The report `report` writes, as JSON of the shape above, each secret
    /// of its evidence the one at its place in `secrets`.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `request` where `report` is not JSON of that
    /// shape, a piece of evidence names a secret it was not handed
    /// or one whose value is not UTF-8, what a check's `said` holds is not a
    /// message for a sentence the check has, or the extension is not one JSON
    /// object with each key once. It quotes nothing of what it was handed.
    pub fn new(report: &str, secrets: &[&Secret]) -> Result<Self, Failure> {
        let given: Given = read(report)?;
        let mut made = lunarlight_doctor::Report::new(given.name);
        for checked in given.checks {
            let (id, title) = (checked.id.clone(), checked.title.clone());
            let said = checked.said.clone();
            let found = finding(checked, secrets)?;
            match said {
                Some(said) => made.push_said(id, title, found, &said).map_err(|refused| {
                    Failure::new(
                        Failure::REQUEST,
                        format_args!("what a check is said by is not its messages: {refused}"),
                    )
                })?,
                None => made.push(id, title, found),
            }
        }
        if let Some(object) = given.extension {
            made.set_extension(&object).map_err(|refused| {
                Failure::new(
                    Failure::REQUEST,
                    format_args!("the extension is not one JSON object: {refused}"),
                )
            })?;
        }
        Ok(Self(made))
    }

    /// Its status, the worst of its checks': `ok`, `warn`, `fail`, or
    /// `skip` where it has no check or every one was skipped.
    #[must_use]
    pub fn status(&self) -> &'static str {
        self.0.status().name()
    }

    /// The exit code it calls for, where a warning exits with `warn` and a
    /// failure with `fail`: 0 where it holds or was skipped.
    #[must_use]
    pub fn exit_code(&self, warn: u8, fail: u8) -> u8 {
        self.0
            .exit_code(lunarlight_doctor::ExitCodes { warn, fail })
    }

    /// The report as lines for a person to read.
    #[must_use]
    pub fn text(&self) -> String {
        self.0.text().to_string()
    }

    /// The report as JSON, in the format `schemas/doctor-report.schema.json`
    /// describes.
    #[must_use]
    pub fn json(&self) -> String {
        self.0.json().to_string()
    }

    /// The report as annotations on a GitHub Actions run.
    #[must_use]
    pub fn github(&self) -> String {
        self.0.github().to_string()
    }

    /// The report as the Markdown of a step's summary, within `within`
    /// bytes: [`STEP_SUMMARY`] for a summary as a runner takes one.
    #[must_use]
    pub fn markdown(&self, within: usize) -> String {
        self.0.markdown().within(within).to_string()
    }

    /// The report as a SARIF 2.1.0 log, with a finding that points at no
    /// file put at `unplaced` where there is one, and every file written
    /// from the directory `root` where there is one.
    #[must_use]
    pub fn sarif(&self, unplaced: Option<&str>, root: Option<&str>) -> String {
        self.0.sarif().located(unplaced, root).to_string()
    }

    /// The report as GitLab's Code Quality report, with a finding that
    /// points at no file put at `unplaced` where there is one.
    #[must_use]
    pub fn code_quality(&self, unplaced: Option<&str>) -> String {
        self.0.code_quality().located(unplaced).to_string()
    }

    /// The report as the annotations of a check run, JSON of each check
    /// that is one and the id of each that is none, with a finding that
    /// points at no file put at `unplaced` where there is one.
    #[must_use]
    pub fn annotations(&self, unplaced: Option<&str>) -> String {
        self.0.annotated().located(unplaced).to_string()
    }
}

/// The finding `checked` describes.
///
/// # Errors
///
/// As [`Report::new`].
fn finding(checked: Checked, secrets: &[&Secret]) -> Result<Finding, Failure> {
    let Checked {
        status,
        what,
        means,
        todo,
        location,
        evidence,
        ..
    } = checked;
    let status = match status {
        Said::Ok => Status::Ok,
        Said::Warn => Status::Warn,
        Said::Fail => Status::Fail,
        Said::Skip => Status::Skip,
    };
    let mut finding = Finding::said(status, what);
    if let Some(means) = means {
        finding = finding.with_means(means);
    }
    if let Some(todo) = todo {
        finding = finding.with_todo(todo);
    }
    if let Some(place) = location {
        let (line, column) = (place.line.unwrap_or(0), place.column.unwrap_or(0));
        finding = finding.at(Location::at_column(place.file, line, column));
    }
    for seen in evidence {
        finding = finding.with(match seen.value {
            Some(value) => Evidence::shown(seen.name, text(value, secrets)?),
            None => Evidence::withheld(seen.name),
        });
    }
    Ok(finding)
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    const KEY: &[u8] = b"hunter2-hunter2";

    fn report(checks: &Value, secrets: &[&Secret]) -> Result<Report, Failure> {
        Report::new(
            &json!({ "name": "acme doctor", "checks": checks }).to_string(),
            secrets,
        )
    }

    fn checked(status: &str) -> Value {
        json!({
            "id": "cache.url",
            "title": "The cache's address",
            "status": status,
            "what": "The cache is reached without TLS.",
            "means": "Its password crosses the network in the clear.",
            "todo": "Use rediss:// in cache.url.",
        })
    }

    #[test]
    fn a_report_is_rendered_seven_ways_and_none_shows_a_secret() {
        let secret = Secret::new(KEY, Some("CACHE_PASSWORD"));
        let mut warned = checked("warn");
        warned["location"] = json!({ "file": "app.toml", "line": 9, "column": 3 });
        warned["evidence"] = json!([
            { "name": "cache.url", "value": [{ "plain": "redis://cache:" }, { "secret": 0 }] },
            { "name": "version", "value": "7.2" },
            { "name": "never-held", "value": null },
        ]);
        let report = report(&json!([warned]), &[&secret]).unwrap();
        assert_eq!(report.status(), "warn");
        assert_eq!((report.exit_code(1, 2), report.exit_code(0, 2)), (1, 0));
        let renderings = [
            report.text(),
            report.json(),
            report.github(),
            report.markdown(STEP_SUMMARY),
            report.sarif(Some("doctor.toml"), Some("/home/someone/acme/")),
            report.sarif(None, None),
            report.code_quality(Some("doctor.toml")),
            report.code_quality(None),
            report.annotations(Some("doctor.toml")),
            report.annotations(None),
        ];
        for rendering in &renderings {
            assert!(!rendering.contains("hunter2"), "{rendering}");
        }
        assert!(renderings[0].contains("[REDACTED:CACHE_PASSWORD]"));
        assert!(renderings[0].contains("app.toml:9:3"));
        assert!(renderings[1].contains(r#""value":"7.2""#));
        assert!(renderings[4].contains("file:///home/someone/acme/"));
        assert!(!renderings[5].contains("file:///"));
        assert_ne!(report.markdown(1), renderings[3]);
        let placed = r#"{"placed":[{"path":"app.toml","line":9,"column":3,"level":"warning","#;
        assert!(renderings[9].starts_with(placed), "{}", renderings[9]);
        assert!(renderings[9].ends_with(r#""unplaced":[]}"#));
        let nowhere = self::report(&json!([checked("fail")]), &[]).unwrap();
        assert_eq!(
            nowhere.annotations(None),
            r#"{"placed":[],"unplaced":["cache.url"]}"#
        );
        let put = nowhere.annotations(Some("doctor.toml"));
        assert!(put.starts_with(
            r#"{"placed":[{"path":"doctor.toml","line":1,"column":null,"level":"failure","#
        ));
        assert!(put.ends_with(r#""unplaced":[]}"#), "{put}");
        assert!(!format!("{report:?}").contains("hunter2"));
    }

    #[test]
    fn a_finding_says_what_its_status_asks_of_it() {
        let failed = report(&json!([checked("fail")]), &[]).unwrap();
        assert_eq!((failed.status(), failed.exit_code(1, 2)), ("fail", 2));
        let bare = json!({ "id": "a", "title": "A", "status": "ok", "what": "Fine." });
        let held = report(&json!([bare]), &[]).unwrap();
        assert_eq!((held.status(), held.exit_code(1, 2)), ("ok", 0));
        let empty = report(&json!([]), &[]).unwrap();
        assert_eq!(empty.status(), "skip");
        let mut said = json!({ "id": "a", "title": "A", "status": "skip", "what": "Off." });
        said["means"] = json!("Nothing was looked at.");
        said["todo"] = json!("Turn it on.");
        let skipped = report(&json!([said]), &[]).unwrap();
        assert!(skipped.text().contains("Nothing was looked at."));
        assert!(skipped.text().contains("Turn it on."));
        for status in ["warn", "fail"] {
            for left_out in ["means", "todo"] {
                let mut told = checked(status);
                told[left_out] = Value::Null;
                let report = report(&json!([told]), &[]).unwrap();
                assert_eq!(report.status(), status);
                assert!(!report.text().contains(&format!("{left_out}:")));
            }
            let said = json!({ "id": "a", "title": "A", "status": status,
                "what": "x is above its default; set it back." });
            let said = report(&json!([said]), &[]).unwrap();
            assert_eq!(said.status(), status);
            assert!(said.json().contains(
                r#""what":"x is above its default; set it back.","means":null,"todo":null,"#
            ));
        }
        let mut unknown = checked("warn");
        unknown["status"] = json!("error");
        assert_eq!(report(&json!([unknown]), &[]).unwrap_err().kind, "request");
    }

    #[test]
    fn a_place_is_a_file_a_line_or_a_column() {
        let at = |location: Value| {
            let mut placed = checked("warn");
            placed["location"] = location;
            report(&json!([placed]), &[]).unwrap().text()
        };
        assert!(at(json!({ "file": "a.toml" })).contains("a.toml\n"));
        assert!(at(json!({ "file": "a.toml", "line": 2 })).contains("a.toml:2\n"));
        assert!(at(json!({ "file": "a.toml", "line": 0, "column": 4 })).contains("a.toml\n"));
        assert!(at(json!({ "file": "a.toml", "line": 2, "column": 4 })).contains("a.toml:2:4\n"));
    }

    #[test]
    fn the_messages_of_a_check_are_written_and_what_is_no_message_refused() {
        let given = |said: Value| {
            let mut told = checked("warn");
            told["said"] = said;
            report(&json!([told]), &[])
        };
        let said = r#"{"what":{"id":"acme.plain","arguments":{"keys":2}}}"#;
        let report = given(json!(said)).unwrap();
        assert!(report.json().contains(&format!(r#""said":{said}"#)));
        assert!(!given(Value::Null).unwrap().json().contains("said"));
        for refused in [r#"{"what":"n0t-a-message"}"#, r#"{"other":{}}"#, "[]"] {
            let refused = given(json!(refused)).unwrap_err();
            assert_eq!(refused.kind, "request");
            assert!(!refused.message.contains("n0t-a-message"));
        }
    }

    #[test]
    fn evidence_that_names_a_secret_it_was_not_handed_is_refused() {
        let mut seen = checked("warn");
        seen["evidence"] = json!([{ "name": "key", "value": [{ "secret": 0 }] }]);
        let refused = report(&json!([seen]), &[]).unwrap_err();
        assert_eq!(refused.kind, "request");
        assert_eq!(Report::new("[]", &[]).unwrap_err().kind, "request");
    }

    #[test]
    fn an_application_s_own_object_is_kept_and_one_that_is_no_object_refused() {
        let given = |extension: Value| {
            Report::new(
                &json!({ "name": "doctor", "checks": [], "extension": extension }).to_string(),
                &[],
            )
        };
        let kept = given(json!("{ \"zone\": \"eu west\" }")).unwrap();
        assert!(kept.json().ends_with(r#","extension":{"zone":"eu west"}}"#));
        assert!(
            kept.sarif(None, None)
                .contains(r#""properties":{"extension":{"zone":"eu west"}}"#)
        );
        assert!(!given(Value::Null).unwrap().json().contains("extension"));
        for object in [r#"{"key":"hunter2","key":1}"#, "[\"hunter2\"]"] {
            let refused = given(json!(object)).unwrap_err();
            assert_eq!(refused.kind, "request");
            assert!(
                refused
                    .message
                    .starts_with("the extension is not one JSON object: "),
                "{}",
                refused.message
            );
            assert!(!refused.message.contains("hunter2"));
        }
    }
}
