//! Where an MDX import or export ends.
//!
//! The parser reads `import` and `export` only when it is handed a function
//! that says whether the lines so far are a whole statement. A JavaScript
//! parser would say it best, and none is carried here: the code is kept as
//! it is written, and only where it ends is needed.
//!
//! So the code is read by counting brackets and finding where strings,
//! comments, regular expressions and JSX start and end. Where a `/` or a
//! `<` stands is all that tells a regular expression from a division and
//! JSX from a comparison, as a JavaScript parser tells them: after a value
//! (a name, a number, a string, `)` or `]`) each is an operator, and
//! anywhere else, after `=`, `(`, `,`, `return` and the like, it starts a
//! regular expression or an element. Two shapes are read otherwise than
//! JavaScript reads them, both rare in an import or export: a `/` after
//! `++` or `--` starts a regular expression, and one after a block's `}`
//! does too, as after an object's.

use std::cell::Cell;

use markdown::MdxSignal;

/// What opens a comment or a string in code, outside of one.
const OPENS: [&str; 5] = ["//", "/*", "\"", "'", "`"];

/// The words after which a `/` starts a regular expression and a `<` an
/// element, as after an operator: each is followed by a value.
const KEYWORDS: [&str; 14] = [
    "await",
    "case",
    "default",
    "delete",
    "do",
    "else",
    "in",
    "instanceof",
    "new",
    "of",
    "return",
    "throw",
    "typeof",
    "void",
];

/// The longest of [`KEYWORDS`], in bytes.
const MOST_KEYWORD_BYTES: usize = 10;

/// Says whether the lines of an import or export so far are whole, and
/// keeps what it read of them.
///
/// The parser asks at each blank line within a statement, each time with
/// the whole statement so far. Read from its first byte each time, a
/// statement of many blank lines would be read once for each of them, a
/// time that grows with the square of its length. So what is read is kept,
/// and the next question about the same statement starts where the last one
/// stopped: the parser asks again only about a statement it was told goes
/// on, with the lines after it added, and a statement it was told is whole
/// is over.
///
/// The parser gathers the statement's lines into a text of their own for
/// each question, a copy of its bytes and no more, which is the part of the
/// time that still grows with the number of blank lines. What is open where
/// the reading stopped is copied once a question too, and is never more
/// than one place of the text for each byte of it.
#[derive(Default)]
pub(crate) struct Guard {
    held: Cell<Held>,
}

/// How far into the statement asked about last it was read, and what was
/// open there.
#[derive(Clone, Default)]
struct Held {
    scan: Scan,
    read: usize,
}

/// Which of the three kinds of text a place of the code is in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Mode {
    /// JavaScript.
    #[default]
    Code,
    /// A JSX tag, between its `<` and its `>`.
    Tag,
    /// The text of a JSX element, between its tags, where a quote is a
    /// character.
    Text,
}

/// Where a JSX expression in braces was opened: the reading goes back to
/// that kind of text at the `}` that closes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Frame {
    back: Mode,
    /// How deep the brackets were where it opened.
    depth: i64,
    /// How many elements were open in the JSX it is in.
    elements: usize,
}

/// What is open at a place of the code: how deep its brackets are, what
/// ends the string, comment or regular expression it is in, and which JSX
/// it is in.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Scan {
    depth: i64,
    until: Option<&'static str>,
    mode: Mode,
    /// Whether the tag read is one that closes an element.
    closing: bool,
    /// How many elements of the JSX read are open.
    elements: usize,
    /// Whether a `/` here starts a regular expression, and a `<` an element.
    value: bool,
    /// The name being read, as far as it could still be one of
    /// [`KEYWORDS`]: none once it is longer, or holds another character.
    word: Option<([u8; MOST_KEYWORD_BYTES], usize)>,
    /// The JSX expressions that are open, the innermost last.
    frames: Vec<Frame>,
}

/// A statement starts where a value may follow.
impl Default for Scan {
    fn default() -> Self {
        Self {
            depth: 0,
            until: None,
            mode: Mode::Code,
            closing: false,
            elements: 0,
            value: true,
            word: Some(([0; MOST_KEYWORD_BYTES], 0)),
            frames: Vec::new(),
        }
    }
}

impl Guard {
    /// Whether `code` is whole: its brackets are closed, and it does not end
    /// within a string, a block comment, a regular expression or JSX.
    /// Nothing else of it is read.
    ///
    /// A statement that is not whole asks the parser for its next line, and
    /// one that is still not whole at the end of the document is refused
    /// there.
    pub(crate) fn whole(&self, code: &str) -> MdxSignal {
        let mut held = self.held.take();
        // A text that ends before where the last was read to is a statement
        // of its own.
        if !code.is_char_boundary(held.read) {
            held = Held::default();
        }
        // What a step reads is settled by its next two characters at most,
        // so it is kept only while two are there: a line added after the
        // last character could change what it reads.
        while let Some(rest) = code.get(held.read..) {
            let mut ahead = rest.chars();
            let (Some(next), Some(_)) = (ahead.next(), ahead.next()) else {
                break;
            };
            held.read = held.read.saturating_add(held.scan.step(rest, next));
        }
        // The last character is read on a copy, and not kept.
        let mut end = held.scan.clone();
        let mut at = held.read;
        while let Some((rest, next)) = code
            .get(at..)
            .and_then(|rest| Some((rest, rest.chars().next()?)))
        {
            at = at.saturating_add(end.step(rest, next));
        }
        // A line comment ends at the end of the code as well as at a line
        // end.
        if end.depth > 0
            || end.until.is_some_and(|until| until != "\n")
            || end.mode != Mode::Code
            || !end.frames.is_empty()
        {
            self.held.set(held);
            MdxSignal::Eof(
                "the import or export goes on".to_owned(),
                Box::new("lunarlight-markdown".to_owned()),
                Box::new("unexpected-eof".to_owned()),
            )
        } else {
            MdxSignal::Ok
        }
    }
}

impl Scan {
    /// Reads the first step of `rest`, whose first character is `next`, and
    /// answers how many bytes it took: at least that character, so a reading
    /// ends whatever the code is.
    fn step(&mut self, rest: &str, next: char) -> usize {
        let second = rest
            .get(next.len_utf8()..)
            .and_then(|after| after.chars().next());
        if let Some(end) = self.until {
            return self.within(end, rest, next, second);
        }
        match self.mode {
            Mode::Code => self.code(rest, next, second),
            Mode::Tag => self.tag(next, second),
            Mode::Text => self.text(next, second),
        }
    }

    /// A step within a string, a comment or a regular expression that ends
    /// at `end`.
    fn within(&mut self, end: &'static str, rest: &str, next: char, second: Option<char>) -> usize {
        if rest.starts_with(end) {
            // A class ends within its regular expression.
            self.until = (end == "]").then_some("/");
            // What ends with a string or a regular expression is a value.
            if !matches!(end, "\n" | "*/") {
                self.value = false;
            }
            return end.len();
        }
        let line_end = matches!(next, '\n' | '\r');
        match end {
            // A line comment ends at a carriage return as at a line feed,
            // and a regular expression holds no line end: one that meets
            // one was not one, and is over.
            "\n" | "/" | "]" if line_end => {
                self.until = None;
                return next.len_utf8();
            }
            // A comment has no escapes, nor has a string of a tag.
            "\n" | "*/" => {}
            _ if self.mode == Mode::Tag => {}
            // The character after a backslash is passed over with it.
            _ if next == '\\' => {
                let after = second.map_or(0, char::len_utf8);
                return next.len_utf8().saturating_add(after);
            }
            // Within a class, a `/` does not end the expression.
            "/" if next == '[' => self.until = Some("]"),
            _ => {}
        }
        next.len_utf8()
    }

    /// A step of JavaScript.
    fn code(&mut self, rest: &str, next: char, second: Option<char>) -> usize {
        if next.is_alphanumeric() || matches!(next, '_' | '$') {
            self.word = self.word.and_then(|(mut word, length)| {
                let byte = u8::try_from(next).ok()?;
                *word.get_mut(length)? = byte;
                Some((word, length.saturating_add(1)))
            });
            self.value = self.word.is_some_and(|(word, length)| {
                word.get(..length)
                    .is_some_and(|word| KEYWORDS.iter().any(|keyword| keyword.as_bytes() == word))
            });
            return next.len_utf8();
        }
        self.word = Some(([0; MOST_KEYWORD_BYTES], 0));
        if next.is_whitespace() {
            return next.len_utf8();
        }
        // The whole of what opens a comment is passed over, so that the `*`
        // of `/*` does not also close it.
        if let Some(start) = OPENS.into_iter().find(|start| rest.starts_with(start)) {
            self.until = Some(match start {
                "//" => "\n",
                "/*" => "*/",
                quote => quote,
            });
            return start.len();
        }
        let value = self.value;
        self.value = true;
        match next {
            '/' if value => self.until = Some("/"),
            '<' if value && second.is_some_and(|after| after == '>' || names(after)) => {
                self.mode = Mode::Tag;
                self.closing = false;
                self.elements = 1;
            }
            '(' | '[' | '{' => self.depth = self.depth.saturating_add(1),
            ')' | ']' => {
                self.depth = self.depth.saturating_sub(1);
                self.value = false;
            }
            '}' => match self.frames.last() {
                Some(frame) if frame.depth == self.depth => {
                    self.mode = frame.back;
                    self.elements = frame.elements;
                    self.frames.pop();
                }
                _ => self.depth = self.depth.saturating_sub(1),
            },
            _ => {}
        }
        next.len_utf8()
    }

    /// A step of a JSX tag.
    fn tag(&mut self, next: char, second: Option<char>) -> usize {
        match next {
            '"' | '\'' => self.until = Some(if next == '"' { "\"" } else { "'" }),
            '{' => self.open(Mode::Tag),
            '/' if second == Some('>') => {
                self.closed();
                return 2;
            }
            '>' if self.closing => self.closed(),
            '>' => self.mode = Mode::Text,
            _ => {}
        }
        next.len_utf8()
    }

    /// A step of a JSX element's text.
    fn text(&mut self, next: char, second: Option<char>) -> usize {
        match next {
            '{' => self.open(Mode::Text),
            '<' if second == Some('/') => {
                self.mode = Mode::Tag;
                self.closing = true;
                return 2;
            }
            '<' => {
                self.mode = Mode::Tag;
                self.closing = false;
                self.elements = self.elements.saturating_add(1);
            }
            _ => {}
        }
        next.len_utf8()
    }

    /// A JSX expression in braces opens, read as code until its `}`.
    fn open(&mut self, back: Mode) {
        self.frames.push(Frame {
            back,
            depth: self.depth,
            elements: self.elements,
        });
        // A value may follow, as `value` still says: JSX starts only where
        // one may, and the `}` of an expression before this one says so too.
        self.mode = Mode::Code;
    }

    /// An element closes, with the tag read: the JSX ends with the last,
    /// and is a value.
    fn closed(&mut self) {
        self.closing = false;
        self.elements = self.elements.saturating_sub(1);
        if self.elements == 0 {
            self.mode = Mode::Code;
            self.value = false;
        } else {
            self.mode = Mode::Text;
        }
    }
}

/// Whether `character` may start an element's name, so that a `<` before it
/// opens a tag.
fn names(character: char) -> bool {
    character.is_alphabetic() || matches!(character, '_' | '$')
}

#[cfg(test)]
mod tests;
