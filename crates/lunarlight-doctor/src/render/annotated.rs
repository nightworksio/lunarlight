//! A report as the annotations of a check run, which a forge shows on the
//! lines of the change under review.

use std::fmt;

use serde::Serialize;

use super::message;
use crate::location::Location;
use crate::report::{Checked, Report};
use crate::status::Status;

/// A report as the annotations of a check run, and the checks no
/// annotation is of.
///
/// ```text
/// {"placed":[{"path":"app.toml","line":9,"column":null,"level":"failure","title":"acme doctor: The cache","message":"The cache is kept in memcached.…"}],"unplaced":["cache.key"]}
/// ```
///
/// Each check that did not simply hold is one annotation, in the order of
/// the report, as each is one annotation of a run on GitHub Actions
/// ([`Github`](crate::Github)) and one issue of a Code Quality report.
///
/// | Status | `level`   |
/// |--------|-----------|
/// | `fail` | `failure` |
/// | `warn` | `warning` |
/// | `skip` | `notice`  |
///
/// A check that holds is no annotation: an annotation is for what a person
/// should look at. A skipped check is one, so that a check nobody ran
/// shows on the change and is not taken for a pass.
///
/// # Where an annotation is
///
/// A check run takes an annotation only with a file and a line. So:
///
/// - a finding that points at a line is on that line, and on its column
///   where it names one, the one column it starts and ends on;
/// - a finding about a whole file is on line 1 of the file;
/// - a finding that points at no file is no annotation, and neither is one
///   whose file is not written from the root, which is absolute, on a
///   drive or climbs out by `..`
///   ([`Location::is_within_root`](crate::Location::is_within_root)). It
///   is one of [`unplaced`](Self::unplaced), for the caller to say in the
///   run's summary, unless [`unplaced_at`](Self::unplaced_at) names a file
///   to put it at, on line 1.
///
/// So every check of the report either holds, is one of
/// [`placed`](Self::placed) or is one of [`unplaced`](Self::unplaced), and
/// none is left out unsaid.
///
/// # What an annotation says
///
/// Its title is the doctor's name and the check's title, and its message
/// the finding's `what`, `means` and `todo` and then each piece of
/// evidence, one to a line, each credential redacted, as an annotation of
/// a run on GitHub Actions says them.
///
/// # How it is handed over
///
/// Written with `{}` it is one line of JSON, and with `{:#}` it is
/// indented: `placed`, each annotation as its `path`, `line`, `column`,
/// `level`, `title` and `message`, and `unplaced`, the id of each check
/// that is none. A program in any language reads that and sends each
/// record to the forge by its own client. With the `forge` feature each
/// is a `lunarlight_forge::Annotation` as well, as
/// `lunarlight_forge::CheckRunEdit::annotations` takes them.
///
/// # What a forge still refuses
///
/// Nothing here cuts a text or changes a path beyond what a
/// [`Location`] writes as `/`. GitHub takes a path
/// written from the repository's root, a message of at most 64 KB and a
/// title of at most 255 characters, and refuses the whole change of a run
/// that holds another: the forge crate refuses it by a kind before it is
/// sent. A doctor whose findings may be that long says less in them.
#[derive(Debug, Clone, Copy)]
pub struct Annotated<'a> {
    report: &'a Report,
    unplaced: Option<&'a str>,
}

impl<'a> Annotated<'a> {
    pub(crate) const fn of(report: &'a Report) -> Self {
        Self {
            report,
            unplaced: None,
        }
    }

    /// The same, with each finding that points at no file put on line 1 of
    /// `file`, such as the doctor's config, so that it is shown too.
    /// [`unplaced`](Self::unplaced) is then empty.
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

    /// Each check that is an annotation, in the order of the report, with
    /// where it is and what it says.
    #[must_use]
    pub fn placed(&self) -> Vec<Placed<'a>> {
        self.report
            .checks()
            .iter()
            .filter_map(|checked| self.place(checked))
            .collect()
    }

    /// Each check that did not simply hold and that no annotation is of,
    /// as it points at no file and [`unplaced_at`](Self::unplaced_at)
    /// names none, in the order of the report.
    #[must_use]
    pub fn unplaced(&self) -> Vec<&'a Checked> {
        super::unplaced(self.report, self.unplaced)
    }

    /// The annotations, in the order of the report, as
    /// `lunarlight_forge::CheckRunEdit::annotations` takes them.
    #[cfg(feature = "forge")]
    #[must_use]
    pub fn annotations(&self) -> Vec<lunarlight_forge::Annotation> {
        self.placed().iter().map(Placed::annotation).collect()
    }

    /// The annotation of `checked`, where it is one.
    fn place(&self, checked: &'a Checked) -> Option<Placed<'a>> {
        let level = level(checked.finding().status())?;
        let location = super::placed(checked);
        Some(Placed {
            checked,
            path: location.map(Location::file).or(self.unplaced)?,
            line: location.and_then(Location::line).unwrap_or(1),
            column: location.and_then(Location::column),
            level,
            title: format!("{}: {}", self.report.name(), checked.title()),
            message: message(checked),
        })
    }
}

impl fmt::Display for Annotated<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (placed, unplaced) = (self.placed(), self.unplaced());
        let written = Written {
            placed: placed.iter().map(Placed::record).collect(),
            unplaced: unplaced.iter().map(|checked| checked.id()).collect(),
        };
        // Writing a list of strings and numbers to a `String` has nothing
        // in it that can fail, so the error is mapped rather than given a
        // variant no caller could ever see.
        let written = if f.alternate() {
            serde_json::to_string_pretty(&written)
        } else {
            serde_json::to_string(&written)
        };
        f.write_str(&written.map_err(|_| fmt::Error)?)
    }
}

/// The report as it is written: the annotations, and the ids of the
/// checks that are none.
#[derive(Serialize)]
struct Written<'a> {
    placed: Vec<Record<'a>>,
    unplaced: Vec<&'a str>,
}

/// One annotation as it is written, with every key.
#[derive(Serialize)]
struct Record<'a> {
    path: &'a str,
    line: u32,
    column: Option<u32>,
    level: &'static str,
    title: &'a str,
    message: &'a str,
}

/// How loud the annotation of a check of `status` is, as GitHub names the
/// level of an annotation of a check run, where it has one.
///
/// It is GitHub's word and no type of the forge crate's, so that a report
/// is written with no forge's client in the build.
const fn level(status: Status) -> Option<&'static str> {
    match status {
        Status::Fail => Some("failure"),
        Status::Warn => Some("warning"),
        Status::Skip => Some("notice"),
        Status::Ok => None,
    }
}

/// One check as an annotation: where it is and what it says.
#[derive(Debug, Clone)]
pub struct Placed<'a> {
    checked: &'a Checked,
    path: &'a str,
    line: u32,
    column: Option<u32>,
    level: &'static str,
    title: String,
    message: String,
}

impl<'a> Placed<'a> {
    /// The check it is of.
    #[must_use]
    pub const fn checked(&self) -> &'a Checked {
        self.checked
    }

    /// The file it is in: the finding's, or the one
    /// [`Annotated::unplaced_at`] names.
    #[must_use]
    pub const fn path(&self) -> &'a str {
        self.path
    }

    /// The line it is on, counted from one: the finding's, or line 1 where
    /// the finding names none.
    #[must_use]
    pub const fn line(&self) -> u32 {
        self.line
    }

    /// The column it starts and ends on, counted from one, where the
    /// finding names one.
    #[must_use]
    pub const fn column(&self) -> Option<u32> {
        self.column
    }

    /// How loud it is, as GitHub names the level of an annotation of a
    /// check run: `failure`, `warning`, or `notice` for a check that was
    /// skipped.
    #[must_use]
    pub const fn level(&self) -> &'static str {
        self.level
    }

    /// Its title: the doctor's name and the check's title.
    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    /// What it says: the finding's sentences and its evidence, one to a
    /// line, each credential redacted.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }

    /// It as the forge crate takes one.
    #[cfg(feature = "forge")]
    #[must_use]
    pub fn annotation(&self) -> lunarlight_forge::Annotation {
        use lunarlight_forge::{Annotation, AnnotationLevel};

        // A check that holds is never placed, so it is here only to have
        // every status answered.
        let level = match self.checked.finding().status() {
            Status::Fail => AnnotationLevel::Failure,
            Status::Warn => AnnotationLevel::Warning,
            Status::Skip | Status::Ok => AnnotationLevel::Notice,
        };
        let annotation =
            Annotation::new(self.path, self.line, level, &self.message).title(&self.title);
        match self.column {
            Some(column) => annotation.columns(column, column),
            None => annotation,
        }
    }

    /// It as it is written.
    fn record(&self) -> Record<'_> {
        Record {
            path: self.path,
            line: self.line,
            column: self.column,
            level: self.level,
            title: &self.title,
            message: &self.message,
        }
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_secret::Secret;
    use lunarlight_testkit::fits;
    use serde_json::{Value, json};

    use super::*;
    use crate::finding::Finding;
    use crate::render::testing::{SPECIMEN_KEY, specimen};

    /// The ids of `checks`.
    fn ids(checks: &[&Checked]) -> Vec<String> {
        checks
            .iter()
            .map(|checked| checked.id().to_owned())
            .collect()
    }

    /// What `annotated` writes, read as JSON.
    fn read(annotated: Annotated<'_>) -> Value {
        serde_json::from_str(&annotated.to_string()).unwrap()
    }

    /// A report with a check of every status, each pointing where its id
    /// says.
    fn pointed() -> Report {
        let mut report = Report::new("doctor");
        report.push("held", "Holds", Finding::ok("fine"));
        report.push("nowhere", "No file", Finding::fail("what", "means", "todo"));
        report.push(
            "whole",
            "A whole file",
            Finding::warn("what", "means", "todo").at(Location::in_file("config/app.toml")),
        );
        report.push(
            "line",
            "A line",
            Finding::fail("what", "means", "todo").at(Location::at_line("config/app.toml", 3)),
        );
        report.push(
            "column",
            "A column",
            Finding::skip("why").at(Location::at_column("config/app.toml", 4, 7)),
        );
        report.push("skipped", "Not run", Finding::skip("why"));
        report
    }

    #[test]
    fn each_check_that_did_not_simply_hold_and_points_at_a_file_is_one_annotation() {
        assert_eq!(
            specimen().annotated().to_string(),
            "{\"placed\":[\
            {\"path\":\"app.toml\",\"line\":12,\"column\":1,\"level\":\"warning\",\
            \"title\":\"acme doctor: The cache's write attempts\",\
            \"message\":\"cache.attempts is set above its default.\\n\
            A write that keeps failing is tried more times.\\n\
            Set it back where nothing needs it.\\ncache.attempts: 12\"},\
            {\"path\":\"app.toml\",\"line\":9,\"column\":null,\"level\":\"failure\",\
            \"title\":\"acme doctor: The cache\",\
            \"message\":\"The cache is kept in memcached, which this host has no client for.\\n\
            Nothing is cached, so every answer is worked out again.\\n\
            Set [cache] kind to redis or memory.\\ncache.kind: memcached\\n\
            cache.url: memcached://[REDACTED:CACHE_PASSWORD]@cache.example\\n\
            CACHE_TOKEN: [REDACTED]\"}],\
            \"unplaced\":[\"cache.key\"]}"
        );
    }

    #[test]
    fn a_finding_is_on_its_line_or_on_the_first_of_its_file() {
        let report = pointed();
        let annotated = report.annotated();
        let failed = "what\nmeans\ntodo";
        assert_eq!(
            read(annotated),
            json!({
                "placed": [
                    { "path": "config/app.toml", "line": 1, "column": null, "level": "warning",
                      "title": "doctor: A whole file", "message": failed },
                    { "path": "config/app.toml", "line": 3, "column": null, "level": "failure",
                      "title": "doctor: A line", "message": failed },
                    { "path": "config/app.toml", "line": 4, "column": 7, "level": "notice",
                      "title": "doctor: A column", "message": "why" },
                ],
                "unplaced": ["nowhere", "skipped"],
            })
        );
        let placed = annotated.placed();
        let said: Vec<_> = placed
            .iter()
            .map(|one| {
                (
                    one.checked().id(),
                    one.path(),
                    one.line(),
                    one.column(),
                    one.level(),
                    one.title(),
                    one.message(),
                )
            })
            .collect();
        assert_eq!(
            said,
            [
                (
                    "whole",
                    "config/app.toml",
                    1,
                    None,
                    "warning",
                    "doctor: A whole file",
                    failed
                ),
                (
                    "line",
                    "config/app.toml",
                    3,
                    None,
                    "failure",
                    "doctor: A line",
                    failed
                ),
                (
                    "column",
                    "config/app.toml",
                    4,
                    Some(7),
                    "notice",
                    "doctor: A column",
                    "why"
                ),
            ]
        );
        assert_eq!(ids(&annotated.unplaced()), ["nowhere", "skipped"]);
    }

    #[test]
    fn a_finding_that_points_at_no_file_is_put_at_the_file_named() {
        let report = pointed();
        let annotated = report.annotated();
        let put = annotated.unplaced_at("doctor.toml");
        let located = report.annotated().located(Some("doctor.toml"));
        assert_eq!(located.to_string(), put.to_string());
        let bare = report.annotated().located(None);
        assert_eq!(bare.to_string(), report.annotated().to_string());
        let written = read(put);
        let placed = written["placed"].as_array().unwrap();
        let at: Vec<_> = placed
            .iter()
            .map(|one| (one["path"].as_str().unwrap(), one["line"].as_u64().unwrap()))
            .collect();
        assert_eq!(
            at,
            [
                ("doctor.toml", 1),
                ("config/app.toml", 1),
                ("config/app.toml", 3),
                ("config/app.toml", 4),
                ("doctor.toml", 1),
            ]
        );
        assert_eq!(placed[0]["level"], "failure");
        assert_eq!(placed[0]["column"], Value::Null);
        assert_eq!(placed[4]["title"], "doctor: Not run");
        assert_eq!(written["unplaced"], json!([]));
        assert_eq!(put.unplaced(), Vec::<&Checked>::new());
        // The first is as it was: naming a file makes another.
        assert_eq!(annotated.placed().len(), 3);
    }

    #[test]
    fn a_finding_whose_file_is_not_written_from_the_root_is_placed_as_one_with_none() {
        let mut report = Report::new("doctor");
        for (id, file) in [
            ("home", "/home/someone/app.toml"),
            ("drive", "C:\\work\\app.toml"),
            ("up", "config/../../app.toml"),
            ("within", "config\\app.toml"),
        ] {
            report.push(
                id,
                id,
                Finding::fail("what", "means", "todo").at(Location::at_line(file, 3)),
            );
        }
        let annotated = report.annotated();
        assert_eq!(ids(&annotated.unplaced()), ["home", "drive", "up"]);
        let placed: Vec<_> = annotated
            .placed()
            .iter()
            .map(|one| (one.path(), one.line()))
            .collect();
        assert_eq!(placed, [("config/app.toml", 3)]);
        let put = annotated.unplaced_at("doctor.toml");
        let placed: Vec<_> = put
            .placed()
            .iter()
            .map(|one| (one.path(), one.line()))
            .collect();
        assert_eq!(
            placed,
            [
                ("doctor.toml", 1),
                ("doctor.toml", 1),
                ("doctor.toml", 1),
                ("config/app.toml", 3)
            ]
        );
        assert_eq!(
            report.github().to_string().lines().next(),
            Some("::error title=doctor%3A home::what%0Ameans%0Atodo")
        );
    }

    #[test]
    fn every_check_holds_or_is_placed_or_is_unplaced() {
        let report = pointed();
        for annotated in [
            report.annotated(),
            report.annotated().unplaced_at("doctor.toml"),
        ] {
            let counted = [
                report.count(Status::Ok),
                annotated.placed().len(),
                annotated.unplaced().len(),
            ];
            assert_eq!(counted.iter().sum::<usize>(), report.checks().len());
        }
    }

    #[test]
    fn a_report_that_holds_annotates_nothing() {
        let mut report = Report::new("doctor");
        assert_eq!(
            report.annotated().to_string(),
            r#"{"placed":[],"unplaced":[]}"#
        );
        report.push(
            "a",
            "A",
            Finding::ok("fine").at(Location::in_file("app.toml")),
        );
        let annotated = report.annotated().unplaced_at("doctor.toml");
        assert_eq!(annotated.to_string(), r#"{"placed":[],"unplaced":[]}"#);
    }

    #[test]
    fn it_is_one_line_or_indented() {
        let report = pointed();
        let annotated = report.annotated();
        let line = annotated.to_string();
        let indented = format!("{annotated:#}");
        assert!(!line.contains('\n'), "{line}");
        assert!(indented.starts_with("{\n  \"placed\": [\n"), "{indented}");
        assert_eq!(
            serde_json::from_str::<Value>(&indented).unwrap(),
            read(annotated)
        );
    }

    #[test]
    fn a_writer_that_fails_stops_it_with_its_error() {
        let report = pointed();
        let whole = report.annotated().to_string().len();
        for room in 0..whole {
            assert!(!fits(&report.annotated(), room), "{room}");
        }
        assert!(fits(&report.annotated(), whole));
    }

    #[test]
    fn no_credential_is_in_an_annotation() {
        let mut report = Report::new("doctor");
        report.push(
            "key",
            "A key",
            Finding::skip("held")
                .at(Location::in_file("app.toml"))
                .shown("key", Secret::new(SPECIMEN_KEY)),
        );
        let annotated = report.annotated();
        assert_eq!(annotated.placed()[0].message(), "held\nkey: [REDACTED]");
        assert!(!annotated.to_string().contains(SPECIMEN_KEY));
        assert!(!format!("{:?}", annotated.placed()).contains(SPECIMEN_KEY));
        assert!(!format!("{annotated:?}").contains(SPECIMEN_KEY));
    }

    #[cfg(feature = "forge")]
    #[test]
    fn each_is_an_annotation_as_the_forge_crate_takes_one() {
        use lunarlight_forge::{Annotation, AnnotationLevel};

        let report = pointed();
        let annotated = report.annotated().unplaced_at("doctor.toml");
        let failed = "what\nmeans\ntodo";
        let at = |path, line, level, message, title| {
            Annotation::new(path, line, level, message).title(title)
        };
        assert_eq!(
            annotated.annotations(),
            [
                at(
                    "doctor.toml",
                    1,
                    AnnotationLevel::Failure,
                    failed,
                    "doctor: No file"
                ),
                at(
                    "config/app.toml",
                    1,
                    AnnotationLevel::Warning,
                    failed,
                    "doctor: A whole file"
                ),
                at(
                    "config/app.toml",
                    3,
                    AnnotationLevel::Failure,
                    failed,
                    "doctor: A line"
                ),
                at(
                    "config/app.toml",
                    4,
                    AnnotationLevel::Notice,
                    "why",
                    "doctor: A column"
                )
                .columns(7, 7),
                at(
                    "doctor.toml",
                    1,
                    AnnotationLevel::Notice,
                    "why",
                    "doctor: Not run"
                ),
            ]
        );
        assert_eq!(annotated.placed()[3].annotation().path(), "config/app.toml");
        // The level each is written with is the forge crate's name of the
        // level it is handed over with.
        let written: Vec<_> = annotated.placed().iter().map(Placed::level).collect();
        assert_eq!(
            written,
            [
                AnnotationLevel::Failure.name(),
                AnnotationLevel::Warning.name(),
                AnnotationLevel::Failure.name(),
                AnnotationLevel::Notice.name(),
                AnnotationLevel::Notice.name(),
            ]
        );
    }
}
