//! An INI file, read and written as Qt's settings read and write it,
//! without disturbing it.
//!
//! A program that keeps its settings in an INI file, as every Qt program
//! does through `QSettings`, rewrites the file as it pleases, and a person
//! edits it between. A change to one setting rewrites that setting's value
//! and every other byte stays.
//!
//! The file is read as `QSettings` reads it (`readIniLine` and
//! `readIniFile` in Qt 6's `qsettings.cpp`):
//!
//! - A line is a section where it starts with `[`, its name up to the `]`,
//!   a setting where it has an `=` outside double quotes, and a comment
//!   where it starts with `;`; a `;` outside quotes ends a line, and what
//!   follows it is a comment. A `#` is no comment. A value in quotes, or a
//!   line that ends with `\`, goes on over the line end. Every other line
//!   is kept as it is and read as nothing.
//! - A section named `General`, in any case, holds the keys in no section,
//!   as the lines before the first section do, and `[%General]` is the
//!   section `General`. A section written twice is one section, and a key
//!   set twice is read where it is set last.
//! - A key and a section are read as Qt reads them: `\` is the `/` that
//!   parts a group from a key, so `WebUI\Port` is the key `WebUI/Port`,
//!   and `%XX` and `%UXXXX` are the characters of those codes.
//! - A value is a [`Value`]: text, a list, bytes, a geometry, no value, or
//!   Qt's binary stream kept as written, as [`Value`] says.
//!
//! A key, a section and a value are written as Qt writes them, so any of
//! them can be: a line end in a value is `\n`, a space in a key `%20`.

use std::fmt;
use std::ops::Range;

use lunarlight_lines::{Ends, without};
pub use qt::Value;

use crate::lined::{line_end, lines};
use crate::{Error, Kind, Limits};

mod qt;

/// What Qt trims from a key and a section's name: `QByteArray::trimmed`'s
/// white space.
const BLANK: [char; 6] = [' ', '\t', '\n', '\u{B}', '\u{C}', '\r'];

/// A section's header, as Qt reads it.
#[derive(Clone, PartialEq, Eq)]
struct Header {
    /// Its name, or none for `General`, which holds the keys in no section.
    name: Option<String>,
    /// Where the line after it starts.
    end: usize,
}

/// One setting, and where it is written.
#[derive(Clone, PartialEq, Eq)]
struct Entry {
    /// The header it stands under, or none before the first.
    header: Option<usize>,
    key: String,
    /// Where its key is written.
    name: Range<usize>,
    value: Value,
    /// Where its first line starts.
    start: usize,
    /// What stands between its key and its value: the `=`, and any white
    /// space beside it.
    between: Range<usize>,
    /// Its value as written, white space at its edges left out.
    raw: Range<usize>,
    /// Where the line after its last starts.
    end: usize,
}

/// An INI file: its text, and the sections and settings in it.
///
/// An edit reads the whole file again, within its limits, so that the place
/// of everything after it is right. Each takes as long as [`read`](Self::read)
/// does, however little it changes.
#[derive(Clone, PartialEq, Eq)]
pub struct Ini {
    text: String,
    headers: Vec<Header>,
    entries: Vec<Entry>,
    limits: Limits,
}

impl fmt::Debug for Ini {
    /// How many sections and settings it has, and not what they say.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Ini")
            .field("sections", &self.headers.len())
            .field("settings", &self.entries.len())
            .finish_non_exhaustive()
    }
}

/// One line as Qt reads one: where it starts, where it ends, before its
/// line end or the `;` of a comment, and its first `=` outside quotes.
struct Logical {
    start: usize,
    end: usize,
    equals: Option<usize>,
}

impl Ini {
    /// The INI file `text`.
    ///
    /// Nothing in it is refused: a line that is neither a section nor a
    /// setting is kept as it is.
    ///
    /// # Errors
    ///
    /// [`Kind::TooLarge`] and [`Kind::TooManyLines`] for a file past
    /// `limits`.
    pub fn read(text: &str, limits: Limits) -> Result<Self, Error> {
        lines(text, limits)?;
        let mut headers = Vec::new();
        let mut entries = Vec::new();
        let mut at = 0;
        while let Some(line) = logical(text, at) {
            at = line.end;
            let body = text.get(line.start..line.end).unwrap_or_default();
            if let Some(rest) = body.strip_prefix('[') {
                let name = rest.split_once(']').map_or(rest, |(name, _)| name);
                headers.push(Header {
                    name: section(name.trim_matches(BLANK)),
                    end: after_line(text, line.end),
                });
            } else if let Some(entry) = entry(text, &line, headers.len().checked_sub(1)) {
                entries.push(entry);
            }
        }
        Ok(Self {
            text: text.to_owned(),
            headers,
            entries,
            limits,
        })
    }

    /// The file as it is: as it was read, with every change made since.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The value of `key` in `section`, or in no section where `section`
    /// is none, where the file sets it last. A key's groups are parted by
    /// `/`, as Qt names them: `WebUI/Port`.
    #[must_use]
    pub fn get(&self, section: Option<&str>, key: &str) -> Option<&Value> {
        self.last(section, key).map(|entry| &entry.value)
    }

    /// The name of every section, in the order the file has them, a
    /// section written twice twice; none for `General`.
    pub fn sections(&self) -> impl Iterator<Item = Option<&str>> {
        self.headers.iter().map(|header| header.name.as_deref())
    }

    /// Every setting, in the order the file has them: its section, its key
    /// and the value it is set to there.
    pub fn settings(&self) -> impl Iterator<Item = (Option<&str>, &str, &Value)> {
        self.entries
            .iter()
            .map(|entry| (self.section_of(entry), entry.key.as_str(), &entry.value))
    }

    /// Sets `key` in `section`, or in no section, which the file sets, to
    /// `value`, written as Qt writes it.
    ///
    /// Its value is rewritten, the white space after the `=` and a comment
    /// after the value kept; where it is set more than once, the last,
    /// which Qt reads.
    ///
    /// # Errors
    ///
    /// [`Kind::Key`] for an empty key or section, [`Kind::NoPath`] for a
    /// key the section does not set, [`Kind::Nested`] for a list within a
    /// list, which Qt writes only as its binary stream, [`Kind::Unclosed`]
    /// where a line before it runs on through an open quote or a last `\`
    /// and would take the value as its own, and the bounds of the limits it
    /// was read within over the file it would make.
    pub fn set(&mut self, section: Option<&str>, key: &str, value: &Value) -> Result<(), Error> {
        let raw = self.found(section, key)?.raw.clone();
        let written = escaped(value, section, key)?;
        let text = format!(
            "{}{written}{}",
            self.slice(..raw.start),
            self.slice(raw.end..)
        );
        self.written(section, key, &written, &text, raw.start)
    }

    /// Sets `key` in `section` as [`set`](Self::set) does, and adds it
    /// where the file does not set it, as [`insert`](Self::insert) adds it.
    ///
    /// # Errors
    ///
    /// As [`set`](Self::set), but for [`Kind::NoPath`].
    pub fn put(&mut self, section: Option<&str>, key: &str, value: &Value) -> Result<(), Error> {
        if self.last(section, key).is_some() {
            return self.set(section, key, value);
        }
        self.insert(section, key, value)
    }

    /// Adds `key`, which `section` does not set, with `value`.
    ///
    /// A new key goes after the last setting of the last header of its
    /// section, or straight after that header, written with the `=` and its
    /// spacing as the setting before it writes them. A key in no section
    /// goes after the last such key, or before the first section. A new
    /// section goes at the end, after a blank line.
    ///
    /// # Errors
    ///
    /// As [`set`](Self::set), but for [`Kind::NoPath`], and
    /// [`Kind::KeyExists`] where `section` sets `key`, at the key it sets
    /// last.
    pub fn insert(&mut self, section: Option<&str>, key: &str, value: &Value) -> Result<(), Error> {
        let asked = checked(section, key)?;
        if let Some(entry) = self.last(section, key) {
            return Err(Error::new(Kind::KeyExists, &self.text, entry.name.start).about(&asked));
        }
        let written = escaped(value, section, key)?;
        let (text, at) = self.added(section, &qt::escaped_key(key), &written);
        self.written(section, key, &written, &text, at)
    }

    /// Makes the file `text`, in which `key` of `section` was written
    /// `written` at byte `at`: where what is written reads back as what Qt
    /// reads of it, unless a line before it went on over its own line end
    /// and took it in.
    fn written(
        &mut self,
        section: Option<&str>,
        key: &str,
        written: &str,
        text: &str,
        at: usize,
    ) -> Result<(), Error> {
        let read = Self::read(text, self.limits)?;
        if read.get(section, key) != Some(&qt::unescaped(written)) {
            let taking = self.taking(at);
            let refused = Error::new(Kind::Unclosed, &self.text, taking);
            // The line that would take it in is a setting's, or a header's
            // or a comment's, which is no setting's. A logical line starts
            // past the blanks before it, where a setting's key does.
            let setting = self.entries.iter().find(|entry| entry.name.start == taking);
            return Err(match setting {
                Some(entry) => refused.about(&steps(self.section_of(entry), &entry.key)),
                None => refused,
            });
        }
        *self = read;
        Ok(())
    }

    /// Where the line that would take in what is written at byte `at`
    /// starts: the last line of the file that starts before it.
    fn taking(&self, at: usize) -> usize {
        let mut starts = Vec::new();
        let mut from = 0;
        while let Some(line) = logical(&self.text, from) {
            starts.push(line.start);
            from = line.end;
        }
        // The last line that starts before `at` is the one before where a
        // search for it ends, and where no line does, `at` itself.
        match starts.binary_search(&at) {
            Ok(found) | Err(found) => found
                .checked_sub(1)
                .and_then(|line| starts.get(line))
                .copied()
                .unwrap_or(at),
        }
    }

    /// Takes out every line that sets `key` in `section`, so that no value
    /// a later one hid comes back, and keeps the lines around them.
    ///
    /// # Errors
    ///
    /// [`Kind::Key`] for an empty key or section, and [`Kind::NoPath`]
    /// where `section` does not set `key`.
    pub fn remove(&mut self, section: Option<&str>, key: &str) -> Result<(), Error> {
        self.found(section, key)?;
        // Whole lines of the file, in its order, which are never refused.
        let taken = self.of(section, key).map(|entry| entry.start..entry.end);
        let text =
            without(&self.text, Ends::Newline, taken).map_err(|_| Error::asked(Kind::NoPath))?;
        // What is left is shorter and has fewer lines, so it reads within
        // the limits the file was read within.
        *self = Self::read(&text, self.limits)?;
        Ok(())
    }

    /// Gives every line that sets `key` in `section` the key `to`, written
    /// as Qt writes a key, and changes nothing else.
    ///
    /// # Errors
    ///
    /// [`Kind::Key`] for an empty key or section, [`Kind::NoPath`] where
    /// `section` does not set `key`, and [`Kind::KeyExists`] where it sets
    /// `to`, at the key it sets last.
    pub fn rename(&mut self, section: Option<&str>, key: &str, to: &str) -> Result<(), Error> {
        let asked = checked(section, to)?;
        self.found(section, key)?;
        if key == to {
            return Ok(());
        }
        if let Some(entry) = self.last(section, to) {
            return Err(Error::new(Kind::KeyExists, &self.text, entry.name.start).about(&asked));
        }
        let written = qt::escaped_key(to);
        let mut text = String::with_capacity(self.text.len());
        let mut kept = 0;
        for entry in self.of(section, key) {
            text.push_str(self.slice(kept..entry.name.start));
            text.push_str(&written);
            kept = entry.name.end;
        }
        text.push_str(self.slice(kept..));
        *self = Self::read(&text, self.limits)?;
        Ok(())
    }

    /// The last setting of `key` in `section`, which Qt reads.
    ///
    /// # Errors
    ///
    /// [`Kind::Key`] for an empty key or section, and [`Kind::NoPath`]
    /// where `section` does not set `key`.
    fn found(&self, section: Option<&str>, key: &str) -> Result<&Entry, Error> {
        let asked = checked(section, key)?;
        self.last(section, key)
            .ok_or_else(|| Error::asked(Kind::NoPath).about(&asked))
    }

    /// Every setting of `key` in `section`, in the order the file has them.
    fn of<'s>(&'s self, section: Option<&'s str>, key: &'s str) -> impl Iterator<Item = &'s Entry> {
        self.entries
            .iter()
            .filter(move |entry| entry.key == key && self.section_of(entry) == section)
    }

    /// The text with the key written `key` set to `written` in `section`,
    /// which does not set it, and the byte its line goes in at.
    fn added(&self, section: Option<&str>, key: &str, written: &str) -> (String, usize) {
        let end = line_end(&self.text);
        let last_header = self
            .headers
            .iter()
            .rposition(|header| header.name.as_deref() == section && section.is_some());
        let place = match (section, last_header) {
            (Some(_), Some(header)) => {
                let after = self.headers.get(header).map_or(0, |header| header.end);
                let entries = self
                    .entries
                    .iter()
                    .filter(|entry| entry.header == Some(header));
                Some(entries.map(|entry| entry.end).fold(after, usize::max))
            }
            (Some(_), None) => None,
            (None, _) => Some(
                self.entries
                    .iter()
                    .filter(|entry| self.section_of(entry).is_none())
                    .map(|entry| entry.end)
                    .next_back()
                    .or_else(|| self.first_header_start())
                    .unwrap_or(self.text.len()),
            ),
        };
        let between = self.between(section);
        let line = format!("{key}{between}{written}{end}");
        let (at, added) = match (place, section) {
            (Some(at), _) => (at, line),
            (None, name) => {
                let gap = if self.text.is_empty() || self.text.ends_with(&format!("{end}{end}")) {
                    ""
                } else {
                    end
                };
                let name = qt::escaped_key(name.unwrap_or_default());
                // A section named `General`, in any case, is written after a
                // `%`, so that it is not read as the keys in no section; Qt
                // writes `%General`, which reads back in that case alone, so
                // the name keeps the case it was given.
                let name = if name.eq_ignore_ascii_case("general") {
                    format!("%{name}")
                } else {
                    name
                };
                (self.text.len(), format!("{gap}[{name}]{end}{line}"))
            }
        };
        let ended = at < self.text.len() || self.text.is_empty() || self.text.ends_with('\n');
        let first = if ended { "" } else { end };
        let text = format!("{}{first}{added}{}", self.slice(..at), self.slice(at..));
        (text, at)
    }

    /// Where the first section's header starts, where the file has one.
    fn first_header_start(&self) -> Option<usize> {
        let first = self.headers.first()?;
        let before = self.slice(..first.end);
        let line = before.trim_end_matches(['\n', '\r']);
        Some(
            line.rfind(['\n', '\r'])
                .map_or(0, |at| at.saturating_add(1)),
        )
    }

    /// What a new setting of `section` writes between its key and its
    /// value: what the setting before it in the section writes, or the
    /// last setting of the file, or `=`, which is also what it writes where
    /// that setting's goes over a line end, as one after a last `\\` does.
    fn between(&self, section: Option<&str>) -> &str {
        let of_section = self
            .entries
            .iter()
            .rev()
            .find(|entry| self.section_of(entry) == section);
        of_section
            .or_else(|| self.entries.last())
            .map(|entry| self.slice(entry.between.clone()))
            .filter(|between| !between.contains(['\n', '\r']))
            .unwrap_or("=")
    }

    fn section_of(&self, entry: &Entry) -> Option<&str> {
        self.headers.get(entry.header?)?.name.as_deref()
    }

    fn last(&self, section: Option<&str>, key: &str) -> Option<&Entry> {
        self.entries
            .iter()
            .rev()
            .find(|entry| entry.key == key && self.section_of(entry) == section)
    }

    fn slice<R: std::slice::SliceIndex<str, Output = str>>(&self, range: R) -> &str {
        self.text.get(range).unwrap_or_default()
    }
}

/// The key path of `key` in `section`, refused as [`Kind::Key`] where
/// either is empty.
fn checked<'k>(section: Option<&'k str>, key: &'k str) -> Result<Vec<&'k str>, Error> {
    let asked = steps(section, key);
    if key.is_empty() || section.is_some_and(str::is_empty) {
        return Err(Error::asked(Kind::Key).about(&asked));
    }
    Ok(asked)
}

/// `value` as Qt writes it, refused as [`Kind::Nested`] for a list within
/// a list, which Qt writes only as its binary stream.
fn escaped(value: &Value, section: Option<&str>, key: &str) -> Result<String, Error> {
    qt::escaped(value).map_err(|_| Error::asked(Kind::Nested).about(&steps(section, key)))
}

/// The key path of the key `key` of `section`, as
/// [`path::get`](crate::path::get) reaches it: the section and then the
/// key's groups, or the key whole as one step where it is in no section,
/// since a first step of more is read as a section.
fn steps<'k>(section: Option<&'k str>, key: &'k str) -> Vec<&'k str> {
    match section {
        Some(section) => std::iter::once(section).chain(key.split('/')).collect(),
        None => vec![key],
    }
}

/// The section a header names, as Qt reads it: none for `General` in any
/// case, `General` for `%General`, and the name unescaped otherwise.
fn section(name: &str) -> Option<String> {
    if name.eq_ignore_ascii_case("general") {
        None
    } else if name.eq_ignore_ascii_case("%general") {
        Some(name.get(1..).unwrap_or_default().to_owned())
    } else {
        Some(qt::unescaped_key(name))
    }
}

/// The next line of `text` from byte `at` on, as `readIniLine` reads one:
/// blank lines and comments passed over, and a value in quotes or after a
/// `\` going on over its line end. None where the text holds no more.
fn logical(text: &str, at: usize) -> Option<Logical> {
    let bytes = text.as_bytes();
    let space = |byte: u8| matches!(byte, b' ' | b'\t' | b'\n' | b'\r' | b'\x0B' | b'\x0C');
    let mut start = at;
    while bytes.get(start).copied().is_some_and(space) {
        start = start.saturating_add(1);
    }
    let mut quoted = false;
    let mut equals = None;
    let mut index = start;
    while let Some(&byte) = bytes.get(index) {
        index = index.saturating_add(1);
        match byte {
            b'=' if !quoted && equals.is_none() => equals = Some(index.saturating_sub(1)),
            b'\\' => {
                // The character after a `\` is its, a line end among them,
                // and `\r\n` and `\n\r` are one line end.
                let escaped = bytes.get(index).copied();
                index = index.saturating_add(usize::from(escaped.is_some()));
                let next = bytes.get(index).copied();
                if matches!(
                    (escaped, next),
                    (Some(b'\n'), Some(b'\r')) | (Some(b'\r'), Some(b'\n'))
                ) {
                    index = index.saturating_add(1);
                }
            }
            b'"' => quoted = !quoted,
            b';' if index == start.saturating_add(1) => {
                // A comment that starts a line takes the line, and the line
                // that follows is read in its place.
                while bytes
                    .get(index)
                    .is_some_and(|byte| !matches!(byte, b'\n' | b'\r'))
                {
                    index = index.saturating_add(1);
                }
                while bytes.get(index).copied().is_some_and(space) {
                    index = index.saturating_add(1);
                }
                start = index;
            }
            // A line end ends a line outside quotes, and so does the `;`
            // of a comment after it.
            b'\n' | b'\r' | b';' if !quoted => {
                index = index.saturating_sub(1);
                break;
            }
            _ => {}
        }
    }
    (index > start).then_some(Logical {
        start,
        end: index,
        equals,
    })
}

/// Where the line `end` is on ends, past its line end.
fn after_line(text: &str, end: usize) -> usize {
    let rest = text.get(end..).unwrap_or_default();
    match rest.find(['\n', '\r']) {
        Some(at) if rest.get(at..).is_some_and(|rest| rest.starts_with("\r\n")) => {
            end.saturating_add(at).saturating_add(2)
        }
        Some(at) => end.saturating_add(at).saturating_add(1),
        None => text.len(),
    }
}

/// The setting `line` of `text` holds under the header `header`, where it
/// holds one: it has an `=` and a key before it.
fn entry(text: &str, line: &Logical, header: Option<usize>) -> Option<Entry> {
    let equals = line.equals?;
    let before = text.get(line.start..equals).unwrap_or_default();
    let key = before.trim_matches(BLANK);
    if key.is_empty() {
        return None;
    }
    let after = text
        .get(equals.saturating_add(1)..line.end)
        .unwrap_or_default();
    let value_at = equals.saturating_add(1).saturating_add(
        after
            .len()
            .saturating_sub(after.trim_start_matches([' ', '\t']).len()),
    );
    let value_end = equals
        .saturating_add(1)
        .saturating_add(after.trim_end_matches([' ', '\t']).len());
    let name = line.start.saturating_add(
        before
            .len()
            .saturating_sub(before.trim_start_matches(BLANK).len()),
    );
    Some(Entry {
        header,
        key: qt::unescaped_key(key),
        name: name..name.saturating_add(key.len()),
        value: qt::unescaped(after),
        start: text
            .get(..line.start)
            .unwrap_or_default()
            .rfind(['\n', '\r'])
            .map_or(0, |at| at.saturating_add(1)),
        between: line
            .start
            .saturating_add(before.trim_end_matches(BLANK).len())..value_at,
        raw: value_at..value_end.max(value_at),
        end: after_line(text, line.end),
    })
}

#[cfg(test)]
mod tests;
