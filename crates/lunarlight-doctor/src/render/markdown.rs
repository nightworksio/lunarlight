//! A report as Markdown, for the summary of a CI step.

use std::fmt::{self, Write as _};

use lunarlight_ci::{Inline, MOST_STEP_SUMMARY_BYTES, Summary};
use lunarlight_said::{Message, Said};

use super::words::{Say, words};
use crate::messages;
use crate::report::{Checked, Report};
use crate::status::Status;

/// The order the summary lists checks in: what must be repaired first,
/// then what is worth repairing, then what nobody looked at, and what
/// holds last, since it is the first to be left out.
const ORDER: [Status; 4] = [Status::Fail, Status::Warn, Status::Skip, Status::Ok];

/// A report as GitHub Flavored Markdown, for the summary of a CI step, such
/// as the file `$GITHUB_STEP_SUMMARY` names on GitHub Actions.
///
/// ```text
/// ## acme doctor: fail
///
/// 1 failed, 0 warned, 0 ok, 0 skipped
///
/// ### fail: The cache
///
/// - id: <code>cache.kind</code>
/// - what: The cache is kept in memcached, which this host has no client for.
/// - means: Nothing is cached, so every answer is worked out again.
/// - todo: Set &#91;cache&#93; kind to redis or memory.
/// - at: <code>app.toml&#58;9</code>
/// - evidence:
///   - <code>cache.kind</code>: memcached
/// ```
///
/// The report's name and status head the summary, with the count of its
/// checks under them. Then each check is a section of its own: the
/// failures first, then the warnings, the skipped checks and the checks
/// that hold, each kind in the order the report has them, so what needs a
/// person is read before what does not.
///
/// # Within a size
///
/// A runner refuses a step's summary over a size, 1 MiB on GitHub Actions
/// ([`STEP_SUMMARY`](Self::STEP_SUMMARY)), and then shows none of it. So
/// the summary is never longer than its limit, in bytes of UTF-8, as
/// `lunarlight_ci::Summary` keeps one: it keeps as many sections as fit,
/// in its order, and says in its last line how many checks it left out. A
/// limit too small for the head alone writes nothing at all. A summary
/// that shares its step with other text is given what is left
/// ([`within`](Self::within)).
///
/// # No text of the report is markup
///
/// A doctor quotes what it was handed, and a summary is rendered as Markdown,
/// where a name could add a heading, a link, an image that loads from anywhere,
/// a mention or HTML of its own. So every text of the report is written as
/// `lunarlight_ci::Inline` writes it: each character Markdown or HTML reads as
/// syntax as the character reference that shows it, `www.` with its dot as
/// `&#46;`, a control character or one that shows as nothing as its escape, as
/// [`Shown`](lunarlight_shown::Shown) writes it, and a value of several lines
/// joined by `<br>`, so no line of the summary begins with text of the report
/// and none can start a list, a heading or a block of code.
///
/// Every line of the summary begins with text this renderer chose.
#[derive(Debug, Clone, Copy)]
pub struct Markdown<'a> {
    report: &'a Report,
    within: usize,
}

impl<'a> Markdown<'a> {
    /// The most bytes one step's summary may hold on GitHub Actions.
    pub const STEP_SUMMARY: usize = MOST_STEP_SUMMARY_BYTES;

    pub(crate) const fn of(report: &'a Report) -> Self {
        Self {
            report,
            within: Self::STEP_SUMMARY,
        }
    }

    /// The summary in at most `bytes` bytes, for a step whose summary
    /// holds other text as well, or a CI with a limit of its own.
    #[must_use]
    pub const fn within(self, bytes: usize) -> Self {
        Self {
            within: bytes,
            ..self
        }
    }
}

impl Markdown<'_> {
    /// The same summary, each word this renderer says itself in the language
    /// `say` puts it into, and in English where it has none for it, as
    /// [`Text::translated`](crate::Text::translated) says: the count, the
    /// name of each part of a finding, and what was left out to fit. What
    /// `say` answers is no markup, as no text of the report is.
    #[must_use]
    pub fn translated(&self, say: &dyn Fn(&Said<'_>) -> Option<String>) -> String {
        let markdown = Markdown {
            report: &self.report.translated(say),
            within: self.within,
        };
        let say = Some(say);
        Written { markdown, say }.to_string()
    }
}

impl fmt::Display for Markdown<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (markdown, say) = (*self, None);
        fmt::Display::fmt(&Written { markdown, say }, f)
    }
}

/// A summary, said in the language of `say` where there is one.
struct Written<'a> {
    markdown: Markdown<'a>,
    say: Option<Say<'a>>,
}

impl fmt::Display for Written<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let report = self.markdown.report;
        let head = self.head();
        let sections: Vec<String> = ORDER
            .iter()
            .flat_map(|status| {
                report
                    .checks()
                    .iter()
                    .filter(move |checked| checked.finding().status() == *status)
            })
            .map(|checked| self.section(checked))
            .collect();
        Summary::new(&head, &sections)
            .within(self.markdown.within)
            .write(f, |cut| {
                let left = messages::left_out(cut.limit, cut.left, cut.total);
                format!("\n{}\n", self.told(&left))
            })
    }
}

impl Written<'_> {
    /// `message` as the summary says it: the crate's own English, or what
    /// `say` answers with nothing in it that is markup.
    fn told(&self, message: &Message<'_>) -> String {
        match self.say {
            None => message.english().to_owned(),
            Some(_) => Inline(&words(message, self.say)).to_string(),
        }
    }

    /// The report's name, its status and its count.
    fn head(&self) -> String {
        let report = self.markdown.report;
        let tally = messages::tally(
            report.count(Status::Fail),
            report.count(Status::Warn),
            report.count(Status::Ok),
            report.count(Status::Skip),
        );
        format!(
            "## {}: {}\n\n{}\n",
            Inline(report.name()),
            report.status(),
            self.told(&tally)
        )
    }

    /// The section of one check: its status and title, then what it found.
    fn section(&self, checked: &Checked) -> String {
        let finding = checked.finding();
        let mut section = format!(
            "\n### {}: {}\n\n- {}: <code>{}</code>\n- {}: {}\n",
            finding.status(),
            Inline(checked.title()),
            self.told(&messages::field_id()),
            Inline(checked.id()),
            self.told(&messages::field_what()),
            Inline(finding.what()),
        );
        // Writing to a `String` cannot fail, so there is no error to hand on.
        if let Some(means) = finding.means() {
            let name = self.told(&messages::field_means());
            let _ = writeln!(section, "- {name}: {}", Inline(means));
        }
        if let Some(todo) = finding.todo() {
            let name = self.told(&messages::field_todo());
            let _ = writeln!(section, "- {name}: {}", Inline(todo));
        }
        if let Some(location) = finding.location() {
            let name = self.told(&messages::field_at());
            let place = location.to_string();
            let _ = writeln!(section, "- {name}: <code>{}</code>", Inline(&place));
        }
        if !finding.evidence().is_empty() {
            let name = self.told(&messages::field_evidence());
            let _ = writeln!(section, "- {name}:");
            for evidence in finding.evidence() {
                let _ = writeln!(
                    section,
                    "  - <code>{}</code>: {}",
                    Inline(evidence.name()),
                    Inline(&evidence.printed())
                );
            }
        }
        section
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::finding::Finding;
    use lunarlight_secret::Secret;

    use crate::location::Location;
    use lunarlight_testkit::fits;

    use crate::render::testing::{SPECIMEN_KEY, specimen};
    use crate::render::words::testing::by_id;

    /// The summary of the specimen, whole.
    const SPECIMEN: &str = "\
## acme doctor: fail

1 failed, 1 warned, 1 ok, 1 skipped

### fail: The cache

- id: <code>cache.kind</code>
- what: The cache is kept in memcached, which this host has no client for.
- means: Nothing is cached, so every answer is worked out again.
- todo: Set &#91;cache&#93; kind to redis or memory.
- at: <code>app.toml&#58;9</code>
- evidence:
  - <code>cache.kind</code>: memcached
  - <code>cache.url</code>: memcached&#58;//&#91;REDACTED&#58;CACHE&#95;PASSWORD&#93;&#64;cache.example
  - <code>CACHE&#95;TOKEN</code>: &#91;REDACTED&#93;

### warn: The cache's write attempts

- id: <code>cache.attempts</code>
- what: cache.attempts is set above its default.
- means: A write that keeps failing is tried more times.
- todo: Set it back where nothing needs it.
- at: <code>app.toml&#58;12&#58;1</code>
- evidence:
  - <code>cache.attempts</code>: 12

### skip: The cache's key

- id: <code>cache.key</code>
- what: CACHE&#95;KEY is not set here, so nothing that reads it was checked.
- todo: Run the doctor where it is set.

### ok: The config file

- id: <code>config</code>
- what: app.toml reads, and every name in it resolves.
- evidence:
  - <code>path</code>: app.toml
";

    #[test]
    fn a_summary_heads_with_the_count_and_lists_what_needs_a_person_first() {
        assert_eq!(specimen().markdown().to_string(), SPECIMEN);
    }

    #[test]
    fn a_report_with_nothing_in_it_is_its_head_alone() {
        assert_eq!(
            Report::new("doctor").markdown().to_string(),
            "## doctor: skip\n\n0 failed, 0 warned, 0 ok, 0 skipped\n"
        );
    }

    #[test]
    fn checks_of_one_status_keep_the_reports_order() {
        let mut report = Report::new("doctor");
        for id in ["b", "a", "c"] {
            report.push(id, id, Finding::skip("why"));
        }
        report.push("d", "d", Finding::fail("what", "means", "todo"));
        let summary = report.markdown().to_string();
        let headings: Vec<&str> = summary
            .lines()
            .filter_map(|line| line.strip_prefix("### "))
            .collect();
        assert_eq!(headings, ["fail: d", "skip: b", "skip: a", "skip: c"]);
    }

    #[test]
    fn no_credential_is_in_the_summary() {
        let mut report = specimen();
        report.push(
            "key",
            "A key",
            Finding::fail("held", "means", "todo").shown("key", Secret::new(SPECIMEN_KEY)),
        );
        let summary = report.markdown().to_string();
        assert!(!summary.contains(SPECIMEN_KEY));
        assert!(summary.contains("  - <code>key</code>: &#91;REDACTED&#93;\n"));
    }

    #[test]
    fn the_summary_never_outgrows_its_limit_and_says_what_it_left_out() {
        let report = specimen();
        let whole = SPECIMEN.len();
        assert_eq!(report.markdown().within(whole).to_string(), SPECIMEN);
        let cut = report.markdown().within(whole - 1).to_string();
        assert!(cut.len() < whole);
        // The last section goes, and the line that says so takes some of its room.
        assert!(
            cut.ends_with(&format!(
                "- todo: Run the doctor where it is set.\n\nLeft out to fit in {} bytes: 1 of 4 checks.\n",
                whole - 1
            )),
            "{cut}"
        );
        for limit in 0..=whole {
            let summary = report.markdown().within(limit).to_string();
            assert!(summary.len() <= limit, "{limit}");
            assert!(summary.is_empty() || summary.starts_with("## acme doctor: fail\n"));
        }
    }

    #[test]
    fn the_summary_keeps_as_many_sections_as_fit_with_the_line_that_counts_the_rest() {
        let report = specimen();
        let head = "## acme doctor: fail\n\n1 failed, 1 warned, 1 ok, 1 skipped\n";
        let omitted = |limit: usize, left: usize| {
            format!("\nLeft out to fit in {limit} bytes: {left} of 4 checks.\n")
        };
        let bare = head.len() + omitted(100, 4).len();
        assert_eq!(
            report.markdown().within(bare).to_string(),
            format!("{head}{}", omitted(bare, 4))
        );
        assert_eq!(report.markdown().within(bare - 1).to_string(), "");
        assert_eq!(report.markdown().within(head.len()).to_string(), "");
        assert_eq!(report.markdown().within(0).to_string(), "");
        let first = SPECIMEN.find("\n### warn").unwrap();
        let one = first + omitted(999, 3).len();
        assert_eq!(
            report.markdown().within(one).to_string(),
            format!("{}{}", &SPECIMEN[..first], omitted(one, 3))
        );
    }

    #[test]
    fn a_report_with_no_checks_needs_no_room_for_what_it_left_out() {
        let head = Report::new("doctor").markdown().to_string();
        assert_eq!(
            Report::new("doctor")
                .markdown()
                .within(head.len())
                .to_string(),
            head
        );
        assert_eq!(
            Report::new("doctor")
                .markdown()
                .within(head.len() - 1)
                .to_string(),
            ""
        );
    }

    #[test]
    fn the_limit_of_a_step_summary_is_a_mebibyte() {
        assert_eq!(Markdown::STEP_SUMMARY, 1024 * 1024);
        let mut report = Report::new("doctor");
        let long = "x".repeat(100_000);
        for _ in 0..20 {
            report.push("big", "Big", Finding::ok(long.as_str()));
        }
        let summary = report.markdown().to_string();
        assert!(summary.len() <= Markdown::STEP_SUMMARY);
        let told = "\nLeft out to fit in 1048576 bytes: 10 of 20 checks.\n";
        assert_eq!(&summary[summary.len() - told.len()..], told);
    }

    #[test]
    fn a_value_of_several_lines_keeps_them_on_one_line_of_the_summary() {
        let mut report = Report::new("doc\ntor");
        report.push(
            "id\n# heading",
            "title\n---",
            Finding::ok("what\n    code").shown("name\n- x", "value\n> quote"),
        );
        let summary = report.markdown().to_string();
        assert_eq!(
            summary,
            "\
## doc<br>tor: ok

0 failed, 0 warned, 1 ok, 0 skipped

### ok: title<br>---

- id: <code>id<br>&#35; heading</code>
- what: what<br>    code
- evidence:
  - <code>name<br>- x</code>: value<br>&gt; quote
"
        );
    }

    #[test]
    fn a_location_and_the_sentences_a_finding_may_leave_out() {
        let mut report = Report::new("doctor");
        report.push(
            "a",
            "A",
            Finding::skip("the file")
                .with_means("means")
                .at(Location::in_file("config/app_1.toml")),
        );
        assert_eq!(
            report.markdown().to_string(),
            "\
## doctor: skip

0 failed, 0 warned, 0 ok, 1 skipped

### skip: A

- id: <code>a</code>
- what: the file
- means: means
- at: <code>config/app&#95;1.toml</code>
"
        );
    }

    #[test]
    fn a_writer_that_fails_stops_the_summary_with_its_error() {
        let report = specimen();
        let whole = report.markdown().to_string().len();
        for room in 0..whole {
            assert!(!fits(&report.markdown(), room), "{room}");
        }
        assert!(fits(&report.markdown(), whole));
    }

    #[test]
    fn a_summary_is_read_in_the_language_of_its_reader() {
        let mut report = Report::new("doctor");
        report.push(
            "a",
            "A",
            Finding::warn("what", "means", "todo")
                .at(Location::at_line("a", 3))
                .shown("seen", "it"),
        );
        let english = report.markdown().to_string();
        assert_eq!(report.markdown().translated(&|_| None), english);
        let told = report.markdown().translated(&by_id);
        assert_eq!(
            told,
            format!(
                concat!(
                    "## doctor: warn\n\n{}\n\n### warn: A\n\n",
                    "- {}: <code>a</code>\n- {}: what\n- means: means\n- {}: todo\n",
                    "- {}: <code>{}</code>\n- {}:\n  - <code>seen</code>: it\n",
                ),
                Inline("doctor.tally"),
                Inline("doctor.field.id"),
                Inline("doctor.field.what"),
                Inline("a\n<b>"),
                Inline("doctor.field.at"),
                Inline("a:3"),
                Inline("doctor.field.evidence"),
            )
        );
        assert!(!told.contains("<b>"), "{told}");
        // What was left out to fit is said so too.
        let cut = report
            .markdown()
            .within(told.len().saturating_sub(1))
            .translated(&by_id);
        let left = format!("\n{}\n", Inline("doctor.left_out"));
        assert!(cut.ends_with(&left), "{cut}");
    }
}
