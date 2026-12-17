//! Credentials in XML.

use std::collections::BTreeMap;

use super::{Fields, Found, is_name, is_word, position};
use crate::keys::Keys;
use crate::{scan, spared};

/// The elements of one line that are named for a key and have not ended.
///
/// An element is known for one by its end, because `<token>` alone is how a
/// manual writes a place for one. Nothing looks ahead for that end: where it
/// comes, it finds where its element started.
#[derive(Default)]
pub(super) struct Tags {
    started: BTreeMap<usize, usize>,
    /// The last tag of the line so far, where an element starts with it.
    last: Option<(usize, usize)>,
}

impl Tags {
    /// The value that ends with the tag at `at`, where it ends one.
    ///
    /// A look from here ends at the next tag.
    pub(super) fn read(
        &mut self,
        fields: &Fields,
        line: &[u8],
        at: usize,
        keys: &Keys,
        references: Option<&Keys>,
    ) -> Option<Found> {
        self.last = None;
        let tag = line.get(at.saturating_add(1)..)?;
        // JSON may write the slash as `\/`.
        let slash = scan::run(tag, |byte| matches!(byte, b'\\' | b'/'));
        let name = tag.get(slash..)?;
        let mut end = scan::run(name, is_name);
        let mut start = 0;
        if name.get(end) == Some(&b':') {
            start = end.saturating_add(1);
            end = start.saturating_add(scan::run(name.get(start..)?, is_name));
        }
        let (key, named) = position(name.get(start..end)?, 0, keys)?;
        if slash > 0 {
            let start = self.started.remove(&key)?;
            let value = line.get(start..at)?;
            fields.real(value, 0..value.len())?;
            let shown = value.trim_ascii().is_empty() || spared::named(references, named, value);
            return (!shown).then(|| Found::new(key, start..at));
        }
        let close = end.saturating_add(scan::run(name.get(end..)?, |byte| {
            !matches!(byte, b'<' | b'>')
        }));
        let empty = name.get(..close)?.ends_with(b"/");
        if name.get(close) == Some(&b'>') && !empty {
            let start = at.saturating_add(1).saturating_add(close).saturating_add(1);
            self.started.insert(key, start);
            self.last = Some((key, start));
        }
        None
    }

    /// What follows the last tag of `line`, where the line was cut short within
    /// a value.
    pub(super) fn unfinished(&self, fields: &Fields, line: &[u8]) -> Option<Found> {
        let (key, start) = self.last?;
        let text = line.get(start..)?;
        let end = scan::run(text, is_word);
        // Nothing is random that is not there.
        fields
            .is_random(text.get(..end)?)
            .then(|| Found::new(key, start..start.saturating_add(end)))
    }
}
