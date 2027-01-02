//! A step's summary: text quoted in it that is no markup, and a summary
//! kept within the size a runner takes.

use std::fmt::{self, Write as _};

use lunarlight_shown::{Shown, ShownLines};

/// The most bytes one step's summary may hold on GitHub Actions. A runner
/// refuses a summary over it, and then shows none of it.
pub const MOST_STEP_SUMMARY_BYTES: usize = 1_048_576;

/// Text quoted in Markdown, such as a step's summary, that shows what it is
/// and does nothing else.
///
/// ```
/// use lunarlight_ci::Inline;
///
/// let name = "[link](https://evil.example)\n# heading";
/// assert_eq!(
///     Inline(name).to_string(),
///     "&#91;link&#93;(https&#58;//evil.example)<br>&#35; heading"
/// );
/// ```
///
/// A tool quotes what it was handed, and a summary is rendered as Markdown,
/// where a name could add a heading, a link, an image that loads from
/// anywhere, a mention or HTML of its own. So the text is made inert:
///
/// - each character Markdown or HTML reads as syntax is written as the
///   character reference that shows it: `&`, `<` and `>` as `&amp;`,
///   `&lt;` and `&gt;`, and `` ` ``, `*`, `_`, `~`, `[`, `]`, `#`, `!`,
///   `|`, `\`, `$`, `@` and `:` as `&#96;` and the like;
/// - `www.` is written with its dot as `&#46;`, which with `:` and `@`
///   written as references leaves nothing GitHub turns into a link on its
///   own: an address, `www.` or an e-mail;
/// - a control character, or one that shows as nothing, is written as its
///   escape, and a backslash as two, as [`Shown`] writes them;
/// - text of several lines keeps them, joined by `<br>`, so no line of the
///   summary begins with quoted text and none can start a list, a heading
///   or a block of code.
///
/// So every line of a summary begins with text its writer chose.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Inline<'a>(pub &'a str);

impl fmt::Display for Inline<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (at, line) in ShownLines::lines_of(self.0).enumerate() {
            if at > 0 {
                f.write_str("<br>")?;
            }
            let shown = Shown(line).to_string();
            for (index, character) in shown.char_indices() {
                match reference(character) {
                    Some(reference) => f.write_str(reference)?,
                    None if character == '.' && after_www(&shown, index) => f.write_str("&#46;")?,
                    None => f.write_char(character)?,
                }
            }
        }
        Ok(())
    }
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

/// What a summary left out to fit, for the line that says so.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct LeftOut {
    /// The most bytes the summary was given.
    pub limit: usize,
    /// How many sections it left out.
    pub left: usize,
    /// How many sections it was handed.
    pub total: usize,
}

/// A summary of a head and sections, never longer than its limit.
///
/// A runner refuses a step's summary over a size, [`MOST_STEP_SUMMARY_BYTES`] on
/// GitHub Actions, and then shows none of it. So the summary is never
/// longer than its limit, in bytes of UTF-8: it keeps the head and as many
/// sections as fit, in their order, and ends with a line that says how many
/// it left out, worded by its writer. A limit too small for the head and
/// that line writes nothing at all. A summary that shares its step with
/// other text is given what is left ([`within`](Self::within)).
///
/// The sections are in the order they matter, since the last are the
/// first to go: what needs a person before what does not.
///
/// ```
/// use lunarlight_ci::Summary;
///
/// let sections = ["\n### one\n\n- the first\n", "\n### two\n\n- the second\n"];
/// let summary = Summary::new("## checks\n", &sections).within(50);
/// let written = summary.written(|cut| format!("\n{} of {} left out.\n", cut.left, cut.total));
/// assert_eq!(written, "## checks\n\n### one\n\n- the first\n\n1 of 2 left out.\n");
/// ```
#[derive(Debug, Clone, Copy)]
pub struct Summary<'a, S> {
    head: &'a str,
    sections: &'a [S],
    within: usize,
}

impl<'a, S: AsRef<str>> Summary<'a, S> {
    /// `head`, then `sections`, within [`MOST_STEP_SUMMARY_BYTES`].
    #[must_use]
    pub const fn new(head: &'a str, sections: &'a [S]) -> Self {
        Self {
            head,
            sections,
            within: MOST_STEP_SUMMARY_BYTES,
        }
    }

    /// The summary in at most `bytes` bytes, for a step whose summary holds
    /// other text as well, or a CI with a limit of its own.
    #[must_use]
    pub const fn within(self, bytes: usize) -> Self {
        Self {
            within: bytes,
            ..self
        }
    }

    /// The summary written to `out`, with the line `left_out` words where
    /// a section is left out.
    ///
    /// # Errors
    ///
    /// The error of `out`, where it fails.
    pub fn write(
        &self,
        out: &mut impl fmt::Write,
        left_out: impl Fn(LeftOut) -> String,
    ) -> fmt::Result {
        let total = self.sections.len();
        let mut sizes = Vec::with_capacity(total.saturating_add(1));
        let mut size = self.head.len();
        sizes.push(size);
        for section in self.sections {
            size = size.saturating_add(section.as_ref().len());
            sizes.push(size);
        }
        for (kept, size) in sizes.iter().enumerate().rev() {
            let left = total.saturating_sub(kept);
            let omitted = if left == 0 {
                String::new()
            } else {
                left_out(LeftOut {
                    limit: self.within,
                    left,
                    total,
                })
            };
            if size.saturating_add(omitted.len()) <= self.within {
                out.write_str(self.head)?;
                for section in self.sections.iter().take(kept) {
                    out.write_str(section.as_ref())?;
                }
                return out.write_str(&omitted);
            }
        }
        Ok(())
    }

    /// The summary as a string, as [`write`](Self::write) writes it.
    #[must_use]
    pub fn written(&self, left_out: impl Fn(LeftOut) -> String) -> String {
        let mut written = String::new();
        // Writing to a `String` cannot fail, so there is no error to hand on.
        let _ = self.write(&mut written, left_out);
        written
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lunarlight_testkit::fits;

    fn inert(text: &str) -> String {
        Inline(text).to_string()
    }

    fn counted(cut: LeftOut) -> String {
        format!(
            "\nLeft out to fit in {} bytes: {} of {} sections.\n",
            cut.limit, cut.left, cut.total
        )
    }

    #[test]
    fn no_text_is_markup() {
        let forged = "# heading <img src=x onerror=alert(1)> [link](https://evil.example) ![i](x) \
                      *em* _em_ ~~s~~ `code` | cell | @someone $x$ :smile: \\ &amp; www.evil.example";
        assert_eq!(
            inert(forged),
            "&#35; heading &lt;img src=x onerror=alert(1)&gt; &#91;link&#93;(https&#58;//evil.example) \
             &#33;&#91;i&#93;(x) &#42;em&#42; &#95;em&#95; &#126;&#126;s&#126;&#126; &#96;code&#96; \
             &#124; cell &#124; &#64;someone &#36;x&#36; &#58;smile&#58; &#92;&#92; &amp;amp; www&#46;evil.example"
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
    fn text_of_several_lines_keeps_them_on_one_line() {
        assert_eq!(
            inert("first\r\nsecond\n- item\n"),
            "first<br>second<br>- item<br>"
        );
        assert_eq!(inert("a\rb"), "a&#92;rb");
        assert_eq!(inert(""), "");
    }

    #[test]
    fn a_character_that_shows_as_nothing_is_written_as_its_escape() {
        assert_eq!(
            inert("user\u{202e}nimda\u{1b}[2J\u{200b}"),
            "user&#92;u{202e}nimda&#92;u{1b}&#91;2J&#92;u{200b}"
        );
    }

    #[test]
    fn a_writer_that_fails_stops_the_text_with_its_error() {
        for text in ["a\nb", "[x]", "www.a"] {
            let whole = inert(text).len();
            for room in 0..whole {
                assert!(!fits(&Inline(text), room), "{text:?} {room}");
            }
            assert!(fits(&Inline(text), whole));
        }
    }

    const HEAD: &str = "## head\n";
    const SECTIONS: [&str; 3] = ["\n### one\n", "\n### two\n", "\n### three\n"];

    #[test]
    fn a_summary_that_fits_is_whole() {
        let whole = format!("{HEAD}{}", SECTIONS.concat());
        let summary = Summary::new(HEAD, &SECTIONS);
        assert_eq!(summary.written(counted), whole);
        assert_eq!(summary.within(whole.len()).written(counted), whole);
    }

    #[test]
    fn the_summary_keeps_as_many_sections_as_fit_with_the_line_that_counts_the_rest() {
        let whole = format!("{HEAD}{}", SECTIONS.concat());
        let summary = Summary::new(HEAD, &SECTIONS);
        assert_eq!(summary.within(whole.len() - 1).written(counted), "");
        let short = |cut: LeftOut| format!("+{}", cut.left);
        let mut kept = Vec::new();
        for limit in 0..=whole.len() + 100 {
            let written = summary.within(limit).written(short);
            assert!(written.len() <= limit, "{limit}");
            if written.is_empty() || written == whole {
                continue;
            }
            let sections = written.matches("###").count();
            let line = format!("+{}", 3 - sections);
            assert_eq!(
                written,
                format!("{HEAD}{}{line}", SECTIONS[..sections].concat()),
                "{limit}"
            );
            kept.push(sections);
        }
        // Every count of sections is kept at some limit, the fewer first.
        kept.dedup();
        assert_eq!(kept, [0, 1, 2]);
        assert_eq!(summary.within(HEAD.len() + 2).written(short), "## head\n+3");
        assert_eq!(summary.within(HEAD.len() + 1).written(short), "");
        assert_eq!(summary.within(0).written(counted), "");
    }

    #[test]
    fn a_summary_with_no_sections_needs_no_room_for_what_it_left_out() {
        let none: [&str; 0] = [];
        let summary = Summary::new(HEAD, &none);
        assert_eq!(summary.within(HEAD.len()).written(counted), HEAD);
        assert_eq!(summary.within(HEAD.len() - 1).written(counted), "");
    }

    #[test]
    fn the_limit_of_a_step_summary_is_a_mebibyte() {
        assert_eq!(MOST_STEP_SUMMARY_BYTES, 1024 * 1024);
        let long = "x".repeat(100_000);
        let sections = vec![long; 20];
        let written = Summary::new("", &sections).written(counted);
        assert!(written.len() <= MOST_STEP_SUMMARY_BYTES);
        assert!(written.ends_with("\nLeft out to fit in 1048576 bytes: 10 of 20 sections.\n"));
    }

    #[test]
    fn a_writer_that_fails_stops_the_summary_with_its_error() {
        struct Shown<'s>(Summary<'s, &'s str>);
        impl fmt::Display for Shown<'_> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.0.write(f, counted)
            }
        }
        let summary = Shown(Summary::new(HEAD, &SECTIONS));
        let whole = summary.to_string().len();
        for room in 0..whole {
            assert!(!fits(&summary, room), "{room}");
        }
        assert!(fits(&summary, whole));
    }
}
