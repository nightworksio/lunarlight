//! Lines of code, indented, with doc comments and comments in the form of
//! each language.

use std::fmt::Write as _;

use crate::escape::{hidden, shown, spell};
use crate::language::Language;

#[cfg(test)]
mod tests;

/// What one level of indentation is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Indent {
    /// This many spaces.
    Spaces(u8),
    /// One tab.
    Tab,
}

impl Indent {
    /// Writes one level.
    fn write(self, into: &mut String) {
        match self {
            Self::Spaces(spaces) => {
                for _ in 0..spaces {
                    into.push(' ');
                }
            }
            Self::Tab => into.push('\t'),
        }
    }
}

/// A file of one language written a line at a time, each at the depth it
/// is opened to.
///
/// The writer indents and comments; the code on each line is the caller's,
/// and is written as it is given. A line ends with `\n` alone, and a line
/// with nothing on it has no indentation either, so a generated file has
/// no white space at the end of any line.
///
/// A doc comment or a comment holds text from anywhere, such as the
/// description of an API, and nothing in it can end the comment early or
/// hide in it: each is written in the language's own form, its lines split
/// where the text's lines end (at `\n`, `\r\n` or `\r`) and the white
/// space at the end of each dropped, and every character a string literal
/// would escape for being a control or showing as nothing written as that
/// escape, so that it is seen and does nothing. What reads a doc comment
/// besides the language, Markdown, a tag or a test runner, is another
/// matter: a text is written for those by [`inert`](crate::inert) first.
/// Beyond that:
///
/// - Rust writes `///` before each line, and `//!` in a module's doc. Swift
///   writes `///` in both, and Go, whose docs are comments, `//`.
/// - TypeScript and PHP write a block, `/** … */`, on one line where the
///   text is one, and `*/` in the text as `*\/`. So does Java, whose doc
///   comments are HTML: there `*/` is `*&#x2f;`, and a backslash, which could
///   begin an escape Java reads first, and a character that shows as nothing
///   are the entities they are.
/// - Python writes a docstring, `"""…"""`, with the backslash and every
///   `"` that follows another escaped, as the string it is, and a `"`
///   that would stand against the closing quotes; a module's doc is the
///   same.
/// - A comment is `//` before each line, `#` in Python, and `?>` in PHP,
///   which would end the PHP code there, is `?\>`. In Java a backslash is
///   written as two, for it reads an escape in a comment too.
/// - In Python's first two lines, a comment that names `coding:` or
///   `coding=` would set the encoding the file is read in (PEP 263), so a
///   space is written before the `:` or `=`.
///
/// ```
/// use lunarlight_codegen::{Language, Writer};
///
/// let mut writer = Writer::new(Language::Rust);
/// writer
///     .doc("A note.\n\nIt says */ and ends.")
///     .open("pub struct Note {")
///     .doc("What it says.")
///     .line("pub text: String,")
///     .close("}");
/// assert_eq!(
///     writer.finish(),
///     "/// A note.\n///\n/// It says */ and ends.\npub struct Note {\n    /// What it says.\n    pub text: String,\n}\n",
/// );
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Writer {
    /// The language of the file.
    language: Language,
    /// What a level of indentation is.
    indent: Indent,
    /// How many levels the next line is indented.
    depth: usize,
    /// The lines written so far.
    written: String,
    /// How many lines that is.
    lines: usize,
}

impl Writer {
    /// A writer of `language`, indenting as [`Language::indent`] says.
    #[must_use]
    pub fn new(language: Language) -> Self {
        Self::indented(language, language.indent())
    }

    /// A writer of `language`, indenting each level by `indent`.
    #[must_use]
    pub const fn indented(language: Language, indent: Indent) -> Self {
        Self {
            language,
            indent,
            depth: 0,
            written: String::new(),
            lines: 0,
        }
    }

    /// Writes `code`, each of its lines at the current depth.
    pub fn line(&mut self, code: &str) -> &mut Self {
        for line in lines(code) {
            self.push(line);
        }
        self
    }

    /// Writes a line with nothing on it.
    pub fn blank(&mut self) -> &mut Self {
        self.push("");
        self
    }

    /// Writes `code`, such as `fn main() {`, and indents what follows one
    /// level deeper.
    pub fn open(&mut self, code: &str) -> &mut Self {
        self.line(code).indent()
    }

    /// Indents what follows one level less, and writes `code`, such as `}`.
    pub fn close(&mut self, code: &str) -> &mut Self {
        self.dedent().line(code)
    }

    /// Indents what follows one level deeper.
    pub fn indent(&mut self) -> &mut Self {
        self.depth = self.depth.saturating_add(1);
        self
    }

    /// Indents what follows one level less, and no less than not at all.
    pub fn dedent(&mut self) -> &mut Self {
        self.depth = self.depth.saturating_sub(1);
        self
    }

    /// How many levels the next line is indented.
    #[must_use]
    pub const fn depth(&self) -> usize {
        self.depth
    }

    /// Writes `text` as the doc comment of what follows, or in Python, of
    /// what it follows.
    pub fn doc(&mut self, text: &str) -> &mut Self {
        self.documented(text, "///")
    }

    /// Writes `text` as the doc comment of the module or file it is in: in
    /// Rust after `//!`, and in the other languages as [`Writer::doc`]
    /// writes it.
    pub fn module_doc(&mut self, text: &str) -> &mut Self {
        self.documented(text, "//!")
    }

    /// Writes `text` as a comment, a line of comment for each of its lines.
    pub fn comment(&mut self, text: &str) -> &mut Self {
        let mark = if self.language == Language::Python {
            "#"
        } else {
            "//"
        };
        for line in lines(text) {
            let mut said = self.shown(line);
            if self.language == Language::Php {
                said = said.replace("?>", "?\\>");
            }
            self.commented(mark, &said);
        }
        self
    }

    /// What has been written.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.written
    }

    /// What has been written, given up.
    #[must_use]
    pub fn finish(self) -> String {
        self.written
    }

    /// Writes `text` as a doc comment, each line after `rust` in Rust.
    fn documented(&mut self, text: &str, rust: &str) -> &mut Self {
        let said: Vec<&str> = lines(text).collect();
        match self.language {
            Language::Rust => self.lined(&said, rust),
            Language::Swift => self.lined(&said, "///"),
            Language::Go => self.lined(&said, "//"),
            Language::TypeScript | Language::Php => {
                let block: Vec<String> = said
                    .into_iter()
                    .map(|line| self.shown(line).replace("*/", "*\\/"))
                    .collect();
                self.block(&block);
            }
            Language::Java => {
                let block: Vec<String> = said.into_iter().map(javadoc).collect();
                self.block(&block);
            }
            Language::Python => {
                if let [line] = said.as_slice() {
                    let line = docstring(line, true);
                    self.said(&format!("\"\"\"{line}\"\"\""));
                } else {
                    for (at, line) in said.iter().enumerate() {
                        let line = docstring(line, false);
                        if at == 0 {
                            self.said(&format!("\"\"\"{line}"));
                        } else {
                            self.said(&line);
                        }
                    }
                    self.push("\"\"\"");
                }
            }
        }
        self
    }

    /// Writes each line of `said` as a comment after `mark`.
    fn lined(&mut self, said: &[&str], mark: &str) {
        for line in said {
            let line = self.shown(line);
            self.commented(mark, &line);
        }
    }

    /// Writes the lines `block`, which hold nothing that ends one, as a block
    /// `/** … */`, on one line where there is one.
    fn block(&mut self, block: &[String]) {
        match block {
            [line] if line.is_empty() => self.push("/** */"),
            [line] => self.push(&format!("/** {line} */")),
            _ => {
                self.push("/**");
                for line in block {
                    self.commented(" *", line);
                }
                self.push(" */");
            }
        }
    }

    /// `line` of a comment, its white space at the end dropped and each
    /// character shown as a comment shows it.
    fn shown(&self, line: &str) -> String {
        let mut said = String::with_capacity(line.len());
        for character in line.trim_end_matches([' ', '\t']).chars() {
            shown(self.language, character, &mut said);
        }
        said
    }

    /// Writes a line of comment: `mark`, and after a space `said`, where
    /// it says anything.
    fn commented(&mut self, mark: &str, said: &str) {
        if said.is_empty() {
            self.said(mark);
        } else {
            self.said(&format!("{mark} {said}"));
        }
    }

    /// Writes `line` of a comment or a doc comment at the current depth.
    /// PEP 263 reads a comment on either of Python's first two lines that
    /// matches `coding[:=]` as the encoding of the file, so one written
    /// there names none.
    fn said(&mut self, line: &str) {
        if self.language == Language::Python
            && self.lines < 2
            && line.trim_start_matches([' ', '\t']).starts_with('#')
        {
            self.push(
                &line
                    .replace("coding:", "coding :")
                    .replace("coding=", "coding ="),
            );
        } else {
            self.push(line);
        }
    }

    /// Writes `line` at the current depth, or an empty line where it is
    /// empty.
    fn push(&mut self, line: &str) {
        if !line.is_empty() {
            for _ in 0..self.depth {
                self.indent.write(&mut self.written);
            }
            self.written.push_str(line);
        }
        self.written.push('\n');
        self.lines = self.lines.saturating_add(1);
    }
}

/// The lines of `text`, each without its end: `\n`, `\r\n` or `\r`. An end
/// at the end of the text ends its last line and starts no other, and a
/// text with nothing in it is one empty line.
pub(crate) fn lines(text: &str) -> impl Iterator<Item = &str> {
    let text = text
        .strip_suffix("\r\n")
        .or_else(|| text.strip_suffix(['\n', '\r']))
        .unwrap_or(text);
    let mut rest = Some(text);
    std::iter::from_fn(move || {
        let now = rest?;
        let Some(end) = now.find(['\n', '\r']) else {
            rest = None;
            return Some(now);
        };
        let (line, after) = now.split_at(end);
        // The end is one byte, or `\r\n`.
        rest = after.strip_prefix("\r\n").or_else(|| after.get(1..));
        Some(line)
    })
}

/// `line` of a doc comment of Java's, its white space at the end dropped: a
/// backslash and each character a literal would escape for being a control
/// or showing as nothing but the tab are written as HTML's entities, and so
/// is the `/` of a `*/`.
fn javadoc(line: &str) -> String {
    let mut written = String::with_capacity(line.len());
    for character in line.trim_end_matches([' ', '\t']).chars() {
        if character == '\\' || (character != '\t' && hidden(character, false)) {
            // Writing to a `String` cannot fail.
            let _ = write!(written, "&#x{:x};", u32::from(character));
        } else {
            written.push(character);
        }
    }
    written.replace("*/", "*&#x2f;")
}

/// `line` of a Python docstring, written so that the docstring reads it
/// back: the backslash escaped, as the string is not raw, each `"` that
/// follows another escaped, so that no three close it, and where `last`,
/// a `"` at the end, which would stand against the closing quotes.
/// Every character a literal would escape for being a control or showing
/// as nothing but the tab is written as Python's escape of it.
fn docstring(line: &str, last: bool) -> String {
    let line = line.trim_end_matches([' ', '\t']);
    let mut written = String::with_capacity(line.len());
    let mut before = None;
    let mut characters = line.chars().peekable();
    while let Some(character) = characters.next() {
        match character {
            '\\' => written.push_str("\\\\"),
            '"' if before == Some('"') || (last && characters.peek().is_none()) => {
                written.push_str("\\\"");
            }
            '\t' => written.push('\t'),
            _ if hidden(character, false) => spell(Language::Python, character, &mut written),
            _ => written.push(character),
        }
        before = Some(character);
    }
    written
}
