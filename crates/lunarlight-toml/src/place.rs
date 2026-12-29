//! The place of a setting in a TOML file some reader refused: the key
//! path of the setting at a byte, for
//! [`Error::refused`](crate::Error::refused), and the byte a key path is
//! written at, for [`Error::setting`](crate::Error::setting).
//!
//! The file is read with the crate's one lexer, in its lenient mode, as a
//! TOML reader's lexer reads it: what the document's reader refuses is
//! read on past, so that a refusal's place is found in the very text that
//! was refused. Of the structure it keeps only what a key path needs: the
//! table each header opens, an array of tables counted item by item, the
//! keys of each line, the items of each array and the entries of each
//! inline table.

use std::collections::BTreeMap;

use crate::lex::{Cursor, Keys, Lenient, Step, starts_value};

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
/// [`Error::refused`](crate::Error::refused) names one.
pub(crate) fn path(text: &str, at: usize) -> Vec<String> {
    let mut scan = Scan::new(text, at, &[]);
    scan.read();
    scan.trail.steps
}

/// The byte of the TOML `text` the key path `sought` is first written at,
/// or that of the deepest of its leading steps the text writes, as
/// [`Error::setting`](crate::Error::setting) places one: the start of the
/// text where it writes none of them. No byte is asked about, so the file
/// is read to its end, which costs no more than reading it once: a place
/// found whole keeps its first byte.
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
        if self.cursor.text.starts_with('\u{feff}') {
            self.cursor.advance('\u{feff}'.len_utf8());
        }
        let mut tables = Tables::default();
        // How many steps of the trail are the table's the last header opened.
        let mut table = 0;
        let mut from = None;
        while from != Some(self.cursor.i) {
            from = Some(self.cursor.i);
            self.blank();
            if self.passed() {
                return;
            }
            let start = self.cursor.i;
            if self.cursor.byte() == Some(b'[') {
                let array = self.cursor.byte_at(1) == Some(b'[');
                self.cursor.advance(if array { 2 } else { 1 });
                let steps = self.keys();
                let lengths = tables.open(&steps, array, &mut self.trail);
                if !self.cursor.line() || self.at < self.cursor.i {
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
            if self.cursor.byte() == Some(b'=') {
                self.cursor.advance(1);
                self.cursor.spaces();
                if self.cursor.byte().is_some_and(starts_value) {
                    self.value();
                }
            }
            // What is left of the line, a comment or what no reader takes, is
            // the setting's, its line end with it, and so is the end of a text
            // whose last line has none: a value that ends leaves the trail
            // its setting's path. Where the value held the byte asked about,
            // that byte is behind the cursor, and reading stops here.
            if !self.cursor.line() || self.at < self.cursor.i {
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

    /// Past the white space, the line ends and the comments at the cursor,
    /// a comment however it is written and a `\r` with no `\n` after it
    /// among them.
    fn blank(&mut self) {
        let Ok(()) = self.cursor.blank(Lenient);
    }

    /// The keys of a dotted key at the cursor, each with the byte it starts
    /// at, as far as the text writes them: none where the cursor is at no
    /// key, and those before a dot no key follows. The cursor is left past
    /// the spaces after them.
    fn keys(&mut self) -> Vec<Step> {
        let Ok(Keys { mut path, last }) = self.cursor.keys(Lenient);
        path.extend(last);
        path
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
        while from != Some(self.cursor.i) {
            from = Some(self.cursor.i);
            match self.cursor.byte() {
                Some(bracket @ (b'[' | b'{')) => {
                    self.cursor.advance(1);
                    let depth = self.trail.len();
                    frames.push(if bracket == b'[' {
                        Frame::Array { depth, items: 0 }
                    } else {
                        Frame::Table { depth }
                    });
                }
                Some(quote @ (b'"' | b'\'')) => {
                    self.cursor.string(quote);
                }
                _ => self.cursor.words(),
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
        while from != Some(self.cursor.i) {
            from = Some(self.cursor.i);
            let Some(frame) = frames.last_mut() else {
                break;
            };
            self.trail.truncate(frame.depth());
            self.blank();
            let Some(byte) = self.cursor.byte().filter(|_| !self.passed()) else {
                break;
            };
            let closes = match frame {
                Frame::Array { .. } => b']',
                Frame::Table { .. } => b'}',
            };
            if byte == closes {
                self.cursor.advance(1);
                // The bracket that closes a frame is the frame's own.
                if self.passed() {
                    break;
                }
                frames.pop();
            } else if byte == b',' {
                self.cursor.advance(1);
            } else if let Frame::Array { items, .. } = frame {
                // Each value is the array's next item, with a comma before
                // it or none, as the author counts them, and starts here.
                self.trail.push(items.to_string(), self.cursor.i);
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
        if none && self.cursor.byte() != Some(b'=') {
            // What no reader takes as a key is the table's: an ASCII byte,
            // as a key starts at any other.
            self.cursor.advance(1);
            return false;
        }
        if self.cursor.byte() == Some(b'=') {
            self.cursor.advance(1);
            self.cursor.spaces();
            if self.passed() {
                return true;
            }
        }
        self.cursor.byte().is_some_and(starts_value)
    }
}
