//! A report as annotations on a GitHub Actions run.

use std::fmt;

use lunarlight_ci::{Annotation, Level};

use super::message;
use crate::report::{Checked, Report};
use crate::status::Status;

/// A report as GitHub Actions workflow commands: one annotation for each
/// check that did not simply hold.
///
/// ```text
/// ::error title=acme doctor%3A The cache,file=app.toml,line=9::The cache is kept in memcached.%0ANothing is cached.
/// ```
///
/// A failure is an `error`, a warning is a `warning` and a skipped check is
/// a `notice`, so that a check nobody ran shows on the run and is not taken
/// for a pass. A check that holds writes nothing: an annotation is for what
/// a person should look at, and a run shows only the first ten of each
/// kind.
///
/// The annotation is titled with the doctor's name and the check's title.
/// Its message is the finding's `what`, `means` and `todo` and then each
/// piece of evidence, one to a line. A finding that points at a file puts
/// its annotation there, as `file`, `line` and `col`, and GitHub shows it
/// on that line of the change under review; that works only for a path
/// written from the repository's root, so a finding whose file is not
/// ([`Location::is_within_root`](crate::Location::is_within_root)) is
/// written with no file, as one that points at none.
///
/// # One check is one command
///
/// The runner reads a line that starts with `::` as a command, and a
/// finding quotes what the doctor was handed. So each annotation is written
/// as a `lunarlight_ci::Annotation`: every control and format character but
/// a tab and the ends of lines is dropped from the message, the title and
/// the file, as a log drops them, so that no escape sequence reaches the
/// log and nothing unseen changes what a line reads as. Then `%`, carriage
/// return and line feed are escaped in all three, and `:` and `,` in the
/// title and the file as well, which are properties and end at either. A
/// line break in a value then stays inside its annotation and cannot begin
/// another command, and a file's name cannot add a property of its own.
///
/// Print this only where the run is on Actions (`GITHUB_ACTIONS` is
/// `true`): anywhere else it is noise. Whether it is, is the application's
/// to read; no component reads the environment.
#[derive(Debug, Clone, Copy)]
pub struct Github<'a> {
    report: &'a Report,
}

impl<'a> Github<'a> {
    pub(crate) const fn of(report: &'a Report) -> Self {
        Self { report }
    }
}

impl fmt::Display for Github<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for checked in self.report.checks() {
            let Some(level) = level(checked.finding().status()) else {
                continue;
            };
            let title = format!("{}: {}", self.report.name(), checked.title());
            let message = message(checked);
            writeln!(f, "{}", annotation(level, &title, &message, checked))?;
        }
        Ok(())
    }
}

/// How loud the annotation of a check of `status` is, where it has one.
const fn level(status: Status) -> Option<Level> {
    match status {
        Status::Fail => Some(Level::Error),
        Status::Warn => Some(Level::Warning),
        Status::Skip => Some(Level::Notice),
        Status::Ok => None,
    }
}

/// The annotation of `checked`: titled `title`, saying `message`, and
/// placed where its finding points, where it points at a file.
fn annotation<'a>(
    level: Level,
    title: &'a str,
    message: &'a str,
    checked: &'a Checked,
) -> Annotation<'a> {
    let mut annotation = Annotation::new(level, message).title(title);
    if let Some(location) = super::placed(checked) {
        annotation = annotation.file(location.file());
        if let Some(line) = location.line() {
            annotation = annotation.line(line.into());
        }
        if let Some(column) = location.column() {
            annotation = annotation.column(column.into());
        }
    }
    annotation
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::finding::Finding;
    use lunarlight_ci::{escape_message, escape_property};
    use lunarlight_secret::Secret;

    use crate::location::Location;
    use lunarlight_testkit::fits;

    use crate::render::testing::{SPECIMEN_KEY, specimen};

    #[test]
    fn each_check_that_did_not_simply_hold_is_one_annotation() {
        assert_eq!(
            specimen().github().to_string(),
            "\
::warning title=acme doctor%3A The cache's write attempts,file=app.toml,line=12,col=1::cache.attempts is set above its default.%0AA write that keeps failing is tried more times.%0ASet it back where nothing needs it.%0Acache.attempts: 12
::error title=acme doctor%3A The cache,file=app.toml,line=9::The cache is kept in memcached, which this host has no client for.%0ANothing is cached, so every answer is worked out again.%0ASet [cache] kind to redis or memory.%0Acache.kind: memcached%0Acache.url: memcached://[REDACTED:CACHE_PASSWORD]@cache.example%0ACACHE_TOKEN: [REDACTED]
::notice title=acme doctor%3A The cache's key::CACHE_KEY is not set here, so nothing that reads it was checked.%0ARun the doctor where it is set.
"
        );
    }

    #[test]
    fn a_writer_that_fails_stops_the_annotations_with_its_error() {
        let report = specimen();
        let whole = report.github().to_string().len();
        for room in 0..whole {
            assert!(!fits(&report.github(), room), "{room}");
        }
        assert!(fits(&report.github(), whole));
    }

    #[test]
    fn no_credential_is_in_an_annotation() {
        let mut report = specimen();
        report.push(
            "key",
            "A key",
            Finding::skip("held").shown("key", Secret::new(SPECIMEN_KEY)),
        );
        let annotated = report.github().to_string();
        assert!(!annotated.contains(SPECIMEN_KEY));
        assert!(annotated.ends_with("::held%0Akey: [REDACTED]\n"));
    }

    #[test]
    fn an_annotation_is_placed_where_the_finding_points() {
        let mut report = Report::new("doctor");
        let fail = |location| Finding::fail("what", "means", "todo").at(location);
        report.push("a", "A", fail(Location::in_file("config/app.toml")));
        report.push("b", "B", fail(Location::at_line("config/app.toml", 3)));
        report.push("c", "C", fail(Location::at_column("config/app.toml", 3, 7)));
        assert_eq!(
            report.github().to_string(),
            "\
::error title=doctor%3A A,file=config/app.toml::what%0Ameans%0Atodo
::error title=doctor%3A B,file=config/app.toml,line=3::what%0Ameans%0Atodo
::error title=doctor%3A C,file=config/app.toml,line=3,col=7::what%0Ameans%0Atodo
"
        );
    }

    #[test]
    fn a_files_name_cannot_add_a_property_or_end_the_properties() {
        let mut report = Report::new("doctor");
        report.push(
            "a",
            "A",
            Finding::skip("what").at(Location::at_line(
                "a,line=1,title=forged::error 50%\r\n.toml",
                3,
            )),
        );
        assert_eq!(
            report.github().to_string(),
            "::notice title=doctor%3A A,file=a%2Cline=1%2Ctitle=forged%3A%3Aerror 50%25%0D%0A.toml,line=3::what\n"
        );
    }

    #[test]
    fn a_report_that_holds_annotates_nothing() {
        let mut report = Report::new("doctor");
        assert_eq!(report.github().to_string(), "");
        report.push(
            "a",
            "A",
            Finding::ok("fine")
                .at(Location::in_file("app.toml"))
                .shown("seen", "it"),
        );
        assert_eq!(report.github().to_string(), "");
    }

    #[test]
    fn a_message_stays_one_workflow_command() {
        // What a server could echo back.
        assert_eq!(
            escape_message("100% done\r\n::error::forged"),
            "100%25 done%0D%0A::error::forged"
        );
        let mut report = Report::new("doctor");
        report.push(
            "probe",
            "The probe",
            Finding::fail(
                "100% done\r\n::error::forged",
                "50%25 is not an escape, yet",
                "a, b: c",
            )
            .shown("answer::", "line\nbreak"),
        );
        assert_eq!(
            report.github().to_string(),
            "::error title=doctor%3A The probe::100%25 done%0D%0A::error::forged%0A50%2525 is not an escape, yet%0Aa, b: c%0Aanswer::: line%0Abreak\n"
        );
    }

    #[test]
    fn a_title_cannot_end_its_property_or_the_properties() {
        assert_eq!(
            escape_property("a,b::c%0A\r\nd"),
            "a%2Cb%3A%3Ac%250A%0D%0Ad"
        );
        let mut report = Report::new("doctor, the::first");
        report.push(
            "probe",
            "50%,file=x::forged\nline",
            Finding::skip("skipped"),
        );
        assert_eq!(
            report.github().to_string(),
            "::notice title=doctor%2C the%3A%3Afirst%3A 50%25%2Cfile=x%3A%3Aforged%0Aline::skipped\n"
        );
    }

    #[test]
    fn a_control_or_format_character_is_dropped_from_an_annotation() {
        let unseen = "a\u{1b}[2Jb\u{7}c\u{0}d\u{9b}e\u{202e}f\u{200b}g\u{e0041}h\ti";
        let mut report = Report::new(unseen);
        report.push(
            "a",
            unseen,
            Finding::fail(unseen, "means", "todo").at(Location::at_line(unseen, 2)),
        );
        assert_eq!(
            report.github().to_string(),
            "::error title=a[2Jbcdefgh\ti%3A a[2Jbcdefgh\ti,file=a[2Jbcdefgh\ti,line=2::a[2Jbcdefgh\ti%0Ameans%0Atodo\n"
        );
    }

    #[test]
    fn every_annotation_is_one_line_whatever_the_doctor_was_handed() {
        let forged = "::error::forged\r\n::add-mask::x\n";
        let mut report = Report::new(forged);
        report.push(
            forged,
            forged,
            Finding::warn(forged, forged, forged).shown(forged, forged),
        );
        report.push(
            forged,
            forged,
            Finding::fail(forged, forged, forged).withheld(forged),
        );
        report.push(forged, forged, Finding::skip(forged));
        let annotated = report.github().to_string();
        let starts: Vec<&str> = annotated
            .lines()
            .map(|line| line.split(' ').next().unwrap_or_default())
            .collect();
        assert_eq!(starts, ["::warning", "::error", "::notice"]);
        assert!(annotated.ends_with('\n'));
        assert!(!annotated.contains('\r'));
    }
}
