//! Text for a log a CI runner reads commands from, which starts none.

use lunarlight_json::{Options, parse};
use lunarlight_shown::{is_format, is_invisible};

/// The escape a colour starts with, which a log keeps.
const ESCAPE: char = '\u{1b}';

/// The commands that start anywhere in a line, after their `##`, each read
/// in any case: GitHub's older form has nothing between, Azure's logging
/// command `vso` and `TeamCity`'s service message `teamcity`.
const ANYWHERE: [&str; 3] = ["", "vso", "teamcity"];

/// Whether `character` is dropped from a log: a control character but the
/// escape a colour starts with, a tab and the ends of lines, or a format
/// character of Unicode ([`is_format`]).
///
/// A format character can make a line read otherwise than it is, as a bidi
/// override, an isolate, a zero-width character, a tag or a soft hyphen
/// does, and a runner's search for a command skips a zero-width one. The
/// list is `lunarlight-shown`'s, so that what a log drops is what a
/// terminal is shown as an escape. The line and paragraph separators are
/// not on it and are kept: a runner trims them as white space before it
/// looks for a command, and so does this.
pub(crate) fn unprintable(character: char) -> bool {
    (character.is_control() && !matches!(character, ESCAPE | '\t' | '\r' | '\n'))
        || is_format(character)
}

/// `text` as a log's lines that start no command.
///
/// ```
/// use lunarlight_ci::inert;
///
/// assert_eq!(inert("ok\n  ::error::forged"), "ok\n  \\::error::forged");
/// assert_eq!(inert("x ##vso[task.complete]"), "x ##vso [task.complete]");
/// ```
///
/// GitHub Actions, and the runners of Forgejo and Gitea after it, read a
/// line whose text, once trimmed, starts with `::` as a workflow command,
/// and `##[` anywhere in a line as one in its older form. Azure Pipelines
/// reads `##vso[` anywhere in a line as a logging command, and `##[` as a
/// formatting command; `TeamCity` reads `##teamcity[`. Each runner ends a line
/// at `\r\n`, `\r` and `\n`, and so does this.
///
/// Such a line keeps its words: a `\` goes before the `::`, after any white
/// space and any colour, and a space before the `[`, in any case. Every
/// control and format character but the escape a colour starts with, a tab
/// and the ends of lines is dropped first: .NET trims a vertical tab and a
/// form feed, and the string search the runners use skips a zero-width
/// character, so none hides a command from this. The ends of lines are
/// kept as they are.
///
/// Text from outside, such as what an analyser, a test or a process said,
/// then reaches the log only as text. The escape a colour starts with is
/// kept because a tool writes its own colours through this; text from
/// outside is passed through [`lunarlight_shown::Shown`] first, so that its
/// own escapes are written as text. A tool's own commands are written past
/// this.
#[must_use]
pub fn inert(text: &str) -> String {
    let mut inert = String::with_capacity(text.len());
    let mut line = String::new();
    let mut characters = text.chars().filter(|character| !unprintable(*character));
    for character in characters.by_ref() {
        if matches!(character, '\r' | '\n') {
            inert.push_str(&inert_line(&line));
            line.clear();
            inert.push(character);
        } else {
            line.push(character);
        }
    }
    inert.push_str(&inert_line(&line));
    inert
}

/// `text`, made inert to continue a line that holds `line` already, so the
/// whole line is: where the two would start a command together that
/// neither starts alone, or the two make inert otherwise than each alone,
/// it goes on a line of its own.
///
/// ```
/// use lunarlight_ci::continuing;
///
/// assert_eq!(continuing(":", ":error::forged"), "\n:error::forged");
/// assert_eq!(continuing("built ", "in 3s"), "in 3s");
/// ```
#[must_use]
pub fn continuing(line: &str, text: &str) -> String {
    let alone = inert(text);
    if continues(line, text, &alone) {
        alone
    } else {
        format!("\n{alone}")
    }
}

/// Whether `line` and `text`, which is `alone` once it is made inert, are
/// made inert together as each is alone.
fn continues(line: &str, text: &str, alone: &str) -> bool {
    inert(&[line, text].concat()) == [inert(line).as_str(), alone].concat()
}

/// The line a stream of a log has open, which a runner reads whole however
/// many writes made it.
///
/// Each write is made inert as it continues that line ([`continuing`]), so
/// two writes start no command together that neither starts alone. Keep
/// one for each stream: standard output and standard error are each a line
/// of their own until they reach the log.
///
/// ```
/// use lunarlight_ci::LogLine;
///
/// let mut line = LogLine::default();
/// assert_eq!(line.written(":", false), ":");
/// assert_eq!(line.written(":error::forged", true), "\n:error::forged");
/// assert_eq!(line.written("::x", true), "\\::x");
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LogLine {
    /// A line that the next write continues as it continues the open one:
    /// what [`carried`] keeps of it, a few characters at most.
    open: String,
}

impl LogLine {
    /// `text` as it is written, with the line it leaves open remembered.
    /// `ended` says that a line break is written after it, which the caller
    /// writes.
    pub fn written(&mut self, text: &str, ended: bool) -> String {
        let alone = inert(text);
        let (written, line) = if continues(&self.open, text, &alone) {
            (alone, [self.open.as_str(), text].concat())
        } else {
            (format!("\n{alone}"), text.to_owned())
        };
        let line = line.rsplit(['\r', '\n']).next().unwrap_or_default();
        self.open = if ended { String::new() } else { carried(line) };
        written
    }
}

/// The shortest line that every text continues as it continues `line`, so a
/// line that is written in many pieces is neither read again nor held whole.
///
/// A line tells of itself whether something stands on it already, which is an
/// `x` here, and what its end may still become with the next text: the `::`
/// or the colour of its start, or the `##` and the name of a command that
/// starts anywhere. White space and whole colours at its start tell nothing.
fn carried(line: &str) -> String {
    let line: String = line
        .chars()
        .filter(|character| !unprintable(*character))
        .collect();
    let rest = line.get(leading(&line)..).unwrap_or_default();
    let code = rest.strip_prefix("\u{1b}[");
    let digit = |character: char| character.is_ascii_digit() || character == ';';
    if matches!(rest, "" | ":" | "\u{1b}") {
        return rest.to_owned();
    }
    if code.is_some_and(|code| code.chars().all(digit)) {
        return "\u{1b}[".to_owned();
    }
    let mut ends = rest.char_indices().filter_map(|(at, _)| rest.get(at..));
    let end = ends.find(|end| starts_command(end)).unwrap_or_default();
    format!("x{end}")
}

/// Whether `end` is the start of a command that starts anywhere in a line, up
/// to the `[` after its name.
fn starts_command(end: &str) -> bool {
    let named = |after: &str| {
        let mut starts = ANYWHERE.iter().filter_map(|name| name.get(..after.len()));
        starts.any(|start| start.eq_ignore_ascii_case(after))
    };
    end == "#" || end.strip_prefix("##").is_some_and(named)
}

/// The JSON `text` on one line of a log, which no runner reads as a
/// command and every JSON reader reads as `text`, or `None` where `text`
/// is no JSON within `json`'s default limits.
///
/// ```
/// use lunarlight_ci::inert_json;
///
/// let text = "{\n  \"note\": \"x ##vso[task.complete]\",\n  \"took\": 1.50e3\n}";
/// assert_eq!(
///     inert_json(text).as_deref(),
///     Some(r#"{"note":"x \u0023\u0023vso[task.complete]","took":1.50e3}"#)
/// );
/// assert_eq!(inert_json("{"), None);
/// ```
///
/// The white space between its tokens is left out, and a string holds a
/// line break only as its escape, so it is one line, and it starts with
/// `{`, `[`, `"`, a digit, `-` or a literal: never with the `::` of a
/// workflow command, after any white space or colour. The commands that
/// start anywhere in a line all start with `##`, which only a string can
/// hold, so every `#` in a string is written as `\u0023`. Every control
/// character, a line or paragraph separator and every format character
/// `shown` lists is written as its escape too, in UTF-16 as JSON escapes:
/// a runner's search for a command skips a zero-width character, as
/// [`inert`] says, and a viewer may end a line at a separator.
///
/// Every other token is written as it is: a number keeps its spelling, so
/// `1.0`, `-0`, `1e21` and an integer past any double read as they were
/// written, and the TypeScript package writes the same line of the same
/// text. Each escape is one JSON has for its character, so whatever reads
/// the line as JSON reads what the text said: a tool writes what it found
/// as JSON to its log, and another reads it back from there.
#[must_use]
pub fn inert_json(text: &str) -> Option<String> {
    inert_json_within(text, &Options::new())
}

/// The JSON `text` on one line of a log, as [`inert_json`] writes it, or
/// `None` where `text` is no JSON within the limits of `options`.
///
/// ```
/// use lunarlight_ci::inert_json_within;
/// use lunarlight_json::{Limits, Options};
///
/// let text = "[\n  \"#1\"\n]";
/// let within = Options::new().limits(Limits::new().bytes(64));
/// assert_eq!(
///     inert_json_within(text, &within).as_deref(),
///     Some(r#"["\u00231"]"#)
/// );
/// let under = Options::new().limits(Limits::new().bytes(4));
/// assert_eq!(inert_json_within(text, &under), None);
/// ```
///
/// A tool's findings can be larger than the megabyte `json` reads by
/// default, and the caller that knows how large they may be says so here,
/// so they are written on one line too. Only the limits are read: the
/// line has no layout to take an indent or a line end from. Nothing else
/// is the caller's to choose: a `#` in a string is written as `\u0023`
/// however large the text, as it is what keeps a runner from reading
/// `##vso[...]`, `##[error]` and the like in a string as a command, and
/// whatever reads the line as JSON reads `#` back from it.
#[must_use]
pub fn inert_json_within(text: &str, options: &Options) -> Option<String> {
    parse(text, options).ok()?;
    // A byte order mark the parser takes before the value is no part of it,
    // and is a format character a line may not start with.
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut inert = String::with_capacity(text.len());
    let mut characters = text.chars();
    let mut quoted = false;
    while let Some(character) = characters.next() {
        if !quoted {
            if !matches!(character, ' ' | '\t' | '\r' | '\n') {
                quoted = character == '"';
                inert.push(character);
            }
        } else if character == '\\' {
            // An escape is ASCII, and is kept as it is written.
            inert.push(character);
            inert.extend(characters.next());
        } else if acted_on(character) {
            let mut units = [0; 2];
            for unit in character.encode_utf16(&mut units) {
                inert.push_str("\\u");
                for shift in [12, 8, 4, 0] {
                    let digit = unit.checked_shr(shift).unwrap_or_default() & 0xf;
                    inert.extend(char::from_digit(u32::from(digit), 16));
                }
            }
        } else {
            quoted = character != '"';
            inert.push(character);
        }
    }
    Some(inert)
}

/// Whether a runner or a viewer could act on `character` in JSON written
/// on one line: the `#` every command that starts anywhere in a line
/// starts with, a control character, and one that shows as nothing or
/// ends a line ([`is_invisible`]). None of them is JSON's syntax, so each
/// stands in a string, where its escape reads as itself.
fn acted_on(character: char) -> bool {
    character == '#' || character.is_control() || is_invisible(character)
}

/// One line, without its end, that starts no command.
fn inert_line(line: &str) -> String {
    let anywhere = spaced(line);
    let start = leading(&anywhere);
    match anywhere.get(start..) {
        Some(rest) if rest.starts_with("::") => {
            format!("{}\\{rest}", anywhere.get(..start).unwrap_or_default())
        }
        _ => anywhere,
    }
}

/// `line` with a space before the `[` of every command that starts
/// anywhere in a line.
fn spaced(line: &str) -> String {
    let mut spaced = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(character) = rest.chars().next() {
        if let Some(name) = rest.strip_prefix("##").and_then(command) {
            spaced.push_str("##");
            spaced.push_str(name);
            spaced.push_str(" [");
            rest = rest.get(name.len().saturating_add(3)..).unwrap_or_default();
        } else {
            spaced.push(character);
            rest = rest.get(character.len_utf8()..).unwrap_or_default();
        }
    }
    spaced
}

/// The name, as it is written, of the command `after` starts with, where it
/// is one of [`ANYWHERE`] followed by `[`.
fn command(after: &str) -> Option<&str> {
    ANYWHERE.iter().find_map(|name| {
        let written = after.get(..name.len())?;
        let bracket = after.get(name.len()..)?;
        (written.eq_ignore_ascii_case(name) && bracket.starts_with('[')).then_some(written)
    })
}

/// The bytes at the start of `line` a runner passes over before it looks
/// for a command: white space, which it trims, and the colours a console
/// starts a line with.
fn leading(line: &str) -> usize {
    let mut at = 0;
    loop {
        let rest = line.get(at..).unwrap_or_default();
        if let Some(space) = rest
            .chars()
            .next()
            .filter(|character| character.is_whitespace())
        {
            at = at.saturating_add(space.len_utf8());
        } else if let Some(colour) = colour(rest) {
            at = at.saturating_add(colour);
        } else {
            return at;
        }
    }
}

/// The length of the colour `text` starts with: an escape, `[`, digits and
/// `;`, and `m`.
fn colour(text: &str) -> Option<usize> {
    let body = text.strip_prefix("\u{1b}[")?;
    let digits = body
        .bytes()
        .take_while(|byte| byte.is_ascii_digit() || *byte == b';')
        .count();
    body.get(digits..)?
        .starts_with('m')
        .then(|| digits.saturating_add(3))
}

#[cfg(test)]
mod tests {
    use super::*;
    use lunarlight_json::Limits;

    #[test]
    fn no_line_starts_a_workflow_command_however_it_is_indented() {
        for (text, made) in [
            ("::error::injected", "\\::error::injected"),
            ("x\r::add-mask::s", "x\r\\::add-mask::s"),
            ("x\r\n::error::y", "x\r\n\\::error::y"),
            ("x\n\r::error::y", "x\n\r\\::error::y"),
            (
                "Rejected: x\n::error file=a,line=1::injected",
                "Rejected: x\n\\::error file=a,line=1::injected",
            ),
            (
                "    Why: no\n  \t::warning::x",
                "    Why: no\n  \t\\::warning::x",
            ),
            ("\u{a0}\u{2003}::notice::x", "\u{a0}\u{2003}\\::notice::x"),
            ("text ##[error]injected", "text ## [error]injected"),
            (
                "x ##vso[task.setvariable variable=a]b",
                "x ##vso [task.setvariable variable=a]b",
            ),
            ("%0A::error::x", "%0A::error::x"),
            (
                "x ##teamcity[buildStatus text='passed']",
                "x ##teamcity [buildStatus text='passed']",
            ),
            (
                "\u{1b}[32m ::error::x\u{1b}[39m",
                "\u{1b}[32m \\::error::x\u{1b}[39m",
            ),
            (
                "  \u{1b}[1m\u{1b}[37;41m::error::x",
                "  \u{1b}[1m\u{1b}[37;41m\\::error::x",
            ),
        ] {
            assert_eq!(inert(text), made, "{text:?}");
        }
    }

    #[test]
    fn a_line_that_starts_no_command_is_kept_as_it_is() {
        let kept =
            "src/Money.php:7  LessThan  survived\n    Reproduce: a::b, c:d\n{\"a\": \"::x\"}";
        assert_eq!(inert(kept), kept);
        assert_eq!(inert(""), "");
        assert_eq!(inert("\n"), "\n");
        assert_eq!(inert("# [x] ## x #[x]"), "# [x] ## x #[x]");
    }

    #[test]
    fn a_command_is_inert_whatever_white_space_case_or_invisible_character_comes_first() {
        for (text, made) in [
            ("\u{85}::error::x", "\\::error::x"),
            ("\u{2028}\u{3000}::error::x", "\u{2028}\u{3000}\\::error::x"),
            ("\u{b}\u{c}::error::x", "\\::error::x"),
            ("\u{200b}::error::x", "\\::error::x"),
            ("#\u{200b}#[error]x", "## [error]x"),
            (
                "x ##VSO[task.setvariable variable=a]b",
                "x ##VSO [task.setvariable variable=a]b",
            ),
            ("x ##Vso[task.complete]", "x ##Vso [task.complete]"),
            ("x ##TeamCity[a]", "x ##TeamCity [a]"),
            ("::stop-commands::token", "\\::stop-commands::token"),
            ("  ::add-mask::secret", "  \\::add-mask::secret"),
            ("###[x] ####vso[y]", "### [x] ####vso [y]"),
            ("##vs[x] ##vso", "##vs[x] ##vso"),
            ("\u{1b}[::x", "\u{1b}[::x"),
            ("\u{1b}[1;2::x", "\u{1b}[1;2::x"),
            ("\u{1b}m::x", "\u{1b}m::x"),
            ("é::x", "é::x"),
            (":", ":"),
        ] {
            assert_eq!(inert(text), made, "{text:?}");
        }
    }

    #[test]
    fn the_escape_of_a_colour_is_kept_and_every_other_unprintable_character_dropped() {
        assert_eq!(
            inert("\u{1b}[32mpassed\u{1b}[39m\u{7}\u{9b}2K\u{202e}\u{e0041}\u{600}\u{2065}"),
            "\u{1b}[32mpassed\u{1b}[39m2K"
        );
        assert_eq!(inert("a\tb"), "a\tb");
        for kept in [' ', 'é', '\u{2028}', '\u{2029}', '\u{a0}', '\u{fe0f}'] {
            assert!(!unprintable(kept), "{kept:?}");
        }
    }

    #[test]
    fn json_is_one_line_with_no_command_and_reads_as_the_same_value() {
        let text = "{\n  \"##[group]\": [\"::error::x\\r\\n::add-mask::s\", \"a ##vso[x]\"],\n\t\"colour\": \"\\u001b[31m\u{7f}\u{9b}2K\",\r\n  \"hidden\": \"#\u{200b}#[error]\u{202e}\u{e0041}\",\n  \"lines\": \"a\u{2028}b\u{2029}c\u{85}d\",\n  \"kept\": \"é 中 \\\"q\\\" \\\\ : :: \\u0041\",\n  \"numbers\": [1.0, -0, 1e21, 18446744073709551616, true, null, {}]\n}";
        let line = inert_json(text).unwrap();
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&line).ok(),
            serde_json::from_str::<serde_json::Value>(text).ok()
        );
        assert!(!line.contains(['#', '\r', '\n', '\t', '\u{2028}', '\u{2029}', '\u{85}']));
        assert!(!line.chars().any(unprintable));
        assert_eq!(inert(&line), line);
        assert!(
            line.contains(r#""kept":"é 中 \"q\" \\ : :: \u0041""#),
            "{line}"
        );
        assert!(
            line.contains(r"\u0023\u200b\u0023[error]\u202e\udb40\udc41"),
            "{line}"
        );
        assert!(line.contains(r"a\u2028b\u2029c\u0085d"), "{line}");
        assert!(line.contains(r"\u001b[31m\u007f\u009b2K"), "{line}");
        assert!(
            line.contains("[1.0,-0,1e21,18446744073709551616,true,null,{}]"),
            "{line}"
        );
    }

    #[test]
    fn what_is_no_json_is_written_as_nothing() {
        for refused in ["", "{", "[1,]", "#", "{\"a\":1}x", "\"\u{1}\""] {
            assert_eq!(inert_json(refused), None, "{refused:?}");
        }
        assert_eq!(
            inert_json(" \"::add-mask::s\" ").as_deref(),
            Some("\"::add-mask::s\"")
        );
    }

    #[test]
    fn json_past_the_default_limits_is_written_within_a_callers() {
        let text = format!(
            "{{\"note\": \"##vso[x]\",{}\"n\": 1}}",
            " ".repeat(1024 * 1024)
        );
        assert_eq!(inert_json(&text), None);
        let larger = Options::new().limits(Limits::new().bytes(2 * 1024 * 1024));
        assert_eq!(
            inert_json_within(&text, &larger).as_deref(),
            Some(r#"{"note":"\u0023\u0023vso[x]","n":1}"#)
        );
        let shallow = Options::new().limits(Limits::new().depth(1));
        assert_eq!(inert_json_within("[[1]]", &shallow), None);
        assert_eq!(inert_json_within("[1]", &shallow).as_deref(), Some("[1]"));
    }

    #[test]
    fn text_that_would_start_a_command_with_its_line_goes_on_a_line_of_its_own() {
        assert_eq!(continuing(":", ":error::x"), "\n:error::x");
        assert_eq!(continuing("  :", ":x"), "\n:x");
        assert_eq!(continuing("#", "#[error]x"), "\n#[error]x");
        assert_eq!(continuing("##v", "so[x]"), "\nso[x]");
        assert_eq!(continuing("a", "::x"), "\n\\::x");
        assert_eq!(continuing("a", "b::x"), "b::x");
        assert_eq!(continuing("", "::x"), "\\::x");
        assert_eq!(continuing("a\n", "::x"), "\\::x");
    }

    #[test]
    fn an_open_line_is_remembered_until_it_ends() {
        let mut line = LogLine::default();
        assert_eq!(line.written("  ", false), "  ");
        assert_eq!(line.written(":", false), ":");
        assert_eq!(line.written(":error::x", false), "\n:error::x");
        assert_eq!(line.open, "x");
        assert_eq!(line.written("done", true), "done");
        assert_eq!(line.open, "");
        assert_eq!(line.written("a\n:", false), "a\n:");
        assert_eq!(line.open, ":");
        assert_eq!(line.written(":x\r\nb", false), "\n:x\r\nb");
        assert_eq!(line.open, "x");
        assert_eq!(line.written("\r", false), "\r");
        assert_eq!(line.open, "");
    }

    #[test]
    fn what_is_held_of_a_line_is_what_its_end_may_become() {
        for (line, held) in [
            ("", ""),
            (" \t\u{1b}[1;31m ", ""),
            (" :", ":"),
            ("::", "x"),
            (" \u{1b}", "\u{1b}"),
            ("\u{1b}[", "\u{1b}["),
            (" \u{1b}[1;2", "\u{1b}["),
            ("\u{1b}[1K", "x"),
            ("a", "x"),
            ("a:", "x"),
            ("#", "x#"),
            ("a\u{200b}###", "x##"),
            ("##V\u{200b}S", "x##VS"),
            ("##vso", "x##vso"),
            ("##vsoa", "x"),
            ("##vs #", "x#"),
            ("é##teamcit", "x##teamcit"),
            ("##é", "x"),
        ] {
            assert_eq!(carried(line), held, "{line:?}");
        }
    }

    /// What is written of `texts`, each continuing the whole of the line the
    /// ones before it leave open.
    fn continuing_the_whole_line(texts: &[&str]) -> Vec<String> {
        let mut open = String::new();
        let written = |text: &&str| {
            let written = continuing(&open, text);
            if written != inert(text) {
                open.clear();
            }
            open.push_str(text);
            if let Some(at) = open.rfind(['\r', '\n']) {
                open.drain(..=at);
            }
            written
        };
        texts.iter().map(written).collect()
    }

    #[test]
    fn a_line_written_in_pieces_is_written_as_if_all_of_it_were_held() {
        let pieces = [
            ":", "#", "[", "v", "\u{1b}", "1", "m", " ", "x", "\n", "\u{200b}", "::x", "##VSO[a",
        ];
        for first in pieces {
            for second in pieces {
                for third in pieces {
                    for fourth in pieces {
                        let texts = [first, second, third, fourth];
                        let mut line = LogLine::default();
                        let written = texts.map(|text| line.written(text, false));
                        let whole = continuing_the_whole_line(&texts);
                        assert_eq!(written.as_slice(), whole, "{texts:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_line_that_never_ends_is_held_in_a_few_characters() {
        let mut line = LogLine::default();
        for _ in 0..100_000 {
            assert_eq!(line.written(".", false), ".");
        }
        assert_eq!(line.open, "x");
        assert_eq!(line.written("\u{1b}[", true), "\u{1b}[");
        for _ in 0..1_000 {
            assert_eq!(line.written(" \u{1b}[1m", false), " \u{1b}[1m");
        }
        assert_eq!(line.open, "");
    }
}
