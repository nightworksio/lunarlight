//! An INI file, read and written as Qt's settings read it, without
//! disturbing it.
//!
//! A program that keeps its settings in an INI file, as every Qt program
//! does through `QSettings`, rewrites the file as it pleases, and a person
//! edits it between. A change to one setting rewrites that setting's value
//! and every other byte stays.
//!
//! A line is a section where it is `[name]`, a setting where it is
//! `key=value`, white space around either part left out, and a comment
//! where it starts with `;` or `#`. Every other line is kept as it is and
//! read as nothing. A setting before the first section is in no section. A
//! section written twice is one section, as Qt reads it, and a key set
//! twice in a section is read where it is set last.
//!
//! Qt keeps a group within a group in the key, its parts parted by `\`:
//! `QSettings` writes `Preferences/WebUI/Port` as the key `WebUI\Port` of
//! the section `[Preferences]`, and a key in no group in `[General]`. A key
//! here is the text before the `=`, `\` and all.
//!
//! A value written wholly between double quotes is the text inside them,
//! `\"` read as `"` and `\\` as `\`; any other value is its text as it is.
//! A value is written as it is where a reader takes it as it is, and in
//! double quotes otherwise: where it has white space at an edge, or holds
//! `"`, `\`, a `,`, which Qt reads as a list, or a `;` or a `#`, which
//! other readers take for a comment.

use std::fmt;
use std::ops::Range;

use crate::lined::{Line, breaks, line_end, lines};
use crate::{Error, Kind, Limits};

/// A section's header, as the file writes it.
#[derive(Clone, PartialEq, Eq)]
struct Header {
    name: String,
    /// Where the line after it starts.
    end: usize,
}

/// One setting, and where it is written.
#[derive(Clone, PartialEq, Eq)]
struct Entry {
    /// The header it stands under, or none before the first.
    header: Option<usize>,
    key: String,
    value: String,
    /// Where its line starts.
    start: usize,
    /// What stands between its key and its value: the `=`, and any white
    /// space beside it.
    between: Range<usize>,
    /// Its value as written, to the end of the line's text.
    raw: Range<usize>,
    /// Where the line after it starts.
    end: usize,
}

/// An INI file: its text, and the sections and settings in it.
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
        let mut headers = Vec::new();
        let mut entries = Vec::new();
        for line in lines(text, limits)? {
            let content = text.get(line.start..line.content).unwrap_or_default();
            let body = content.trim_matches([' ', '\t']);
            if body.is_empty() || body.starts_with([';', '#']) {
                continue;
            }
            if let Some(name) = body
                .strip_prefix('[')
                .and_then(|rest| rest.strip_suffix(']'))
            {
                let name = name.trim_matches([' ', '\t']).to_owned();
                headers.push(Header {
                    name,
                    end: line.end,
                });
                continue;
            }
            if let Some(entry) = entry(text, line, headers.len().checked_sub(1)) {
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
    /// is none, where the file sets it last.
    #[must_use]
    pub fn get(&self, section: Option<&str>, key: &str) -> Option<&str> {
        self.last(section, key).map(|entry| entry.value.as_str())
    }

    /// The name of every section, in the order the file has them, a
    /// section written twice twice.
    pub fn sections(&self) -> impl Iterator<Item = &str> {
        self.headers.iter().map(|header| header.name.as_str())
    }

    /// Every setting, in the order the file has them: its section, its key
    /// and the value it is set to there.
    pub fn settings(&self) -> impl Iterator<Item = (Option<&str>, &str, &str)> {
        self.entries.iter().map(|entry| {
            (
                self.section_of(entry),
                entry.key.as_str(),
                entry.value.as_str(),
            )
        })
    }

    /// Sets `key` in `section`, or in no section, to `value`.
    ///
    /// Where the key is set, its value is rewritten, the white space after
    /// the `=` kept; where it is set more than once, the last. A new key
    /// goes after the last setting of the last header of its section, or
    /// straight after that header, written with the `=` and its spacing as
    /// the setting before it writes them. A key in no section goes after
    /// the last such key, or before the first section. A new section goes
    /// at the end, after a blank line.
    ///
    /// # Errors
    ///
    /// [`Kind::LineBreak`] where the section, the key or the value holds a
    /// line end, [`Kind::Key`] for a section or a key no reader would read
    /// back, and the bounds of the limits it was read within over the file
    /// it would make.
    pub fn set(&mut self, section: Option<&str>, key: &str, value: &str) -> Result<(), Error> {
        if breaks(key) || breaks(value) || section.is_some_and(breaks) {
            return Err(Error::asked(Kind::LineBreak));
        }
        if !is_key(key) || section.is_some_and(|name| !is_name(name)) {
            return Err(Error::asked(Kind::Key));
        }
        let written = written(value);
        let text = if let Some(entry) = self.last(section, key) {
            format!(
                "{}{written}{}",
                self.slice(..entry.raw.start),
                self.slice(entry.raw.end..)
            )
        } else {
            self.added(section, key, &written)
        };
        *self = Self::read(&text, self.limits)?;
        Ok(())
    }

    /// Takes out the line that sets `key` in `section` last, the one
    /// [`set`](Self::set) would rewrite, and keeps the lines around it.
    /// Says whether there was one.
    pub fn remove(&mut self, section: Option<&str>, key: &str) -> bool {
        let Some(entry) = self.last(section, key) else {
            return false;
        };
        let unended = entry.end == self.text.len() && !self.text.ends_with('\n');
        let start = if unended {
            // The last line had no line end, so the one before it goes.
            let before = self.slice(..entry.start);
            before
                .strip_suffix("\r\n")
                .or_else(|| before.strip_suffix('\n'))
                .map_or(entry.start, str::len)
        } else {
            entry.start
        };
        let text = format!("{}{}", self.slice(..start), self.slice(entry.end..));
        // What is left is shorter and has fewer lines, so it reads within
        // the limits the file was read within.
        if let Ok(read) = Self::read(&text, self.limits) {
            *self = read;
        }
        true
    }

    /// The text with `key` set to `written` in `section`, which does not
    /// set it.
    fn added(&self, section: Option<&str>, key: &str, written: &str) -> String {
        let end = line_end(&self.text);
        let last_header = self
            .headers
            .iter()
            .rposition(|header| Some(header.name.as_str()) == section);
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
                    .filter(|entry| entry.header.is_none())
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
                let name = name.unwrap_or_default();
                (self.text.len(), format!("{gap}[{name}]{end}{line}"))
            }
        };
        let ended = at < self.text.len() || self.text.is_empty() || self.text.ends_with('\n');
        let first = if ended { "" } else { end };
        format!("{}{first}{added}{}", self.slice(..at), self.slice(at..))
    }

    /// Where the first section's header starts, where the file has one.
    fn first_header_start(&self) -> Option<usize> {
        let first = self.headers.first()?;
        let before = self.slice(..first.end);
        let line = before.trim_end_matches(['\n', '\r']);
        Some(line.rfind('\n').map_or(0, |at| at.saturating_add(1)))
    }

    /// What a new setting of `section` writes between its key and its
    /// value: what the setting before it in the section writes, or the
    /// last setting of the file, or `=`.
    fn between(&self, section: Option<&str>) -> &str {
        let of_section = self
            .entries
            .iter()
            .rev()
            .find(|entry| self.section_of(entry) == section);
        of_section
            .or_else(|| self.entries.last())
            .map_or("=", |entry| self.slice(entry.between.clone()))
    }

    fn section_of(&self, entry: &Entry) -> Option<&str> {
        let header = self.headers.get(entry.header?)?;
        Some(header.name.as_str())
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

/// The setting `line` of `text` holds under the header `header`, where it
/// holds one.
fn entry(text: &str, line: Line, header: Option<usize>) -> Option<Entry> {
    let content = text.get(line.start..line.content).unwrap_or_default();
    let (before, after) = content.split_once('=')?;
    let key = before.trim_matches([' ', '\t']);
    if key.is_empty() {
        return None;
    }
    let key_end = line
        .start
        .saturating_add(before.trim_end_matches([' ', '\t']).len());
    let equals = line.start.saturating_add(before.len());
    let leading = after
        .len()
        .saturating_sub(after.trim_start_matches([' ', '\t']).len());
    let value_at = equals.saturating_add(1).saturating_add(leading);
    Some(Entry {
        header,
        key: key.to_owned(),
        value: read_value(after),
        start: line.start,
        between: key_end..value_at,
        raw: value_at..line.content,
        end: line.end,
    })
}

/// The value the text after a setting's `=` says: what is between its
/// double quotes, `\"` read as `"` and `\\` as `\`, where it is wholly
/// between them, and otherwise the text, white space at its edges gone.
fn read_value(raw: &str) -> String {
    let text = raw.trim_matches([' ', '\t']);
    let Some(inside) = text.strip_prefix('"') else {
        return text.to_owned();
    };
    let mut value = String::with_capacity(inside.len());
    let mut characters = inside.char_indices();
    while let Some((at, character)) = characters.next() {
        match character {
            '"' if at.saturating_add(1) == inside.len() => return value,
            '"' => break,
            '\\' => match characters.next() {
                Some((_, escaped @ ('"' | '\\'))) => value.push(escaped),
                Some((_, other)) => {
                    value.push('\\');
                    value.push(other);
                }
                None => break,
            },
            other => value.push(other),
        }
    }
    text.to_owned()
}

/// `value` as it is written after a key's `=`: as it is, or in double
/// quotes with `\` and `"` escaped where a reader would take it otherwise.
fn written(value: &str) -> String {
    let quoted = value.starts_with([' ', '\t'])
        || value.ends_with([' ', '\t'])
        || value.contains(['"', '\\', ',', ';', '#']);
    if !quoted {
        return value.to_owned();
    }
    format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
}

/// Whether a reader reads `key` back as the key it is: one that is not
/// empty, has no white space at an edge and no `=`, and does not start as
/// a section or a comment does.
fn is_key(key: &str) -> bool {
    is_name(key) && !key.contains('=') && !key.starts_with(['[', ';', '#'])
}

/// Whether a reader reads `name` back as the section it is: one that is
/// not empty and has no white space at an edge.
fn is_name(name: &str) -> bool {
    !name.is_empty() && name.trim_matches([' ', '\t']) == name
}

#[cfg(test)]
mod tests;
