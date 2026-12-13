//! Where a TOML reader's refusal is: the line, the column and the key path
//! of the setting at the byte it names, and what is wrong, as its message
//! says.
//!
//! A program reads its own settings with a TOML reader and serde, and the
//! reader says where it stopped as a span of bytes and why as a message. A
//! person fixes the file in an editor, so the span is read here into the
//! line and the column the editor shows and into the key path of the
//! setting there, `vendor.1.surface.0.base`; and the message, serde's or
//! the reader's own, into a [`Toml`] reason. Neither the message nor the
//! key path is kept in the error's own message: the reader's message
//! quotes the file, a value it holds among it, and the key path names a
//! setting of the file.
//!
//! The key path is found by reading the file's structure up to that byte
//! as a TOML reader's lexer reads it, without reading a value: the table
//! each header opens, an array of tables counted item by item, the keys of
//! each line, the items of each array and the entries of each inline
//! table. Every TOML reader, `toml`, `toml_edit` and serde's spans alike,
//! gives a span of the same bytes, so what is taken is the span and the
//! message, never one crate's error type.

use std::collections::BTreeMap;
use std::fmt;
use std::ops::Range;

use crate::{Error, Kind};

/// What a TOML reader refused a file for, as its message says it: a
/// mistake TOML itself names, or one of the refusals serde words the same
/// way for every program.
///
/// Each is told from the message's first words, which serde writes one way
/// in any program; a reader's own words, its syntax among them, and a
/// program's own check are [`Refused`](Self::Refused).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Toml {
    /// The reader refuses the file for a reason of its own: what TOML's
    /// syntax allows, or a check the program makes that serde has no word
    /// for.
    Refused,
    /// A key is written twice in one table, or a table twice: `duplicate
    /// key`.
    DuplicateKey,
    /// A setting the program does not read: serde's `unknown field`. The
    /// key path ends with its key.
    UnknownField,
    /// A setting the program needs is not in the file: serde's `missing
    /// field`. The key path is the table's that leaves it out, then the
    /// setting's own key, which the message names.
    MissingField,
    /// A setting is given twice where the program reads it once: serde's
    /// `duplicate field`.
    DuplicateField,
    /// A value is not of the type its setting takes: serde's `invalid
    /// type`.
    InvalidType,
    /// A value is of its setting's type, but not one the setting takes:
    /// serde's `invalid value`.
    InvalidValue,
    /// A value holds more or fewer items than its setting takes: serde's
    /// `invalid length`.
    InvalidLength,
    /// A value is not one of the names its setting takes: serde's `unknown
    /// variant`.
    UnknownVariant,
}

/// The first words of each message a reason is told by, as serde and the
/// TOML readers write them.
const SAID: [(&str, Toml); 8] = [
    ("duplicate key", Toml::DuplicateKey),
    ("unknown field `", Toml::UnknownField),
    ("missing field `", Toml::MissingField),
    ("duplicate field `", Toml::DuplicateField),
    ("invalid type: ", Toml::InvalidType),
    ("invalid value: ", Toml::InvalidValue),
    ("invalid length ", Toml::InvalidLength),
    ("unknown variant `", Toml::UnknownVariant),
];

impl Toml {
    /// The reason's name, in `snake_case`: what a caller logs and matches
    /// on, and what a vector expects.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Refused => "toml",
            Self::DuplicateKey => "duplicate_key",
            Self::UnknownField => "unknown_field",
            Self::MissingField => "missing_field",
            Self::DuplicateField => "duplicate_field",
            Self::InvalidType => "invalid_type",
            Self::InvalidValue => "invalid_value",
            Self::InvalidLength => "invalid_length",
            Self::UnknownVariant => "unknown_variant",
        }
    }

    /// The reason a reader's `message` says. A syntax error reads `invalid
    /// value` with no `:` after it, so serde's is told by the colon.
    fn of(message: &str) -> Self {
        SAID.iter()
            .find(|(first, _)| message.starts_with(first))
            .map_or(Self::Refused, |&(_, reason)| reason)
    }
}

impl fmt::Display for Toml {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Refused => "the TOML reader refuses the file",
            Self::DuplicateKey => "a key is written twice",
            Self::UnknownField => "a setting is not one that is read",
            Self::MissingField => "a setting that is needed is missing",
            Self::DuplicateField => "a setting is given twice",
            Self::InvalidType => "a value is not of the type its setting takes",
            Self::InvalidValue => "a value is not one its setting takes",
            Self::InvalidLength => "a value holds more or fewer items than its setting takes",
            Self::UnknownVariant => "a value is not one of the names its setting takes",
        })
    }
}

impl Error {
    /// A TOML reader's refusal of `text`, read at the byte its `span`
    /// starts at into the line, the column and the key path of the setting
    /// there, and its `message` into a [`Toml`] reason: `Error::toml(text,
    /// error.span(), error.message())` for a `toml` or a `toml_edit` error,
    /// or a `Spanned` value's span for a program's own check.
    ///
    /// The key path is the setting the byte is in, as a TOML reader reads
    /// the file up to it: the table a header opens, and in a header's key
    /// the table that key names; a key and a value of a line, through each
    /// array, by the item's index from `0`, and each inline table; and in
    /// what is between them, the table or the array that holds it. A
    /// [`Toml::MissingField`] adds the key the message names to the table's.
    /// A byte of the file's own table names no setting, and has no path;
    /// nor does the empty span at the start of the file, which a reader
    /// gives that table.
    ///
    /// A refusal the reader gives no span for has no place in the file, and
    /// no path. The message is read for its reason alone and not kept: it
    /// may quote the file, and the caller holds it already.
    ///
    /// ```
    /// use lunarlight_config::{Error, Kind, Toml};
    ///
    /// let text = "[server]\nport = \"eighty\"\n";
    /// let error = Error::toml(text, Some(16..24), "invalid type: string \"eighty\", expected u16");
    /// assert_eq!(error.reason(), Kind::Toml(Toml::InvalidType));
    /// assert_eq!((error.line(), error.column()), (Some(2), Some(8)));
    /// assert_eq!(error.path(), Some(["server".to_owned(), "port".to_owned()].as_slice()));
    /// assert_eq!(error.to_string(), "line 2, column 8: a value is not of the type its setting takes");
    /// ```
    #[must_use]
    pub fn toml(text: &str, span: Option<Range<usize>>, message: &str) -> Self {
        let reason = Toml::of(message);
        let Some(span) = span else {
            return Self::asked(Kind::Toml(reason));
        };
        // A reader gives the file's own table the empty span at its start,
        // and every other table the bytes of its header, its key or its
        // braces: so that span is no byte's, and names no setting.
        let mut steps = if span == (0..0) {
            Vec::new()
        } else {
            path(text, span.start)
        };
        if reason == Toml::MissingField
            && let Some(key) = message
                .strip_prefix("missing field `")
                .and_then(|rest| rest.strip_suffix('`'))
        {
            steps.push(key.to_owned());
        }
        let error = Self::new(Kind::Toml(reason), text, span.start);
        if steps.is_empty() {
            error
        } else {
            error.about(&steps)
        }
    }
}

/// The bytes a TOML reader's lexer ends a bare key and any other word at.
const TOKEN_ENDS: &[u8] = b".=,[]{} \t#\r\n";

/// Whether `byte` starts a word a TOML reader's lexer reads as one, a bare
/// key or a value that is no string: neither what ends one nor a quote,
/// which starts a string.
fn starts_word(byte: u8) -> bool {
    !TOKEN_ENDS.contains(&byte) && byte != b'"' && byte != b'\''
}

/// One key of a dotted key, and the byte it starts at.
struct Step {
    key: String,
    start: usize,
}

/// How many of `steps` lead to the byte `at` in them: up to the one it is
/// in, or the one before the dot or the space it is on.
fn through(steps: &[Step], at: usize) -> usize {
    steps
        .iter()
        .take_while(|step| step.start <= at)
        .count()
        .max(1)
        .min(steps.len())
}

/// The key path of the setting at byte `at` of the TOML `text`, as
/// [`Error::toml`] names one.
pub(crate) fn path(text: &str, at: usize) -> Vec<String> {
    let mut scan = Scan { text, i: 0, at };
    // A reader skips the byte order mark a file may start with.
    if text.starts_with('\u{feff}') {
        scan.advance('\u{feff}'.len_utf8());
    }
    let mut tables = Tables::default();
    let mut table: Vec<String> = Vec::new();
    loop {
        scan.blank();
        if scan.passed() {
            return table;
        }
        let start = scan.i;
        if scan.byte() == Some(b'[') {
            let array = scan.byte_at(1) == Some(b'[');
            scan.advance(if array { 2 } else { 1 });
            let steps = scan.keys();
            let (opened, lengths) = tables.open(&steps, array);
            if !scan.line() || at < scan.i {
                // A bracket is the whole table's, and a key the table it
                // names.
                let first = steps.first().map_or(start, |step| step.start);
                if at < first {
                    return opened;
                }
                let length = lengths
                    .get(through(&steps, at).saturating_sub(1))
                    .copied()
                    .unwrap_or(opened.len());
                return opened.get(..length).unwrap_or(&opened).to_vec();
            }
            table = opened;
            continue;
        }
        let steps = scan.keys();
        scan.spaces();
        if scan.passed() {
            return joined(&table, steps.get(..through(&steps, at)).unwrap_or(&[]));
        }
        let setting = joined(&table, &steps);
        if scan.byte() == Some(b'=') {
            scan.advance(1);
            scan.spaces();
            if scan.passed() {
                return setting;
            }
            if scan.byte().is_some_and(starts_value)
                && let Some(found) = scan.value(&setting)
            {
                return found;
            }
        }
        // What is left of the line, a comment or what no reader takes, is
        // the setting's, its line end with it, and so is the end of a text
        // whose last line has none.
        if !scan.line() || at < scan.i {
            return setting;
        }
    }
}

/// `table`'s path, then each of `steps`.
fn joined(table: &[String], steps: &[Step]) -> Vec<String> {
    let mut path = table.to_vec();
    path.extend(steps.iter().map(|step| step.key.clone()));
    path
}

/// Whether `byte` starts a value: a string, an array, an inline table, or
/// a word, a `.` among them, as a reader joins a float's.
fn starts_value(byte: u8) -> bool {
    matches!(byte, b'"' | b'\'' | b'[' | b'{' | b'.') || starts_word(byte)
}

/// The tables the headers so far open, each array of tables with how many
/// items it has: the path a header names holds the index of the last item
/// of each array of tables on the way.
#[derive(Default)]
struct Tables {
    /// The tables: the file's own first, each a key's of the one before.
    nodes: Vec<Node>,
}

/// A table that a header opens or passes through, or an array of them.
#[derive(Default)]
struct Node {
    /// The table under each key.
    keys: BTreeMap<String, usize>,
    /// For an array of tables, each of its items, a table of its own.
    items: Option<Vec<usize>>,
}

impl Tables {
    /// The node `index`, made where it is not yet.
    fn node(&mut self, index: usize) -> Option<&mut Node> {
        if self.nodes.is_empty() {
            self.nodes.push(Node::default());
        }
        self.nodes.get_mut(index)
    }

    /// A node of its own, and its index.
    fn added(&mut self) -> usize {
        self.node(0);
        self.nodes.push(Node::default());
        self.nodes.len().saturating_sub(1)
    }

    /// The path of the table a header of `steps` opens, `array` where it is
    /// `[[…]]`, with the length of that path after each step: a step that
    /// is an array of tables is followed by the index of its last item, and
    /// the last step of `[[…]]` adds an item.
    fn open(&mut self, steps: &[Step], array: bool) -> (Vec<String>, Vec<usize>) {
        let mut path = Vec::new();
        let mut lengths = Vec::new();
        let mut at = 0;
        for (index, step) in steps.iter().enumerate() {
            let found = self
                .node(at)
                .and_then(|node| node.keys.get(&step.key).copied());
            let child = found.unwrap_or_else(|| {
                let child = self.added();
                if let Some(node) = self.node(at) {
                    node.keys.insert(step.key.clone(), child);
                }
                child
            });
            path.push(step.key.clone());
            at = child;
            if array && index.saturating_add(1) == steps.len() {
                let item = self.added();
                if let Some(node) = self.node(child) {
                    node.items.get_or_insert_with(Vec::new).push(item);
                }
            }
            if let Some(items) = self.node(child).and_then(|node| node.items.as_ref())
                && let Some(&last) = items.last()
            {
                path.push(items.len().saturating_sub(1).to_string());
                at = last;
            }
            lengths.push(path.len());
        }
        (path, lengths)
    }
}

/// An array or an inline table a value is read in. Each holds the length
/// of its own path, which is the start of the path being read, so a frame
/// costs the same however deep it is.
enum Frame {
    /// An array: the index of the item being read or the next, and whether
    /// one was read since the last comma.
    Array {
        depth: usize,
        item: usize,
        read: bool,
    },
    /// An inline table.
    Table { depth: usize },
}

impl Frame {
    /// The length of the array's or the table's path.
    const fn depth(&self) -> usize {
        match self {
            Self::Array { depth, .. } | Self::Table { depth } => *depth,
        }
    }
}

/// A reader of a TOML file's structure, up to the byte asked about.
struct Scan<'t> {
    text: &'t str,
    /// The next byte to read.
    i: usize,
    /// The byte asked about.
    at: usize,
}

impl Scan<'_> {
    fn byte(&self) -> Option<u8> {
        self.byte_at(0)
    }

    fn byte_at(&self, ahead: usize) -> Option<u8> {
        self.text
            .as_bytes()
            .get(self.i.saturating_add(ahead))
            .copied()
    }

    fn advance(&mut self, by: usize) {
        self.i = self.i.saturating_add(by).min(self.text.len());
    }

    /// Whether what was read holds the byte asked about: it is behind the
    /// cursor, or the cursor is at the end of the text, where a byte past
    /// it is taken to be.
    fn passed(&self) -> bool {
        self.at < self.i || self.i >= self.text.len()
    }

    /// Past the spaces and tabs at the cursor.
    fn spaces(&mut self) {
        while matches!(self.byte(), Some(b' ' | b'\t')) {
            self.advance(1);
        }
    }

    /// Past the white space, the line ends and the comments at the cursor.
    fn blank(&mut self) {
        loop {
            match self.byte() {
                Some(b' ' | b'\t' | b'\r' | b'\n') => self.advance(1),
                Some(b'#') => {
                    while self.byte().is_some_and(|byte| byte != b'\n') {
                        self.advance(1);
                    }
                }
                _ => return,
            }
        }
    }

    /// Past the rest of the line, its line end among it. Whether there was
    /// one, or the text ended first.
    fn line(&mut self) -> bool {
        while let Some(byte) = self.byte() {
            self.advance(1);
            if byte == b'\n' {
                return true;
            }
        }
        false
    }

    /// Past a word: up to a byte that ends one.
    fn word(&mut self) {
        while self.byte().is_some_and(|byte| !TOKEN_ENDS.contains(&byte)) {
            self.advance(1);
        }
    }

    /// Past the string at the cursor, which `quote`, a `"` or a `'`, opens,
    /// as a TOML reader's lexer reads one: to its closing quotes, or, where nothing
    /// closes it, up to its line end, or to the end of the text for one of
    /// several lines. A `\` in a basic string escapes a `\` or a `"` after
    /// it. Answers where what is between the quotes starts and ends.
    fn string(&mut self, quote: u8) -> Range<usize> {
        let triple = self.byte_at(1) == Some(quote) && self.byte_at(2) == Some(quote);
        let opens = if triple { 3 } else { 1 };
        self.advance(opens);
        let start = self.i;
        loop {
            match self.byte() {
                None => return start..self.i,
                Some(b'\\') if quote == b'"' => {
                    self.advance(1);
                    if matches!(self.byte(), Some(b'\\' | b'"')) {
                        self.advance(1);
                    }
                }
                Some(b'\n') if !triple => return start..self.i,
                Some(byte)
                    if byte == quote
                        && (!triple
                            || (self.byte_at(1) == Some(quote)
                                && self.byte_at(2) == Some(quote))) =>
                {
                    let mut end = self.i;
                    self.advance(opens);
                    // Up to two quotes more close a string of several lines,
                    // its last characters.
                    for _ in 0..2 {
                        if triple && self.byte() == Some(quote) {
                            self.advance(1);
                            end = end.saturating_add(1);
                        }
                    }
                    return start..end;
                }
                Some(_) => self.advance(1),
            }
        }
    }

    /// The keys of a dotted key at the cursor, each with the byte it starts
    /// at: bare, or in quotes, a basic one's escapes read as a reader reads
    /// them. None where the cursor is at no key.
    fn keys(&mut self) -> Vec<Step> {
        let mut steps = Vec::new();
        loop {
            self.spaces();
            let start = self.i;
            let key = match self.byte() {
                Some(quote @ (b'"' | b'\'')) => {
                    let between = self.string(quote);
                    let written = self.text.get(between).unwrap_or_default();
                    if quote == b'"' {
                        unescaped(written)
                    } else {
                        written.to_owned()
                    }
                }
                Some(byte) if starts_word(byte) => {
                    self.word();
                    self.text.get(start..self.i).unwrap_or_default().to_owned()
                }
                _ => return steps,
            };
            steps.push(Step { key, start });
            self.spaces();
            if self.byte() != Some(b'.') {
                return steps;
            }
            self.advance(1);
        }
    }

    /// Past a value that is no string and no collection, as a reader joins
    /// one: words and dots, and a word after a space, as a date's time is.
    /// A byte that starts no value is passed alone: each of them is ASCII,
    /// a byte that ends a word or a quote.
    fn scalar(&mut self) {
        let start = self.i;
        loop {
            match self.byte() {
                Some(b'.') => self.advance(1),
                Some(byte) if starts_word(byte) => self.word(),
                Some(b' ' | b'\t') => {
                    let mut after = self.i;
                    while matches!(self.text.as_bytes().get(after), Some(b' ' | b'\t')) {
                        after = after.saturating_add(1);
                    }
                    match self.text.as_bytes().get(after) {
                        Some(&byte) if starts_word(byte) => self.i = after,
                        _ => break,
                    }
                }
                _ => break,
            }
        }
        if self.i == start {
            self.advance(1);
        }
    }

    /// The path of the byte asked about where the value at the cursor,
    /// whose path is `path`, holds it, or nothing where the value ends
    /// before it. The arrays and inline tables within are read on a stack
    /// of their own, so a file nested deep is read in as much memory as its
    /// text and no more of the call stack.
    fn value(&mut self, path: &[String]) -> Option<Vec<String>> {
        let mut frames: Vec<Frame> = Vec::new();
        let mut here = path.to_vec();
        loop {
            match self.byte() {
                Some(bracket @ (b'[' | b'{')) => {
                    self.advance(1);
                    if self.passed() {
                        return Some(here);
                    }
                    let depth = here.len();
                    frames.push(if bracket == b'[' {
                        Frame::Array {
                            depth,
                            item: 0,
                            read: false,
                        }
                    } else {
                        Frame::Table { depth }
                    });
                }
                Some(quote @ (b'"' | b'\'')) => {
                    self.string(quote);
                    if self.passed() {
                        return Some(here);
                    }
                }
                _ => {
                    self.scalar();
                    if self.passed() {
                        return Some(here);
                    }
                }
            }
            match self.next(&mut frames, &mut here) {
                Next::Found => return Some(here),
                Next::Value => {}
                Next::Closed => return None,
            }
        }
    }

    /// What comes after a value in the innermost of `frames`: the next
    /// value, past the brackets that close frames on the way; the byte
    /// asked about, where it is passed first; or the end of the last frame.
    /// `here` is left the path of the value or of the byte.
    fn next(&mut self, frames: &mut Vec<Frame>, here: &mut Vec<String>) -> Next {
        loop {
            let Some(frame) = frames.last_mut() else {
                return Next::Closed;
            };
            here.truncate(frame.depth());
            self.blank();
            let Some(byte) = self.byte().filter(|_| !self.passed()) else {
                return Next::Found;
            };
            match frame {
                Frame::Array { item, read, .. } => match byte {
                    b']' | b',' => {
                        self.advance(1);
                        if self.passed() {
                            return Next::Found;
                        }
                        if byte == b']' {
                            frames.pop();
                        } else if *read {
                            *item = item.saturating_add(1);
                            *read = false;
                        }
                    }
                    _ => {
                        // A value after a value with no comma between is
                        // the next item.
                        if *read {
                            *item = item.saturating_add(1);
                        }
                        *read = true;
                        here.push(item.to_string());
                        return Next::Value;
                    }
                },
                Frame::Table { .. } => match byte {
                    b'}' | b',' => {
                        self.advance(1);
                        if self.passed() {
                            return Next::Found;
                        }
                        if byte == b'}' {
                            frames.pop();
                        }
                    }
                    _ => {
                        let steps = self.keys();
                        self.spaces();
                        if self.passed() {
                            let held = steps.get(..through(&steps, self.at)).unwrap_or(&[]);
                            here.extend(held.iter().map(|step| step.key.clone()));
                            return Next::Found;
                        }
                        if steps.is_empty() && self.byte() != Some(b'=') {
                            // What no reader takes as a key is the table's:
                            // an ASCII byte, as a key starts at any other.
                            self.advance(1);
                            if self.passed() {
                                return Next::Found;
                            }
                            continue;
                        }
                        here.extend(steps.into_iter().map(|step| step.key));
                        if self.byte() == Some(b'=') {
                            self.advance(1);
                            self.spaces();
                            if self.passed() {
                                return Next::Found;
                            }
                        }
                        if self.byte().is_some_and(starts_value) {
                            return Next::Value;
                        }
                    }
                },
            }
        }
    }
}

/// What comes after a value within an array or an inline table.
enum Next {
    /// The byte asked about.
    Found,
    /// The next value.
    Value,
    /// The array or the table the value began closes.
    Closed,
}

/// A basic string's text, its escapes read as a TOML reader reads them: a
/// `\` before what escapes nothing is kept, with what follows it read as
/// itself, and a code too short or of no character is U+FFFD.
fn unescaped(written: &str) -> String {
    let mut text = String::with_capacity(written.len());
    let mut characters = written.chars();
    while let Some(character) = characters.next() {
        if character != '\\' {
            text.push(character);
            continue;
        }
        let mut ahead = characters.clone();
        let escaped = match ahead.next() {
            Some('b') => Some('\u{8}'),
            Some('e') => Some('\u{1b}'),
            Some('f') => Some('\u{c}'),
            Some('n') => Some('\n'),
            Some('r') => Some('\r'),
            Some('t') => Some('\t'),
            Some('\\') => Some('\\'),
            Some('"') => Some('"'),
            Some('x') => Some(code(&mut ahead, 2)),
            Some('u') => Some(code(&mut ahead, 4)),
            Some('U') => Some(code(&mut ahead, 8)),
            _ => None,
        };
        match escaped {
            Some(escaped) => {
                text.push(escaped);
                characters = ahead;
            }
            None => text.push('\\'),
        }
    }
    text
}

/// The character of the next `digits` hexadecimal digits of `characters`,
/// as many as there are taken: U+FFFD where there are fewer, or where
/// they are no character's.
fn code(characters: &mut std::str::Chars<'_>, digits: usize) -> char {
    let mut value: u32 = 0;
    for _ in 0..digits {
        let mut ahead = characters.clone();
        let Some(digit) = ahead.next().and_then(|character| character.to_digit(16)) else {
            return '\u{fffd}';
        };
        // Eight hexadecimal digits are 32 bits, so nothing is lost.
        value = value.wrapping_mul(16).wrapping_add(digit);
        *characters = ahead;
    }
    char::from_u32(value).unwrap_or('\u{fffd}')
}

#[cfg(test)]
mod tests;
