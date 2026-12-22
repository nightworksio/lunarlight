//! Workflow commands, written as the runner reads them: annotations, masks
//! and the outputs a step sets.

use std::fmt;

use lunarlight_lines::{Ends, split};
use lunarlight_secret::Secret;

use crate::log::unprintable;

/// How loud an annotation is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    /// `notice`: worth knowing, and no fault.
    Notice,
    /// `warning`.
    Warning,
    /// `error`.
    Error,
}

impl Level {
    /// The command's name, which is its name in every language.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Notice => "notice",
            Self::Warning => "warning",
            Self::Error => "error",
        }
    }
}

/// One annotation, as the workflow command that makes it: one line, without
/// its end.
///
/// ```
/// use lunarlight_ci::{Annotation, Level};
///
/// let annotation = Annotation::new(Level::Error, "50% left\n::error::forged")
///     .title("lint: a, b")
///     .file("src/app.rs")
///     .line(3);
/// assert_eq!(
///     annotation.to_string(),
///     "::error title=lint%3A a%2C b,file=src/app.rs,line=3::50%25 left%0A::error::forged"
/// );
/// ```
///
/// GitHub Actions reads it, and the runners of Forgejo and Gitea read the
/// same commands. It keeps ten annotations of each level from a step and
/// fifty from a job, and drops the rest without a word, so a tool that may
/// write more ranks them first and writes the ones that matter.
///
/// # One annotation is one command
///
/// The runner reads a line that starts with `::` as a command, and an
/// annotation quotes what a tool was handed. So every control and format
/// character but a tab and the ends of lines is dropped from each value
/// first, as a log drops them ([`inert`](crate::inert)), so that no escape
/// sequence reaches the log, and then the message and the properties are
/// escaped as the runner's own toolkit escapes them ([`escape_message`],
/// [`escape_property`]). A line break then stays inside its annotation and
/// cannot begin another command, and a file's name cannot add a property
/// of its own.
///
/// A path is written from the repository's root: only then is the
/// annotation shown on that line of the change under review.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Annotation<'a> {
    level: Level,
    message: &'a str,
    title: Option<&'a str>,
    file: Option<&'a str>,
    line: Option<u64>,
    end_line: Option<u64>,
    column: Option<u64>,
    end_column: Option<u64>,
}

impl<'a> Annotation<'a> {
    /// An annotation of `level` that says `message`, placed nowhere.
    #[must_use]
    pub const fn new(level: Level, message: &'a str) -> Self {
        Self {
            level,
            message,
            title: None,
            file: None,
            line: None,
            end_line: None,
            column: None,
            end_column: None,
        }
    }

    /// The annotation, with a title above its message.
    #[must_use]
    pub const fn title(self, title: &'a str) -> Self {
        Self {
            title: Some(title),
            ..self
        }
    }

    /// The annotation, on the file `path`.
    #[must_use]
    pub const fn file(self, path: &'a str) -> Self {
        Self {
            file: Some(path),
            ..self
        }
    }

    /// The annotation, from the line `line` of its file, counted from 1.
    #[must_use]
    pub const fn line(self, line: u64) -> Self {
        Self {
            line: Some(line),
            ..self
        }
    }

    /// The annotation, to the line `line` of its file.
    #[must_use]
    pub const fn end_line(self, line: u64) -> Self {
        Self {
            end_line: Some(line),
            ..self
        }
    }

    /// The annotation, from the column `column` of its line, counted from 1.
    #[must_use]
    pub const fn column(self, column: u64) -> Self {
        Self {
            column: Some(column),
            ..self
        }
    }

    /// The annotation, to the column `column`.
    #[must_use]
    pub const fn end_column(self, column: u64) -> Self {
        Self {
            end_column: Some(column),
            ..self
        }
    }
}

impl fmt::Display for Annotation<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let texts = [("title", self.title), ("file", self.file)];
        let numbers = [
            ("line", self.line),
            ("endLine", self.end_line),
            ("col", self.column),
            ("endColumn", self.end_column),
        ];
        let properties: Vec<String> = texts
            .into_iter()
            .filter_map(|(name, value)| {
                value.map(|value| format!("{name}={}", escape_property(&printable(value))))
            })
            .chain(
                numbers
                    .into_iter()
                    .filter_map(|(name, value)| value.map(|value| format!("{name}={value}"))),
            )
            .collect();
        let gap = if properties.is_empty() { "" } else { " " };
        write!(
            f,
            "::{}{gap}{}::{}",
            self.level.name(),
            properties.join(","),
            escape_message(&printable(self.message))
        )
    }
}

/// `text` without a control or format character but a tab and the ends of
/// lines.
fn printable(text: &str) -> String {
    text.chars()
        .filter(|character| *character != '\u{1b}' && !unprintable(*character))
        .collect()
}

/// `message` as one workflow command's message: a line break would start
/// another command, and `%` is what an escape begins with.
///
/// It escapes and does nothing else; [`Annotation`] drops what a log
/// should not show before it escapes.
///
/// It follows GitHub Actions' workflow commands, as the Actions toolkit
/// escapes a command's data. The escapes of markdown, xml, yaml, TOML,
/// codegen and shown look alike and each follows the definition of its own
/// reader, so none is shared with another.
#[must_use]
pub fn escape_message(message: &str) -> String {
    message
        .replace('%', "%25")
        .replace('\r', "%0D")
        .replace('\n', "%0A")
}

/// `value` as one property of a workflow command: escaped as a message is,
/// and `:` and `,` as well, since `::` ends the properties and `,` ends
/// each one.
#[must_use]
pub fn escape_property(value: &str) -> String {
    escape_message(value)
        .replace(':', "%3A")
        .replace(',', "%2C")
}

/// The commands that mask `secret` in the log: the whole value, and each
/// of its lines on its own as well.
///
/// ```
/// use lunarlight_ci::masks;
/// use lunarlight_secret::Secret;
///
/// let key = Secret::new("first line\nsecond line".to_owned());
/// let masks: Vec<String> = masks(&key).iter().map(|mask| mask.expose().clone()).collect();
/// assert_eq!(
///     masks,
///     ["::add-mask::first line%0Asecond line", "::add-mask::first line", "::add-mask::second line"]
/// );
/// ```
///
/// A runner masks a value after it is set, and only in what is printed
/// after that, so the masks are written before anything else. It masks a
/// value of several lines line by line too, unevenly between runners, so
/// each line is masked on its own as well. A line ends at a `\n`, a `\r\n`
/// or a lone `\r`, as each runner ends a line of its log. A value, or a
/// line, that is white space alone is not masked: masking a space would
/// hide every space of the log.
///
/// Each command holds the secret, so each is a [`Secret`], named as
/// `secret` is, and written out with `expose`. Only `%` and the ends of
/// lines are escaped, so that the runner reads back the value it masks.
#[must_use]
pub fn masks(secret: &Secret<String>) -> Vec<Secret<String>> {
    let value = secret.expose().as_str();
    let lines = split(value, Ends::All)
        .filter_map(|line| value.get(line.content))
        .filter(|line| *line != value);
    std::iter::once(value)
        .chain(lines)
        .filter(|part| !part.trim().is_empty())
        .map(|part| {
            let command = format!("::add-mask::{}", escape_message(part));
            Secret::named_if(secret.name(), command)
        })
        .collect()
}

/// Why a step's output cannot be written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum OutputError {
    /// The name is empty, or holds a line break, `=` or `<`, each of which
    /// the runner reads as the end of a name.
    Name,
    /// The delimiter is empty, holds a line break, or is in the name.
    Delimiter,
    /// The delimiter is in the value, which would end it there.
    DelimiterInValue,
}

impl OutputError {
    /// Its kind in every language, in `snake_case`.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::Delimiter => "delimiter",
            Self::DelimiterInValue => "delimiter_in_value",
        }
    }
}

impl fmt::Display for OutputError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Name => "the name is empty, or holds a line break, `=` or `<`",
            Self::Delimiter => "the delimiter is empty, holds a line break, or is in the name",
            Self::DelimiterInValue => "the delimiter is in the value",
        })
    }
}

impl std::error::Error for OutputError {}

/// The value `value` of the output `name`, as it is appended to the file
/// `GITHUB_OUTPUT` names; the same form sets an environment variable in the
/// file `GITHUB_ENV` names.
///
/// ```
/// use lunarlight_ci::output;
///
/// let written = output("plan", "a\nb", "ghadelimiter_5d8c0f6e").unwrap();
/// assert_eq!(written, "plan<<ghadelimiter_5d8c0f6e\na\nb\nghadelimiter_5d8c0f6e\n");
/// ```
///
/// The value is written between two lines of `delimiter`, so it may hold
/// any text, line breaks included, and nothing in it ends it early: a
/// value of `name=value` lines that held a line break would set an output
/// of the next line's choosing. The delimiter is the caller's to choose,
/// at random for each value, as the runner's toolkit does with
/// `ghadelimiter_` and a fresh UUID: a delimiter whoever writes the value
/// can guess can be written into it. One the value or the name holds is
/// refused, as the toolkit refuses it.
///
/// # Errors
///
/// [`OutputError`], where the name, the value or the delimiter cannot be
/// written so.
pub fn output(name: &str, value: &str, delimiter: &str) -> Result<String, OutputError> {
    if name.is_empty() || name.contains(['\r', '\n', '=', '<']) {
        return Err(OutputError::Name);
    }
    if delimiter.is_empty() || delimiter.contains(['\r', '\n']) || name.contains(delimiter) {
        return Err(OutputError::Delimiter);
    }
    if value.contains(delimiter) {
        return Err(OutputError::DelimiterInValue);
    }
    Ok(format!("{name}<<{delimiter}\n{value}\n{delimiter}\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_annotation_without_properties_has_no_space_before_its_message() {
        assert_eq!(
            Annotation::new(Level::Notice, "said").to_string(),
            "::notice::said"
        );
        assert_eq!(
            Annotation::new(Level::Warning, "").to_string(),
            "::warning::"
        );
    }

    #[test]
    fn every_property_is_written_in_one_order() {
        let annotation = Annotation::new(Level::Error, "m")
            .end_column(9)
            .column(2)
            .end_line(4)
            .line(3)
            .file("a.rs")
            .title("t");
        assert_eq!(
            annotation.to_string(),
            "::error title=t,file=a.rs,line=3,endLine=4,col=2,endColumn=9::m"
        );
        assert_eq!(
            Annotation::new(Level::Error, "m").line(1).to_string(),
            "::error line=1::m"
        );
    }

    #[test]
    fn a_files_name_cannot_add_a_property_or_end_the_properties() {
        let annotation = Annotation::new(Level::Notice, "what")
            .file("a,line=1,title=forged::error 50%\r\n.toml")
            .line(3);
        assert_eq!(
            annotation.to_string(),
            "::notice file=a%2Cline=1%2Ctitle=forged%3A%3Aerror 50%25%0D%0A.toml,line=3::what"
        );
        assert_eq!(
            escape_property("a,b::c%0A\r\nd"),
            "a%2Cb%3A%3Ac%250A%0D%0Ad"
        );
    }

    #[test]
    fn a_message_stays_one_command_and_shows_no_escape_sequence() {
        assert_eq!(
            escape_message("100% done\r\n::error::forged"),
            "100%25 done%0D%0A::error::forged"
        );
        assert_eq!(
            Annotation::new(Level::Error, "a\u{1b}[2J\tb\u{202e}c\u{7}\r\n::x")
                .title("t\u{1b}\u{200b}")
                .to_string(),
            "::error title=t::a[2J\tbc%0D%0A::x"
        );
        for level in [Level::Notice, Level::Warning, Level::Error] {
            let written = Annotation::new(level, "x\n::error::y\r")
                .title("\n")
                .to_string();
            assert!(!written.contains(['\r', '\n']), "{written}");
            assert!(written.starts_with(&format!("::{} ", level.name())));
        }
    }

    #[test]
    fn a_secret_is_masked_whole_and_line_by_line() {
        let shown = |secret: &Secret<String>| -> Vec<String> {
            masks(secret)
                .iter()
                .map(|mask| mask.expose().clone())
                .collect()
        };
        assert_eq!(shown(&Secret::new("a%b".to_owned())), ["::add-mask::a%25b"]);
        assert_eq!(
            shown(&Secret::new("one\r\ntwo\n \nthree\n".to_owned())),
            [
                "::add-mask::one%0D%0Atwo%0A %0Athree%0A",
                "::add-mask::one",
                "::add-mask::two",
                "::add-mask::three"
            ]
        );
        assert_eq!(
            shown(&Secret::new("one\rtwo".to_owned())),
            [
                "::add-mask::one%0Dtwo",
                "::add-mask::one",
                "::add-mask::two"
            ]
        );
        assert_eq!(
            shown(&Secret::new("one\r\ntwo".to_owned())),
            [
                "::add-mask::one%0D%0Atwo",
                "::add-mask::one",
                "::add-mask::two"
            ]
        );
        assert_eq!(
            shown(&Secret::new("one\rtwo\r\nthree\nfour\r".to_owned())),
            [
                "::add-mask::one%0Dtwo%0D%0Athree%0Afour%0D",
                "::add-mask::one",
                "::add-mask::two",
                "::add-mask::three",
                "::add-mask::four"
            ]
        );
        assert_eq!(
            shown(&Secret::new("one\r".to_owned())),
            ["::add-mask::one%0D", "::add-mask::one"]
        );
        assert_eq!(
            shown(&Secret::new("one\u{2028}two".to_owned())),
            ["::add-mask::one\u{2028}two"]
        );
        assert_eq!(
            shown(&Secret::new(" \n\t".to_owned())),
            Vec::<String>::new()
        );
        assert_eq!(
            shown(&Secret::new(" \r\t".to_owned())),
            Vec::<String>::new()
        );
        assert_eq!(shown(&Secret::new(String::new())), Vec::<String>::new());
    }

    #[test]
    fn a_mask_is_a_secret_named_as_its_value_is() {
        let key = Secret::named("API_KEY", "hunter2-hunter2".to_owned());
        let masks = masks(&key);
        assert_eq!(masks[0].name(), Some("API_KEY"));
        let printed = format!("{masks:?}");
        assert!(!printed.contains("hunter2"), "{printed}");
        assert_eq!(super::masks(&Secret::new("x".to_owned()))[0].name(), None);
    }

    #[test]
    fn an_output_is_written_between_its_delimiters() {
        assert_eq!(output("a", "", "EOF"), Ok("a<<EOF\n\nEOF\n".to_owned()));
        assert_eq!(
            output("a", "x\ny=z\n", "EOF"),
            Ok("a<<EOF\nx\ny=z\n\nEOF\n".to_owned())
        );
    }

    #[test]
    fn an_output_that_could_end_early_is_refused() {
        for name in ["", "a\nb", "a\rb", "a=b", "a<<b", "a<b"] {
            assert_eq!(output(name, "v", "EOF"), Err(OutputError::Name), "{name:?}");
        }
        for delimiter in ["", "E\nOF", "E\rOF", "a"] {
            assert_eq!(
                output("a", "v", delimiter),
                Err(OutputError::Delimiter),
                "{delimiter:?}"
            );
        }
        assert_eq!(
            output("a", "x\nEOF\ny", "EOF"),
            Err(OutputError::DelimiterInValue)
        );
        assert_eq!(
            output("a", "xEOFy", "EOF"),
            Err(OutputError::DelimiterInValue)
        );
    }

    #[test]
    fn each_refusal_has_a_kind_and_a_sentence() {
        for (error, kind) in [
            (OutputError::Name, "name"),
            (OutputError::Delimiter, "delimiter"),
            (OutputError::DelimiterInValue, "delimiter_in_value"),
        ] {
            assert_eq!(error.kind(), kind);
            assert_ne!(error.to_string(), "");
        }
    }
}
