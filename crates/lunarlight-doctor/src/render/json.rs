//! A report as one JSON document, for a program to read.

use std::fmt;

use serde::{Serialize, Serializer};
use serde_json::value::RawValue;

use crate::report::{Checked, Report};
use crate::status::Status;

/// The version of the report format this crate writes, which every report
/// carries as `version` and `schemas/doctor-report.schema.json` describes.
///
/// It rises when a reader written for the version before would misread a
/// report: a key removed, renamed or given another meaning. A key added
/// does not raise it, so a reader ignores a key it does not know.
pub const VERSION: u32 = 1;

/// What a doctor found: each check it ran and how it came out, in one
/// format whichever project's doctor wrote it.
#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[cfg_attr(
    test,
    schemars(title = "doctor report", transform = crate::schema::every_key_but_the_extension)
)]
pub(crate) struct Document<'a> {
    /// The version of this format the report is written in. A reader that
    /// finds another version does not guess.
    #[cfg_attr(test, schemars(extend("const" = VERSION)))]
    version: u32,
    /// The doctor that wrote the report, such as `acme doctor`.
    name: &'a str,
    /// The report's own status: the worst of its checks', where `fail`
    /// outranks `warn`, `warn` outranks `ok` and `ok` outranks `skip`. A
    /// report with no check that answered is `skip`.
    status: Status,
    /// Every check and what it found, in the order they ran.
    checks: &'a [Checked],
    /// The application's own object, a section it keeps beside the checks
    /// in a shape of its own, written as the application wrote it. A report
    /// without one has no `extension`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, schemars(with = "serde_json::Map<String, serde_json::Value>"))]
    extension: Option<Box<RawValue>>,
}

impl<'a> Document<'a> {
    /// The document of `report`.
    ///
    /// # Errors
    ///
    /// Where the report's extension is not JSON, which it always is, as
    /// [`Report::set_extension`] read it: the error is passed on rather
    /// than given a variant no caller could ever see.
    fn of(report: &'a Report) -> Result<Self, serde_json::Error> {
        Ok(Self {
            version: VERSION,
            name: report.name(),
            status: report.status(),
            checks: report.checks(),
            extension: extension(report)?,
        })
    }
}

/// The application's own object of `report`, as serde writes it: as the
/// text it is, which no value is turned back into.
///
/// # Errors
///
/// As [`Document::of`].
pub(crate) fn extension(report: &Report) -> Result<Option<Box<RawValue>>, serde_json::Error> {
    report
        .extension()
        .map(|object| RawValue::from_string(object.to_owned()))
        .transpose()
}

/// A report is written by serde as the document [`Json`] renders, so an
/// application that answers with a report inside a document of its own
/// embeds the same format and not one that resembles it. Its extension is
/// written as JSON text, which `serde_json` writes as it is, so this is for
/// a JSON document.
impl Serialize for Report {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        Document::of(self)
            .map_err(serde::ser::Error::custom)?
            .serialize(serializer)
    }
}

/// A report as one JSON document, as `schemas/doctor-report.schema.json`
/// describes it.
///
/// ```text
/// {"version":1,"name":"acme doctor","status":"fail","checks":[{"id":"cache.kind",…}]}
/// ```
///
/// Written with `{}` it is one line, which is what a log line or a pipe
/// wants. Written with `{:#}` it is indented, for a person or a file kept
/// under version control.
///
/// Every key is always there, and a value that is not known is `null`, so
/// a reader never has to tell a missing key from an empty one. The one key
/// that may be missing is `extension`, the application's own object
/// ([`Report::set_extension`]): a reader that looks for it knows the
/// application, and one that does not never meets it. It is written on one
/// line in the indented document too, as the application wrote it. Evidence
/// whose whole value is a credential has a `null` value, and a value with a
/// credential inside it is written with the credential redacted.
#[derive(Debug, Clone, Copy)]
pub struct Json<'a> {
    report: &'a Report,
}

impl<'a> Json<'a> {
    pub(crate) const fn of(report: &'a Report) -> Self {
        Self { report }
    }
}

impl fmt::Display for Json<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Writing a document made of strings, a number, lists and JSON
        // already read to a `String` has nothing in it that can fail, so
        // the error is mapped rather than given a variant no caller could
        // ever see.
        let document = Document::of(self.report).map_err(|_| fmt::Error)?;
        let written = if f.alternate() {
            serde_json::to_string_pretty(&document)
        } else {
            serde_json::to_string(&document)
        };
        f.write_str(&written.map_err(|_| fmt::Error)?)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;
    use crate::finding::Finding;
    use lunarlight_secret::{Secret, SecretText};

    use crate::location::Location;
    use lunarlight_testkit::fits;

    use crate::render::testing::{SPECIMEN_KEY, specimen};

    #[test]
    fn a_report_is_one_line_of_json_with_its_keys_in_one_order() {
        let mut report = Report::new("acme doctor");
        report.push(
            "cache.kind",
            "The cache",
            Finding::fail("what", "means", "todo")
                .shown("cache.kind", "memcached")
                .withheld("CACHE_URL")
                .at(Location::at_line("app.toml", 9)),
        );
        report.push("config", "The config file", Finding::ok("It reads."));
        assert_eq!(
            report.json().to_string(),
            concat!(
                r#"{"version":1,"name":"acme doctor","status":"fail","checks":["#,
                r#"{"id":"cache.kind","title":"The cache","status":"fail","what":"what","#,
                r#""means":"means","todo":"todo","#,
                r#""location":{"file":"app.toml","line":9,"column":null},"evidence":["#,
                r#"{"name":"cache.kind","value":"memcached"},{"name":"CACHE_URL","value":null}]},"#,
                r#"{"id":"config","title":"The config file","status":"ok","what":"It reads.","#,
                r#""means":null,"todo":null,"location":null,"evidence":[]}]}"#,
            )
        );
    }

    #[test]
    fn a_report_with_nothing_in_it_is_still_a_whole_document() {
        assert_eq!(
            Report::new("doctor").json().to_string(),
            r#"{"version":1,"name":"doctor","status":"skip","checks":[]}"#
        );
        assert_eq!(
            format!("{:#}", Report::new("doctor").json()),
            "{\n  \"version\": 1,\n  \"name\": \"doctor\",\n  \"status\": \"skip\",\n  \"checks\": []\n}"
        );
    }

    #[test]
    fn the_indented_document_says_what_the_one_line_says() {
        let report = specimen();
        let line = report.json().to_string();
        let indented = format!("{:#}", report.json());
        assert!(!line.contains('\n'));
        assert_eq!(indented.lines().count(), 78);
        assert_eq!(
            serde_json::from_str::<Value>(&line).unwrap(),
            serde_json::from_str::<Value>(&indented).unwrap()
        );
    }

    #[test]
    fn a_writer_that_fails_stops_the_document_with_its_error() {
        let report = specimen();
        let whole = report.json().to_string().len();
        assert!(!fits(&report.json(), whole - 1));
        assert!(fits(&report.json(), whole));
    }

    #[test]
    fn no_credential_is_in_the_document() {
        let mut report = specimen();
        report.push(
            "key",
            "A key",
            Finding::ok("held")
                .shown("whole", Secret::new(SPECIMEN_KEY))
                .shown(
                    "part",
                    SecretText::plain("Bearer ").and_secret(Secret::new(SPECIMEN_KEY)),
                ),
        );
        let line = report.json().to_string();
        assert!(!line.contains(SPECIMEN_KEY));
        assert!(!format!("{:#}", report.json()).contains(SPECIMEN_KEY));
        assert!(
            !serde_json::to_string(&report)
                .unwrap()
                .contains(SPECIMEN_KEY)
        );
        assert!(!format!("{report:?}").contains(SPECIMEN_KEY));
        assert!(
            line.ends_with(
                r#""evidence":[{"name":"whole","value":null},{"name":"part","value":"Bearer [REDACTED]"}]}]}"#
            ),
            "{line}"
        );
    }

    #[test]
    fn a_report_serialises_as_the_document_it_renders() {
        let report = specimen();
        let rendered: Value = serde_json::from_str(&report.json().to_string()).unwrap();
        assert_eq!(serde_json::to_value(&report).unwrap(), rendered);
        assert_eq!(rendered["version"], json!(VERSION));
        assert_eq!(rendered["name"], "acme doctor");
        assert_eq!(rendered["status"], "fail");
        assert_eq!(
            rendered["checks"][3],
            json!({
                "id": "cache.key",
                "title": "The cache's key",
                "status": "skip",
                "what": "CACHE_KEY is not set here, so nothing that reads it was checked.",
                "means": null,
                "todo": "Run the doctor where it is set.",
                "location": null,
                "evidence": [],
            })
        );
    }

    #[test]
    fn what_a_doctor_was_handed_is_quoted_and_never_ends_a_string() {
        let mut report = Report::new("doctor");
        report.push(
            "probe",
            "The \"probe\"",
            Finding::ok("line\nbreak\ttab \\ \u{1b} é").shown("\"", "\"}]}"),
        );
        let line = report.json().to_string();
        assert!(line.contains(r#""title":"The \"probe\"""#), "{line}");
        assert!(
            line.contains(r#""what":"line\nbreak\ttab \\ \u001b é""#),
            "{line}"
        );
        assert!(line.contains(r#"{"name":"\"","value":"\"}]}"}"#), "{line}");
        let read: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(read["checks"][0]["what"], "line\nbreak\ttab \\ \u{1b} é");
    }

    #[test]
    fn an_application_s_object_is_the_last_key_written_as_the_application_wrote_it() {
        let mut report = Report::new("doctor");
        report
            .set_extension("{ \"peers\": [ 2, 1.50 ], \"zone\": \"eu west\" }")
            .unwrap();
        let object = r#"{"peers":[2,1.50],"zone":"eu west"}"#;
        assert_eq!(
            report.json().to_string(),
            format!(
                r#"{{"version":1,"name":"doctor","status":"skip","checks":[],"extension":{object}}}"#
            )
        );
        assert_eq!(
            format!("{:#}", report.json()),
            format!(
                "{{\n  \"version\": 1,\n  \"name\": \"doctor\",\n  \"status\": \"skip\",\n  \"checks\": [],\n  \"extension\": {object}\n}}"
            )
        );
        assert_eq!(
            serde_json::to_string(&report).unwrap(),
            report.json().to_string()
        );
        let read: Value = serde_json::from_str(&report.json().to_string()).unwrap();
        assert_eq!(
            read["extension"],
            json!({ "peers": [2, 1.5], "zone": "eu west" })
        );
        assert!(
            !Report::new("doctor")
                .json()
                .to_string()
                .contains("extension")
        );
    }
}
