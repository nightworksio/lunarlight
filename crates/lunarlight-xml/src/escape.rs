//! Text and values written so that a reader reads back exactly what was
//! meant.
//!
//! What is written here goes between bytes that were left as they were, so
//! the writing follows the file: its line ends, and whether it escapes `>`.

use std::borrow::Cow;

use lunarlight_said::Message;

use crate::decode::is_char;
use crate::messages;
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

impl Unwritable {
    fn message(&self) -> Message<'static> {
        let character = format!("U+{:04X}", u32::from(self.char));
        messages::unwritable(&character, self.at).into_owned()
    }
}

lunarlight_said::says!(Unwritable);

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
            Cow::Owned(self.write(text, None))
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
        Ok(self.write(text, Some(&keep)))
    }

    /// `text` written as the text of an element, with the markup that
    /// `keep` accepts, where there is a `keep`, written as it is.
    fn write(self, text: &str, keep: Option<&dyn Fn(&str) -> bool>) -> String {
        let mut written = String::with_capacity(text.len());
        // Where the markup at each `<` ends, found in one pass before the
        // walk, so that no `<` looks for its end itself. Text that keeps
        // nothing has no markup to find.
        let ends = if keep.is_some() {
            markup_ends(text.bytes().rev(), text.len())
        } else {
            Vec::new()
        };
        let mut ends = ends.into_iter();
        // The walk is over the characters, which always ends. Those of a tag
        // that is kept are passed over.
        let mut next = 0;
        for (at, char) in text.char_indices() {
            // Every `<` takes its end, one in a tag that is kept as well, so
            // that each `<` after it takes its own.
            let end = if char == '<' {
                ends.next().flatten()
            } else {
                None
            };
            if at < next {
                continue;
            }
            if let Some(keep) = keep
                && let Some(end) = end
                && let Some(tag) = text.get(at..end)
                && keep(tag)
            {
                written.push_str(tag);
                next = end;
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

/// What an [`HtmlEscape`] writes for a control character: a C0 control
/// other than the tab, the line feed, the form feed and the carriage
/// return, or one of `U+007F` to `U+009F`.
///
/// HTML has no spelling for one that a reader takes without complaint:
/// written as it is, WHATWG's HTML Living Standard calls it a parse error
/// (control-character-in-input-stream), and written as a reference it is
/// one as well (control-character-reference), the C1 ones read as the
/// characters windows-1252 gives them. A browser reads one written as it
/// is as itself, but for NUL, which it drops from text and reads as
/// `U+FFFD` in a value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum Controls {
    /// Written as it is, so the bytes of the text are the bytes it was
    /// given, as a browser reads them.
    #[default]
    Kept,
    /// Left out, so what is written is HTML with no parse error in it.
    Dropped,
}

/// How text and values are escaped for HTML, as WHATWG's HTML Living
/// Standard reads them: `&` as `&amp;`, `<` as `&lt;`, `>` as `&gt;`, and,
/// unless told not to, `"` as `&quot;` and `'` as `&#39;`.
///
/// One escape serves text between tags and a value between either quote,
/// so a template that writes the same value in both, or does not know which
/// quote it is in, writes it once; [`text`](Self::text) writes text that
/// stays between tags with only the `&` and `<` it needs escaped. `'` is
/// written `&#39;` rather than `&apos;`, which HTML 4 does not know and
/// every HTML reader knows by its number. The tab, the line feed and the
/// carriage return are written as they are: HTML reads them so in text and
/// in a value between quotes, a carriage return as a line's end, as it
/// reads every line's end.
///
/// What [`Escape`] writes is XML and reads the same as HTML; what this
/// writes is HTML, which a control character kept makes no XML. The raw
/// text of a `script` or a `style` reads no references, so it is not
/// written with either.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct HtmlEscape {
    controls: Controls,
    quotes: bool,
}

/// Both quotes escaped and control characters kept.
impl Default for HtmlEscape {
    fn default() -> Self {
        Self::new()
    }
}

impl HtmlEscape {
    /// Both quotes escaped, so what it writes is text or a value between
    /// either quote, and control characters kept.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            controls: Controls::Kept,
            quotes: true,
        }
    }

    /// The same escape, writing a control character as `controls` says.
    #[must_use]
    pub const fn controls(self, controls: Controls) -> Self {
        Self { controls, ..self }
    }

    /// The same escape, writing `"` and `'` as they are where `quotes` is
    /// `false`: for text between tags alone, which no quote ends. A value
    /// between quotes is written with them escaped.
    #[must_use]
    pub const fn quotes(self, quotes: bool) -> Self {
        Self { quotes, ..self }
    }

    /// `text` written as HTML: as the text of an element and, with the
    /// quotes escaped, as a value between either quote. It is borrowed
    /// where nothing in it needs escaping.
    #[must_use]
    pub fn escape(self, text: &str) -> Cow<'_, str> {
        self.write(text, true, self.quotes)
    }

    /// `text` written as the text of an element, and nowhere else: `&` as
    /// `&amp;` and `<` as `&lt;`, with `>` and both quotes written as they
    /// are, whatever [`quotes`](Self::quotes) says. A control character is
    /// written as [`controls`](Self::controls) says. It is borrowed where
    /// nothing in it needs escaping.
    ///
    /// Element text needs less than a value does. Between tags a reader
    /// takes `&` to begin a reference and `<` to begin a tag, and every
    /// other character as itself: a quote ends only a value, and `>` ends
    /// only a tag. So the text a person wrote is kept as they wrote it, an
    /// apostrophe and a quotation in it included, and reads back the same.
    /// A value between quotes, or text that may become one, is written with
    /// [`escape`](Self::escape).
    #[must_use]
    pub fn text(self, text: &str) -> Cow<'_, str> {
        self.write(text, false, false)
    }

    /// `text` with `&` and `<` escaped, `>` too where `greater` says so, and
    /// both quotes where `quotes` does.
    fn write(self, text: &str, greater: bool, quotes: bool) -> Cow<'_, str> {
        let special = |char: char| match char {
            '&' | '<' => true,
            '>' => greater,
            '"' | '\'' => quotes,
            _ => self.controls == Controls::Dropped && control(char),
        };
        if !text.contains(special) {
            return Cow::Borrowed(text);
        }
        let mut written = String::with_capacity(text.len());
        for char in text.chars() {
            match char {
                '&' => written.push_str("&amp;"),
                '<' => written.push_str("&lt;"),
                '>' if greater => written.push_str("&gt;"),
                '"' if quotes => written.push_str("&quot;"),
                '\'' if quotes => written.push_str("&#39;"),
                _ if control(char) && self.controls == Controls::Dropped => {}
                _ => written.push(char),
            }
        }
        Cow::Owned(written)
    }
}

/// Whether HTML calls `char` a control character it takes in no spelling:
/// a control that is no ASCII whitespace.
const fn control(char: char) -> bool {
    matches!(char, '\0'..='\u{8}' | '\u{b}' | '\u{e}'..='\u{1f}' | '\u{7f}'..='\u{9f}')
}

/// Where the comment, instruction or tag that starts at each `<` of a text
/// ends, past its last byte, in the order the `<` are written, or `None`
/// where nothing ends it. A comment ends at the first `-->` after its
/// `<!--`, an instruction at the first `?>` after its `<?`, and a tag at
/// the first `>` that is not inside a quoted value.
///
/// `back` gives the text's bytes from its last to its first, and `length`
/// is how many there are. Each byte is read once: where a tag read from a
/// byte ends depends only on whether that byte is outside quotes or inside
/// one of the two, so it is known, for all three, from where one read from
/// the byte after it ends. However many `<` a text holds, and however few
/// `>`, the work is its length, where a search from every `<` would be its
/// length squared.
fn markup_ends(back: impl Iterator<Item = u8>, length: usize) -> Vec<Option<usize>> {
    let mut ends = Vec::new();
    // Where a tag read from the byte after this one ends: read outside
    // quotes, inside `"`, and inside `'`.
    let (mut plain, mut double, mut single) = (None, None, None);
    // The three bytes after this one, the nearest first.
    let mut after = (0_u8, 0_u8, 0_u8);
    // Where the first `-->` that starts one, two, three and four bytes on
    // ends, and the first `?>` that starts one and two bytes on.
    let mut comments = (None, None, None, None);
    let mut instructions = (None, None);
    for (at, byte) in (0..length).rev().zip(back) {
        let next = at.saturating_add(1);
        let comment = if [byte, after.0, after.1] == *b"-->" {
            Some(at.saturating_add(3))
        } else {
            comments.0
        };
        let instruction = if [byte, after.0] == *b"?>" {
            Some(at.saturating_add(2))
        } else {
            instructions.0
        };
        (plain, double, single) = match byte {
            b'>' => (Some(next), double, single),
            b'"' => (double, plain, single),
            b'\'' => (single, double, plain),
            _ => (plain, double, single),
        };
        if byte == b'<' {
            ends.push(if [after.0, after.1, after.2] == *b"!--" {
                comments.3
            } else if after.0 == b'?' {
                instructions.1
            } else {
                plain
            });
        }
        comments = (comment, comments.0, comments.1, comments.2);
        instructions = (instruction, instructions.0);
        after = (byte, after.0, after.1);
    }
    ends.reverse();
    ends
}

#[cfg(test)]
mod tests;
