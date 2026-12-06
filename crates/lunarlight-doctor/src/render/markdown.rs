//! A report as Markdown, for the summary of a CI step.

use std::fmt::{self, Write as _};

use crate::report::{Checked, Report};
use crate::shown::{Shown, lines};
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
/// the summary is never longer than its limit, in bytes of UTF-8: it keeps
/// as many sections as fit, in its order, and says in its last line how
/// many it left out. A limit too small for the head alone writes nothing
/// at all. A summary that shares its step with other text is given what is
/// left ([`within`](Self::within)).
///
/// # No text of the report is markup
///
/// A doctor quotes what it was handed, and a summary is rendered as
/// Markdown, where a name could add a heading, a link, an image that loads
/// from anywhere, a mention or HTML of its own. So every text of the
/// report is made inert before it is written:
///
/// - each character Markdown or HTML reads as syntax is written as the
///   character reference that shows it: `&`, `<` and `>` as `&amp;`,
///   `&lt;` and `&gt;`, and `` ` ``, `*`, `_`, `~`, `[`, `]`, `#`, `!`,
///   `|`, `\`, `$`, `@` and `:` as `&#96;` and the like;
/// - `www.` is written with its dot as `&#46;`, which with `:` and `@`
///   written as references leaves nothing GitHub turns into a link on its
///   own: an address, `www.` or an e-mail;
/// - a control character, or one that shows as nothing, is written as its
///   escape, as [`Shown`] writes it;
/// - a value of several lines keeps them, joined by `<br>`, so no line of
///   the summary begins with text of the report and none can start a
///   list, a heading or a block of code.
///
/// Every line of the summary begins with text this renderer chose.
#[derive(Debug, Clone, Copy)]
pub struct Markdown<'a> {
    report: &'a Report,
    within: usize,
}

impl<'a> Markdown<'a> {
    /// The most bytes one step's summary may hold on GitHub Actions.
    pub const STEP_SUMMARY: usize = 1_048_576;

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

impl fmt::Display for Markdown<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let report = self.report;
        let head = head(report);
        let sections: Vec<String> = ORDER
            .iter()
            .flat_map(|status| {
                report
                    .checks()
                    .iter()
                    .filter(move |checked| checked.finding().status() == *status)
            })
            .map(section)
            .collect();
        let total = sections.len();
        let mut sizes = Vec::with_capacity(total.saturating_add(1));
        let mut size = head.len();
        sizes.push(size);
        for section in &sections {
            size = size.saturating_add(section.len());
            sizes.push(size);
        }
        for (kept, size) in sizes.iter().enumerate().rev() {
            let left = total.saturating_sub(kept);
            let omitted = if left == 0 {
                String::new()
            } else {
                format!(
                    "\nLeft out to fit in {} bytes: {left} of {total} checks.\n",
                    self.within
                )
            };
            if size.saturating_add(omitted.len()) <= self.within {
                f.write_str(&head)?;
                for section in sections.iter().take(kept) {
                    f.write_str(section)?;
                }
                return f.write_str(&omitted);
            }
        }
        Ok(())
    }
}

/// The report's name, its status and its count.
fn head(report: &Report) -> String {
    format!(
        "## {}: {}\n\n{} failed, {} warned, {} ok, {} skipped\n",
        inert(report.name()),
        report.status(),
        report.count(Status::Fail),
        report.count(Status::Warn),
        report.count(Status::Ok),
        report.count(Status::Skip),
    )
}

/// The section of one check: its status and title, then what it found.
fn section(checked: &Checked) -> String {
    let finding = checked.finding();
    let mut section = format!(
        "\n### {}: {}\n\n- id: <code>{}</code>\n- what: {}\n",
        finding.status(),
        inert(checked.title()),
        inert(checked.id()),
        inert(finding.what()),
    );
    // Writing to a `String` cannot fail, so there is no error to hand on.
    if let Some(means) = finding.means() {
        let _ = writeln!(section, "- means: {}", inert(means));
    }
    if let Some(todo) = finding.todo() {
        let _ = writeln!(section, "- todo: {}", inert(todo));
    }
    if let Some(location) = finding.location() {
        let _ = writeln!(
            section,
            "- at: <code>{}</code>",
            inert(&location.to_string())
        );
    }
    if !finding.evidence().is_empty() {
        section.push_str("- evidence:\n");
        for evidence in finding.evidence() {
            let _ = writeln!(
                section,
                "  - <code>{}</code>: {}",
                inert(evidence.name()),
                inert(&evidence.printed())
            );
        }
    }
    section
}

/// `text` as Markdown that shows it and does nothing else: its lines joined
/// by `<br>`, each as [`Shown`] writes it, with every character Markdown
/// or HTML would read as syntax written as its reference.
fn inert(text: &str) -> String {
    let mut inert = String::with_capacity(text.len());
    for (at, line) in lines(text).enumerate() {
        if at > 0 {
            inert.push_str("<br>");
        }
        let shown = Shown(line).to_string();
        for (index, character) in shown.char_indices() {
            match reference(character) {
                Some(reference) => inert.push_str(reference),
                None if character == '.' && after_www(&shown, index) => inert.push_str("&#46;"),
                None => inert.push(character),
            }
        }
    }
    inert
}

/// Whether the three characters before `index` of `text` are `www`, in
/// any case: the dot after them is what GitHub makes a link of.
fn after_www(text: &str, index: usize) -> bool {
    index
        .checked_sub(3)
        .and_then(|start| text.get(start..index))
        .is_some_and(|before| before.eq_ignore_ascii_case("www"))
}

/// The reference that shows `character` where Markdown or HTML would read
/// it as syntax, or `None` where it shows as itself.
const fn reference(character: char) -> Option<&'static str> {
    Some(match character {
        '&' => "&amp;",
        '<' => "&lt;",
        '>' => "&gt;",
        '!' => "&#33;",
        '#' => "&#35;",
        '$' => "&#36;",
        '*' => "&#42;",
        ':' => "&#58;",
        '@' => "&#64;",
        '[' => "&#91;",
        '\\' => "&#92;",
        ']' => "&#93;",
        '_' => "&#95;",
        '`' => "&#96;",
        '|' => "&#124;",
        '~' => "&#126;",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::finding::Finding;
    use lunarlight_secret::Secret;

    use crate::location::Location;
    use crate::render::testing::{SPECIMEN_KEY, fits, specimen};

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
        assert!(
            summary.ends_with("\nLeft out to fit in 1048576 bytes: 10 of 20 checks.\n"),
            "{}",
            &summary[summary.len() - 80..]
        );
    }

    #[test]
    fn no_text_of_the_report_is_markup() {
        let forged = "# heading <img src=x onerror=alert(1)> [link](https://evil.example) ![i](x) \
                      *em* _em_ ~~s~~ `code` | cell | @someone $x$ :smile: \\ &amp; www.evil.example";
        assert_eq!(
            inert(forged),
            "&#35; heading &lt;img src=x onerror=alert(1)&gt; &#91;link&#93;(https&#58;//evil.example) \
             &#33;&#91;i&#93;(x) &#42;em&#42; &#95;em&#95; &#126;&#126;s&#126;&#126; &#96;code&#96; \
             &#124; cell &#124; &#64;someone &#36;x&#36; &#58;smile&#58; &#92; &amp;amp; www&#46;evil.example"
        );
    }

    #[test]
    fn www_is_found_in_any_case_and_only_before_a_dot() {
        assert_eq!(
            inert("WwW.a www.b awww.c"),
            "WwW&#46;a www&#46;b awww&#46;c"
        );
        assert_eq!(inert("www ww.a w.w.w. www"), "www ww.a w.w.w. www");
        assert_eq!(inert(".www.é.www."), ".www&#46;é.www&#46;");
        assert_eq!(inert("éww."), "éww.");
        assert!(after_www("www.", 3));
        assert!(!after_www("ww.", 2));
        assert!(!after_www("é.", 2));
    }

    #[test]
    fn a_value_of_several_lines_keeps_them_on_one_line_of_the_summary() {
        assert_eq!(
            inert("first\r\nsecond\n- item\n"),
            "first<br>second<br>- item<br>"
        );
        assert_eq!(inert("a\rb"), "a&#92;rb");
        assert_eq!(inert(""), "");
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
    fn a_character_that_shows_as_nothing_is_written_as_its_escape() {
        assert_eq!(
            inert("user\u{202e}nimda\u{1b}[2J\u{200b}"),
            "user&#92;u{202e}nimda&#92;u{1b}&#91;2J&#92;u{200b}"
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
}
