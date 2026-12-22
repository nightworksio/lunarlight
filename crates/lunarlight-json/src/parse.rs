//! Reading a text into a [`Document`].
//!
//! The reader keeps its own list of the arrays and objects that are open,
//! rather than making a call for each, so a text that nests deep is refused
//! at the depth the caller sets and never overflows the stack. Each step
//! reads at least one byte or moves to a state that does, so the time is
//! linear in the text.

use std::collections::BTreeMap;

use crate::document::{Document, KeySlot, Slot, Value, What};
use crate::scan::{self, Said, Wrong};
use crate::style::{Marks, Shown, Style};
use crate::{Error, Kind, LineEnd, Options};

/// Reads `text` as one JSON value, as RFC 8259 defines it, into a tree that
/// knows where each value and key is written, or says why not.
///
/// A byte order mark at the start is passed over, and stays in the text
/// before the value. A key that a member before it in its object has is
/// kept, and [`Document::duplicates`] lists it.
///
/// # Errors
///
/// [`Kind::TooLarge`] for a text longer than the limits allow, before
/// anything is read, and [`Kind::TooDeep`] at the first array or object
/// that nests deeper than they allow. [`Kind::End`], [`Kind::Unexpected`],
/// [`Kind::Number`], [`Kind::Escape`], [`Kind::Surrogate`],
/// [`Kind::Control`] and [`Kind::Trailing`] for a text that is not JSON.
pub fn parse<'t>(text: &'t str, options: &Options) -> Result<Document<'t>, Error> {
    let limits = options.limits;
    if text.len() > limits.most_bytes() {
        let kind = Kind::TooLarge {
            limit: limits.most_bytes(),
        };
        return Err(Error::new(kind, text, limits.most_bytes()));
    }
    let mut reader = Reader {
        text,
        bytes: text.as_bytes(),
        at: 0,
        start: 0,
        depth: limits.most_depth(),
        nodes: Vec::new(),
        children: Vec::new(),
        strings: Vec::new(),
        duplicates: Vec::new(),
        marks: Marks::default(),
    };
    reader
        .read()
        .map_err(|(kind, at)| Error::new(kind, text, at))?;
    reader.duplicates.sort_unstable_by_key(|(_, later)| *later);
    let shown = shown(text, &reader.nodes, &reader.children);
    let style = Style::of(shown, &reader.marks, options);
    Ok(Document {
        text,
        nodes: reader.nodes,
        children: reader.children,
        strings: reader.strings,
        duplicates: reader.duplicates,
        style,
        limits,
    })
}

/// What `text`, read into `nodes`, shows of the space between its values.
fn shown<'t>(text: &'t str, nodes: &[Slot], children: &[usize]) -> Shown<'t> {
    let end = if text.contains("\r\n") {
        Some(LineEnd::CrLf)
    } else {
        text.contains('\n').then_some(LineEnd::Lf)
    };
    let first = nodes
        .first()
        .and_then(|root| match &root.what {
            What::Object(range) | What::Array(range) => children.get(range.start),
            _ => None,
        })
        .and_then(|first| nodes.get(*first));
    Shown {
        end,
        space: first.and_then(|first| text.get(first.gap..first.start())),
        colon: nodes.iter().find_map(|node| {
            let key = node.key.as_ref()?;
            text.get(key.span.end..node.span.start)
        }),
        comma: nodes.iter().find_map(|node| {
            let space = text.get(node.gap..node.start())?;
            (node.index > 0 && !space.contains('\n')).then_some(space)
        }),
    }
}

/// Reads `text` as [`parse`] reads it, and refuses it where an object has
/// a key more than once.
///
/// Of two members with one key, some readers take the first and others the
/// last, so a stranger's text that has one says two things, and whoever
/// reads it after this reader may be told the other. A caller that reads a
/// delivery, an answer or a key set it did not write reads it here, within
/// the size and the depth of its own limits, in one call.
///
/// # Errors
///
/// As [`parse`], and [`Kind::Repeated`] at the later key of the first key
/// an object has twice, in the order they are written.
pub fn parse_unique<'t>(text: &'t str, options: &Options) -> Result<Document<'t>, Error> {
    let document = parse(text, options)?;
    if let Some((_, later)) = document.duplicates().next() {
        let at = later
            .key()
            .map_or(later.span().start, |key| key.span().start);
        return Err(Error::new(Kind::Repeated, text, at));
    }
    Ok(document)
}

/// Reads `bytes` as one JSON object, as [`parse_unique`] reads a text: its
/// bytes as UTF-8, each key once and an object at the root, in one call.
///
/// What a stranger sends, an answer, a delivery or a record, is read for
/// its members by name, so this is the one step every reader of one takes,
/// within the size and the depth of its own limits. A value that is no
/// object names no member, and a key written twice names two.
///
/// # Errors
///
/// [`Kind::TooLarge`] for more bytes than the limits allow, before any is
/// read, as [`parse`] refuses a text; [`Kind::Unexpected`] at the first
/// byte that is no part of a UTF-8 character, as JSON is written in UTF-8;
/// as [`parse_unique`] for the text; and [`Kind::NotAnObject`] at the
/// value, where it is no object.
pub fn parse_object<'b>(bytes: &'b [u8], options: &Options) -> Result<Document<'b>, Error> {
    let most = options.limits.most_bytes();
    if bytes.len() > most {
        return Err(Error::in_bytes(Kind::TooLarge { limit: most }, bytes, most));
    }
    let text = std::str::from_utf8(bytes)
        .map_err(|wrong| Error::in_bytes(Kind::Unexpected, bytes, wrong.valid_up_to()))?;
    let document = parse_unique(text, options)?;
    let root = document.root();
    if !matches!(root.value(), Value::Object(_)) {
        return Err(Error::new(Kind::NotAnObject, text, root.span().start));
    }
    Ok(document)
}

/// What the reader looks for next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Want {
    /// A value.
    Value,
    /// A member's key.
    Key,
    /// The colon after a key.
    Colon,
    /// What follows an opening bracket: its closing one, or the first
    /// member or element.
    Open,
    /// What follows a value: a comma or a closing bracket, or, after the
    /// document's own value, the end of the text.
    Next,
}

/// An array or object that is open.
struct Frame {
    /// Its place in the list of values.
    node: usize,
    /// `}` for an object, `]` for an array.
    close: u8,
    /// Where its children start in the list of those of every open one.
    from: usize,
    /// The key of the member whose value is read next.
    key: Option<KeySlot>,
    /// Where the space before its next child begins.
    gap: usize,
}

struct Reader<'t> {
    text: &'t str,
    bytes: &'t [u8],
    at: usize,
    /// Where the document's own value's space begins, after a byte order
    /// mark.
    start: usize,
    /// The most arrays and objects open at once.
    depth: usize,
    nodes: Vec<Slot>,
    children: Vec<usize>,
    strings: Vec<Said<'t>>,
    duplicates: Vec<(usize, usize)>,
    marks: Marks,
}

impl Reader<'_> {
    fn read(&mut self) -> Result<(), Wrong> {
        if self.text.starts_with('\u{feff}') {
            self.at = '\u{feff}'.len_utf8();
            self.start = self.at;
        }
        let mut open: Vec<Frame> = Vec::new();
        // The children of every open array and object, the innermost last.
        let mut pending: Vec<usize> = Vec::new();
        let mut want = Want::Value;
        loop {
            self.space();
            let byte = self.bytes.get(self.at).copied();
            want = match want {
                Want::Value => self.value(byte, &mut open, &mut pending)?,
                Want::Key => {
                    if byte != Some(b'"') {
                        return Err(self.unexpected());
                    }
                    let start = self.at;
                    let name = self.string()?;
                    if let Some(frame) = open.last_mut() {
                        frame.key = Some(KeySlot {
                            span: start..self.at,
                            name,
                        });
                    }
                    Want::Colon
                }
                Want::Colon => {
                    if byte != Some(b':') {
                        return Err(self.unexpected());
                    }
                    self.at = self.at.saturating_add(1);
                    Want::Value
                }
                Want::Open | Want::Next => {
                    if let Some(frame) = open.pop_if(|frame| byte == Some(frame.close)) {
                        self.close(&frame, &mut pending);
                        Want::Next
                    } else if let Some(frame) = open.last_mut() {
                        self.member(byte, want, frame)?
                    } else if byte.is_some() {
                        return Err((Kind::Trailing, self.at));
                    } else {
                        return Ok(());
                    }
                }
            };
        }
    }

    /// Reads what comes before a member of the open `frame` that is not
    /// closed at `byte`: after a value, the comma that separates it from the
    /// next, and says what the member starts with, a key in an object and a
    /// value in an array.
    fn member(&mut self, byte: Option<u8>, want: Want, frame: &mut Frame) -> Result<Want, Wrong> {
        if want == Want::Next {
            if byte != Some(b',') {
                return Err(self.unexpected());
            }
            self.at = self.at.saturating_add(1);
            frame.gap = self.at;
        }
        Ok(if frame.close == b'}' {
            Want::Key
        } else {
            Want::Value
        })
    }

    /// Reads the value that starts with `byte`, or opens it where it is an
    /// array or object, and says what to look for next.
    fn value(
        &mut self,
        byte: Option<u8>,
        open: &mut Vec<Frame>,
        pending: &mut Vec<usize>,
    ) -> Result<Want, Wrong> {
        let start = self.at;
        let what = match byte {
            Some(bracket @ (b'{' | b'[')) => {
                if open.len() >= self.depth {
                    return Err((Kind::TooDeep { limit: self.depth }, start));
                }
                let node = self.add(start..start, What::Null, open, pending);
                self.at = self.at.saturating_add(1);
                open.push(Frame {
                    node,
                    close: if bracket == b'{' { b'}' } else { b']' },
                    from: pending.len(),
                    key: None,
                    gap: self.at,
                });
                return Ok(Want::Open);
            }
            Some(b'"') => What::String(self.string()?),
            Some(b'-' | b'0'..=b'9') => {
                self.at = scan::number(self.bytes, start).ok_or((Kind::Number, start))?;
                What::Number
            }
            Some(b't') => self.word("true", What::Bool(true))?,
            Some(b'f') => self.word("false", What::Bool(false))?,
            Some(b'n') => self.word("null", What::Null)?,
            _ => return Err(self.unexpected()),
        };
        self.add(start..self.at, what, open, pending);
        Ok(Want::Next)
    }

    /// Reads `word`, which is what `what` is written as.
    fn word(&mut self, word: &str, what: What) -> Result<What, Wrong> {
        let end = self.at.saturating_add(word.len());
        if self.bytes.get(self.at..end) != Some(word.as_bytes()) {
            return Err((Kind::Unexpected, self.at));
        }
        self.at = end;
        Ok(what)
    }

    /// Reads the string that starts here, and says where what it says is
    /// in the list of strings.
    fn string(&mut self) -> Result<usize, Wrong> {
        let (end, said) = scan::string(self.text, self.at, &mut self.marks)?;
        self.at = end;
        self.strings.push(said);
        Ok(self.strings.len().saturating_sub(1))
    }

    /// Adds a value of `span` to the list, as the next child of the
    /// innermost open array or object, and says where it is in the list.
    fn add(
        &mut self,
        span: std::ops::Range<usize>,
        what: What,
        open: &mut [Frame],
        pending: &mut Vec<usize>,
    ) -> usize {
        let node = self.nodes.len();
        let (parent, index, key, gap) = match open.last_mut() {
            Some(frame) => {
                let index = pending.len().saturating_sub(frame.from);
                pending.push(node);
                (Some(frame.node), index, frame.key.take(), frame.gap)
            }
            None => (None, 0, None, self.start),
        };
        self.nodes.push(Slot {
            span,
            parent,
            index,
            key,
            gap,
            shadowed: false,
            what,
        });
        node
    }

    /// Closes `frame` at its closing bracket, here, with the children it
    /// has, and finds the keys an object repeats.
    fn close(&mut self, frame: &Frame, pending: &mut Vec<usize>) {
        let first = self.children.len();
        self.children
            .extend_from_slice(pending.get(frame.from..).unwrap_or_default());
        pending.truncate(frame.from);
        let range = first..self.children.len();
        self.at = self.at.saturating_add(1);
        let object = frame.close == b'}';
        let what = if object {
            What::Object(range.clone())
        } else {
            What::Array(range.clone())
        };
        if let Some(slot) = self.nodes.get_mut(frame.node) {
            slot.span.end = self.at;
            slot.what = what;
        }
        if object {
            self.repeated(range);
        }
    }

    /// Notes each member among `range` of the children whose key one before
    /// it has, with the nearest such one, which it shadows.
    fn repeated(&mut self, range: std::ops::Range<usize>) {
        let mut seen: BTreeMap<&str, usize> = BTreeMap::new();
        let mut found = Vec::new();
        // Every child of an object is a member, which has a key.
        let children = self.children.get(range).unwrap_or_default();
        let named = children.iter().filter_map(|&child| {
            let key = self.nodes.get(child)?.key.as_ref()?;
            Some((self.strings.get(key.name)?, child))
        });
        for (name, child) in named {
            if let Some(earlier) = seen.insert(name, child) {
                found.push((earlier, child));
            }
        }
        for (earlier, later) in found {
            if let Some(slot) = self.nodes.get_mut(earlier) {
                slot.shadowed = true;
            }
            self.duplicates.push((earlier, later));
        }
    }

    /// Passes over the space JSON allows between tokens.
    fn space(&mut self) {
        while matches!(self.bytes.get(self.at), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.at = self.at.saturating_add(1);
        }
    }

    /// What is wrong with the byte here, which is not the one JSON wants.
    fn unexpected(&self) -> Wrong {
        if self.at < self.bytes.len() {
            (Kind::Unexpected, self.at)
        } else {
            (Kind::End, self.at)
        }
    }
}

#[cfg(test)]
mod tests;
