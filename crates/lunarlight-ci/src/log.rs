//! Text for a log a CI runner reads commands from, which starts none.

use std::ops::RangeInclusive;

/// The Unicode format characters (general category Cf, Unicode 16) a log
/// drops: each can make a line read otherwise than it is, as a bidi
/// override, an isolate, a zero-width character, a tag or a soft hyphen
/// does, and a runner's search for a command skips a zero-width one. The
/// list is written out, and not asked of a table of Unicode, so that every
/// implementation drops exactly the same ones.
const FORMATTING: [RangeInclusive<char>; 20] = [
    '\u{ad}'..='\u{ad}',
    '\u{600}'..='\u{605}',
    '\u{61c}'..='\u{61c}',
    '\u{6dd}'..='\u{6dd}',
    '\u{70f}'..='\u{70f}',
    '\u{890}'..='\u{891}',
    '\u{8e2}'..='\u{8e2}',
    '\u{180e}'..='\u{180e}',
    '\u{200b}'..='\u{200f}',
    '\u{202a}'..='\u{202e}',
    '\u{2060}'..='\u{2064}',
    '\u{2066}'..='\u{206f}',
    '\u{feff}'..='\u{feff}',
    '\u{fff9}'..='\u{fffb}',
    '\u{110bd}'..='\u{110bd}',
    '\u{110cd}'..='\u{110cd}',
    '\u{13430}'..='\u{1343f}',
    '\u{1bca0}'..='\u{1bca3}',
    '\u{1d173}'..='\u{1d17a}',
    '\u{e0000}'..='\u{e007f}',
];

/// The escape a colour starts with, which a log keeps.
const ESCAPE: char = '\u{1b}';

/// The commands that start anywhere in a line, after their `##`, each read
/// in any case: GitHub's older form has nothing between, Azure's logging
/// command `vso` and `TeamCity`'s service message `teamcity`.
const ANYWHERE: [&str; 3] = ["", "vso", "teamcity"];

/// Whether `character` is dropped from a log: a control character but the
/// escape a colour starts with, a tab and the ends of lines, or one of
/// [`FORMATTING`].
pub(crate) fn unprintable(character: char) -> bool {
    (character.is_control() && !matches!(character, ESCAPE | '\t' | '\r' | '\n'))
        || FORMATTING.iter().any(|range| range.contains(&character))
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
    let together = inert(&[line, text].concat());
    if together == [inert(line), alone.clone()].concat() {
        alone
    } else {
        format!("\n{alone}")
    }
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
    /// What the open line holds so far, as it was given.
    open: String,
}

impl LogLine {
    /// `text` as it is written, with the line it leaves open remembered.
    /// `ended` says that a line break is written after it, which the caller
    /// writes.
    pub fn written(&mut self, text: &str, ended: bool) -> String {
        let written = continuing(&self.open, text);
        let line = if written == inert(text) {
            [self.open.as_str(), text].concat()
        } else {
            text.to_owned()
        };
        self.open = if ended {
            String::new()
        } else {
            line.rsplit(['\r', '\n'])
                .next()
                .unwrap_or_default()
                .to_owned()
        };
        written
    }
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
            inert("\u{1b}[32mpassed\u{1b}[39m\u{7}\u{9b}2K\u{202e}\u{e0041}\u{600}"),
            "\u{1b}[32mpassed\u{1b}[39m2K"
        );
        assert_eq!(inert("a\tb"), "a\tb");
        for kept in [' ', 'é', '\u{2028}', '\u{a0}', '\u{2065}', '\u{fe0f}'] {
            assert!(!unprintable(kept), "{kept:?}");
        }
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
        assert_eq!(line.open, ":error::x");
        assert_eq!(line.written("done", true), "done");
        assert_eq!(line.open, "");
        assert_eq!(line.written("a\n:", false), "a\n:");
        assert_eq!(line.open, ":");
        assert_eq!(line.written(":x\r\nb", false), "\n:x\r\nb");
        assert_eq!(line.open, "b");
        assert_eq!(line.written("\r", false), "\r");
        assert_eq!(line.open, "");
    }
}
