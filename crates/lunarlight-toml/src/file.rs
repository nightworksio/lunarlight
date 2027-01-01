//! A TOML file, edited a value at a time with every other byte as it was.

use std::fmt;
use std::ops::Range;

use lunarlight_lines::{Ends, first_end, without};

use super::Reason;
use super::document::{self, Document, How, Node, Refusal, Scalar, Shape, Walk};
use super::value::{Value, dotted};
use crate::lined::bounded;
use crate::{Error, Kind, Limits};

mod add;
mod look;
mod splice;

/// A TOML file: its text, and the tables, keys and values in it, edited
/// one edit after another, each made on the file as the ones before it
/// left it.
///
/// The edits are those of `lunarlight-json`'s session and mean what they
/// mean there: [`set`](Self::set) a value the file has, [`put`](Self::put)
/// one with the keys on the way added, [`insert`](Self::insert) a key a
/// table lacks, or [`insert_at`](Self::insert_at) an index among its
/// members, [`remove`](Self::remove) and [`rename`](Self::rename), and a
/// path that names nothing is refused as there. Two are TOML's own:
/// [`push`](Self::push) an item onto an array or an array of tables, and
/// [`clear`](Self::clear) a table of every key it holds; and
/// [`comment`](Self::comment) writes a comment above what a path names. A
/// refused edit leaves the file as it was.
///
/// A key path names a value as [`Error::path`] holds one: each step a key
/// of a table, the empty key `""` among them, or the index of an item of
/// an array or of an array of tables, from `0`. A value set over one the
/// file has is written in its place, and every other byte stays: its key,
/// the spaces around its `=`, a comment after it, and every other line. A
/// value that already says what the new one says, however it is written,
/// is left as it is.
///
/// A [`Value::Table`] is a table, and a list of tables an array of tables:
/// where a header can open it, set or added as a section of its own, and in
/// braces anywhere else, as [`Value`] says; a [`Value::Inline`] is a table
/// in braces wherever it goes, `token = { secret = "NAME" }`. A table set
/// over one the file has keeps its header and its place, and its keys are
/// written into it one after another, as [`insert`](Self::insert) writes a
/// key. [`sectioned`](Self::sectioned) says which of the two ways the file
/// writes a table or an array of them.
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
///   tables on its way. A table, or an array of tables, added where a
///   header can open it is a section of its own in the same place.
///
/// A line added takes the line end of the file's first line.
///
/// An edit reads the file it makes, within its limits, so that the place of
/// everything after it is right. Each takes as long as [`read`](Self::read)
/// does, however little it changes and however many keys the table it writes
/// has.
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
    /// The TOML file `text`, read within `limits`: a [`Limits`], or the
    /// bounds of a component that reads other files within the same ones
    /// and converts them into it.
    ///
    /// # Errors
    ///
    /// [`Kind::TooLarge`] and [`Kind::TooManyLines`] for a file past
    /// `limits`. [`Reason::Refused`](super::Reason::Refused) for a file
    /// whose structure a TOML reader refuses: a header, a key, a string, an
    /// array or an inline table that is not written as TOML writes one, a
    /// bare value that is no boolean and starts as no number and no date,
    /// or a control character in a string or a comment.
    /// [`Kind::TooDeep`] for arrays and inline tables nested more than
    /// [`MOST_DEPTH`](super::MOST_DEPTH) deep, at the bracket or brace one
    /// level too deep.
    /// [`Reason::DuplicateKey`](super::Reason::DuplicateKey) for a key or a
    /// table defined twice, an inline table a key is added to, or a table a
    /// header defines that a dotted key writes in. Either is at the byte
    /// the reader stops at, about the setting there, as [`Error::refused`]
    /// names one.
    pub fn read(text: &str, limits: impl Into<Limits>) -> Result<Self, Error> {
        let limits = limits.into();
        Ok(Self {
            document: structure(text, limits)?,
            original: text.to_owned(),
            text: text.to_owned(),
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

    /// The line end a line added to the file is written with: that of its
    /// first line, and `\n` for a file of one line.
    /// `spelt`, where this file can hold it: a text in three quotes is
    /// written with line feeds, so in a file whose lines end in a carriage
    /// return and a line feed it is written on one line, which leaves each
    /// of the file's lines ending as the rest do.
    pub(super) fn spelt(&self, spelt: Scalar) -> Scalar {
        match spelt {
            Scalar::MultiBasic | Scalar::MultiLiteral if self.line_end() != "\n" => Scalar::Basic,
            spelt => spelt,
        }
    }

    fn line_end(&self) -> &'static str {
        first_end(&self.text, Ends::Newline)
            .unwrap_or_default()
            .text()
    }

    /// The value at `path`, where the file holds one this crate reads
    /// there: text, a boolean, an integer within 64 bits, an array of them,
    /// or a table of them, its keys in the order the file names them, the
    /// file's own for the empty path; an array of tables is a list of its
    /// tables. Nothing for a float, a date or a time, an array or a table
    /// that holds one, tables and arrays nested more than
    /// [`MOST_DEPTH`](super::MOST_DEPTH) deep, and a path that names
    /// nothing.
    #[must_use]
    pub fn get<S: AsRef<str>>(&self, path: &[S]) -> Option<Value> {
        let steps = steps(path);
        let node = self.document.walk(&steps).found()?;
        self.document.value_of(&self.text, node)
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
    /// escapes. A [`Value::Table`] set over a table a header, an item of
    /// an array of tables or dotted keys write is written into it: the
    /// table is [`clear`](Self::clear)ed, its header and its place kept,
    /// and each key of the value [`insert`](Self::insert)ed in its order.
    /// Any other value set over such a table, which no value is written
    /// over, takes it out as [`remove`](Self::remove) does, and adds the
    /// key as [`put`](Self::put) adds it, a [`Value::Inline`] among them,
    /// which is written in braces on its key's line. An inline table is a
    /// value like any other, written over in braces.
    ///
    /// # Errors
    ///
    /// [`Kind::NoPath`] where the file has no value at `path`, and for the
    /// empty path, the file's own table; [`Kind::Mismatch`] where it steps
    /// into a value of another kind, or names an item of an array of
    /// tables with a value that is no table, which only a table can be.
    /// [`Reason::DuplicateKey`](super::Reason::DuplicateKey) for a value
    /// with a table that holds a key twice, about that key's path within
    /// the value at `path`, at the first byte that names what the path
    /// reaches in the file. [`Kind::TooDeep`] at no place for a value whose
    /// lists and tables nest more than [`MOST_DEPTH`](super::MOST_DEPTH)
    /// deep, which no file holds where it can be read back. The bounds of
    /// the limits it was read within over the file it would make, and a
    /// refusal of what it would make as [`read`](Self::read) refuses a
    /// file, at its byte in that text.
    pub fn set<S: AsRef<str>>(&mut self, path: &[S], value: &Value) -> Result<(), Error> {
        let steps = steps(path);
        let node = self.found(&steps)?;
        self.unique(&steps, value)?;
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
        self.unique(&steps, value)?;
        if let Walk::Missing { table, depth } = self.document.walk(&steps) {
            let text = self
                .added(table, steps.get(depth..).unwrap_or_default(), value)
                .unwrap_or_else(|| self.text.clone());
            return self.made(text);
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
        self.unique(&steps, value)?;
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
        let text = text.unwrap_or_else(|| self.text.clone());
        let made = structure(&text, self.limits)?;
        // Where the key landed is read back: TOML has no place for it at
        // `index` where it is read anywhere else.
        let landed = made.walk(&within).found().and_then(|table| {
            let named =
                |&member: &usize| made.nodes.get(member).is_some_and(|held| held.key == key);
            made.members(table).iter().position(named)
        });
        if landed != Some(index) {
            let in_way = members
                .get(index)
                .or(members.last())
                .copied()
                .unwrap_or(table);
            return Err(self.refusal(Kind::Mismatch, in_way, &steps));
        }
        self.text = text;
        self.document = made;
        Ok(())
    }

    /// The text with `key` set to `value` in the table `table`, written
    /// before its member `member`.
    fn before(&self, table: usize, member: usize, key: &str, value: &Value) -> Option<String> {
        // A line of its own can hold a text over lines; an entry of an
        // inline table is kept on its one line.
        let written = value.written(Scalar::Basic);
        let lined = value.written(self.spelt(Scalar::MultiBasic));
        let at = self.document.nodes.get(member).map_or(0, |held| held.at);
        let headed = match self.document.nodes.get(member).map(|held| &held.shape) {
            Some(Shape::Tables(_)) => true,
            Some(Shape::Table(held)) => matches!(held.how, How::Header | How::Implicit),
            _ => false,
        };
        let held = self.document.table(table)?;
        let text = match held.how {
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
                    self.line_before(at, &format!("{} = {lined}", dotted(&keys)))
                }
            }
            How::Implicit => {
                let end = self.line_end();
                let opened = dotted(&self.document.header_path(table));
                let line = dotted(&[key]);
                self.line_before(at, &format!("[{opened}]{end}{line} = {lined}{end}"))
            }
            _ if headed => return self.added(table, &[key], value),
            _ => self.line_before(at, &format!("{} = {lined}", dotted(&[key]))),
        };
        Some(text)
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
        let end = self.line_end();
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
        self.made(text)
    }

    /// Takes every key out of the table at `path`, the file's own for the
    /// empty path, and leaves the table, empty, where it is: a header's
    /// table and an item of an array of tables keep their header's line,
    /// and an inline table its braces, `{}`. What is taken is what
    /// [`remove`](Self::remove) takes for each key, and every other byte
    /// stays, a comment between the lines among them.
    ///
    /// A table that only dotted keys or the headers of the tables within it
    /// write has nothing to keep once its keys are gone: it is taken out
    /// and written again empty, as [`put`](Self::put) writes an empty
    /// [`Value::Table`], so that what is inserted next goes into it.
    ///
    /// # Errors
    ///
    /// [`Kind::NoPath`] and [`Kind::Mismatch`] as for [`set`](Self::set)
    /// where the file has no value at `path`, and [`Kind::Mismatch`] where
    /// what it names is no table.
    pub fn clear<S: AsRef<str>>(&mut self, path: &[S]) -> Result<(), Error> {
        let steps = steps(path);
        let table = if steps.is_empty() {
            0
        } else {
            self.found(&steps)?
        };
        let Some(held) = self.document.table(table) else {
            return Err(self.refusal(Kind::Mismatch, table, &steps));
        };
        if matches!(held.how, How::Dotted | How::Implicit) {
            let mut emptied = self.clone();
            emptied.cut(table)?;
            emptied.put(&steps, &Value::Table(Vec::new()))?;
            *self = emptied;
            return Ok(());
        }
        let members = self.document.members(table);
        let text = self.without(table, &members)?;
        // What is left is shorter and has fewer lines, so it reads within
        // the limits the file was read within.
        self.made(text)
    }

    /// Adds `value` as the last item of the array or the array of tables at
    /// `path`, or, where the file has no value at `path`, puts a list of
    /// that one item there as [`put`](Self::put) does.
    ///
    /// An item of an array of tables is a [`Value::Table`], written as a
    /// section of its own, `[[a.b]]` and its keys' lines, after the last
    /// of the run of sections the array's last item and the tables within
    /// it have. An item of an array is written after its last item, on a
    /// line of its own with that item's indentation where the array runs
    /// over several lines, so that a `,` after the last item follows the
    /// new one; into an empty array it is the only one, `[item]`.
    ///
    /// # Errors
    ///
    /// As [`set`](Self::set) where the path steps into a value of another
    /// kind, and [`Kind::Mismatch`] where it names a value that is no array,
    /// or an array of tables and `value` is no [`Value::Table`], a
    /// [`Value::Inline`] among them, which no array of tables holds.
    pub fn push<S: AsRef<str>>(&mut self, path: &[S], value: &Value) -> Result<(), Error> {
        let mut steps = steps(path);
        if let Walk::Missing { .. } = self.document.walk(&steps) {
            // Copying the value takes a call for each of its levels.
            shallow(&steps, value)?;
            return self.put(&steps, &Value::List(vec![value.clone()]));
        }
        let node = self.found(&steps)?;
        let items = match self.document.nodes.get(node).map(|held| &held.shape) {
            Some(Shape::Array(items) | Shape::Tables(items)) => items.len(),
            _ => 0,
        };
        let index = items.to_string();
        steps.push(&index);
        self.unique(&steps, value)?;
        let text = match (self.document.nodes.get(node), value) {
            (Some(held), Value::Table(_)) if matches!(held.shape, Shape::Tables(_)) => {
                let at = self.document.region_end(node);
                let mut keys = self.document.header_path(node);
                self.sections_added(at, &mut keys, &Value::List(vec![value.clone()]))
            }
            (Some(held), _) if matches!(held.shape, Shape::Array(_)) => {
                self.item_added(held, &value.written(Scalar::Basic))
            }
            _ => return Err(self.refusal(Kind::Mismatch, node, &steps)),
        };
        self.made(text)
    }

    /// Writes `comment` on lines of its own, each `# ` and one of its lines,
    /// straight before the line that first names what `path` names, with
    /// that line's indentation: a key's line, or the header of a table or
    /// of an item of an array of tables. A line the comment holds is ended
    /// by `\n`, and a `\r` before it is the line end's, not the comment's;
    /// an empty one is written `#`.
    ///
    /// A comment says why a setting is there, so it goes where a person
    /// reads it, above the setting, after any comment already above it.
    /// What [`put`](Self::put), [`push`](Self::push) or
    /// [`insert`](Self::insert) adds is commented by naming it next: a
    /// table added as a section after a blank line has its comment between
    /// the two, and a new item of an array of tables, `["routes", "2"]`,
    /// above its `[[routes]]`.
    ///
    /// ```
    /// use lunarlight_toml::{Limits, Toml, Value};
    ///
    /// let mut file = Toml::read("[[routes]]\nid = \"a\"\n", Limits::new())?;
    /// let route = Value::Table(vec![("id".to_owned(), Value::Text("b".to_owned()))]);
    /// file.push(&["routes"], &route)?;
    /// file.comment(&["routes", "1"], "imported from a.toml")?;
    /// assert_eq!(
    ///     file.text(),
    ///     "[[routes]]\nid = \"a\"\n\n# imported from a.toml\n[[routes]]\nid = \"b\"\n",
    /// );
    /// # Ok::<(), lunarlight_toml::Error>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`Kind::NoPath`] and [`Kind::Mismatch`] as for [`set`](Self::set),
    /// and [`Kind::Mismatch`] where what `path` names is within an array or
    /// an inline table, whose members a line of their own need not hold. The
    /// bounds of the limits it was read within over the file it would make,
    /// and a refusal of what it would make as [`read`](Self::read) refuses
    /// a file, a control character in the comment among it, at its byte in
    /// that text.
    pub fn comment<S: AsRef<str>>(&mut self, path: &[S], comment: &str) -> Result<(), Error> {
        let steps = steps(path);
        let node = self.found(&steps)?;
        if self.braced(node) {
            return Err(self.refusal(Kind::Mismatch, node, &steps));
        }
        let end = self.line_end();
        let lines: Vec<String> = comment
            .split('\n')
            .map(|line| {
                let line = line.strip_suffix('\r').unwrap_or(line);
                if line.is_empty() {
                    "#".to_owned()
                } else {
                    format!("# {line}")
                }
            })
            .collect();
        let at = self.document.nodes.get(node).map_or(0, |held| held.at);
        let text = self.line_before(at, &lines.join(end));
        self.made(text)
    }

    /// Whether the node `node` is within an array or an inline table: an
    /// item or an entry of one, or a table or a value within one.
    fn braced(&self, node: usize) -> bool {
        let nodes = &self.document.nodes;
        let mut at = nodes.get(node).and_then(|held| held.parent);
        // Each step goes to a parent, which is read before its child, so
        // the walk ends within as many steps as there are nodes.
        while let Some(parent) = at {
            let braces = nodes.get(parent).is_some_and(|held| match &held.shape {
                Shape::Array(_) => true,
                Shape::Table(table) => table.how == How::Inline,
                _ => false,
            });
            if braces {
                return true;
            }
            at = nodes.get(parent).and_then(|held| held.parent);
        }
        false
    }

    /// Whether the file writes what `path` names as sections of its own,
    /// each under a header: `Some(true)` for a table a header opens, one
    /// only named on the way to another's header, an array of tables,
    /// `[[…]]`, and an item of one; `Some(false)` for a value written on
    /// the line of its key or within another, an array in brackets, an
    /// inline table in braces and a table dotted keys write among them.
    /// Nothing where the path names nothing, and for the empty path, the
    /// file's own table, which no header writes.
    ///
    /// [`get`](Self::get) reads an array of tables and an array of inline
    /// tables as the same list, and this tells them apart: an item is
    /// [`push`](Self::push)ed onto either, but only an array of tables
    /// takes a section [`splice`](Self::splice)d onto it.
    ///
    /// ```
    /// use lunarlight_toml::{Limits, Toml};
    ///
    /// let file = Toml::read("routes = [{ id = \"a\" }]\n[[hooks]]\nid = \"b\"\n", Limits::new())?;
    /// assert_eq!(file.sectioned(&["routes"]), Some(false));
    /// assert_eq!(file.sectioned(&["hooks"]), Some(true));
    /// assert_eq!(file.sectioned(&["presets"]), None);
    /// # Ok::<(), lunarlight_toml::Error>(())
    /// ```
    #[must_use]
    pub fn sectioned<S: AsRef<str>>(&self, path: &[S]) -> Option<bool> {
        let steps = steps(path);
        let node = self
            .document
            .walk(&steps)
            .found()
            .filter(|_| !steps.is_empty())?;
        let held = self.document.nodes.get(node)?;
        Some(match &held.shape {
            Shape::Tables(_) => true,
            Shape::Table(table) => matches!(table.how, How::Header | How::Implicit | How::Item),
            Shape::Array(_) | Shape::Scalar(_) => false,
        })
    }

    /// The text with the item `written` after the last item of the array
    /// `held`, as [`push`](Self::push) says.
    fn item_added(&self, held: &Node, written: &str) -> String {
        let Some(last) = held.members.last() else {
            // An array is `[` and `]` at least, so what is between them is
            // within its value.
            let within = held.value.start.saturating_add(1)..held.value.end.saturating_sub(1);
            let blank = self
                .slice(within.clone())
                .bytes()
                .all(|byte| matches!(byte, b' ' | b'\t'));
            let at = if blank {
                within
            } else {
                within.start..within.start
            };
            return self.spliced(at, written);
        };
        if !self.slice(held.value.start..last.start).contains('\n') {
            return self.spliced(last.end..last.end, &format!(", {written}"));
        }
        let start = self
            .slice(..last.start)
            .rfind('\n')
            .map_or(0, |end| end.saturating_add(1));
        let from = self.slice(start..);
        let width = from
            .len()
            .saturating_sub(from.trim_start_matches([' ', '\t']).len());
        let indent = self.slice(start..start.saturating_add(width));
        let end = self.line_end();
        // Where the last item's line holds nothing after it but a `,` and a
        // comment, the new item is a line of its own after that line, and
        // the comment stays with the item it is about. A `,` after the last
        // item follows the new one, as the author ends the array's items.
        let after = self.slice(last.end..);
        let rest = after.split('\n').next().unwrap_or_default();
        let rest = rest.strip_suffix('\r').unwrap_or(rest);
        let spaced = rest.trim_start_matches([' ', '\t']);
        let (comma, tail) = match spaced.strip_prefix(',') {
            Some(tail) => (true, tail.trim_start_matches([' ', '\t'])),
            None => (false, spaced),
        };
        if after.contains('\n') && (tail.is_empty() || tail.starts_with('#')) {
            let line = last.end.saturating_add(rest.len());
            let next = self.slice(line..).find('\n').map_or(self.text.len(), |at| {
                line.saturating_add(at).saturating_add(1)
            });
            let ended = if comma { "," } else { "" };
            let parted = if comma { "" } else { "," };
            return format!(
                "{}{parted}{}{indent}{written}{ended}{end}{}",
                self.slice(..last.end),
                self.slice(last.end..next),
                self.slice(next..)
            );
        }
        self.spliced(last.end..last.end, &format!(",{end}{indent}{written}"))
    }

    /// The node `steps` names, or why it names none.
    fn found(&self, steps: &[&str]) -> Result<usize, Error> {
        self.reached(steps, [Kind::NoPath, Kind::Mismatch])
    }

    /// The node `steps` names in the file a section is spliced from, or
    /// why it names none, as [`Kind::NoSource`] and
    /// [`Kind::SourceMismatch`]: the caller tells by the kind which of the
    /// two files the place is in.
    fn source(&self, steps: &[&str]) -> Result<usize, Error> {
        self.reached(steps, [Kind::NoSource, Kind::SourceMismatch])
    }

    /// The node `steps` names, or the refusal of `missing` where it names
    /// none and of `mismatch` where it steps into a value of another kind.
    fn reached(&self, steps: &[&str], [missing, mismatch]: [Kind; 2]) -> Result<usize, Error> {
        let (kind, node) = match self.document.walk(steps) {
            Walk::Found(node) if !steps.is_empty() => return Ok(node),
            Walk::Found(node)
            | Walk::Missing { table: node, .. }
            | Walk::Blocked {
                node,
                mismatch: false,
            } => (missing, node),
            Walk::Blocked {
                node,
                mismatch: true,
            } => (mismatch, node),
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
    fn made(&mut self, text: String) -> Result<(), Error> {
        self.document = structure(&text, self.limits)?;
        self.text = text;
        Ok(())
    }

    /// Writes `value` at the node `node`, which `steps` names: over its
    /// value, into a table where it is a table, or in place of a table,
    /// which is taken out and the key added again. An item of an array of
    /// tables can be nothing but a table, and an inline table is written
    /// over in braces.
    fn written(&mut self, node: usize, steps: &[&str], value: &Value) -> Result<(), Error> {
        if self.document.value_of(&self.text, node).as_ref() == Some(value) {
            return Ok(());
        }
        let held = self
            .document
            .nodes
            .get(node)
            .ok_or_else(|| self.refusal(Kind::NoPath, node, steps))?;
        match (&held.shape, value) {
            (Shape::Table(table), Value::Table(_)) if table.how != How::Inline => {
                self.refilled(steps, value)
            }
            (Shape::Table(table), _) if table.how == How::Item => {
                Err(self.refusal(Kind::Mismatch, node, steps))
            }
            (Shape::Table(table), _) if table.how != How::Inline => {
                self.replaced(node, steps, value)
            }
            (Shape::Tables(_), _) => self.replaced(node, steps, value),
            (shape, _) => {
                let spelt = match shape {
                    Shape::Scalar(spelt) => self.spelt(*spelt),
                    _ => Scalar::Basic,
                };
                let text = self.spliced(held.value.clone(), &value.written(spelt));
                self.made(text)
            }
        }
    }

    /// Clears the table `steps` names and writes each key of `value`, a
    /// table, into it, or leaves the file as it was where any of it is
    /// refused.
    fn refilled(&mut self, steps: &[&str], value: &Value) -> Result<(), Error> {
        let mut filled = self.clone();
        filled.clear(steps)?;
        let table = filled.found(steps)?;
        if let Some(text) = filled.filled(table, value) {
            filled.made(text)?;
        }
        *self = filled;
        Ok(())
    }

    /// Refuses `value`, to be written at `steps`, where its lists and
    /// tables nest past [`MOST_DEPTH`](super::MOST_DEPTH), or a table of it
    /// holds a key twice, as [`set`](Self::set) says.
    fn unique(&self, steps: &[&str], value: &Value) -> Result<(), Error> {
        shallow(steps, value)?;
        let Some(within) = value.repeated() else {
            return Ok(());
        };
        let (Walk::Found(node) | Walk::Missing { table: node, .. } | Walk::Blocked { node, .. }) =
            self.document.walk(steps);
        let mut named = steps.to_vec();
        named.extend(within.iter().map(String::as_str));
        Err(self.refusal(Kind::Refused(Reason::DuplicateKey), node, &named))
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
        let text = self.without(node, &[node])?;
        // What is left is shorter and has fewer lines, so it reads within
        // the limits the file was read within.
        self.made(text)
    }

    /// The text without the lines of `nodes`, which `node` is or holds.
    ///
    /// They are whole lines of the document's own, in its order, which
    /// `without` takes out. One it would not take is a removal TOML has no
    /// place for, at `node`, as a mismatch is.
    fn without(&self, node: usize, nodes: &[usize]) -> Result<String, Error> {
        let removal = self.document.removal(nodes);
        without(&self.text, Ends::Newline, removal)
            .map_err(|_| self.refusal(Kind::Mismatch, node, &[]))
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
}

/// What the TOML `text` holds, read within `limits`, or why it is refused.
fn structure(text: &str, limits: Limits) -> Result<Document, Error> {
    bounded(text, limits)?;
    document::read(text).map_err(|refusal| refused(text, refusal))
}

/// The steps of `path`, as text: each a key as TOML reads it, the empty
/// one among them.
fn steps<S: AsRef<str>>(path: &[S]) -> Vec<&str> {
    path.iter().map(AsRef::as_ref).collect()
}

/// The refusal of `text`, at its byte, about the setting there as
/// [`Error::refused`] names one.
fn refused(text: &str, refusal: Refusal) -> Error {
    let steps = super::path(text, refusal.at);
    let error = Error::new(refusal.kind, text, refusal.at);
    if steps.is_empty() {
        error
    } else {
        error.about(&steps)
    }
}

/// Refuses `value`, to be written at `steps`, where its lists and tables
/// nest more than [`MOST_DEPTH`](super::MOST_DEPTH) deep, a list or a
/// table in no other one deep.
///
/// No file holds such a value where it can be read back: a TOML reader
/// refuses arrays and inline tables nested so, and [`Toml::get`] answers
/// nothing for tables nested so however they are written. Checking it for
/// a key written twice, writing it and comparing it with the value there
/// take a call for each level, so a value deep enough would use up the
/// stack first. It is refused as the reader refuses what it would make,
/// at no place, as the value is the reason and not the file.
fn shallow(steps: &[&str], value: &Value) -> Result<(), Error> {
    if !value.nested_past(super::MOST_DEPTH) {
        return Ok(());
    }
    let error = Error::asked(Kind::TooDeep {
        limit: super::MOST_DEPTH,
    });
    // The file's own table is no setting, so its refusal names none.
    Err(if steps.is_empty() {
        error
    } else {
        error.about(steps)
    })
}

#[cfg(test)]
mod tests;
