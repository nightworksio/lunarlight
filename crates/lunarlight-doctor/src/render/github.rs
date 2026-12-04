//! A report as annotations on a GitHub Actions run.

use std::fmt::{self, Write as _};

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
/// written from the repository's root, which is one reason a
/// [`Location`](crate::Location) is never absolute.
///
/// # One check is one command
///
/// The runner reads a line that starts with `::` as a command, and a
/// finding quotes what the doctor was handed. So the message, the title and
/// the file are escaped as the runner's own toolkit escapes them: `%`,
/// carriage return and line feed in all three, and `:` and `,` in the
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
            let Some(command) = command(checked.finding().status()) else {
                continue;
            };
            writeln!(
                f,
                "::{command} {}::{}",
                properties(self.report.name(), checked),
                data(&message(checked))
            )?;
        }
        Ok(())
    }
}

/// The workflow command that annotates a check of `status`, where one
/// does.
const fn command(status: Status) -> Option<&'static str> {
    match status {
        Status::Fail => Some("error"),
        Status::Warn => Some("warning"),
        Status::Skip => Some("notice"),
        Status::Ok => None,
    }
}

/// The properties of the annotation of `checked`, in the report of the
/// doctor `name`: its title, and where it points, where it points at a
/// file.
fn properties(name: &str, checked: &Checked) -> String {
    let title = format!("{name}: {}", checked.title());
    let mut properties = format!("title={}", property(&title));
    if let Some(location) = checked.finding().location() {
        // Writing to a `String` cannot fail, so there is no error to hand on.
        let _ = write!(properties, ",file={}", property(location.file()));
        if let Some(line) = location.line() {
            let _ = write!(properties, ",line={line}");
        }
        if let Some(column) = location.column() {
            let _ = write!(properties, ",col={column}");
        }
    }
    properties
}

/// What the annotation of `checked` says, one sentence or one piece of
/// evidence to a line.
fn message(checked: &Checked) -> String {
    let finding = checked.finding();
    let said = [Some(finding.what()), finding.means(), finding.todo()];
    let seen = finding
        .evidence()
        .iter()
        .map(|evidence| format!("{}: {}", evidence.name(), evidence.printed()));
    said.into_iter()
        .flatten()
        .map(str::to_owned)
        .chain(seen)
        .collect::<Vec<_>>()
        .join("\n")
}

/// `message` as one workflow command's message: a line break would start
/// another command, and `%` is what an escape begins with.
fn data(message: &str) -> String {
    message
        .replace('%', "%25")
        .replace('\r', "%0D")
        .replace('\n', "%0A")
}

/// `value` as one property of a workflow command: escaped as a message is,
/// and `:` and `,` as well, since `::` ends the properties and `,` ends
/// each one.
fn property(value: &str) -> String {
    data(value).replace(':', "%3A").replace(',', "%2C")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::finding::Finding;
    use lunarlight_secret::Secret;

    use crate::location::Location;
    use crate::render::testing::{SPECIMEN_KEY, fits, specimen};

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
            data("100% done\r\n::error::forged"),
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
        assert_eq!(property("a,b::c%0A\r\nd"), "a%2Cb%3A%3Ac%250A%0D%0Ad");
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
