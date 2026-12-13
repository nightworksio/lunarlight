//! Text and values written so that a reader reads back exactly what was
//! meant.
//!
//! What is written here goes between bytes that were left as they were, so
//! the writing follows the file: its line ends, and whether it escapes `>`.

use std::borrow::Cow;
use std::fmt;

use crate::decode::is_char;
use crate::node::Quote;

/// A character XML cannot hold in any spelling, in text that was to be
/// written: a control character other than a tab, a line feed or a
/// carriage return, or `U+FFFE` or `U+FFFF`. Written as it is or as a
/// reference, no reader accepts it, so nothing is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Unwritable {
    char: char,
    at: usize,
}

impl Unwritable {
    /// Refuses `text` at the first such character in it.
    fn check(text: &str) -> Result<(), Self> {
        match text.char_indices().find(|(_, char)| !is_char(*char)) {
            Some((at, char)) => Err(Self { char, at }),
            None => Ok(()),
        }
    }

    /// The character. It is a control character or a noncharacter, never
    /// a part of what the text says.
    #[must_use]
    pub const fn char(&self) -> char {
        self.char
    }

    /// Where it is, in bytes from the start of what was to be written.
    #[must_use]
    pub const fn at(&self) -> usize {
        self.at
    }

    /// The kind's name, in `snake_case`, as the reader's errors have one.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "unwritable"
    }
}

impl fmt::Display for Unwritable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "U+{:04X} at byte {} is a character XML cannot hold",
            u32::from(self.char),
            self.at
        )
    }
}

impl std::error::Error for Unwritable {}

/// What a line ends with in a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LineEnd {
    /// `\n`.
    #[default]
    Lf,
    /// `\r\n`. A reader makes it `\n` again.
    CrLf,
}

/// How text and values are escaped.
///
/// It follows XML 1.0: the references of section 4.1 and the
/// predefined entities of section 4.6. The escapes of ci, markdown, yaml,
/// TOML, codegen and shown look alike and each follows the definition of
/// its own reader, so none is shared with another.
///
/// What it writes reads back as given in HTML too, as text and as a value
/// between quotes: every reference it writes is one HTML reads the same
/// way. A value HTML has written without quotes is given quotes along with
/// its new text. The raw text of an HTML `script` or `style` reads no
/// references, so it is not written with this.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Escape {
    line: LineEnd,
    greater: bool,
}

impl Escape {
    /// `\n` for a line's end, and `>` escaped only where XML requires it:
    /// after `]]`.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            line: LineEnd::Lf,
            greater: false,
        }
    }

    /// What a line's end in text is written as.
    #[must_use]
    pub const fn line(self, line: LineEnd) -> Self {
        Self { line, ..self }
    }

    /// Whether `>` is always written `&gt;`, as some files do throughout.
    #[must_use]
    pub const fn greater(self, greater: bool) -> Self {
        Self { greater, ..self }
    }

    /// `text` written as the text of an element. It is borrowed where
    /// nothing in it needs escaping.
    ///
    /// # Errors
    ///
    /// [`Unwritable`] at the first character that no spelling makes XML,
    /// which [`is_char`](crate::is_char) refuses.
    pub fn text(self, text: &str) -> Result<Cow<'_, str>, Unwritable> {
        Unwritable::check(text)?;
        let escaped = text.contains(['&', '<', '\r'])
            || text.contains("]]>")
            || (self.greater && text.contains('>'))
            || (self.line == LineEnd::CrLf && text.contains('\n'));
        Ok(if escaped {
            Cow::Owned(self.write(text, &|_| false))
        } else {
            Cow::Borrowed(text)
        })
    }

    /// `text` written as the text of an element, with each tag, comment or
    /// instruction in it that `keep` accepts written as it is: the markup a
    /// message may carry inline, such as `<b>` or `<x id="1"/>`.
    ///
    /// # Errors
    ///
    /// [`Unwritable`] at the first character that no spelling makes XML, in
    /// the text or in markup that is kept.
    pub fn text_keeping(
        self,
        text: &str,
        keep: impl Fn(&str) -> bool,
    ) -> Result<String, Unwritable> {
        Unwritable::check(text)?;
        Ok(self.write(text, &keep))
    }

    fn write(self, text: &str, keep: &dyn Fn(&str) -> bool) -> String {
        let mut written = String::with_capacity(text.len());
        // The walk is over the characters, which always ends. Those of a tag
        // that is kept are passed over.
        let mut next = 0;
        for (at, char) in text.char_indices() {
            if at < next {
                continue;
            }
            let rest = text.get(at..).unwrap_or_default();
            if char == '<'
                && let Some(length) = markup(rest)
                && let Some(tag) = rest.get(..length)
                && keep(tag)
            {
                written.push_str(tag);
                next = at.saturating_add(length);
                continue;
            }
            match char {
                '&' => written.push_str("&amp;"),
                '<' => written.push_str("&lt;"),
                '>' if self.greater || written.ends_with("]]") => written.push_str("&gt;"),
                '\n' if self.line == LineEnd::CrLf => written.push_str("\r\n"),
                // A `\r` written as it is would be read as a line's end.
                '\r' => written.push_str("&#13;"),
                _ => written.push(char),
            }
        }
        written
    }

    /// `value` written as an attribute's value between `quote`s. A tab and a
    /// line's end are written as references, because written as they are a
    /// reader makes each a space. It is borrowed where nothing in it needs
    /// escaping.
    ///
    /// # Errors
    ///
    /// [`Unwritable`] at the first character that no spelling makes XML.
    pub fn attribute(self, value: &str, quote: Quote) -> Result<Cow<'_, str>, Unwritable> {
        Unwritable::check(value)?;
        let special = |char: char| {
            matches!(char, '&' | '<' | '\t' | '\n' | '\r')
                || char == quote.char()
                || (self.greater && char == '>')
        };
        if !value.contains(special) {
            return Ok(Cow::Borrowed(value));
        }
        let mut written = String::with_capacity(value.len());
        for char in value.chars() {
            match char {
                '&' => written.push_str("&amp;"),
                '<' => written.push_str("&lt;"),
                '>' if self.greater => written.push_str("&gt;"),
                '"' if quote == Quote::Double => written.push_str("&quot;"),
                '\'' if quote == Quote::Single => written.push_str("&apos;"),
                '\t' => written.push_str("&#9;"),
                '\n' => written.push_str("&#10;"),
                '\r' => written.push_str("&#13;"),
                _ => written.push(char),
            }
        }
        Ok(Cow::Owned(written))
    }
}

/// How long the comment, instruction or tag at the start of `text` is. A
/// `>` inside a quoted value does not end a tag.
fn markup(text: &str) -> Option<usize> {
    for (open, close) in [("<!--", "-->"), ("<?", "?>")] {
        if let Some(rest) = text.strip_prefix(open) {
            return Some(
                open.len()
                    .saturating_add(rest.find(close)?)
                    .saturating_add(close.len()),
            );
        }
    }
    let mut quote = None;
    for (at, char) in text.char_indices() {
        match (quote, char) {
            (None, '"' | '\'') => quote = Some(char),
            (Some(open), _) if open == char => quote = None,
            (None, '>') => return Some(at.saturating_add(1)),
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests;
