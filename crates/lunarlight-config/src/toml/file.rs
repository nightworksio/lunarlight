//! A TOML file, edited a value at a time with every other byte as it was.

use std::fmt;
use std::ops::Range;

use super::document::{self, Document, How, Refusal, Scalar, Shape, Walk};
use super::value::{Value, dotted};
use crate::lined::{line_end, lines};
use crate::{Error, Kind, Limits};

/// A TOML file: its text, and the tables, keys and values in it.
///
/// A key path names a value as [`Error::path`] holds one: each step a key
/// of a table, the empty key `""` among them, or the index of an item of
/// an array or of an array of tables, from `0`. A value set over one the file has is written in its
/// place, and every other byte stays: its key, the spaces around its `=`,
/// a comment after it, and every other line. A value that already says
/// what the new one says, however it is written, is left as it is.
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

    /// The value at `path`, where the file holds one this crate reads
    /// there: text, a boolean, an integer within 64 bits, or an array of
    /// them. Nothing for a table, a float, a date or a time, an array that
    /// holds one, and a path that names nothing.
    #[must_use]
    pub fn get<S: AsRef<str>>(&self, path: &[S]) -> Option<Value> {
        let steps: Vec<&str> = path.iter().map(AsRef::as_ref).collect();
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

    /// Sets the value at `path` to `value`, written in place of the value
    /// there or added where the file has none, as [`Toml`] says.
    ///
    /// A text written over one in single quotes stays in them where it
    /// holds no `'` and no control character but the tab; any other text
    /// is written in double quotes, with TOML's escapes.
    ///
    /// # Errors
    ///
    /// [`Kind::Path`] for an empty path; and, at the first byte that names
    /// it, for a path that names a table no value
    /// writes, or an array of tables, or that steps into a value that is no
    /// table, or to an item an array does not have: no item is added to
    /// an array. The bounds of the limits it was read within over the file
    /// it would make.
    pub fn set<S: AsRef<str>>(&mut self, path: &[S], value: &Value) -> Result<(), Error> {
        let steps = asked(path)?;
        let text = match self.document.walk(&steps) {
            Walk::Found(node) => match self.replaced(node, value) {
                Some(Ok(text)) => text,
                Some(Err(at)) => return Err(Error::new(Kind::Path, &self.text, at).about(&steps)),
                None => return Ok(()),
            },
            Walk::Missing { table, depth } => {
                self.added(table, steps.get(depth..).unwrap_or_default(), value)
            }
            Walk::Blocked(node) => {
                let at = self.document.nodes.get(node).map_or(0, |held| held.at);
                return Err(Error::new(Kind::Path, &self.text, at).about(&steps));
            }
        };
        *self = Self::read(&text, self.limits)?;
        Ok(())
    }

    /// Takes out what `path` names: a setting's lines, a member of an
    /// array or an inline table with the `,` that parts it from the next,
    /// or from the one before where it is the last, or a table's header
    /// and section with every line and section of what it holds. Every
    /// other byte stays, the comments around it among them. Says whether
    /// there was anything to take out.
    ///
    /// # Errors
    ///
    /// [`Kind::Path`] for an empty path.
    pub fn remove<S: AsRef<str>>(&mut self, path: &[S]) -> Result<bool, Error> {
        let steps = asked(path)?;
        let Walk::Found(node) = self.document.walk(&steps) else {
            return Ok(false);
        };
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
        *self = Self::read(&text, self.limits)?;
        Ok(true)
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

    /// The text with `value` written over the value `node`; nothing where
    /// it says what `value` says already, and the byte that names it where
    /// it is a table no value writes or an array of tables.
    fn replaced(&self, node: usize, value: &Value) -> Option<Result<String, usize>> {
        let held = self.document.nodes.get(node)?;
        let table = match &held.shape {
            Shape::Table(table) => table.how != How::Inline,
            Shape::Tables(_) => true,
            Shape::Array(_) | Shape::Scalar(_) => false,
        };
        if table {
            return Some(Err(held.at));
        }
        if self.document.value_of(&self.text, node).as_ref() == Some(value) {
            return None;
        }
        let literal = matches!(held.shape, Shape::Scalar(Scalar::Literal));
        Some(Ok(self.spliced(held.value.clone(), &value.written(literal))))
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

/// The steps of `path`, which a value is set at or taken out of. An empty
/// step is TOML's empty key, `""`, which a TOML file may have.
fn asked<S: AsRef<str>>(path: &[S]) -> Result<Vec<&str>, Error> {
    let steps: Vec<&str> = path.iter().map(AsRef::as_ref).collect();
    if steps.is_empty() {
        return Err(Error::asked(Kind::Path));
    }
    Ok(steps)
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
