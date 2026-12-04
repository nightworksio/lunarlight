//! A report as lines for a person to read.

use std::fmt::{self, Write as _};
use std::ops::RangeInclusive;

use crate::report::Report;
use crate::status::Status;

/// What a line begins with when it continues the value of the line above.
const CONTINUED: &str = "  | ";

/// The characters that show as nothing and still change what a reader
/// sees, each written as its escape.
///
/// They are the format characters of Unicode that have no mark of their
/// own, and the two separators that end a line without being a line feed.
/// The list is written out, and not asked of a table of Unicode, so that
/// every implementation of this renderer escapes exactly the same ones.
const INVISIBLE: [RangeInclusive<char>; 12] = [
    // The soft hyphen.
    '\u{ad}'..='\u{ad}',
    // The Arabic letter mark, which turns the direction of text.
    '\u{61c}'..='\u{61c}',
    // The Mongolian vowel separator.
    '\u{180e}'..='\u{180e}',
    // Zero-width spaces and joiners, and the left-to-right and
    // right-to-left marks.
    '\u{200b}'..='\u{200f}',
    // The line and paragraph separators, and the embeddings and overrides
    // that turn the direction of the text after them.
    '\u{2028}'..='\u{202e}',
    // The word joiner, the invisible operators and the isolates.
    '\u{2060}'..='\u{206f}',
    // The byte order mark, a zero-width space anywhere but first.
    '\u{feff}'..='\u{feff}',
    // The interlinear annotation marks.
    '\u{fff9}'..='\u{fffb}',
    // The format controls of Egyptian hieroglyphs.
    '\u{13430}'..='\u{1343f}',
    // The format controls of shorthand.
    '\u{1bca0}'..='\u{1bca3}',
    // The format controls of musical notation.
    '\u{1d173}'..='\u{1d17a}',
    // The tag characters, which spell text nobody sees.
    '\u{e0000}'..='\u{e007f}',
];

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
/// own. Any other control character is written as its escape, such as
/// `\u{1b}`, so a value cannot move the cursor or recolour the terminal
/// either.
///
/// # No character goes unseen
///
/// A character that shows as nothing can still change what is read. A
/// right-to-left override (`U+202E`) shows the text after it backwards, so
/// a value can read as another than it is, and a zero-width space makes two
/// different names look the same. Each of these is written as its escape
/// too, such as `\u{202e}`. The cost is that a value which uses one
/// honestly, an emoji joined from several or a word in a script that
/// needs a joiner, shows its parts and the escape between them. A report
/// is read to find out what a value is, so that is the side to err on. The
/// JSON report carries every character as it was.
#[derive(Debug, Clone, Copy)]
pub struct Text<'a> {
    report: &'a Report,
}

impl<'a> Text<'a> {
    pub(crate) const fn of(report: &'a Report) -> Self {
        Self { report }
    }
}

impl fmt::Display for Text<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let report = self.report;
        for checked in report.checks() {
            let finding = checked.finding();
            let named = format!("{}: {}", checked.id(), checked.title());
            lines(f, &tag(finding.status()), &named)?;
            lines(f, "  what:  ", finding.what())?;
            if let Some(means) = finding.means() {
                lines(f, "  means: ", means)?;
            }
            if let Some(todo) = finding.todo() {
                lines(f, "  todo:  ", todo)?;
            }
            if let Some(location) = finding.location() {
                lines(f, "  at:    ", &location.to_string())?;
            }
            for evidence in finding.evidence() {
                let seen = format!("{}: {}", evidence.name(), evidence.printed());
                lines(f, "  - ", &seen)?;
            }
        }
        let counted = format!(
            "{}: {} failed, {} warned, {} ok, {} skipped",
            report.name(),
            report.count(Status::Fail),
            report.count(Status::Warn),
            report.count(Status::Ok),
            report.count(Status::Skip),
        );
        lines(f, &tag(report.status()), &counted)
    }
}

/// `status` as a line begins with it, padded so what follows lines up.
fn tag(status: Status) -> String {
    let tag = format!("[{status}]");
    format!("{tag:<7}")
}

/// Whether `character` is written as its escape: a control character
/// (`U+0000` to `U+001F` and `U+007F` to `U+009F`), or one of
/// [`INVISIBLE`].
fn escaped(character: char) -> bool {
    character.is_control() || INVISIBLE.iter().any(|range| range.contains(&character))
}

/// Writes `text` after `lead`, each further line of it after
/// [`CONTINUED`], and every control and invisible character in it as its
/// escape.
///
/// A line ends at `\n`, and a `\r` before it belongs to the ending. A `\r`
/// anywhere else is a control character like any other, and is escaped.
fn lines(out: &mut fmt::Formatter<'_>, lead: &str, text: &str) -> fmt::Result {
    let mut lead = lead;
    for line in text.split('\n') {
        out.write_str(lead)?;
        for character in line.strip_suffix('\r').unwrap_or(line).chars() {
            if escaped(character) {
                write!(out, "{}", character.escape_default())?;
            } else {
                out.write_char(character)?;
            }
        }
        out.write_char('\n')?;
        lead = CONTINUED;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::finding::Finding;
    use lunarlight_secret::Secret;

    use super::escaped;
    use crate::location::Location;
    use crate::render::testing::{SPECIMEN_KEY, fits, specimen};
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
    fn the_escaped_characters_are_the_listed_ones_and_no_others() {
        let both_ends = [
            ('\u{ad}', '\u{ad}'),
            ('\u{61c}', '\u{61c}'),
            ('\u{180e}', '\u{180e}'),
            ('\u{200b}', '\u{200f}'),
            ('\u{2028}', '\u{202e}'),
            ('\u{2060}', '\u{206f}'),
            ('\u{feff}', '\u{feff}'),
            ('\u{fff9}', '\u{fffb}'),
            ('\u{13430}', '\u{1343f}'),
            ('\u{1bca0}', '\u{1bca3}'),
            ('\u{1d173}', '\u{1d17a}'),
            ('\u{e0000}', '\u{e007f}'),
            // The control characters.
            ('\u{0}', '\u{1f}'),
            ('\u{7f}', '\u{9f}'),
        ];
        let listed = |character: char| {
            both_ends
                .iter()
                .any(|(first, last)| (*first..=*last).contains(&character))
        };
        let mut count = 0_u32;
        for character in '\u{0}'..=char::MAX {
            assert_eq!(escaped(character), listed(character), "{character:?}");
            count += u32::from(escaped(character));
        }
        assert_eq!(
            count,
            1 + 1 + 1 + 5 + 7 + 16 + 1 + 3 + 16 + 4 + 8 + 128 + 32 + 33
        );
        for seen in [
            ' ', '~', '\u{a0}', 'é', '✓', '\u{fe0f}', '\u{202f}', '\u{2027}', '\u{205f}',
        ] {
            assert!(!escaped(seen), "{seen:?}");
        }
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
