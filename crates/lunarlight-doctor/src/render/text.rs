//! A report as lines for a person to read.

use std::fmt::{self, Write as _};

use lunarlight_said::Said;
use lunarlight_shown::{Shown, ShownLines};
use lunarlight_unicode::columns;

use super::words::{Say, words};
use crate::messages;
use crate::report::Report;
use crate::status::Status;

/// What a line begins with when it continues the value of the line above.
const CONTINUED: &str = "  | ";

/// A report as lines for a person to read: each check under its status, id
/// and title, and one last line that counts them.
///
/// ```text
/// [fail] cache.kind: The cache
///   what:  The cache is kept in memcached, which this host has no client for.
///   means: Nothing is cached, so every answer is worked out again.
///   todo:  Set [cache] kind to redis or memory.
///   at:    app.toml:9
///   - cache.kind: memcached
///   - CACHE_TOKEN: [REDACTED]
/// [fail] acme doctor: 1 failed, 0 warned, 0 ok, 0 skipped
/// ```
///
/// The count is the last line because the end of the output is what a
/// terminal still shows once the run is over.
///
/// # No line is the reader's to forge
///
/// A doctor quotes what it was handed: a setting's value, the answer of a
/// service. Printed as it came, a value holding a line break starts a line
/// of its own, and a GitHub Actions runner reads a line that starts with
/// `::` as a workflow command whatever printed it. Here a value keeps its
/// lines, and each line it continues on begins with `  | `, so every line of the
/// output begins with text this renderer chose and never with the value's
/// own.
///
/// # No character goes unseen
///
/// Each line of a value is written as [`Shown`] writes it, and its lines
/// are those [`ShownLines`](lunarlight_shown::ShownLines) keeps. So a control
/// character is written as its escape, such as `\u{1b}`, and a value cannot
/// move the cursor or recolour the terminal; and a character that shows as
/// nothing but turns the direction of the text or joins two names into one
/// look is written as its escape too, such as `\u{202e}`. The JSON report
/// carries every character as it was.
#[derive(Debug, Clone, Copy)]
pub struct Text<'a> {
    report: &'a Report,
}

impl<'a> Text<'a> {
    pub(crate) const fn of(report: &'a Report) -> Self {
        Self { report }
    }
}

impl Text<'_> {
    /// The same lines, each word this renderer says itself in the language
    /// `say` puts it into, and in English where it has none for it: the name
    /// of each part of a finding, and the count. What a check found is said
    /// in it too, as [`Report::translated`] says it, and a status is the word
    /// it has in every language.
    ///
    /// `say` is handed what a message says, as a catalog read from
    /// [`MESSAGES`](crate::MESSAGES) answers it. What it answers is written
    /// as every value is: it starts no line and hides no character.
    ///
    /// ```
    /// use lunarlight_doctor::{Finding, Report};
    ///
    /// let mut report = Report::new("acme doctor");
    /// report.push("config", "The config", Finding::ok("It reads."));
    /// let text = report.text().translated(&|said| match said.id() {
    ///     "doctor.field.what" => Some("wat".to_owned()),
    ///     _ => None,
    /// });
    /// assert!(text.contains("  wat:   It reads.\n"));
    /// ```
    #[must_use]
    pub fn translated(&self, say: &dyn Fn(&Said<'_>) -> Option<String>) -> String {
        let report = &self.report.translated(say);
        let say = Some(say);
        Lines { report, say }.to_string()
    }
}

impl fmt::Display for Text<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let report = self.report;
        fmt::Display::fmt(&Lines { report, say: None }, f)
    }
}

/// The lines of a report, said in the language of `say` where there is one.
struct Lines<'a> {
    report: &'a Report,
    say: Option<Say<'a>>,
}

impl fmt::Display for Lines<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let report = self.report;
        let [what, means, todo, at] = self.leads();
        for checked in report.checks() {
            let finding = checked.finding();
            let named = format!("{}: {}", checked.id(), checked.title());
            lines_after(f, &tag(finding.status()), &named)?;
            lines_after(f, &what, finding.what())?;
            if let Some(said) = finding.means() {
                lines_after(f, &means, said)?;
            }
            if let Some(said) = finding.todo() {
                lines_after(f, &todo, said)?;
            }
            if let Some(location) = finding.location() {
                lines_after(f, &at, &location.to_string())?;
            }
            for evidence in finding.evidence() {
                let seen = format!("{}: {}", evidence.name(), evidence.printed());
                lines_after(f, "  - ", &seen)?;
            }
        }
        let counted = messages::counted(
            report.name(),
            report.count(Status::Fail),
            report.count(Status::Warn),
            report.count(Status::Ok),
            report.count(Status::Skip),
        );
        let counted = words(&counted, self.say);
        lines_after(f, &tag(report.status()), &counted)
    }
}

impl Lines<'_> {
    /// What each part of a finding begins its line with: its name, padded to
    /// the longest of them, so that what follows lines up.
    fn leads(&self) -> [String; 4] {
        let names = [
            messages::field_what(),
            messages::field_means(),
            messages::field_todo(),
            messages::field_at(),
        ]
        .map(|name| Shown(&words(&name, self.say)).to_string());
        let widest = names.iter().map(|name| columns(name)).max();
        let widest = widest.unwrap_or_default();
        names.map(|name| {
            let past = " ".repeat(widest.saturating_sub(columns(&name)));
            format!("  {name}:{past} ")
        })
    }
}

/// `status` as a line begins with it, padded so what follows lines up.
fn tag(status: Status) -> String {
    let tag = format!("[{status}]");
    format!("{tag:<7}")
}

/// Writes `text` after `lead`, each further line of it after
/// [`CONTINUED`], and every control and invisible character in it as its
/// escape, as [`ShownLines`](lunarlight_shown::ShownLines) writes it.
fn lines_after(out: &mut fmt::Formatter<'_>, lead: &str, text: &str) -> fmt::Result {
    let mut lead = lead;
    for line in ShownLines::lines_of(text) {
        out.write_str(lead)?;
        fmt::Display::fmt(&Shown(line), out)?;
        out.write_char('\n')?;
        lead = CONTINUED;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::finding::Finding;
    use lunarlight_secret::Secret;

    use crate::location::Location;
    use lunarlight_testkit::fits;

    use crate::render::testing::{SPECIMEN_KEY, specimen};
    use crate::render::words::testing::by_id;
    use crate::report::Report;

    #[test]
    fn a_report_is_written_check_by_check_and_counted_on_its_last_line() {
        assert_eq!(
            specimen().text().to_string(),
            "\
[ok]   config: The config file
  what:  app.toml reads, and every name in it resolves.
  - path: app.toml
[warn] cache.attempts: The cache's write attempts
  what:  cache.attempts is set above its default.
  means: A write that keeps failing is tried more times.
  todo:  Set it back where nothing needs it.
  at:    app.toml:12:1
  - cache.attempts: 12
[fail] cache.kind: The cache
  what:  The cache is kept in memcached, which this host has no client for.
  means: Nothing is cached, so every answer is worked out again.
  todo:  Set [cache] kind to redis or memory.
  at:    app.toml:9
  - cache.kind: memcached
  - cache.url: memcached://[REDACTED:CACHE_PASSWORD]@cache.example
  - CACHE_TOKEN: [REDACTED]
[skip] cache.key: The cache's key
  what:  CACHE_KEY is not set here, so nothing that reads it was checked.
  todo:  Run the doctor where it is set.
[fail] acme doctor: 1 failed, 1 warned, 1 ok, 1 skipped
"
        );
    }

    #[test]
    fn a_report_is_read_in_the_language_of_its_reader() {
        let mut report = Report::new("doctor");
        report.push(
            "a",
            "A",
            Finding::warn("what", "means", "todo").at(Location::at_line("a.toml", 3)),
        );
        let english = report.text().to_string();
        assert_eq!(report.text().translated(&|_| None), english);
        // Each name is padded to the longest, a break in one is written out,
        // and one the language has no word for is in English.
        assert_eq!(
            report.text().translated(&by_id),
            concat!(
                "[warn] a: A\n",
                "  doctor.field.what: what\n",
                "  means:             means\n",
                "  a\\n<b>:            todo\n",
                "  doctor.field.at:   a.toml:3\n",
                "[warn] doctor.counted\n",
            )
        );
    }

    #[test]
    fn no_credential_is_in_the_lines() {
        let mut report = specimen();
        report.push(
            "key",
            "A key",
            Finding::ok("held").shown("key", Secret::new(SPECIMEN_KEY)),
        );
        let text = report.text().to_string();
        assert!(!text.contains(SPECIMEN_KEY));
        assert!(text.contains("  - key: [REDACTED]\n"));
    }

    #[test]
    fn a_finding_says_where_it_points_after_what_to_do() {
        let mut report = Report::new("doctor");
        report.push(
            "a",
            "A",
            Finding::ok("the file").at(Location::in_file("config/app.toml")),
        );
        report.push(
            "b",
            "B",
            Finding::skip("the line")
                .with_todo("todo")
                .at(Location::at_line("config/app.toml", 3))
                .shown("seen", "it"),
        );
        report.push(
            "c",
            "C",
            Finding::ok("the column").at(Location::at_column("a\nb\u{202e}.toml", 3, 7)),
        );
        assert_eq!(
            report.text().to_string(),
            "\
[ok]   a: A
  what:  the file
  at:    config/app.toml
[skip] b: B
  what:  the line
  todo:  todo
  at:    config/app.toml:3
  - seen: it
[ok]   c: C
  what:  the column
  at:    a
  | b\\u{202e}.toml:3:7
[ok]   doctor: 0 failed, 0 warned, 2 ok, 1 skipped
"
        );
    }

    #[test]
    fn a_character_that_shows_as_nothing_is_written_as_its_escape() {
        let mut report = Report::new("doctor");
        report.push(
            "user\u{202e}nimda",
            "zero\u{200b}width",
            Finding::ok("soft\u{ad}hyphen, line\u{2028}separator, paragraph\u{2029}separator")
                .shown(
                    "isolate\u{2066}d",
                    "bom\u{feff}, tag\u{e0041}, joined\u{200d}",
                ),
        );
        assert_eq!(
            report.text().to_string(),
            "\
[ok]   user\\u{202e}nimda: zero\\u{200b}width
  what:  soft\\u{ad}hyphen, line\\u{2028}separator, paragraph\\u{2029}separator
  - isolate\\u{2066}d: bom\\u{feff}, tag\\u{e0041}, joined\\u{200d}
[ok]   doctor: 0 failed, 0 warned, 1 ok, 0 skipped
"
        );
    }

    #[test]
    fn a_report_with_nothing_in_it_is_its_count_alone() {
        assert_eq!(
            Report::new("doctor").text().to_string(),
            "[skip] doctor: 0 failed, 0 warned, 0 ok, 0 skipped\n"
        );
    }

    #[test]
    fn the_last_line_carries_the_reports_own_status_and_every_count() {
        let mut report = Report::new("doctor");
        for _ in 0..2 {
            report.push("a", "A", Finding::ok("fine"));
        }
        for _ in 0..3 {
            report.push("b", "B", Finding::skip("unknown"));
        }
        assert_eq!(
            report.text().to_string().lines().last(),
            Some("[ok]   doctor: 0 failed, 0 warned, 2 ok, 3 skipped")
        );
        for _ in 0..4 {
            report.push("c", "C", Finding::warn("costly", "means", "todo"));
        }
        assert_eq!(
            report.text().to_string().lines().last(),
            Some("[warn] doctor: 0 failed, 4 warned, 2 ok, 3 skipped")
        );
        report.push("d", "D", Finding::fail("broken", "means", "todo"));
        assert_eq!(
            report.text().to_string().lines().last(),
            Some("[fail] doctor: 1 failed, 4 warned, 2 ok, 3 skipped")
        );
    }

    #[test]
    fn a_value_of_several_lines_keeps_them_and_starts_none_of_its_own() {
        let mut report = Report::new("doctor");
        report.push(
            "probe",
            "The probe",
            Finding::warn(
                "probe: Error: unknown option\nUse -help for a list of options.",
                "first\r\nsecond",
                "third",
            )
            .shown(
                "answer",
                "100% done\r\n::error::forged\n  ::warning::indented",
            ),
        );
        assert_eq!(
            report.text().to_string(),
            "\
[warn] probe: The probe
  what:  probe: Error: unknown option
  | Use -help for a list of options.
  means: first
  | second
  todo:  third
  - answer: 100% done
  | ::error::forged
  |   ::warning::indented
[warn] doctor: 0 failed, 1 warned, 0 ok, 0 skipped
"
        );
    }

    #[test]
    fn a_value_that_ends_its_last_line_is_followed_by_an_empty_one() {
        let mut report = Report::new("doctor");
        report.push("a", "A", Finding::ok("ended\n").shown("empty", ""));
        assert_eq!(
            report.text().to_string(),
            "[ok]   a: A\n  what:  ended\n  | \n  - empty: \n[ok]   doctor: 0 failed, 0 warned, 1 ok, 0 skipped\n"
        );
    }

    #[test]
    fn no_line_begins_with_what_the_doctor_was_handed() {
        let forged = "::error::forged\n::add-mask::x\r\n::stop-commands::y";
        let mut report = Report::new(forged);
        report.push(
            forged,
            forged,
            Finding::fail(forged, forged, forged).shown(forged, forged),
        );
        let text = report.text().to_string();
        assert_eq!(text.lines().count(), 22);
        for line in text.lines() {
            assert!(!line.trim_start().starts_with("::"), "{line}");
        }
    }

    #[test]
    fn a_control_character_is_written_as_its_escape() {
        let mut report = Report::new("doc\ttor");
        report.push(
            "bell\u{7}",
            "lone\rreturn",
            Finding::ok("\u{1b}[31mred\u{1b}[0m and a tab\there")
                .shown("nel\u{85}", "nul\0 and é and ✓"),
        );
        assert_eq!(
            report.text().to_string(),
            "\
[ok]   bell\\u{7}: lone\\rreturn
  what:  \\u{1b}[31mred\\u{1b}[0m and a tab\\there
  - nel\\u{85}: nul\\u{0} and é and ✓
[ok]   doc\\ttor: 0 failed, 0 warned, 1 ok, 0 skipped
"
        );
    }

    #[test]
    fn a_writer_that_fails_stops_the_rendering_with_its_error() {
        let report = specimen();
        let whole = report.text().to_string().len();
        for room in 0..whole {
            assert!(!fits(&report.text(), room), "{room}");
        }
        assert!(fits(&report.text(), whole));
    }
}
