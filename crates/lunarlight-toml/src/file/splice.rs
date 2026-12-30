//! A section of another TOML file, or an item of its array of tables,
//! written into this one with its own bytes.

use std::ops::Range;

use super::{Toml, steps};
use crate::document::{How, Shape, Walk};
use crate::value::dotted;
use crate::{Error, Kind};

/// Where the bytes of a section spliced in go.
enum Into {
    /// In place of the table or the item at `node`, from the byte `at`
    /// its first section starts at.
    Over { node: usize, at: usize },
    /// After a blank line at the byte `at`.
    After { at: usize },
}

impl Toml {
    /// Writes the table at `from_path` of the file `from`, a table a header
    /// opens or an item of an array of tables, into this file at `path`,
    /// with its own bytes: its header, its comments, its blank lines, its
    /// layout and the order of its keys, and every section of a table
    /// within it, so that a preset another file holds is taken over as its
    /// author wrote it.
    ///
    /// Each header of what is taken is written again with its key path at
    /// `path` in place of its key path at `from_path`, and every other
    /// byte of it stays. Its own header is `[path]` where it goes as a
    /// table, and `[[path]]` where it goes as an item of an array of
    /// tables: over an item, onto an array of tables, or, where the file
    /// has nothing at `path`, as the item it was in `from`.
    ///
    /// - Over a table a header opens, or one only named on the way to
    ///   another's header, or over an item of an array of tables, it
    ///   replaces that table in place: the table's sections are taken out
    ///   and what is spliced written where the first of them started.
    /// - Onto an array of tables it is the array's last item, after the run
    ///   of sections of the last item and the tables within it.
    /// - Where the file has nothing at `path`, it goes where
    ///   [`put`](Self::put) writes a table, after a blank line.
    ///
    /// Over any other value it is refused, and the value stays: an array,
    /// an array of inline tables, `routes = [{ … }]`, among them, which
    /// [`sectioned`](Self::sectioned) tells from an array of tables, an
    /// inline table, a table dotted keys write, and a value of one line. A
    /// caller that means to write the sections in its place
    /// [`remove`](Self::remove)s it first.
    ///
    /// A last line with no line end is given the file's.
    ///
    /// # Errors
    ///
    /// [`Kind::NoSource`] and [`Kind::SourceMismatch`], where
    /// [`set`](Self::set) would refuse `from_path` as [`Kind::NoPath`] and
    /// [`Kind::Mismatch`], about `from` and in its text, and
    /// [`Kind::SourceMismatch`] where what it names is no table a header
    /// opens and no item of an array of tables: kinds of their own, so that
    /// a caller knows which of the two files the place is in. As for
    /// [`set`](Self::set) about this file where `path` is empty or steps
    /// into a value of another kind, and [`Kind::Mismatch`] where it names a
    /// value that is neither a table a header can open nor an array of
    /// tables, or is within one, an inline table, a table dotted keys write
    /// or an array, which no header can open.
    ///
    /// The bounds of the limits this file was read within over the file it
    /// would make, and a refusal of what it would make as
    /// [`read`](Self::read) refuses a file, a key the spliced table and the
    /// file both define, or a table defined twice, among it, at its byte in
    /// that text.
    pub fn splice<S: AsRef<str>, F: AsRef<str>>(
        &mut self,
        path: &[S],
        from: &Self,
        from_path: &[F],
    ) -> Result<(), Error> {
        let path = steps(path);
        let from_steps = steps(from_path);
        let source = from.source(&from_steps)?;
        let from_item = match from.document.table(source).map(|table| table.how) {
            Some(How::Header) => false,
            Some(How::Item) => true,
            _ => return Err(from.refusal(Kind::SourceMismatch, source, &from_steps)),
        };
        let (into, item, keys) = if let Walk::Missing { table, depth } = self.document.walk(&path) {
            if !self.headed_table(table) {
                return Err(self.refusal(Kind::Mismatch, table, &path));
            }
            let mut keys = self.document.header_path(table);
            keys.extend(path.iter().skip(depth).map(|step| (*step).to_owned()));
            let at = self.header_at(table);
            (Into::After { at }, from_item, keys)
        } else {
            let node = self.found(&path)?;
            let keys = self.document.header_path(node);
            match self.document.nodes.get(node).map(|held| &held.shape) {
                Some(Shape::Table(table)) if matches!(table.how, How::Header | How::Implicit) => {
                    let at = self.first_section(node);
                    (Into::Over { node, at }, false, keys)
                }
                Some(Shape::Table(table)) if table.how == How::Item => {
                    let at = self.first_section(node);
                    (Into::Over { node, at }, true, keys)
                }
                Some(Shape::Tables(_)) => {
                    let at = self.document.region_end(node);
                    (Into::After { at }, true, keys)
                }
                // Any other value is what the file says at `path`, an array
                // of inline tables among it, which the sections would take
                // the place of: a caller that means to replace it says so,
                // and takes it out first.
                _ => return Err(self.refusal(Kind::Mismatch, node, &path)),
            }
        };
        let end = self.line_end();
        let spliced = from.taken_out(source, &keys, item, end);
        let text = match into {
            Into::After { at } => self.headed(at, &spliced),
            Into::Over { node, at } => {
                // Every byte the table's sections hold is at or after the
                // first of them, so what comes before it is as it was.
                let mut text = self.slice(..at).to_owned();
                text.push_str(&spliced);
                let mut kept = at;
                for range in self.document.removal(&[node]) {
                    text.push_str(self.slice(kept..range.start.max(kept)));
                    kept = kept.max(range.end);
                }
                text.push_str(self.slice(kept..));
                text
            }
        };
        self.made(&text)
    }

    /// Whether the table `table` is one a header can open a table within:
    /// the file's own, a header's, an item, or one only named on the way.
    fn headed_table(&self, table: usize) -> bool {
        self.document.table(table).is_some_and(|held| {
            matches!(
                held.how,
                How::Root | How::Header | How::Item | How::Implicit
            )
        })
    }

    /// The byte the first section of the table `node` starts at.
    fn first_section(&self, node: usize) -> usize {
        self.document
            .runs(node)
            .first()
            .map_or(self.text.len(), |run| run.start)
    }

    /// The bytes of every section within the table `source`, each run of
    /// them in the order the file writes them, with each header's key path
    /// to `source` written as `keys`, and its own header as `[keys]`, or
    /// `[[keys]]` where it is an `item`. A run that ends the text with no
    /// line end is given `end`.
    fn taken_out(&self, source: usize, keys: &[String], item: bool, end: &str) -> String {
        let header = dotted(keys);
        let own = self.document.table(source).and_then(|table| table.header);
        // A header names an item by its array of tables, which is the node
        // each header within the item names on its way.
        let by = match self.document.table(source).map(|table| table.how) {
            Some(How::Item) => self
                .document
                .nodes
                .get(source)
                .and_then(|held| held.parent)
                .unwrap_or(source),
            _ => source,
        };
        let names = self
            .document
            .nodes
            .get(by)
            .map(|held| held.names.clone())
            .unwrap_or_default();
        let mut out = String::new();
        for run in self.ordered(source, item) {
            let mut kept = run.start;
            for name in names.iter().filter(|name| run.contains(&name.start)) {
                let line = self
                    .slice(..name.start)
                    .rfind('\n')
                    .map_or(0, |at| at.saturating_add(1));
                let (written, with) = if Some(line) == own {
                    let brackets = self.brackets(line, name.end);
                    let (opens, closes) = if item { ("[[", "]]") } else { ("[", "]") };
                    (brackets, format!("{opens}{header}{closes}"))
                } else {
                    (self.first_key(line)..name.end, header.clone())
                };
                out.push_str(self.slice(kept..written.start.max(kept)));
                out.push_str(&with);
                kept = kept.max(written.end);
            }
            out.push_str(self.slice(kept..run.end));
            if !out.ends_with('\n') {
                out.push_str(end);
            }
        }
        out
    }

    /// The runs of the sections within the table `source`, as
    /// [`taken_out`](Self::taken_out) writes them: in the order the file
    /// writes them, but for an `item` its own section first, since a
    /// section of a table within an item before the item's own header
    /// would be read as within the item before it.
    fn ordered(&self, source: usize, item: bool) -> Vec<Range<usize>> {
        let runs = self.document.runs(source);
        let own = self
            .document
            .table(source)
            .and_then(|table| table.header.map(|header| header..table.last));
        let Some(own) =
            own.filter(|own| item && runs.first().is_some_and(|run| run.start != own.start))
        else {
            return runs;
        };
        let mut ordered = vec![own.clone()];
        for run in runs {
            if run.contains(&own.start) {
                ordered.push(run.start..own.start);
                ordered.push(own.end..run.end);
            } else {
                ordered.push(run);
            }
        }
        ordered.retain(|run| !run.is_empty());
        ordered
    }

    /// The bytes of a header line starting at `line` from its first
    /// bracket to its last, the key path ending at `keys_end` between them.
    fn brackets(&self, line: usize, keys_end: usize) -> Range<usize> {
        let open = line.saturating_add(self.spaces_at(line));
        let after = keys_end.saturating_add(self.spaces_at(keys_end));
        let count = if self.slice(open..).starts_with("[[") {
            2
        } else {
            1
        };
        open..after.saturating_add(count)
    }

    /// The byte the first key of the header line starting at `line` starts
    /// at, past its brackets and the spaces around them.
    fn first_key(&self, line: usize) -> usize {
        let mut at = line.saturating_add(self.spaces_at(line));
        let brackets = self
            .slice(at..)
            .bytes()
            .take(2)
            .take_while(|&byte| byte == b'[')
            .count();
        at = at.saturating_add(brackets);
        at.saturating_add(self.spaces_at(at))
    }

    /// How many spaces and tabs the text holds from byte `at` on.
    fn spaces_at(&self, at: usize) -> usize {
        self.slice(at..)
            .bytes()
            .take_while(|&byte| matches!(byte, b' ' | b'\t'))
            .count()
    }
}
