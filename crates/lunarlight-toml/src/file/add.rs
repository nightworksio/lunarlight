//! Where a key the file does not have is added: a line in its table's
//! section, an entry in its inline table, or a header of its own, as a
//! person would write it.

use super::Toml;
use crate::document::{How, Scalar};
use crate::value::{Value, dotted};

impl Toml {
    /// The text with the keys `rest` set to `value` within the table
    /// `table`, which holds none of the first: a table or an array of
    /// tables as sections of its own where a header can open it.
    pub(super) fn added(&self, table: usize, rest: &[&str], value: &Value) -> Option<String> {
        let held = self.document.table(table)?;
        // A line of its own can hold a text over lines; an entry of an
        // inline table is kept on its one line.
        let written = value.written(Scalar::Basic);
        let lined = value.written(self.spelt(Scalar::MultiBasic));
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
                    self.line_added(table, &dotted(&keys), &lined)
                }
            }
            // Every other table is one a header can open, and so can one
            // within it.
            _ if value.sectioned() => {
                let at = self.header_at(table);
                let mut keys = self.document.header_path(table);
                keys.extend(rest.iter().map(|step| (*step).to_owned()));
                Some(self.sections_added(at, &mut keys, value))
            }
            How::Root | How::Header | How::Item if rest.len() == 1 => {
                self.line_added(table, &dotted(rest), &lined)
            }
            _ => self.header_added(table, rest, &lined),
        }
    }

    /// The text with each key of `value`, a table, in the table `table`,
    /// which holds none, so that they are read back once, or nothing where
    /// there is no key to write. They are where [`insert`](Self::insert)
    /// puts one after another: in braces where the table is written so, and
    /// otherwise the lines of its keys and then its sections, below its
    /// header.
    pub(super) fn filled(&self, table: usize, value: &Value) -> Option<String> {
        let held = self.document.table(table)?;
        if held.how == How::Inline {
            let braces = self.document.nodes.get(table)?.value.clone();
            return Some(self.spliced(braces, &value.written(Scalar::Basic)));
        }
        let mut keys = self.document.header_path(table);
        let mut lines = String::new();
        let (most, texts) = (self.limits.most_bytes(), self.spelt(Scalar::MultiBasic));
        value.lines_within(&mut keys, self.line_end(), most, texts, &mut lines);
        let at = held.last;
        let ended = self.ended(at);
        (!lines.is_empty()).then(|| self.spliced(at..at, &format!("{ended}{lines}")))
    }

    /// The text with the line `key = written` after the last line that
    /// sets a key within `table`, with that line's indentation.
    pub(super) fn line_added(&self, table: usize, key: &str, written: &str) -> Option<String> {
        let held = self.document.table(table)?;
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
        let end = self.line_end();
        let ended = self.ended(at);
        Some(self.spliced(at..at, &format!("{ended}{indent}{key} = {written}{end}")))
    }

    /// The text with the header of the table `rest` names within `table`,
    /// but for its last step, and the line of that step under it.
    pub(super) fn header_added(
        &self,
        table: usize,
        rest: &[&str],
        written: &str,
    ) -> Option<String> {
        let (key, within) = rest.split_last()?;
        let mut keys = self.document.header_path(table);
        keys.extend(within.iter().map(|step| (*step).to_owned()));
        let end = self.line_end();
        let header = dotted(&keys);
        let key = dotted(&[*key]);
        Some(self.headed(
            self.header_at(table),
            &format!("[{header}]{end}{key} = {written}{end}"),
        ))
    }

    /// Where a header written for a table within `table` goes: at the end
    /// of the file for one within the file's own table, and otherwise
    /// after the last of the run of sections `table` and the tables within
    /// it have.
    pub(super) fn header_at(&self, table: usize) -> usize {
        if table == 0 {
            self.text.len()
        } else {
            self.document.region_end(table)
        }
    }

    /// The text with `value` written at byte `at` as the sections of the
    /// key path `keys`, as [`Value::sections_within`] writes them.
    pub(super) fn sections_added(
        &self,
        at: usize,
        keys: &mut Vec<String>,
        value: &Value,
    ) -> String {
        let mut written = String::new();
        let most = self.limits.most_bytes();
        value.sections_within(keys, self.line_end(), most, &mut written);
        self.headed(at, &written)
    }

    /// The text with `sections`, which start with a header, at byte `at`:
    /// after a blank line, and after a line end where the line before has
    /// none.
    pub(super) fn headed(&self, at: usize, sections: &str) -> String {
        let end = self.line_end();
        let ended = self.ended(at);
        let before = self.slice(..at);
        let blank =
            at <= self.document.start || before.ends_with("\n\n") || before.ends_with("\n\r\n");
        let gap = if blank { "" } else { end };
        self.spliced(at..at, &format!("{ended}{gap}{sections}"))
    }

    /// The text with the entry `key = written` in the inline table
    /// `table`: after its last, or as its only one.
    pub(super) fn entry_added(&self, table: usize, key: &str, written: &str) -> Option<String> {
        let held = self.document.nodes.get(table)?;
        if let Some(last) = held.members.last() {
            return Some(self.spliced(last.end..last.end, &format!(", {key} = {written}")));
        }
        let within = held.value.start.saturating_add(1)..held.value.end.saturating_sub(1);
        Some(self.spliced(within, &format!(" {key} = {written} ")))
    }

    /// The line end a line added at byte `at` needs before it: the file's,
    /// where the text before it is a last line with none.
    pub(super) fn ended(&self, at: usize) -> &'static str {
        let before = self.slice(self.document.start..at);
        if before.is_empty() || before.ends_with('\n') {
            ""
        } else {
            self.line_end()
        }
    }
}
