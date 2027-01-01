//! A report as GitLab's Code Quality report.

use std::fmt;

use serde::Serialize;

use super::fingerprint::fingerprints;
use super::message;
use crate::report::{Checked, Report};
use crate::status::Status;

/// A report as the JSON of GitLab's Code Quality report, which a merge
/// request shows each finding of on its line.
///
/// ```text
/// [{"description":"The cache is kept in memcached.…","check_name":"cache.kind","fingerprint":"5d0c…","severity":"major","location":{"path":"app.toml","lines":{"begin":9}}}]
/// ```
///
/// Each check that did not simply hold is one issue, in the order of the
/// report, as each is one annotation ([`Github`](crate::Github)): an issue
/// is what a merge request shows, and one that is gone is shown as
/// resolved.
///
/// | Status | `severity` |
/// |--------|------------|
/// | `fail` | `major`    |
/// | `warn` | `minor`    |
/// | `skip` | `info`     |
///
/// An issue's `description` is the finding's `what`, `means` and `todo`
/// and then each piece of evidence, one to a line, as an annotation says
/// them, with each credential redacted; its `check_name` is the check's
/// id. Its `fingerprint` is the finding's, the SHA-256 of the doctor's
/// name, the check's id, its file, its `what` and how many checks that say
/// the same with that id and file come before it, the same as in
/// [`Sarif`](crate::Sarif). GitLab
/// tells a finding it has seen from a new one by it, and it stays while
/// lines are added above the finding.
///
/// GitLab takes an issue only with a file and a line, so an issue is
/// located at the line its finding points at, or at line 1 of the file
/// where the finding is about the whole file. A finding that points at no
/// file, or at one not written from the root
/// ([`Location::is_within_root`](crate::Location::is_within_root)), is no
/// issue, unless [`unplaced_at`](Self::unplaced_at) names a file
/// to put it at; each such check is one of [`unplaced`](Self::unplaced),
/// for the caller to say elsewhere, such as in the job's log, so that
/// every check of the report either holds, is an issue or is named there,
/// and none is left out unsaid.
///
/// The report is a list of issues and nothing beside them, so the
/// application's own object ([`Report::set_extension`]) has no place in it
/// and is not written.
///
/// Written with `{}` the report is one line, and with `{:#}` it is
/// indented.
#[derive(Debug, Clone, Copy)]
pub struct CodeQuality<'a> {
    report: &'a Report,
    unplaced: Option<&'a str>,
}

impl<'a> CodeQuality<'a> {
    pub(crate) const fn of(report: &'a Report) -> Self {
        Self {
            report,
            unplaced: None,
        }
    }

    /// The report with each finding that points at no file located at
    /// line 1 of `file`, such as the doctor's config, so that it is shown
    /// too.
    #[must_use]
    pub const fn unplaced_at(self, file: &'a str) -> Self {
        Self {
            unplaced: Some(file),
            ..self
        }
    }

    /// The same, placed where a caller has a file to place it at:
    /// `unplaced` as [`unplaced_at`](Self::unplaced_at).
    #[must_use]
    pub const fn located(self, unplaced: Option<&'a str>) -> Self {
        Self { unplaced, ..self }
    }

    /// Each check that did not simply hold and that no issue is of, as it
    /// points at no file and [`unplaced_at`](Self::unplaced_at) names
    /// none, in the order of the report: the checks
    /// [`Annotated::unplaced`](crate::Annotated::unplaced) names.
    #[must_use]
    pub fn unplaced(&self) -> Vec<&'a Checked> {
        super::unplaced(self.report, self.unplaced)
    }
}

impl fmt::Display for CodeQuality<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let issues = issues(self.report, self.unplaced);
        // Writing a list of strings and numbers to a `String` has nothing
        // in it that can fail, so the error is mapped rather than given a
        // variant no caller could ever see.
        let written = if f.alternate() {
            serde_json::to_string_pretty(&issues)
        } else {
            serde_json::to_string(&issues)
        };
        f.write_str(&written.map_err(|_| fmt::Error)?)
    }
}

/// One issue, with the keys GitLab requires, in the order its
/// documentation lists them.
#[derive(Serialize)]
struct Issue<'a> {
    description: String,
    check_name: &'a str,
    fingerprint: String,
    severity: &'static str,
    location: Place<'a>,
}

#[derive(Serialize)]
struct Place<'a> {
    path: &'a str,
    lines: Lines,
}

#[derive(Serialize)]
struct Lines {
    begin: u32,
}

/// The issues of `report`, with each finding that points at no file at
/// `unplaced`, where it names one.
fn issues<'a>(report: &'a Report, unplaced: Option<&'a str>) -> Vec<Issue<'a>> {
    report
        .checks()
        .iter()
        .zip(fingerprints(report))
        .filter_map(|(checked, fingerprint)| {
            let severity = severity(checked.finding().status())?;
            Some(Issue {
                description: message(checked),
                check_name: checked.id(),
                fingerprint,
                severity,
                location: place(checked, unplaced)?,
            })
        })
        .collect()
}

/// The severity of the issue of a check of `status`, where it is one.
const fn severity(status: Status) -> Option<&'static str> {
    match status {
        Status::Fail => Some("major"),
        Status::Warn => Some("minor"),
        Status::Skip => Some("info"),
        Status::Ok => None,
    }
}

/// Where the issue of `checked` is: the line its finding points at, line
/// 1 of its file, or line 1 of `unplaced`.
fn place<'a>(checked: &'a Checked, unplaced: Option<&'a str>) -> Option<Place<'a>> {
    let location = super::placed(checked);
    Some(Place {
        path: location.map(crate::location::Location::file).or(unplaced)?,
        lines: Lines {
            begin: location
                .and_then(crate::location::Location::line)
                .unwrap_or(1),
        },
    })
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

    fn read(report: CodeQuality<'_>) -> Value {
        serde_json::from_str(&report.to_string()).unwrap()
    }

    #[test]
    fn each_check_that_did_not_simply_hold_and_points_at_a_file_is_an_issue() {
        let report = specimen();
        let printed = fingerprints(&report);
        assert_eq!(
            read(report.code_quality()),
            json!([
                {
                    "description": "cache.attempts is set above its default.\nA write that keeps failing is tried more times.\nSet it back where nothing needs it.\ncache.attempts: 12",
                    "check_name": "cache.attempts",
                    "fingerprint": printed[1],
                    "severity": "minor",
                    "location": { "path": "app.toml", "lines": { "begin": 12 } },
                },
                {
                    "description": "The cache is kept in memcached, which this host has no client for.\nNothing is cached, so every answer is worked out again.\nSet [cache] kind to redis or memory.\ncache.kind: memcached\ncache.url: memcached://[REDACTED:CACHE_PASSWORD]@cache.example\nCACHE_TOKEN: [REDACTED]",
                    "check_name": "cache.kind",
                    "fingerprint": printed[2],
                    "severity": "major",
                    "location": { "path": "app.toml", "lines": { "begin": 9 } },
                },
            ])
        );
    }

    #[test]
    fn a_finding_that_points_at_no_file_is_placed_where_the_caller_says() {
        let report = specimen();
        let issues = read(report.code_quality().unplaced_at("doctor.toml"));
        let located = report.code_quality().located(Some("doctor.toml"));
        assert_eq!(read(located), issues);
        assert_eq!(issues.as_array().unwrap().len(), 3);
        assert_eq!(
            issues[2],
            json!({
                "description": "CACHE_KEY is not set here, so nothing that reads it was checked.\nRun the doctor where it is set.",
                "check_name": "cache.key",
                "fingerprint": fingerprints(&report)[3],
                "severity": "info",
                "location": { "path": "doctor.toml", "lines": { "begin": 1 } },
            })
        );
    }

    #[test]
    fn a_check_that_is_no_issue_is_named_apart_unless_a_file_is_named() {
        let report = specimen();
        let ids = |checks: Vec<&Checked>| {
            checks
                .iter()
                .map(|checked| checked.id().to_owned())
                .collect::<Vec<_>>()
        };
        let issues = report.code_quality();
        assert_eq!(ids(issues.unplaced()), ["cache.key"]);
        assert_eq!(read(issues).as_array().unwrap().len(), 2);
        assert_eq!(ids(issues.unplaced_at("doctor.toml").unplaced()), [""; 0]);
        assert_eq!(ids(report.annotated().unplaced()), ids(issues.unplaced()));
        let mut held = Report::new("doctor");
        held.push("a", "A", Finding::ok("fine"));
        assert_eq!(ids(held.code_quality().unplaced()), [""; 0]);
    }

    #[test]
    fn an_issue_about_a_whole_file_is_at_its_first_line() {
        let mut report = Report::new("doctor");
        report.push(
            "a",
            "A",
            Finding::warn("what", "means", "todo").at(Location::in_file("a.toml")),
        );
        report.push(
            "b",
            "B",
            Finding::skip("why").at(Location::at_column("b.toml", 4, 2)),
        );
        let fingerprints = fingerprints(&report);
        assert_eq!(
            report.code_quality().to_string(),
            format!(
                concat!(
                    r#"[{{"description":"what\nmeans\ntodo","check_name":"a","fingerprint":"{}","#,
                    r#""severity":"minor","location":{{"path":"a.toml","lines":{{"begin":1}}}}}},"#,
                    r#"{{"description":"why","check_name":"b","fingerprint":"{}","#,
                    r#""severity":"info","location":{{"path":"b.toml","lines":{{"begin":4}}}}}}]"#,
                ),
                fingerprints[0], fingerprints[1]
            )
        );
    }

    #[test]
    fn a_report_that_holds_has_no_issue() {
        let mut report = Report::new("doctor");
        assert_eq!(report.code_quality().to_string(), "[]");
        assert_eq!(format!("{:#}", report.code_quality()), "[]");
        report.push("a", "A", Finding::ok("fine").at(Location::in_file("a")));
        assert_eq!(report.code_quality().unplaced_at("b").to_string(), "[]");
    }

    #[test]
    fn the_indented_report_says_what_the_one_line_says() {
        let report = specimen();
        let indented = format!("{:#}", report.code_quality());
        assert!(indented.starts_with("[\n  {\n    \"description\""));
        assert_eq!(
            serde_json::from_str::<Value>(&indented).unwrap(),
            read(report.code_quality())
        );
    }

    #[test]
    fn no_credential_is_in_the_report() {
        let mut report = specimen();
        report.push(
            "key",
            "A key",
            Finding::fail("held", "means", "todo")
                .shown("key", Secret::new(SPECIMEN_KEY))
                .at(Location::in_file("a")),
        );
        let issues = report.code_quality().to_string();
        assert!(!issues.contains(SPECIMEN_KEY));
        assert!(issues.contains(r#""description":"held\nmeans\ntodo\nkey: [REDACTED]""#));
    }

    #[test]
    fn a_writer_that_fails_stops_the_report_with_its_error() {
        let report = specimen();
        let whole = report.code_quality().to_string().len();
        assert!(!fits(&report.code_quality(), whole - 1));
        assert!(fits(&report.code_quality(), whole));
    }
}
