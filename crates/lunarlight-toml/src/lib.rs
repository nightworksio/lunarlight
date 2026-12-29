//! Layer 1, values: a TOML file read as a TOML reader reads its structure,
//! and edited a value at a time with every other byte as it was.
//!
//! A program that writes into a TOML file another program or a person
//! owns, a project's manifest or a tool's settings, changes one value and
//! keeps every comment, blank line and key where the author put them.
//!
//! A writer that read the values and wrote them out again would lose all
//! of that, so each edit here rewrites the bytes of one value, adds the
//! lines of one key, or takes out those of one, and a file read and
//! written back unchanged is the same bytes.
//!
//! - [`Toml::read`] reads a file within [`Limits`], and refuses what a TOML
//!   reader refuses of its structure: a table or a key defined twice among
//!   it.
//! - [`Toml::get`] reads the [`Value`] at a key path, of the types every
//!   language reads alike: text, an integer, a boolean, a list, and a
//!   table. [`Toml::settings`] names every value the file sets,
//!   [`Toml::keys`] the keys of a table, [`Toml::len`] the items of an
//!   array, [`Toml::span`] where a value is written, and
//!   [`Toml::sectioned`] whether a table is written under headers.
//! - The edits are those of `lunarlight-json`'s session, and mean what
//!   they mean there: [`Toml::set`] a value the file has, [`Toml::put`]
//!   one with what is missing on the way added, [`Toml::insert`] a key a
//!   table lacks, [`Toml::insert_at`] an index among its members,
//!   [`Toml::remove`] and [`Toml::rename`].
//! - Four are TOML's own: [`Toml::push`] an item onto an array or an
//!   array of tables, `[[…]]`, [`Toml::clear`] a table so that it is
//!   filled again in its place, [`Toml::splice`] in another file's table
//!   with its own bytes, and [`Toml::comment`] what a path names with a
//!   line above it.
//! - [`quoted`] writes a text as a basic string, and [`quote_into`] onto a
//!   buffer: the one writer of a TOML string on one line, which every
//!   edit writes through. A text of several lines written over one in
//!   three quotes, or given a line of its own, stays over lines in three
//!   quotes, so that a change to one of its lines changes one line of
//!   the file. [`bare`] reads a value written without quotes.
//! - [`spelt`] says what a value written without quotes is where it is
//!   spelt as TOML spells one, a [`Spelt`]: a boolean, an integer, a
//!   float, a date or a time. Reading leaves that spelling to the program
//!   the file is for, and [`Toml::spelling`] holds every such value of a
//!   file to it for a caller that is that program.
//! - [`Error::refused`] reads a TOML reader's refusal of a program's own
//!   settings, `toml`'s, `toml_edit`'s or the program's check of a value it
//!   holds the span of, into the line, the column and the key path of the
//!   setting it is at, and its message into a [`Reason`].
//!   [`Error::setting`] goes the other way, for a setting the program
//!   refuses by a check of its own after the reader took it: from its key
//!   path to the place it is written.
//! - An [`Error`] says what is wrong, as a [`Kind`], and where: the byte,
//!   and the line and the column an editor shows. Where it is about one
//!   setting it holds that setting's key path. It never quotes the file,
//!   the key path included, which the caller shows where it chooses. With
//!   the `problem` feature, which is off by default, it explains itself as
//!   a `lunarlight_problem::Problem`.
//!
//! Nothing here touches a disk: text goes in and text comes out, so the
//! caller writes a file the way it writes any other.
//!
//! # Which TOML is read
//!
//! The structure is read as TOML 1.1 has it, which reads every TOML 1.0
//! file as TOML 1.0 does: a header's and a key's spelling, the four kinds
//! of string and their escapes, the arrays and the inline tables, a
//! comment and a line end. Arrays and inline tables nest at most
//! [`MOST_DEPTH`] deep, and a value to write whose lists and tables nest
//! deeper is refused before it is written.
//!
//! How a number or a date is spelt is not read: no edit changes it, and
//! the program that reads the file refuses it there. A float has no one
//! spelling in every language, and a date or a time is held differently by
//! each reader, so neither is a [`Value`]: reading one answers nothing, and
//! a caller that sets one writes it as text.
//!
//! # A line
//!
//! A line ends at `\n`, and a `\r` before it is part of its end, so a file
//! written on Windows is read as the same lines. A line that is added to a
//! file is written with the line end the file's first line ends with, or
//! `\n` in a file of one line.
//!
//! # A refusal's place
//!
//! A program reads its own settings with a TOML reader and serde, and the
//! reader says where it stopped as a span of bytes and why as a message. A
//! person fixes the file in an editor, so the span is read here into the
//! line and the column the editor shows and into the key path of the
//! setting there, `vendor.1.surface.0.base`; and the message, serde's or
//! the reader's own, into a [`Reason`].
//!
//! Neither the message nor the key path is kept in the error's own
//! message: the reader's message quotes the file, a value it holds among
//! it, and the key path names a setting of the file.
//!
//! The key path is found by reading the file's structure up to that byte
//! as a TOML reader's lexer reads it, without reading a value: the table
//! each header opens, an array of tables counted item by item, the keys of
//! each line, the items of each array and the entries of each inline
//! table.
//!
//! Every TOML reader, `toml`, `toml_edit` and serde's spans alike, gives a
//! span of the same bytes, so what is taken is the span and the message,
//! never one crate's error type.
//!
//! A program also refuses a setting after the reader took it, by a check
//! of its own: a port that is taken, two entries with one name.
//!
//! It knows the setting by its key path, and the place is found the other
//! way, from the path to the byte the setting is written at, by the same
//! reading of the file's structure: each step of the path being read is
//! pushed with the byte it starts at, and the first byte the whole path is
//! pushed at is the setting's place.
//!
//! ```
//! use lunarlight_toml::{Error, Kind, Limits, Reason, Toml, Value};
//!
//! let written = "[package]\nversion = \"1.0.0\" # bumped by CI\n";
//! let mut manifest = Toml::read(written, Limits::new())?;
//! manifest.set(&["package", "version"], &Value::Text("1.1.0".to_owned()))?;
//! manifest.put(&["tool", "app", "strict"], &Value::Bool(true))?;
//! assert_eq!(
//!     manifest.text(),
//!     "[package]\nversion = \"1.1.0\" # bumped by CI\n\n[tool.app]\nstrict = true\n",
//! );
//! assert_eq!(manifest.get(&["tool", "app", "strict"]), Some(Value::Bool(true)));
//!
//! let text = "[server]\nport = \"eighty\"\n";
//! let error = Error::refused(text, Some(16..24), "invalid type: string \"eighty\", expected u16");
//! assert_eq!(error.reason(), Kind::Refused(Reason::InvalidType));
//! assert_eq!((error.line(), error.column()), (Some(2), Some(8)));
//! assert_eq!(
//!     error.with_path().to_string(),
//!     "line 2, column 8, setting server.port: a value is not of the type its setting takes",
//! );
//! # Ok::<(), lunarlight_toml::Error>(())
//! ```

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

use std::collections::BTreeMap;
use std::ops::{Deref, DerefMut, Range};

pub use document::{MOST_DEPTH, bare};
pub use error::{Error, Kind};
use escape::unescaped;
pub use file::Toml;
pub use limits::Limits;
pub use reason::Reason;
pub use spelt::{Spelt, spelt};
pub use value::{Value, quote_into, quoted};

mod document;
mod error;
mod escape;
mod file;
mod limits;
mod lined;
#[cfg(feature = "problem")]
mod problem;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
mod reason;
mod spelt;
#[cfg(test)]
mod tables;
mod value;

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
/// [`Error::refused`] names one.
pub(crate) fn path(text: &str, at: usize) -> Vec<String> {
    let mut scan = Scan::new(text, at, &[]);
    scan.read();
    scan.trail.steps
}

/// The byte of the TOML `text` the key path `sought` is first written at,
/// or that of the deepest of its leading steps the text writes, as
/// [`Error::setting`] places one: the start of the text where it
/// writes none of them. No byte is asked about, so the file is read to its
/// end, which costs no more than reading it once: a place found whole
/// keeps its first byte.
pub(crate) fn place(text: &str, sought: &[&str]) -> usize {
    let mut scan = Scan::new(text, usize::MAX, sought);
    scan.read();
    scan.trail.found.at
}

/// The key path being read, each step pushed as the reader reaches it: so
/// that a path is held once however many lines a table's header leads,
/// and the steps of each line, each array and each inline table are pushed
/// onto its table's and taken off again.
///
/// Where a path is sought, the trail counts how many of the steps it holds
/// are the sought path's first, as they are pushed and taken off, and
/// keeps the byte the deepest of them is first pushed at. A step pushed is
/// compared alone, with the one step of the sought path after those
/// counted, so the file is read in the time of its text however deep its
/// paths are.
struct Trail<'s> {
    steps: Vec<String>,
    /// The path whose place is sought, or none.
    sought: &'s [&'s str],
    /// How many of the steps held are the first steps of the sought path.
    matched: usize,
    /// The deepest of the sought path's leading steps pushed so far.
    found: Found,
}

/// How many of a sought path's leading steps were found, and the byte
/// the first of them that deep was pushed at.
struct Found {
    depth: usize,
    at: usize,
}

impl<'s> Trail<'s> {
    const fn new(sought: &'s [&'s str]) -> Self {
        Self {
            steps: Vec::new(),
            sought,
            matched: 0,
            found: Found { depth: 0, at: 0 },
        }
    }

    const fn len(&self) -> usize {
        self.steps.len()
    }

    /// `step`, written at the byte `start`, after the steps held. A path
    /// written again keeps its first place.
    fn push(&mut self, step: String, start: usize) {
        if self.matched == self.steps.len() && self.sought.get(self.matched) == Some(&step.as_str())
        {
            // The steps held are fewer than the sought path's, so one more
            // is within its length.
            self.matched = self.matched.saturating_add(1);
            if self.matched > self.found.depth {
                self.found = Found {
                    depth: self.matched,
                    at: start,
                };
            }
        }
        self.steps.push(step);
    }

    /// The first `length` steps alone.
    fn truncate(&mut self, length: usize) {
        self.steps.truncate(length);
        self.matched = self.matched.min(length);
    }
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
    /// `[[…]]`, pushed onto `trail` in place of what it held, each step at
    /// the byte its key starts at; and the length of that path after each
    /// step: a step that is an array of tables is followed by the index of
    /// its last item, at the same byte, and the last step of `[[…]]` adds
    /// an item.
    fn open(&mut self, steps: &[Step], array: bool, trail: &mut Trail<'_>) -> Vec<usize> {
        trail.truncate(0);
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
            trail.push(step.key.clone(), step.start);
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
                trail.push(items.len().saturating_sub(1).to_string(), step.start);
                at = last;
            }
            lengths.push(trail.len());
        }
        lengths
    }
}

/// An array or an inline table a value is read in. Each holds the length
/// of its own path, which is the start of the path being read, so a frame
/// costs the same however deep it is.
enum Frame {
    /// An array, with how many values it holds so far.
    Array { depth: usize, items: usize },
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

/// A reader's place in the text of a TOML file: the next byte it reads,
/// passed a byte or a run of bytes at a time, and never past the end. The
/// lenient scan that finds a refusal's setting and the reader of a file's
/// whole structure read the text the same way, a run of bytes of one kind
/// counted rather than read a byte a turn.
struct Cursor<'t> {
    text: &'t str,
    /// The next byte to read.
    i: usize,
}

impl<'t> Cursor<'t> {
    const fn new(text: &'t str) -> Self {
        Self { text, i: 0 }
    }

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

    /// How many bytes from the cursor on `holds` holds for, up to the
    /// first it does not: a run read by counting, which ends at the end of
    /// the text.
    fn run(&self, holds: impl Fn(u8) -> bool) -> usize {
        self.text
            .as_bytes()
            .get(self.i..)
            .unwrap_or_default()
            .iter()
            .take_while(|&&byte| holds(byte))
            .count()
    }

    /// Past the run of bytes from the cursor on that `holds` holds for.
    fn pass(&mut self, holds: impl Fn(u8) -> bool) {
        self.advance(self.run(holds));
    }

    /// Past the spaces and tabs at the cursor.
    fn spaces(&mut self) {
        self.pass(|byte| matches!(byte, b' ' | b'\t'));
    }
}

impl<'t> Deref for Scan<'t> {
    type Target = Cursor<'t>;

    fn deref(&self) -> &Cursor<'t> {
        &self.cursor
    }
}

impl DerefMut for Scan<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.cursor
    }
}

/// A reader of a TOML file's structure, up to the byte asked about.
///
/// Each loop of the reader takes another turn only where the one before
/// read a byte, and a run of bytes of one kind is counted, not read a byte
/// a turn. Every turn reads one byte at least, so this ends no loop early;
/// it bounds each loop by the bytes it reads, so one whose reading goes
/// wrong ends at once rather than turning on the same byte for ever.
struct Scan<'t> {
    /// Where it is in the file's text.
    cursor: Cursor<'t>,
    /// The byte asked about.
    at: usize,
    /// The key path of what is being read.
    trail: Trail<'t>,
}

impl<'t> Scan<'t> {
    const fn new(text: &'t str, at: usize, sought: &'t [&'t str]) -> Self {
        Self {
            cursor: Cursor::new(text),
            at,
            trail: Trail::new(sought),
        }
    }

    /// Reads the file up to the byte asked about, the trail left its key
    /// path.
    fn read(&mut self) {
        // A reader skips the byte order mark a file may start with.
        if self.text.starts_with('\u{feff}') {
            self.advance('\u{feff}'.len_utf8());
        }
        let mut tables = Tables::default();
        // How many steps of the trail are the table's the last header opened.
        let mut table = 0;
        let mut from = None;
        while from != Some(self.i) {
            from = Some(self.i);
            self.blank();
            if self.passed() {
                return;
            }
            let start = self.i;
            if self.byte() == Some(b'[') {
                let array = self.byte_at(1) == Some(b'[');
                self.advance(if array { 2 } else { 1 });
                let steps = self.keys();
                let lengths = tables.open(&steps, array, &mut self.trail);
                if !self.line() || self.at < self.i {
                    // A bracket is the whole table's, and a key the table it
                    // names.
                    let first = steps.first().map_or(start, |step| step.start);
                    if self.at >= first {
                        let length = lengths
                            .get(through(&steps, self.at).saturating_sub(1))
                            .copied()
                            .unwrap_or(self.trail.len());
                        self.trail.truncate(length);
                    }
                    return;
                }
                table = self.trail.len();
                continue;
            }
            let steps = self.keys();
            let held = through(&steps, self.at);
            for step in steps {
                self.trail.push(step.key, step.start);
            }
            if self.passed() {
                // A line's steps hold at most as many as the text has bytes.
                self.trail.truncate(table.saturating_add(held));
                return;
            }
            if self.byte() == Some(b'=') {
                self.advance(1);
                self.spaces();
                if self.byte().is_some_and(starts_value) {
                    self.value();
                }
            }
            // What is left of the line, a comment or what no reader takes, is
            // the setting's, its line end with it, and so is the end of a text
            // whose last line has none: a value that ends leaves the trail
            // its setting's path. Where the value held the byte asked about,
            // that byte is behind the cursor, and reading stops here.
            if !self.line() || self.at < self.i {
                return;
            }
            self.trail.truncate(table);
        }
    }

    /// Whether what was read holds the byte asked about: it is behind the
    /// cursor, or the cursor is at the end of the text, where a byte past
    /// it is taken to be.
    const fn passed(&self) -> bool {
        self.at < self.cursor.i || self.cursor.i >= self.cursor.text.len()
    }

    /// Past the white space, the line ends and the comments at the cursor:
    /// up to a byte that is none of them, where the cursor stays and the
    /// loop ends.
    fn blank(&mut self) {
        let mut from = None;
        while from != Some(self.i) {
            from = Some(self.i);
            match self.byte() {
                Some(b' ' | b'\t' | b'\r' | b'\n') => self.advance(1),
                Some(b'#') => self.pass(|byte| byte != b'\n'),
                _ => {}
            }
        }
    }

    /// Past the rest of the line, its line end among it. Whether there was
    /// one, or the text ended first.
    fn line(&mut self) -> bool {
        self.pass(|byte| byte != b'\n');
        let ends = self.byte() == Some(b'\n');
        self.advance(1);
        ends
    }

    /// Past a word: up to a byte that ends one.
    fn word(&mut self) {
        self.pass(|byte| !TOKEN_ENDS.contains(&byte));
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
        let mut from = None;
        while from != Some(self.i) {
            from = Some(self.i);
            match self.byte() {
                // A `\` passes a `\` or a `"` after it: in a basic string an
                // escape, and in a literal one neither ends the string, so
                // passing it is the same as reading it.
                Some(b'\\') => {
                    self.advance(1);
                    if matches!(self.byte(), Some(b'\\' | b'"')) {
                        self.advance(1);
                    }
                }
                Some(b'\n') if !triple => break,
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
                // At the end of the text the cursor stays where it is.
                _ => self.advance(1),
            }
        }
        start..self.i
    }

    /// The keys of a dotted key at the cursor, each with the byte it starts
    /// at: bare, or in quotes, a basic one's escapes read as a reader reads
    /// them. None where the cursor is at no key. The cursor is left past
    /// the spaces after them.
    fn keys(&mut self) -> Vec<Step> {
        let mut steps = Vec::new();
        let mut from = None;
        while from != Some(self.i) {
            from = Some(self.i);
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
                _ => break,
            };
            steps.push(Step { key, start });
            self.spaces();
            if self.byte() != Some(b'.') {
                break;
            }
            self.advance(1);
        }
        steps
    }

    /// Past a value that is no string and no collection, as a reader joins
    /// one: words and dots, and a word after a space, as a date's time is.
    /// A byte that starts no value is passed alone: each of them is ASCII,
    /// a byte that ends a word or a quote.
    fn scalar(&mut self) {
        let start = self.i;
        let mut from = None;
        while from != Some(self.i) {
            from = Some(self.i);
            match self.byte() {
                Some(b'.') => self.advance(1),
                Some(byte) if starts_word(byte) => self.word(),
                // A word after spaces is the value's too; any other byte, a
                // space before anything else among them, ends it.
                _ => {
                    let spaces = self.run(|byte| matches!(byte, b' ' | b'\t'));
                    match self.byte_at(spaces) {
                        Some(byte) if starts_word(byte) => self.advance(spaces),
                        _ => break,
                    }
                }
            }
        }
        if self.i == start {
            self.advance(1);
        }
    }

    /// Past the value at the cursor, whose path the trail holds: up to the
    /// byte asked about where the value holds it, the trail left its path,
    /// or to the value's end, the trail left the value's own. The arrays and
    /// inline tables within are read on a stack of their own, so a file
    /// nested deep is read in as much memory as its text and no more of the
    /// call stack.
    fn value(&mut self) {
        let mut frames: Vec<Frame> = Vec::new();
        let mut from = None;
        while from != Some(self.i) {
            from = Some(self.i);
            match self.byte() {
                Some(bracket @ (b'[' | b'{')) => {
                    self.advance(1);
                    let depth = self.trail.len();
                    frames.push(if bracket == b'[' {
                        Frame::Array { depth, items: 0 }
                    } else {
                        Frame::Table { depth }
                    });
                }
                Some(quote @ (b'"' | b'\'')) => {
                    self.string(quote);
                }
                _ => self.scalar(),
            }
            // Once what was read holds the byte asked about, the path is the
            // value's, or that of the frame a bracket opened, and reading
            // stops; `next` stops where what follows a value holds it.
            if self.passed() {
                return;
            }
            if !self.next(&mut frames) {
                return;
            }
        }
    }

    /// Past what comes after a value in the innermost of `frames`, the
    /// brackets that close frames on the way among it, up to the next
    /// value, the trail left its path: whether there is one to read. False
    /// where the last frame closes first, or where the byte asked about is
    /// passed first, the trail left the path of what holds it, and reading
    /// stops there.
    fn next(&mut self, frames: &mut Vec<Frame>) -> bool {
        let mut from = None;
        while from != Some(self.i) {
            from = Some(self.i);
            let Some(frame) = frames.last_mut() else {
                break;
            };
            self.trail.truncate(frame.depth());
            self.blank();
            let Some(byte) = self.byte().filter(|_| !self.passed()) else {
                break;
            };
            let closes = match frame {
                Frame::Array { .. } => b']',
                Frame::Table { .. } => b'}',
            };
            if byte == closes {
                self.advance(1);
                // The bracket that closes a frame is the frame's own.
                if self.passed() {
                    break;
                }
                frames.pop();
            } else if byte == b',' {
                self.advance(1);
            } else if let Frame::Array { items, .. } = frame {
                // Each value is the array's next item, with a comma before
                // it or none, as the author counts them, and starts here.
                self.trail.push(items.to_string(), self.i);
                *items = items.saturating_add(1);
                return true;
            } else if self.entry() {
                return true;
            }
        }
        false
    }

    /// Past the keys of an entry of an inline table at the cursor, pushed
    /// onto the trail, and its `=`: whether the reader reads on, to the
    /// entry's value or to the byte asked about where it is among them.
    /// False where what follows is the table's.
    fn entry(&mut self) -> bool {
        let steps = self.keys();
        let depth = self.trail.len();
        let held = through(&steps, self.at);
        let none = steps.is_empty();
        for step in steps {
            self.trail.push(step.key, step.start);
        }
        if self.passed() {
            // An entry's steps hold at most as many as the text has bytes.
            self.trail.truncate(depth.saturating_add(held));
            return true;
        }
        if none && self.byte() != Some(b'=') {
            // What no reader takes as a key is the table's: an ASCII byte,
            // as a key starts at any other.
            self.advance(1);
            return false;
        }
        if self.byte() == Some(b'=') {
            self.advance(1);
            self.spaces();
            if self.passed() {
                return true;
            }
        }
        self.byte().is_some_and(starts_value)
    }
}

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts
/// a refused file into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];

#[cfg(test)]
mod tests;
