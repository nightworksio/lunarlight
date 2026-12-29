//! A TOML file's structure: its tables, keys and values, each with where
//! it is written, read so that a value can be written over, a key added
//! and one taken out with every other byte as it was.
//!
//! The structure is read as TOML 1.1 has it, and so is what decides where
//! a value starts and ends: a header's and a key's spelling, the strings
//! and their escapes, the arrays and the inline tables, a comment and a
//! line end. A table or a key defined twice is refused as a TOML reader
//! refuses it, which is also what tells which of them an edit would
//! change. How a number or a date is spelt is not read: no edit here
//! changes it, and the program that reads the file refuses it there.
//!
//! Every loop takes another turn only where the one before read a byte,
//! so one whose reading goes wrong ends at once rather than turning on the
//! same byte for ever; arrays and inline tables nested in one another are
//! read on a stack of their own, at most [`MOST_DEPTH`] deep.

use std::collections::BTreeMap;
use std::ops::{Deref, DerefMut, Range};

use super::value::{bare_key, control};
use super::{Cursor, Kind, Reason};

mod scalar;
mod walk;

pub use scalar::bare;
use scalar::scalar;

/// How deep arrays and inline tables may be nested in one another before
/// the file is refused: as deep as `toml_edit` reads them. A value is held
/// as deep as it is nested, so the bound is what keeps a file of nothing
/// but brackets from taking the stack a value is read back and dropped on.
pub const MOST_DEPTH: usize = 80;

/// How a table comes to be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum How {
    /// The file's own table.
    Root,
    /// One a header names, `[a.b]`.
    Header,
    /// One only named on the way to a header's, `a` of `[a.b]`, which a
    /// header of its own may still define.
    Implicit,
    /// One a dotted key makes, `a` of `a.b = 1`, in a section or an
    /// inline table.
    Dotted,
    /// An item of an array of tables, `[[a]]`.
    Item,
    /// An inline table, `{ a = 1 }`.
    Inline,
}

/// What a string or a bare value is written as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Scalar {
    Basic,
    MultiBasic,
    Literal,
    MultiLiteral,
    Bare,
}

/// A table, with the keys it holds and where a line written into it goes.
#[derive(Clone)]
pub(super) struct Table {
    pub(super) how: How,
    /// The node under each key.
    pub(super) keys: BTreeMap<String, usize>,
    /// For a header's table and an item, where its header's line starts:
    /// its section runs from there to `last`.
    pub(super) header: Option<usize>,
    /// Where a line written into it goes: after the last line that writes
    /// in it, or after its header's line, or after a byte order mark.
    pub(super) last: usize,
    /// The setting written on that last line, whose indentation a line
    /// added takes.
    pub(super) last_entry: Option<usize>,
    /// For a dotted table, the table whose section or braces write it.
    pub(super) owner: usize,
}

/// What a node is.
#[derive(Clone)]
pub(super) enum Shape {
    Table(Table),
    /// An array of tables, each item a table of its own.
    Tables(Vec<usize>),
    /// An array, each item a value of its own.
    Array(Vec<usize>),
    Scalar(Scalar),
}

impl Shape {
    /// The table it is, where it is one.
    const fn table(&self) -> Option<&Table> {
        match self {
            Self::Table(table) => Some(table),
            _ => None,
        }
    }

    /// The table it is, to change, where it is one.
    const fn table_mut(&mut self) -> Option<&mut Table> {
        match self {
            Self::Table(table) => Some(table),
            _ => None,
        }
    }
}

/// A table, an array of tables, or a value, and where it is written.
#[derive(Clone)]
pub(super) struct Node {
    pub(super) parent: Option<usize>,
    /// Its key in its parent, or its index as an item.
    pub(super) key: String,
    pub(super) shape: Shape,
    /// The first byte that names it: its key's, in a header, a dotted key
    /// or an inline table, or an item's own.
    pub(super) at: usize,
    /// Where its value is written; empty for a table no value writes.
    pub(super) value: Range<usize>,
    /// For a value set on a line of its own, `key = value`: its lines, from
    /// the first's start to the last's end, its line end among them.
    pub(super) line: Option<Range<usize>>,
    /// For an item of an array or an entry of an inline table: the array
    /// or the table, and which of its members it is.
    pub(super) member: Option<(usize, usize)>,
    /// For an array or an inline table: each of its members, from an
    /// item's first byte, or an entry's first key's, to its value's end.
    pub(super) members: Vec<Range<usize>>,
    /// Every key that names it, in a header or a dotted key, in the order
    /// the file writes them: a key renamed is written again at each.
    pub(super) names: Vec<Range<usize>>,
}

/// A TOML file's structure, read.
#[derive(Clone)]
pub(super) struct Document {
    /// Every table and value, the file's own table first and each other
    /// in the order the file names it.
    pub(super) nodes: Vec<Node>,
    /// The tables a header opens, in the order the headers are written.
    pub(super) sections: Vec<usize>,
    /// Where the file starts after a byte order mark.
    pub(super) start: usize,
}

/// Why and where the file is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Refusal {
    pub(super) kind: Kind,
    pub(super) at: usize,
}

/// What a path names in a document.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Walk {
    /// A node.
    Found(usize),
    /// A key the table `table` does not hold, the `depth`th step.
    Missing { table: usize, depth: usize },
    /// A value or an array the path steps into by a step that names
    /// nothing in it: a step of another kind than it holds, a key into a
    /// value or an array, where `mismatch`, and otherwise an index past
    /// its end.
    Blocked { node: usize, mismatch: bool },
}

impl Walk {
    /// The node it found, where it found one.
    pub(super) const fn found(&self) -> Option<usize> {
        match self {
            Self::Found(node) => Some(*node),
            _ => None,
        }
    }
}

/// The structure of the TOML `text`.
pub(super) fn read(text: &str) -> Result<Document, Refusal> {
    let mut reader = Reader {
        cursor: Cursor::new(text),
        nodes: Vec::new(),
        sections: Vec::new(),
    };
    let start = reader.document()?;
    Ok(Document {
        nodes: reader.nodes,
        sections: reader.sections,
        start,
    })
}

const fn refused<T>(at: usize) -> Result<T, Refusal> {
    Err(Refusal {
        kind: Kind::Refused(Reason::Refused),
        at,
    })
}

/// The refusal of an array or an inline table that opens at `at`, one
/// level past [`MOST_DEPTH`].
const fn too_deep<T>(at: usize) -> Result<T, Refusal> {
    Err(Refusal {
        kind: Kind::TooDeep { limit: MOST_DEPTH },
        at,
    })
}

const fn twice<T>(at: usize) -> Result<T, Refusal> {
    Err(Refusal {
        kind: Kind::Refused(Reason::DuplicateKey),
        at,
    })
}

/// A dotted key: the keys of the tables it passes through, and its last.
struct Dotted {
    path: Vec<Step>,
    last: Step,
}

/// A key of a dotted key, and the byte it starts at.
struct Step {
    key: String,
    start: usize,
    end: usize,
}

/// An array or an inline table a value is read in, the byte its bracket
/// is at, and whether a value was read last, which a `,` or the closing
/// bracket follows.
#[derive(Clone, Copy)]
struct Frame {
    node: usize,
    start: usize,
    after: bool,
}

struct Reader<'t> {
    /// Where it is in the file's text.
    cursor: Cursor<'t>,
    nodes: Vec<Node>,
    sections: Vec<usize>,
}

impl<'t> Deref for Reader<'t> {
    type Target = Cursor<'t>;

    fn deref(&self) -> &Cursor<'t> {
        &self.cursor
    }
}

impl DerefMut for Reader<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.cursor
    }
}

impl<'t> Reader<'t> {
    fn slice(&self, range: Range<usize>) -> &'t str {
        self.text.get(range).unwrap_or_default()
    }

    fn shape(&self, node: usize) -> Option<&Shape> {
        self.nodes.get(node).map(|held| &held.shape)
    }

    fn table_mut(&mut self, node: usize) -> Option<&mut Table> {
        self.nodes
            .get_mut(node)
            .and_then(|held| held.shape.table_mut())
    }

    /// The node `node` comes to be `shape`, once its value shows which.
    fn reshape(&mut self, node: usize, shape: Shape) {
        if let Some(held) = self.nodes.get_mut(node) {
            held.shape = shape;
        }
    }

    /// The file, line by line; where it starts after a byte order mark.
    fn document(&mut self) -> Result<usize, Refusal> {
        if self.text.starts_with('\u{feff}') {
            self.advance('\u{feff}'.len_utf8());
        }
        let start = self.i;
        self.nodes.push(Node {
            parent: None,
            key: String::new(),
            shape: Shape::Table(Table {
                how: How::Root,
                keys: BTreeMap::new(),
                header: None,
                last: start,
                last_entry: None,
                owner: 0,
            }),
            at: start,
            value: start..start,
            line: None,
            member: None,
            members: Vec::new(),
            names: Vec::new(),
        });
        // The table the lines are written into: the file's own, until a
        // header opens another.
        let mut table = 0;
        let mut from = None;
        while from != Some(self.i) {
            from = Some(self.i);
            let line = self.i;
            self.spaces();
            match self.byte() {
                Some(b'[') => table = self.header(line)?,
                Some(b'#' | b'\r' | b'\n') => {
                    self.end()?;
                }
                Some(_) => self.entry(table, line)?,
                None => break,
            }
        }
        Ok(start)
    }

    /// Past what may end a line, a comment among it, and the line end:
    /// where the next line starts, or the end of the text.
    fn end(&mut self) -> Result<usize, Refusal> {
        self.spaces();
        if self.byte() == Some(b'#') {
            self.comment()?;
        }
        match self.byte() {
            None => Ok(self.i),
            Some(b'\n') => {
                self.advance(1);
                Ok(self.i)
            }
            Some(b'\r') if self.byte_at(1) == Some(b'\n') => {
                self.advance(2);
                Ok(self.i)
            }
            Some(_) => refused(self.i),
        }
    }

    /// Past a comment, up to its line end: one that holds a control
    /// character but the tab is refused, a `\r` among them unless a `\n`
    /// follows it.
    fn comment(&mut self) -> Result<(), Refusal> {
        self.advance(1);
        let length = self.run(|byte| byte != b'\n');
        let ends = self.byte_at(length) == Some(b'\n');
        let body = self
            .text
            .as_bytes()
            .get(self.i..self.i.saturating_add(length))
            .unwrap_or_default();
        let held = match body.split_last() {
            Some((b'\r', before)) if ends => before,
            _ => body,
        };
        if let Some(at) = held.iter().position(|&byte| control(byte)) {
            return refused(self.i.saturating_add(at));
        }
        self.advance(length);
        Ok(())
    }

    /// Past a header's line, `[a.b]` or `[[a.b]]` and what may end it,
    /// which starts at `line`: the table it opens.
    fn header(&mut self, line: usize) -> Result<usize, Refusal> {
        let array = self.byte_at(1) == Some(b'[');
        let brackets = if array { 2 } else { 1 };
        self.advance(brackets);
        let dotted = self.keys()?;
        for _ in 0..brackets {
            if self.byte() != Some(b']') {
                return refused(self.i);
            }
            self.advance(1);
        }
        let end = self.end()?;
        let opened = self.open(&dotted, array)?;
        if let Some(table) = self.table_mut(opened) {
            table.header = Some(line);
            table.last = end;
        }
        self.sections.push(opened);
        Ok(opened)
    }

    /// The keys of a dotted key at the cursor, each with the byte it
    /// starts at, the cursor left past the spaces after them.
    fn keys(&mut self) -> Result<Dotted, Refusal> {
        let mut path = Vec::new();
        let mut from = None;
        while from != Some(self.i) {
            from = Some(self.i);
            self.spaces();
            let start = self.i;
            let key = match self.byte() {
                Some(b'"') => {
                    let between = self.basic()?;
                    super::unescaped(self.slice(between))
                }
                Some(b'\'') => {
                    let between = self.literal()?;
                    self.slice(between).to_owned()
                }
                Some(byte) if bare_key(byte) => {
                    self.pass(bare_key);
                    self.slice(start..self.i).to_owned()
                }
                _ => break,
            };
            let last = Step {
                key,
                start,
                end: self.i,
            };
            self.spaces();
            if self.byte() != Some(b'.') {
                return Ok(Dotted { path, last });
            }
            path.push(last);
            self.advance(1);
        }
        refused(self.i)
    }

    /// The node `key` names in the table `table`.
    fn child(&self, table: usize, key: &str) -> Option<usize> {
        let held = self.nodes.get(table)?.shape.table()?;
        held.keys.get(key).copied()
    }

    /// How the node `node` came to be, where it is a table.
    fn how(&self, node: usize) -> Option<How> {
        self.nodes.get(node)?.shape.table().map(|table| table.how)
    }

    /// A node of `shape` under `key` of the table `parent`, named at `at`.
    fn add(&mut self, parent: usize, key: &str, at: usize, shape: Shape) -> usize {
        let node = self.nodes.len();
        self.nodes.push(Node {
            parent: Some(parent),
            key: key.to_owned(),
            shape,
            at,
            value: at..at,
            line: None,
            member: None,
            members: Vec::new(),
            names: Vec::new(),
        });
        // An item's parent is its array of tables, which keeps it by its
        // place and holds no key.
        if let Some(table) = self.table_mut(parent) {
            table.keys.insert(key.to_owned(), node);
        }
        node
    }

    /// A table that comes to be `how`, which `owner` writes where it is
    /// dotted.
    const fn table(how: How, owner: usize) -> Shape {
        Shape::Table(Table {
            how,
            keys: BTreeMap::new(),
            header: None,
            last: 0,
            last_entry: None,
            owner,
        })
    }

    /// Another item of the array of tables `tables`, which holds `index`
    /// items, named at `at`.
    fn item(&mut self, tables: usize, index: usize, at: usize) -> usize {
        let item = self.add(tables, &index.to_string(), at, Self::table(How::Item, 0));
        if let Some(Shape::Tables(items)) = self.nodes.get_mut(tables).map(|held| &mut held.shape) {
            items.push(item);
        }
        item
    }

    /// The table a header of `steps` opens, `array` where it is `[[…]]`:
    /// each step but the last a table it passes through, made where it is
    /// not yet, and an array of tables's last item; the last a table no
    /// header defined yet, or an array of tables another item is added to.
    fn open(&mut self, dotted: &Dotted, array: bool) -> Result<usize, Refusal> {
        let Dotted { path, last } = dotted;
        let mut at = 0;
        for step in path {
            let named = match self.child(at, &step.key) {
                None => self.add(at, &step.key, step.start, Self::table(How::Implicit, 0)),
                Some(child) => child,
            };
            self.named(named, step);
            at = match self.shape(named) {
                Some(Shape::Table(table)) if table.how != How::Inline => named,
                Some(Shape::Tables(items)) => items.last().copied().unwrap_or(named),
                _ => return twice(step.start),
            };
        }
        let child = self.child(at, &last.key);
        // The number of items `child` holds, where it is an array of tables.
        let items = child.and_then(|child| match self.shape(child) {
            Some(Shape::Tables(items)) => Some(items.len()),
            _ => None,
        });
        let (named, opened) = match (child, array, items) {
            (None, false, _) => {
                let table = self.add(at, &last.key, last.start, Self::table(How::Header, 0));
                (table, table)
            }
            (None, true, _) => {
                let tables = self.add(at, &last.key, last.start, Shape::Tables(Vec::new()));
                (tables, self.item(tables, 0, last.start))
            }
            (Some(child), false, _) if self.how(child) == Some(How::Implicit) => {
                if let Some(table) = self.table_mut(child) {
                    table.how = How::Header;
                }
                (child, child)
            }
            (Some(child), true, Some(index)) => (child, self.item(child, index, last.start)),
            _ => return twice(last.start),
        };
        self.named(named, last);
        Ok(opened)
    }

    /// Notes that the key `step` names the node `node`.
    fn named(&mut self, node: usize, step: &Step) {
        if let Some(held) = self.nodes.get_mut(node) {
            held.names.push(step.start..step.end);
        }
    }

    /// Past a setting's line, `key = value` and what may end it, which
    /// starts at `line` in the section of `table`.
    fn entry(&mut self, table: usize, line: usize) -> Result<(), Refusal> {
        let dotted = self.keys()?;
        if self.byte() != Some(b'=') {
            return refused(self.i);
        }
        self.advance(1);
        self.spaces();
        let leaf = self.place(table, &dotted)?;
        self.value(leaf)?;
        let end = self.end()?;
        let mut at = self.nodes.get_mut(leaf).and_then(|held| {
            held.line = Some(line..end);
            held.parent
        });
        // Every table the line writes in, the dotted ones on its way and
        // the section's own, ends at it.
        while let Some(node) = at {
            if let Some(held) = self.table_mut(node) {
                held.last = end;
                held.last_entry = Some(leaf);
            }
            at = self
                .nodes
                .get(node)
                .and_then(|held| held.parent)
                .filter(|_| node != table);
        }
        Ok(())
    }

    /// The node a dotted key of `steps` sets in `container`, a section's
    /// table or an inline table: each step but the last a table a dotted
    /// key made, and the last a key no table holds yet.
    fn place(&mut self, container: usize, dotted: &Dotted) -> Result<usize, Refusal> {
        let Dotted { path, last } = dotted;
        let mut at = container;
        for step in path {
            at = match (
                self.child(at, &step.key),
                self.child(at, &step.key).and_then(|child| self.how(child)),
            ) {
                (None, _) => self.add(
                    at,
                    &step.key,
                    step.start,
                    Self::table(How::Dotted, container),
                ),
                (Some(child), Some(How::Dotted)) => child,
                // A table only named on the way to a header's is defined by
                // the dotted key, as a TOML reader takes it, and no header
                // defines it after.
                (Some(child), Some(How::Implicit)) => {
                    if let Some(table) = self.table_mut(child) {
                        table.how = How::Dotted;
                        table.owner = container;
                    }
                    child
                }
                _ => return twice(step.start),
            };
            self.named(at, step);
        }
        if self.child(at, &last.key).is_some() {
            return twice(last.start);
        }
        let leaf = self.add(at, &last.key, last.start, Shape::Scalar(Scalar::Bare));
        self.named(leaf, last);
        Ok(leaf)
    }

    /// Past the value at the cursor, read into `node`, with the arrays and
    /// the inline tables within it.
    fn value(&mut self, node: usize) -> Result<(), Refusal> {
        let mut frames: Vec<Frame> = Vec::new();
        let mut into = node;
        let mut from = None;
        while from != Some(self.i) {
            from = Some(self.i);
            let start = self.i;
            if let Some(bracket @ (b'[' | b'{')) = self.byte() {
                if frames.len() >= MOST_DEPTH {
                    break;
                }
                self.advance(1);
                let shape = if bracket == b'[' {
                    Shape::Array(Vec::new())
                } else {
                    Self::table(How::Inline, 0)
                };
                self.reshape(into, shape);
                frames.push(Frame {
                    node: into,
                    start,
                    after: false,
                });
            } else {
                let kind = self.scalar()?;
                self.reshape(into, Shape::Scalar(kind));
                self.done(into, start);
                if let Some(frame) = frames.last_mut() {
                    frame.after = true;
                }
            }
            match self.next(&mut frames)? {
                Some(member) => into = member,
                None => return Ok(()),
            }
        }
        // Every other step moves the cursor on, so the loop ends only at a
        // bracket or a brace that would open a frame past the depth, where
        // the cursor stands.
        too_deep(self.i)
    }

    /// The value `node`, read from `start` to the cursor: its member's end
    /// where it is one.
    fn done(&mut self, node: usize, start: usize) {
        let end = self.i;
        let member = self.nodes.get_mut(node).and_then(|held| {
            held.value = start..end;
            held.member
        });
        if let Some((container, index)) = member
            && let Some(member) = self
                .nodes
                .get_mut(container)
                .and_then(|held| held.members.get_mut(index))
        {
            member.end = end;
        }
    }

    /// Past what follows a value in the innermost of `frames`, the
    /// brackets that close frames on the way among it, up to the next
    /// value: the node it is read into, or none where the last frame
    /// closes.
    fn next(&mut self, frames: &mut Vec<Frame>) -> Result<Option<usize>, Refusal> {
        let mut from = None;
        while from != Some(self.i) {
            from = Some(self.i);
            let Some(&Frame { node, start, after }) = frames.last() else {
                return Ok(None);
            };
            self.blank()?;
            let array = matches!(self.shape(node), Some(Shape::Array(_)));
            let closes = if array { b']' } else { b'}' };
            match self.byte() {
                Some(byte) if byte == closes => {
                    self.advance(1);
                    self.done(node, start);
                    frames.pop();
                    if let Some(frame) = frames.last_mut() {
                        frame.after = true;
                    }
                }
                Some(b',') if after => {
                    self.advance(1);
                    if let Some(frame) = frames.last_mut() {
                        frame.after = false;
                    }
                }
                Some(_) if !after => return self.member(node, array).map(Some),
                _ => break,
            }
        }
        refused(self.i)
    }

    /// Past the white space, the line ends and the comments between the
    /// members of an array or an inline table.
    fn blank(&mut self) -> Result<(), Refusal> {
        let mut from = None;
        while from != Some(self.i) {
            from = Some(self.i);
            self.spaces();
            match self.byte() {
                Some(b'#') => self.comment()?,
                Some(b'\n') => self.advance(1),
                Some(b'\r') if self.byte_at(1) == Some(b'\n') => self.advance(2),
                _ => {}
            }
        }
        Ok(())
    }

    /// The next member of `container`, an array's item or an inline
    /// table's entry, whose value starts at the cursor once its keys and
    /// its `=` are passed.
    fn member(&mut self, container: usize, array: bool) -> Result<usize, Refusal> {
        let start = self.i;
        let index = self
            .nodes
            .get(container)
            .map_or(0, |held| held.members.len());
        let node = if array {
            let item = self.add(
                container,
                &index.to_string(),
                start,
                Shape::Scalar(Scalar::Bare),
            );
            if let Some(Shape::Array(items)) =
                self.nodes.get_mut(container).map(|held| &mut held.shape)
            {
                items.push(item);
            }
            item
        } else {
            let dotted = self.keys()?;
            if self.byte() != Some(b'=') {
                return refused(self.i);
            }
            self.advance(1);
            self.spaces();
            self.place(container, &dotted)?
        };
        if let Some(held) = self.nodes.get_mut(container) {
            held.members.push(start..start);
        }
        if let Some(held) = self.nodes.get_mut(node) {
            held.member = Some((container, index));
        }
        Ok(node)
    }
}

#[cfg(test)]
mod tests;
