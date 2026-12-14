//! A TOML file, edited a value at a time with every other byte as it was.

use std::fmt;
use std::ops::Range;

use super::document::{self, Document, How, Refusal, Scalar, Shape, Walk};
use super::value::{Value, dotted};
use crate::lined::{line_end, lines};
use crate::{Error, Kind, Limits};

/// A TOML file: its text, and the tables, keys and values in it, edited
/// one edit after another, each made on the file as the ones before it
/// left it.
///
/// The edits are those of `lunarlight-json`'s session and mean what they
/// mean there: [`set`](Self::set) a value the file has, [`put`](Self::put)
/// one with the keys on the way added, [`insert`](Self::insert) a key a
/// table lacks, or [`insert_at`](Self::insert_at) an index among its
/// members, [`remove`](Self::remove) and [`rename`](Self::rename), and a
/// path that names nothing is refused as there. A refused edit leaves
/// the file as it was.
///
/// A key path names a value as [`Error::path`] holds one: each step a key
/// of a table, the empty key `""` among them, or the index of an item of
/// an array or of an array of tables, from `0`. A value set over one the
/// file has is written in its place, and every other byte stays: its key,
/// the spaces around its `=`, a comment after it, and every other line. A
/// value that already says what the new one says, however it is written,
/// is left as it is.
///
/// A key the file does not have is added where a person would write it:
///
/// - In a table a header opens, or in the file's own table, a line `key =
///   value` after the last line that sets a key of that table, or straight
///   after its header, or at the start of the file, with the indentation
///   of the line before it.
/// - In a table dotted keys make, `a.b = 1`, a line of the dotted key
///   from the same table on, after the last line that sets a key within
///   it.
/// - In an inline table, an entry after its last, `, key = value`, or
///   the only one, `{ key = value }`.
/// - Where tables on the way are missing, or the table is only named on
///   the way to another's header, a header of its own, `[a.b]`, and the
///   key's line under it, after a blank line: at the end of the file for
///   one within the file's own table, and otherwise after the last of the
///   run of sections the table and the tables within it have, so that
///   the header opens a table within the same item of every array of
///   tables on its way.
///
/// A line added takes the line end of the file's first line.
#[derive(Clone)]
pub struct Toml {
    original: String,
    text: String,
    document: Document,
    limits: Limits,
}

impl fmt::Debug for Toml {
    /// How many values it holds, and not what they say.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Toml")
            .field("settings", &self.document.settings(&self.text).count())
            .finish_non_exhaustive()
    }
}

impl PartialEq for Toml {
    fn eq(&self, other: &Self) -> bool {
        self.text == other.text && self.limits == other.limits
    }
}

impl Eq for Toml {}

impl Toml {
    /// The TOML file `text`.
    ///
    /// # Errors
    ///
    /// [`Kind::TooLarge`] and [`Kind::TooManyLines`] for a file past
    /// `limits`. [`Reason::Refused`](super::Reason::Refused) for a file
    /// whose structure a TOML reader refuses: a header, a key, a string, an
    /// array or an inline table that is not written as TOML writes one, a
    /// bare value that is no boolean and starts as no number and no date,
    /// a control character in a string or a comment, or arrays and inline
    /// tables nested more than [`DEPTH`](super::DEPTH) deep.
    /// [`Reason::DuplicateKey`](super::Reason::DuplicateKey) for a key or a
    /// table defined twice, an inline table a key is added to, or a table a
    /// header defines that a dotted key writes in. Either is at the byte
    /// the reader stops at, about the setting there, as [`Error::toml`]
    /// names one.
    pub fn read(text: &str, limits: Limits) -> Result<Self, Error> {
        lines(text, limits)?;
        let document = document::read(text).map_err(|refusal| refused(text, refusal))?;
        Ok(Self {
            original: text.to_owned(),
            text: text.to_owned(),
            document,
            limits,
        })
    }

    /// The file as it is: as it was read, with every change made since.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The file as it was read, before any change.
    #[must_use]
    pub fn original(&self) -> &str {
        &self.original
    }

    /// The value at `path`, where the file holds one this crate reads
    /// there: text, a boolean, an integer within 64 bits, or an array of
    /// them. Nothing for a table, a float, a date or a time, an array that
    /// holds one, and a path that names nothing.
    #[must_use]
    pub fn get<S: AsRef<str>>(&self, path: &[S]) -> Option<Value> {
        let steps = steps(path);
        match self.document.walk(&steps) {
            Walk::Found(node) => self.document.value_of(&self.text, node),
            _ => None,
        }
    }

    /// Every value the file sets that is no table and no item of an array,
    /// in the order the file sets them: its key path, and its value where
    /// it is one [`get`](Self::get) reads.
    pub fn settings(&self) -> impl Iterator<Item = (Vec<String>, Option<Value>)> + '_ {
        self.document.settings(&self.text)
    }

    /// Sets the value at `path`, which the file has, to `value`.
    ///
    /// A value is written in place of the one there, its key, its spacing
    /// and its comment kept. A text written over one in single quotes
    /// stays in them where it holds no `'` and no control character but
    /// the tab; any other text is written in double quotes, with TOML's
    /// escapes. A table, which no value is written over, is taken out as
    /// [`remove`](Self::remove) takes it, and the key added as
    /// [`put`](Self::put) adds it.
    ///
    /// # Errors
    ///
    /// [`Kind::NoPath`] where the file has no value at `path`, and for the
    /// empty path, the file's own table; [`Kind::Mismatch`] where it steps
    /// into a value of another kind, or names an item of an array of
    /// tables, which only a table can be. The bounds of the limits it was
    /// read within over the file it would make.
    pub fn set<S: AsRef<str>>(&mut self, path: &[S], value: &Value) -> Result<(), Error> {
        let steps = steps(path);
        let node = self.found(&steps)?;
        self.written(node, &steps, value)
    }

    /// Sets the value at `path` as [`set`](Self::set) does, and adds the
    /// keys on the way that are missing, where [`Toml`] says.
    ///
    /// # Errors
    ///
    /// As [`set`](Self::set). An index that is missing is
    /// [`Kind::NoPath`]: no item is added to an array.
    pub fn put<S: AsRef<str>>(&mut self, path: &[S], value: &Value) -> Result<(), Error> {
        let steps = steps(path);
        if let Walk::Missing { table, depth } = self.document.walk(&steps) {
            let text = self.added(table, steps.get(depth..).unwrap_or_default(), value);
            return self.made(&text);
        }
        let node = self.found(&steps)?;
        self.written(node, &steps, value)
    }

    /// Adds the key `key` with `value` to the table at `path`, the file's
    /// own table for the empty path, where [`Toml`] says.
    ///
    /// # Errors
    ///
    /// As [`set`](Self::set) where the file has no table at `path`, and
    /// [`Kind::KeyExists`] where that table has `key`.
    pub fn insert<S: AsRef<str>>(
        &mut self,
        path: &[S],
        key: &str,
        value: &Value,
    ) -> Result<(), Error> {
        let mut steps = steps(path);
        let table = if steps.is_empty() {
            0
        } else {
            self.found(&steps)?
        };
        steps.push(key);
        match self.document.table(table).map(|held| held.keys.get(key)) {
            Some(None) => self.put(&steps, value),
            Some(Some(&held)) => Err(self.refusal(Kind::KeyExists, held, &steps)),
            None => Err(self.refusal(Kind::Mismatch, table, &steps)),
        }
    }

    /// Adds the key `key` with `value` to the table at `path`, as
    /// [`insert`](Self::insert) does, at `index` among the table's members
    /// in the order the file names them: `0` for the first, and the number
    /// of members for after the last.
    ///
    /// The key is written where the member at `index` is: a line before
    /// that member's line, with its indentation, or an entry before its
    /// entry in braces. Where that member is a table a header names, the
    /// key goes where [`insert`](Self::insert) puts it, which is before the
    /// header only where the table's own lines come first; a table only
    /// named on the way to a header's is given a header of its own before
    /// that member's.
    ///
    /// # Errors
    ///
    /// As [`insert`](Self::insert), [`Kind::NoPath`] where `index` is past
    /// the last member, and [`Kind::Mismatch`] where TOML has no place for
    /// a key at `index`: a table a header names comes before the table's
    /// own lines, or the key would be written after a member it is to come
    /// before. At the first byte that names the member in the way.
    pub fn insert_at<S: AsRef<str>>(
        &mut self,
        path: &[S],
        index: usize,
        key: &str,
        value: &Value,
    ) -> Result<(), Error> {
        let mut steps = steps(path);
        let table = if steps.is_empty() {
            0
        } else {
            self.found(&steps)?
        };
        let within = steps.clone();
        steps.push(key);
        match self.document.table(table).map(|held| held.keys.get(key)) {
            Some(None) => {}
            Some(Some(&held)) => return Err(self.refusal(Kind::KeyExists, held, &steps)),
            None => return Err(self.refusal(Kind::Mismatch, table, &steps)),
        }
        let members = self.document.members(table);
        let text = match members.get(index) {
            Some(&member) => self.before(table, member, key, value),
            None if index == members.len() => self.added(table, &[key], value),
            None => return Err(self.refusal(Kind::NoPath, table, &steps)),
        };
        let made = Self::read(&text, self.limits)?;
        // Where the key landed is read back: TOML has no place for it at
        // `index` where it is read anywhere else.
        let landed = match made.document.walk(&within) {
            Walk::Found(table) => made.document.members(table).iter().position(|&member| {
                made.document
                    .nodes
                    .get(member)
                    .is_some_and(|held| held.key == key)
            }),
            _ => None,
        };
        if landed != Some(index) {
            let in_way = members
                .get(index)
                .or(members.last())
                .copied()
                .unwrap_or(table);
            return Err(self.refusal(Kind::Mismatch, in_way, &steps));
        }
        self.made(made.text())
    }

    /// The text with `key` set to `value` in the table `table`, written
    /// before its member `member`.
    fn before(&self, table: usize, member: usize, key: &str, value: &Value) -> String {
        let written = value.written(false);
        let at = self.document.nodes.get(member).map_or(0, |held| held.at);
        let headed = match self.document.nodes.get(member).map(|held| &held.shape) {
            Some(Shape::Tables(_)) => true,
            Some(Shape::Table(held)) => matches!(held.how, How::Header | How::Implicit),
            _ => false,
        };
        let Some(held) = self.document.table(table) else {
            return self.text.clone();
        };
        match held.how {
            How::Inline => self.entry_before(table, at, &dotted(&[key]), &written),
            How::Dotted => {
                let mut keys = self.document.keys_from(held.owner, table);
                keys.push(key.to_owned());
                let inline = self
                    .document
                    .table(held.owner)
                    .is_some_and(|owner| owner.how == How::Inline);
                if inline {
                    self.entry_before(held.owner, at, &dotted(&keys), &written)
                } else {
                    self.line_before(at, &format!("{} = {written}", dotted(&keys)))
                }
            }
            How::Implicit => {
                let end = line_end(&self.text);
                let opened = dotted(&self.document.header_path(table));
                let line = dotted(&[key]);
                self.line_before(at, &format!("[{opened}]{end}{line} = {written}{end}"))
            }
            _ if headed => self.added(table, &[key], value),
            _ => self.line_before(at, &format!("{} = {written}", dotted(&[key]))),
        }
    }

    /// The text with `line` on a line of its own before the line byte `at`
    /// is on, with that line's indentation.
    fn line_before(&self, at: usize, line: &str) -> String {
        let start = self
            .slice(..at)
            .rfind('\n')
            .map_or(self.document.start, |end| end.saturating_add(1))
            .max(self.document.start);
        let from = self.slice(start..);
        let width = from
            .len()
            .saturating_sub(from.trim_start_matches([' ', '\t']).len());
        let indent = self.slice(start..start.saturating_add(width));
        let end = line_end(&self.text);
        self.spliced(start..start, &format!("{indent}{line}{end}"))
    }

    /// The text with the entry `key = written` in the inline table
    /// `table`, before the entry byte `at` is in.
    fn entry_before(&self, table: usize, at: usize, key: &str, written: &str) -> String {
        let start = self
            .document
            .nodes
            .get(table)
            .and_then(|held| held.members.iter().find(|member| member.contains(&at)))
            .map_or(at, |member| member.start);
        self.spliced(start..start, &format!("{key} = {written}, "))
    }

    /// Takes out what `path` names: a setting's lines, a member of an
    /// array or an inline table with the `,` that parts it from the next,
    /// or from the one before where it is the last, or a table's header
    /// and section with every line and section of what it holds. Every
    /// other byte stays, the comments around it among them.
    ///
    /// # Errors
    ///
    /// [`Kind::NoPath`] and [`Kind::Mismatch`] as for [`set`](Self::set).
    pub fn remove<S: AsRef<str>>(&mut self, path: &[S]) -> Result<(), Error> {
        let steps = steps(path);
        let node = self.found(&steps)?;
        self.cut(node)
    }

    /// Gives what `path` names the key `key`, written again at every
    /// header and dotted key that names it, and nothing else changed.
    ///
    /// # Errors
    ///
    /// [`Kind::NoPath`] and [`Kind::Mismatch`] as for [`set`](Self::set),
    /// [`Kind::Mismatch`] for an item of an array, which has no key, and
    /// [`Kind::KeyExists`] where its table has `key` for another.
    pub fn rename<S: AsRef<str>>(&mut self, path: &[S], key: &str) -> Result<(), Error> {
        let mut steps = steps(path);
        let node = self.found(&steps)?;
        let held = self.document.nodes.get(node);
        let siblings = held
            .and_then(|held| held.parent)
            .and_then(|parent| self.document.table(parent));
        let (Some(held), Some(siblings)) = (held, siblings) else {
            return Err(self.refusal(Kind::Mismatch, node, &steps));
        };
        if held.key == key {
            return Ok(());
        }
        if let Some(&other) = siblings.keys.get(key) {
            steps.pop();
            steps.push(key);
            return Err(self.refusal(Kind::KeyExists, other, &steps));
        }
        let written = dotted(&[key]);
        let mut text = String::with_capacity(self.text.len());
        let mut kept = 0;
        for name in &held.names {
            text.push_str(self.slice(kept..name.start));
            text.push_str(&written);
            kept = name.end;
        }
        text.push_str(self.slice(kept..));
        self.made(&text)
    }

    /// The node `steps` names, or why it names none.
    fn found(&self, steps: &[&str]) -> Result<usize, Error> {
        let (kind, node) = match self.document.walk(steps) {
            Walk::Found(node) if !steps.is_empty() => return Ok(node),
            Walk::Found(node)
            | Walk::Missing { table: node, .. }
            | Walk::Blocked {
                node,
                mismatch: false,
            } => (Kind::NoPath, node),
            Walk::Blocked {
                node,
                mismatch: true,
            } => (Kind::Mismatch, node),
        };
        Err(self.refusal(kind, node, steps))
    }

    /// The refusal of `kind`, at the first byte that names the node
    /// `node`, about the setting at `steps`.
    fn refusal(&self, kind: Kind, node: usize, steps: &[&str]) -> Error {
        let at = self
            .document
            .nodes
            .get(node)
            .map_or(self.document.start, |held| held.at);
        let error = Error::new(kind, &self.text, at);
        if steps.is_empty() {
            error
        } else {
            error.about(steps)
        }
    }

    /// The file made `text`, as it was read in the first place.
    fn made(&mut self, text: &str) -> Result<(), Error> {
        let made = Self::read(text, self.limits)?;
        *self = Self {
            original: std::mem::take(&mut self.original),
            ..made
        };
        Ok(())
    }

    /// Writes `value` at the node `node`, which `steps` names: over its
    /// value, or in place of a table, which is taken out and the key added
    /// again. An item of an array of tables can be nothing but a table.
    fn written(&mut self, node: usize, steps: &[&str], value: &Value) -> Result<(), Error> {
        let Some(held) = self.document.nodes.get(node) else {
            return Ok(());
        };
        match &held.shape {
            Shape::Table(table) if table.how == How::Item => {
                Err(self.refusal(Kind::Mismatch, node, steps))
            }
            Shape::Table(table) if table.how != How::Inline => self.replaced(node, steps, value),
            Shape::Tables(_) => self.replaced(node, steps, value),
            _ if self.document.value_of(&self.text, node).as_ref() == Some(value) => Ok(()),
            shape => {
                let literal = matches!(shape, Shape::Scalar(Scalar::Literal));
                let text = self.spliced(held.value.clone(), &value.written(literal));
                self.made(&text)
            }
        }
    }

    /// Takes out the table `node`, which `steps` names, and adds its key
    /// again with `value`, or leaves the file as it was where either is
    /// refused.
    fn replaced(&mut self, node: usize, steps: &[&str], value: &Value) -> Result<(), Error> {
        let mut taken = self.clone();
        taken.cut(node)?;
        taken.put(steps, value)?;
        *self = taken;
        Ok(())
    }

    /// Takes out the node `node`, as [`remove`](Self::remove) says.
    fn cut(&mut self, node: usize) -> Result<(), Error> {
        let mut ranges = self.document.removal(node);
        // The last line of a text that ends without a line end takes the
        // line end before it, so that no empty line is left at the end.
        if let Some(last) = ranges.last_mut()
            && last.end == self.text.len()
            && !self.text.ends_with('\n')
        {
            let before = self.slice(..last.start);
            last.start = before
                .strip_suffix("\r\n")
                .or_else(|| before.strip_suffix('\n'))
                .map_or(last.start, str::len);
        }
        let mut text = String::with_capacity(self.text.len());
        let mut kept = 0;
        for range in ranges {
            text.push_str(self.slice(kept..range.start));
            kept = range.end;
        }
        text.push_str(self.slice(kept..));
        // What is left is shorter and has fewer lines, so it reads within
        // the limits the file was read within.
        self.made(&text)
    }

    fn slice<R: std::slice::SliceIndex<str, Output = str>>(&self, range: R) -> &str {
        self.text.get(range).unwrap_or_default()
    }

    /// The text with `with` in place of the bytes `range`.
    fn spliced(&self, range: Range<usize>, with: &str) -> String {
        format!(
            "{}{with}{}",
            self.slice(..range.start),
            self.slice(range.end..)
        )
    }

    /// The text with the keys `rest` set to `value` within the table
    /// `table`, which holds none of the first.
    fn added(&self, table: usize, rest: &[&str], value: &Value) -> String {
        let Some(held) = self.document.table(table) else {
            return self.text.clone();
        };
        let written = value.written(false);
        match held.how {
            How::Inline => self.entry_added(table, &dotted(rest), &written),
            How::Dotted => {
                let mut keys = self.document.keys_from(held.owner, table);
                keys.extend(rest.iter().map(|step| (*step).to_owned()));
                let inline = self
                    .document
                    .table(held.owner)
                    .is_some_and(|owner| owner.how == How::Inline);
                if inline {
                    self.entry_added(held.owner, &dotted(&keys), &written)
                } else {
                    self.line_added(table, &dotted(&keys), &written)
                }
            }
            How::Root | How::Header | How::Item if rest.len() == 1 => {
                self.line_added(table, &dotted(rest), &written)
            }
            _ => self.header_added(table, rest, &written),
        }
    }

    /// The text with the line `key = written` after the last line that
    /// sets a key within `table`, with that line's indentation.
    fn line_added(&self, table: usize, key: &str, written: &str) -> String {
        let Some(held) = self.document.table(table) else {
            return self.text.clone();
        };
        let at = held.last;
        let indent = held
            .last_entry
            .and_then(|entry| self.document.nodes.get(entry))
            .and_then(|entry| entry.line.as_ref())
            .map_or("", |line| {
                let from = self.slice(line.start..);
                let width = from
                    .len()
                    .saturating_sub(from.trim_start_matches([' ', '\t']).len());
                self.slice(line.start..line.start.saturating_add(width))
            });
        let end = line_end(&self.text);
        let ended = self.ended(at);
        self.spliced(at..at, &format!("{ended}{indent}{key} = {written}{end}"))
    }

    /// The text with the header of the table `rest` names within `table`,
    /// but for its last step, and the line of that step under it.
    fn header_added(&self, table: usize, rest: &[&str], written: &str) -> String {
        let Some((key, within)) = rest.split_last() else {
            return self.text.clone();
        };
        let mut keys = self.document.header_path(table);
        keys.extend(within.iter().map(|step| (*step).to_owned()));
        let at = if table == 0 {
            self.text.len()
        } else {
            self.document.region_end(table)
        };
        let end = line_end(&self.text);
        let ended = self.ended(at);
        let before = self.slice(..at);
        let blank =
            at <= self.document.start || before.ends_with("\n\n") || before.ends_with("\n\r\n");
        let gap = if blank { "" } else { end };
        let header = dotted(&keys);
        let key = dotted(&[*key]);
        self.spliced(
            at..at,
            &format!("{ended}{gap}[{header}]{end}{key} = {written}{end}"),
        )
    }

    /// The text with the entry `key = written` in the inline table
    /// `table`: after its last, or as its only one.
    fn entry_added(&self, table: usize, key: &str, written: &str) -> String {
        let Some(held) = self.document.nodes.get(table) else {
            return self.text.clone();
        };
        if let Some(last) = held.members.last() {
            return self.spliced(last.end..last.end, &format!(", {key} = {written}"));
        }
        let within = held.value.start.saturating_add(1)..held.value.end.saturating_sub(1);
        self.spliced(within, &format!(" {key} = {written} "))
    }

    /// The line end a line added at byte `at` needs before it: the file's,
    /// where the text before it is a last line with none.
    fn ended(&self, at: usize) -> &'static str {
        let before = self.slice(self.document.start..at);
        if before.is_empty() || before.ends_with('\n') {
            ""
        } else {
            line_end(&self.text)
        }
    }
}

/// The steps of `path`. An empty step is TOML's empty key, `""`, which a
/// TOML file may have.
fn steps<S: AsRef<str>>(path: &[S]) -> Vec<&str> {
    path.iter().map(AsRef::as_ref).collect()
}

/// The refusal of `text`, at its byte, about the setting there as
/// [`Error::toml`] names one.
fn refused(text: &str, refusal: Refusal) -> Error {
    let steps = super::path(text, refusal.at);
    let error = Error::new(Kind::Toml(refusal.reason), text, refusal.at);
    if steps.is_empty() {
        error
    } else {
        error.about(&steps)
    }
}

#[cfg(test)]
mod tests;
