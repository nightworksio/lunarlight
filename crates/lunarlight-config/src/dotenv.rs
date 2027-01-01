//! An environment file, read and written as Docker Compose reads it, without
//! disturbing it.
//!
//! An environment file is one an operator edits by hand, and it often
//! arrives with lines of comments that say what each setting costs. Those
//! comments are the documentation of the whole stack: a writer that wrote
//! out keys and values would delete them the first time anything changed a
//! setting. So the file is held as the text it is. Changing one value
//! rewrites that value; every other byte stays, trailing white space and
//! whether the last line ends in a line end among them.
//!
//! A line is a setting where it is `KEY=value` or `KEY: value`, with
//! `export ` before it or not, and a key of letters, digits, `_`, `.`, `-`,
//! `[` and `]`, letters and digits of any script, as Compose reads it. A
//! line of a key alone is a setting too, whose value Compose takes from
//! the environment it runs in. Every other line, a comment, a blank line,
//! a line Compose would refuse, is kept as it is and read as nothing, so an
//! unfamiliar or broken file is written back as it came rather than tidied.

use std::fmt;
use std::ops::Range;

use lunarlight_lines::{Ends, without};

use crate::lined::{Line, line_end, lines};
use crate::{Error, Kind, Limits};

mod quoted;

/// What a setting says, as Compose reads it.
///
/// Compose expands `$NAME` and `${NAME}` in every value that is not in
/// single quotes. A reference the file holds is the operator's, and is
/// kept as it is written: the expansion is Compose's to do, against an
/// environment this crate does not see. [`refers`](Self::refers) says
/// whether there is one.
#[derive(Clone, PartialEq, Eq)]
pub struct Value {
    text: String,
    refers: bool,
    inherits: bool,
}

impl Value {
    /// The value, its quotes and escapes read, `$$` read as one `$`, and
    /// every reference as it is written.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Whether Compose expands a reference in it: a `$` outside single
    /// quotes, not written `$$` or `\$`, before `{`, a letter or `_`.
    #[must_use]
    pub const fn refers(&self) -> bool {
        self.refers
    }

    /// Whether the file names the key alone, `KEY` on its line, so that
    /// Compose takes its value from the environment it runs in, which this
    /// crate does not see. Its text is then empty.
    #[must_use]
    pub const fn inherits(&self) -> bool {
        self.inherits
    }
}

impl fmt::Debug for Value {
    /// How long it is and whether it refers, and not what it says: a
    /// setting is often a credential.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Value")
            .field("bytes", &self.text.len())
            .field("refers", &self.refers)
            .field("inherits", &self.inherits)
            .finish()
    }
}

/// One setting, and where it is written.
#[derive(Clone, PartialEq, Eq)]
struct Entry {
    key: String,
    /// Where its key is written.
    name: Range<usize>,
    value: Value,
    /// Where its first line starts.
    start: usize,
    /// Its value as written: from after its `=` or `:` and the white space
    /// after it to its closing quote, or where it is unquoted to the comment
    /// after it and the white space before that; to the end of its line's
    /// text where it opens a quote nothing closes; and where it is a key
    /// alone, the end of its key, where nothing is written.
    raw: Range<usize>,
    /// Where the line after its last starts.
    end: usize,
    /// Whether its value opens a quote that nothing closes.
    open: bool,
}

/// An environment file: its text, and the settings in it.
///
/// An edit reads the whole file again, within its limits, so that the place
/// of everything after it is right. Each takes as long as [`read`](Self::read)
/// does, however little it changes.
#[derive(Clone, PartialEq, Eq)]
pub struct Dotenv {
    text: String,
    entries: Vec<Entry>,
    limits: Limits,
}

impl fmt::Debug for Dotenv {
    /// How many settings it has, and not what they say.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Dotenv")
            .field("settings", &self.entries.len())
            .finish_non_exhaustive()
    }
}

impl Dotenv {
    /// The environment file `text`.
    ///
    /// Nothing in it is refused: a line that is not a setting is kept as
    /// it is.
    ///
    /// # Errors
    ///
    /// [`Kind::TooLarge`] and [`Kind::TooManyLines`] for a file past
    /// `limits`.
    pub fn read(text: &str, limits: Limits) -> Result<Self, Error> {
        let lines = lines(text, limits)?;
        let mut entries = Vec::new();
        let mut next = 0;
        while let Some(line) = lines.get(next).copied() {
            next = next.saturating_add(1);
            if let Some(entry) = entry(text, &lines, line, &mut next) {
                entries.push(entry);
            }
        }
        Ok(Self {
            text: text.to_owned(),
            entries,
            limits,
        })
    }

    /// The file as it is: as it was read, with every change made since.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The value of `key`. Where the file sets it more than once, the last
    /// is the one Compose reads, as a shell would.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.last(key).map(|entry| &entry.value)
    }

    /// Every key the file sets, in the order it sets them, a key set twice
    /// twice.
    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.entries.iter().map(|entry| entry.key.as_str())
    }

    /// Every setting, in the order the file has them: each key with the
    /// value it is set to there.
    pub fn settings(&self) -> impl Iterator<Item = (&str, &Value)> {
        self.entries
            .iter()
            .map(|entry| (entry.key.as_str(), &entry.value))
    }

    /// Sets `key`, which the file sets, to `value`, written so that
    /// Compose reads back exactly `value` and expands nothing in it: as it
    /// is where it holds nothing but letters, digits and `_-./:@+,=%~`, and
    /// in double quotes with `\`, `"` and `$` escaped, and a line end
    /// written as its escape, otherwise.
    ///
    /// Its value as written is rewritten, its quotes among them, and the
    /// white space straight after its `=` and a comment after it stay, which
    /// keeps it under the comment that explains it and beside the one that
    /// says what it is; where it is set more than once, the last, which
    /// Compose reads.
    ///
    /// # Errors
    ///
    /// [`Kind::Key`] for a key Compose would not read, [`Kind::NoPath`]
    /// for one the file does not set, [`Kind::Unclosed`] where a setting
    /// before it opens a quote nothing closes, which the value written
    /// would close, and the bounds of the limits it was read within over
    /// the file it would make.
    pub fn set(&mut self, key: &str, value: &str) -> Result<(), Error> {
        let found = self.found(key)?;
        let raw = found.raw.clone();
        // A key alone is given the `=` its value is written after.
        let equals = if found.value.inherits { "=" } else { "" };
        let (before, after) = (self.slice(..raw.start), self.slice(raw.end..));
        let tail = after.split(['\n', '\r']).next().unwrap_or_default();
        let written = quoted::written_before(value, tail);
        let text = format!("{before}{equals}{written}{after}");
        self.written(key, value, &text)
    }

    /// Sets `key` to `value` as [`set`](Self::set) does, and adds it where
    /// the file does not set it: at the end, since anywhere else would be a
    /// guess, with the file's line end.
    ///
    /// # Errors
    ///
    /// As [`set`](Self::set), but for [`Kind::NoPath`].
    pub fn put(&mut self, key: &str, value: &str) -> Result<(), Error> {
        if self.last(key).is_some() {
            return self.set(key, value);
        }
        self.insert(key, value)
    }

    /// Adds `key`, which the file does not set, with `value`, where
    /// [`put`](Self::put) adds one.
    ///
    /// # Errors
    ///
    /// As [`set`](Self::set), but for [`Kind::NoPath`], and
    /// [`Kind::KeyExists`] where the file sets `key`, at the key it sets
    /// last.
    pub fn insert(&mut self, key: &str, value: &str) -> Result<(), Error> {
        checked(key)?;
        if let Some(entry) = self.last(key) {
            return Err(Error::new(Kind::KeyExists, &self.text, entry.name.start).about(&[key]));
        }
        let end = line_end(&self.text);
        let ended = self.text.is_empty() || self.text.ends_with('\n');
        let first = if ended { "" } else { end };
        let written = quoted::written(value);
        let text = format!("{}{first}{key}={written}{end}", self.text);
        self.written(key, value, &text)
    }

    /// Makes the file `text`, in which `key` was given `value`: where it
    /// reads back, and every other setting is as it was.
    fn written(&mut self, key: &str, value: &str, text: &str) -> Result<(), Error> {
        let read = Self::read(text, self.limits)?;
        // A quote an earlier setting leaves open, which Compose refuses,
        // would close at a quote the value is written in: that setting
        // would read otherwise, and so would every one after it. Where the
        // earlier setting is of the same key, it takes the value's line
        // into its own, and the value does not read back.
        let back = read.get(key).map(Value::text) == Some(value);
        if !back || read.others(key) != self.others(key) {
            // The setting that opens a quote nothing closes, and not one
            // whose value, read, starts with a quote, as `K="'"` does. A
            // value written as `set` writes it reads back unless one does.
            // Where none is found, the start of the file is the place, and
            // no setting is named.
            let open = self.entries.iter().find(|entry| entry.open);
            let refused = Error::new(
                Kind::Unclosed,
                &self.text,
                open.map_or(0, |entry| entry.start),
            );
            return Err(open
                .into_iter()
                .fold(refused, |refused, entry| refused.about(&[&entry.key])));
        }
        *self = read;
        Ok(())
    }

    /// Every setting but the last of `key`, the one [`set`](Self::set)
    /// writes, in order: one of `key` before it is another setting, which
    /// stays as it is.
    fn others(&self, key: &str) -> Vec<(&str, &Value)> {
        let last = self.entries.iter().rposition(|entry| entry.key == key);
        self.entries
            .iter()
            .enumerate()
            .filter(|(at, _)| Some(*at) != last)
            .map(|(_, entry)| (entry.key.as_str(), &entry.value))
            .collect()
    }

    /// Takes out every line that sets `key`, so that no value a later one
    /// hid comes back, and keeps the lines around them.
    ///
    /// What it does not put back is a line end an added key took before
    /// it: the file holds no record of whether it ended in one before.
    ///
    /// # Errors
    ///
    /// [`Kind::NoPath`] where the file does not set `key`.
    pub fn remove(&mut self, key: &str) -> Result<(), Error> {
        self.found(key)?;
        let lines = self.entries.iter().filter(|entry| entry.key == key);
        let taken: Vec<_> = lines.map(|entry| entry.start..entry.end).collect();
        self.taken(taken)
    }

    /// Takes out the last setting of `key` alone, the one Compose reads and
    /// [`set`](Self::set) writes, and keeps every one before it: where the
    /// file sets `key` more than once, the value it hid comes back.
    ///
    /// It is what undoes one line added below another of the same key, as a
    /// file whose lines are an operator's, each set over by the next, asks.
    /// [`remove`](Self::remove) leaves `key` unset.
    ///
    /// # Errors
    ///
    /// As [`remove`](Self::remove).
    pub fn remove_last(&mut self, key: &str) -> Result<(), Error> {
        let found = self.found(key)?;
        let taken = found.start..found.end;
        self.taken([taken])
    }

    /// Takes out the lines `taken`, each from where its first starts to where
    /// the line after its last does.
    fn taken(&mut self, taken: impl IntoIterator<Item = Range<usize>>) -> Result<(), Error> {
        let text =
            without(&self.text, Ends::Newline, taken).map_err(|_| Error::asked(Kind::NoPath))?;
        // They are whole lines of the file, in its order, which are never
        // refused. What is left is shorter and has fewer lines, so it reads
        // within the limits the file was read within; it is read again so that
        // every place in it is where it is.
        *self = Self::read(&text, self.limits)?;
        Ok(())
    }

    /// Gives every line that sets `key` the key `to`, and changes nothing
    /// else.
    ///
    /// # Errors
    ///
    /// [`Kind::Key`] for a key Compose would not read, [`Kind::NoPath`]
    /// where the file does not set `key`, and [`Kind::KeyExists`] where it
    /// sets `to`, at the key it sets last.
    pub fn rename(&mut self, key: &str, to: &str) -> Result<(), Error> {
        checked(to)?;
        self.found(key)?;
        if key == to {
            return Ok(());
        }
        if let Some(entry) = self.last(to) {
            return Err(Error::new(Kind::KeyExists, &self.text, entry.name.start).about(&[to]));
        }
        let mut text = String::with_capacity(self.text.len());
        let mut kept = 0;
        for entry in self.entries.iter().filter(|entry| entry.key == key) {
            text.push_str(self.slice(kept..entry.name.start));
            text.push_str(to);
            kept = entry.name.end;
        }
        text.push_str(self.slice(kept..));
        *self = Self::read(&text, self.limits)?;
        Ok(())
    }

    /// The last setting of `key`, which Compose reads.
    ///
    /// # Errors
    ///
    /// [`Kind::Key`] for a key Compose would not read, and
    /// [`Kind::NoPath`] for one the file does not set.
    fn found(&self, key: &str) -> Result<&Entry, Error> {
        checked(key)?;
        self.last(key)
            .ok_or_else(|| Error::asked(Kind::NoPath).about(&[key]))
    }

    fn last(&self, key: &str) -> Option<&Entry> {
        self.entries.iter().rev().find(|entry| entry.key == key)
    }

    fn slice<R: std::slice::SliceIndex<str, Output = str>>(&self, range: R) -> &str {
        self.text.get(range).unwrap_or_default()
    }
}

/// Refuses `key` as [`Kind::Key`] where Compose would not read it.
fn checked(key: &str) -> Result<(), Error> {
    if is_key(key) {
        Ok(())
    } else {
        Err(Error::asked(Kind::Key).about(&[key]))
    }
}

/// Whether `key` is one Compose reads as a key: letters and digits of any
/// script, `_`, `.`, `-`, `[` and `]`, at least one.
///
/// Compose takes Go's letters and numbers, Unicode's categories `L` and
/// `N`; Rust's alphabetic characters are those and a few marks that
/// belong to a letter, which Compose refuses the file for.
fn is_key(key: &str) -> bool {
    !key.is_empty()
        && key.chars().all(|character| {
            character.is_alphanumeric() || matches!(character, '_' | '.' | '-' | '[' | ']')
        })
}

/// `key` without the `export` and the white space before it, where it
/// has them.
fn exported(key: &str) -> &str {
    match key.strip_prefix("export") {
        Some(rest) if rest.starts_with([' ', '\t']) => rest.trim_start_matches([' ', '\t']),
        _ => key,
    }
}

/// The setting `line` of `text` holds, where it holds one. A value in
/// quotes that go on past the line takes the lines up to the one that
/// closes them, and `next` moves past them.
fn entry(text: &str, lines: &[Line], line: Line, next: &mut usize) -> Option<Entry> {
    // A blank line is no key, and a comment's key starts with `#`, which no
    // key does, so neither is a setting. A key ends at the first `=` or
    // `:`, as Compose reads `KEY: value` as it reads `KEY=value`.
    let content = text.get(line.start..line.content).unwrap_or_default();
    let Some(separator) = content.find(['=', ':']) else {
        return alone(line, content);
    };
    let before = content.get(..separator).unwrap_or_default();
    let key = exported(before.trim_matches([' ', '\t']));
    if !is_key(key) {
        return None;
    }
    // The key is the last word before the `=` or the `:`.
    let name = line
        .start
        .saturating_add(before.trim_end_matches([' ', '\t']).len())
        .saturating_sub(key.len());
    let raw = line.start.saturating_add(before.len()).saturating_add(1);
    let after = text.get(raw..line.content).unwrap_or_default();
    let value_at = raw.saturating_add(
        after
            .len()
            .saturating_sub(after.trim_start_matches([' ', '\t']).len()),
    );
    let (value, raw_end, end, open) = if let Some((value, closing)) = quoted::closed(text, value_at)
    {
        // The lines up to the one the closing quote is on are the
        // setting's too.
        let mut last = line;
        while let Some(more) = lines.get(*next).copied().filter(|_| last.end <= closing) {
            last = more;
            *next = next.saturating_add(1);
        }
        (value, closing.saturating_add(1), last.end, false)
    } else {
        // A value that starts with a quote and is not closed opens one.
        let open = text
            .get(value_at..)
            .is_some_and(|rest| rest.starts_with(['"', '\'']));
        let rest = text.get(value_at..line.content).unwrap_or_default();
        let raw_end = if open {
            line.content
        } else {
            value_at.saturating_add(quoted::bare(rest).len())
        };
        (quoted::unquoted(after), raw_end, line.end, open)
    };
    Some(Entry {
        key: key.to_owned(),
        name: name..name.saturating_add(key.len()),
        value,
        start: line.start,
        raw: value_at..raw_end,
        end,
        open,
    })
}

/// The setting of a `line` whose `content` is a key alone, where it is:
/// Compose takes its value from the environment it runs in.
fn alone(line: Line, content: &str) -> Option<Entry> {
    let key = exported(content.trim_matches([' ', '\t']));
    if !is_key(key) {
        return None;
    }
    let end = line
        .start
        .saturating_add(content.trim_end_matches([' ', '\t']).len());
    let name = end.saturating_sub(key.len())..end;
    Some(Entry {
        key: key.to_owned(),
        name,
        value: Value {
            text: String::new(),
            refers: false,
            inherits: true,
        },
        start: line.start,
        raw: end..end,
        end: line.end,
        open: false,
    })
}

#[cfg(test)]
mod tests;
