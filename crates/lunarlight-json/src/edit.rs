//! Edits planned on a document by path, each as the bytes it replaces.
//!
//! Each edit touches only the bytes it must: a new value replaces the old
//! one's bytes and no others, a member that is added or taken out takes one
//! comma and the space beside it, and a key that is renamed keeps its
//! quotes. What is added is written in the document's own style, which
//! [`Style`] reads from it. An edit that would make a
//! text the document's limits refuse is refused instead, so every edit
//! gives a text that reads again.

use std::borrow::Cow;
use std::ops::Range;

use crate::document::{Document, EMPTY, KeySlot, Slot, Step, Value, What};
use crate::new::New;
use crate::plan::{self, Change, Planned, Sort, Spot, Tree};
use crate::style::Style;
use crate::{Edits, Error, Kind, Limits};

impl Document<'_> {
    /// Replaces the value `path` names with `value`, written as this
    /// document writes one. A string stays between its own quotes. A value
    /// that already says what `value` says, however it is written, is left
    /// as it is: `"b"` set to `b` changes nothing.
    ///
    /// # Errors
    ///
    /// [`Kind::NoPath`] or [`Kind::Mismatch`] where the path leads nowhere,
    /// [`Kind::Spelling`] for a number JSON does not spell so or a raw value
    /// that is not one JSON value, and
    /// [`Kind::TooLarge`] or [`Kind::TooDeep`] where the text would pass
    /// the document's limits.
    pub fn set(&self, path: &[Step<'_>], value: &New<'_>) -> Result<Edits, Error> {
        self.planned(plan::set(self, path, value))
    }

    /// Sets the value `path` names, as [`set`](Self::set) does, and adds
    /// the keys on the way that are missing, each as an object within the
    /// one before, in the place [`insert`](Self::insert) chooses.
    ///
    /// # Errors
    ///
    /// As [`set`](Self::set). An index that is missing is [`Kind::NoPath`]:
    /// no element is added to an array.
    pub fn put(&self, path: &[Step<'_>], value: &New<'_>) -> Result<Edits, Error> {
        self.planned(plan::put(self, path, value))
    }

    /// Adds a member of `key` and `value` to the object `path` names, in
    /// the object's own layout: on a line of its own where its members are,
    /// with their indentation and the space they have around their commas.
    ///
    /// Where the object has more than one member and their keys are in
    /// order, the member goes where its key belongs in that order, and
    /// otherwise last.
    ///
    /// # Errors
    ///
    /// [`Kind::NoPath`] or [`Kind::Mismatch`] where the path leads to no
    /// object, [`Kind::KeyExists`] where the object has the key, and as
    /// [`set`](Self::set) for the value.
    pub fn insert(&self, path: &[Step<'_>], key: &str, value: &New<'_>) -> Result<Edits, Error> {
        self.planned(plan::insert(self, path, key, value))
    }

    /// Adds a member as [`insert`](Self::insert) does, at `index` among the
    /// object's members: 0 for the first, and the number of members for
    /// after the last.
    ///
    /// # Errors
    ///
    /// As [`insert`](Self::insert), and [`Kind::NoPath`] where `index` is
    /// past the last member.
    pub fn insert_at(
        &self,
        path: &[Step<'_>],
        index: usize,
        key: &str,
        value: &New<'_>,
    ) -> Result<Edits, Error> {
        self.planned(plan::insert_at(self, path, index, key, value))
    }

    /// Takes out the member or element `path` names, with one comma and the
    /// space between it and its neighbour. Every member of its object with
    /// the same key goes too, so that no value it hid comes back.
    ///
    /// # Errors
    ///
    /// [`Kind::NoPath`] or [`Kind::Mismatch`] where the path leads nowhere,
    /// and [`Kind::NoPath`] for the empty path: the document's own value is
    /// no member or element.
    pub fn remove(&self, path: &[Step<'_>]) -> Result<Edits, Error> {
        self.planned(plan::remove(self, path))
    }

    /// Gives the member `path` names the key `key`, written as this
    /// document writes one, between the key's own quotes.
    ///
    /// # Errors
    ///
    /// [`Kind::NoPath`] or [`Kind::Mismatch`] where the path leads to no
    /// member, [`Kind::KeyExists`] where another member of the object has
    /// `key`, and [`Kind::DuplicateKey`] where another has the key it has:
    /// that one's value would be read in its place.
    pub fn rename(&self, path: &[Step<'_>], key: &str) -> Result<Edits, Error> {
        self.planned(plan::rename(self, path, key))
    }

    /// The bytes `change` replaces, and with what.
    fn planned(&self, change: Planned<Self>) -> Result<Edits, Error> {
        let mut edits = Edits::new();
        match change? {
            Change::None => {}
            Change::Value { at, mut text } => {
                edits.replace(self.slot(at).span.clone(), std::mem::take(&mut *text));
            }
            Change::String { at, mut text } => {
                edits.replace(inside(&self.slot(at).span), std::mem::take(&mut *text));
            }
            Change::Key { at, mut text, .. } => {
                let key = self.slot(at).key.as_ref();
                let span = key.map_or(0..0, |key| inside(&key.span));
                edits.replace(span, std::mem::take(&mut *text));
            }
            Change::Fill {
                object,
                gap,
                member,
                after,
            } => {
                let mut text = gap;
                member.onto(&mut text);
                text.push_str(&after);
                edits.replace(inside(&self.slot(object).span), text);
            }
            Change::Insert {
                object,
                index,
                gap,
                member,
                after,
            } => {
                let mut text = String::new();
                let children = self.children_of(self.slot(object));
                let at = if let Some(next) = children.get(index) {
                    let next = self.slot(*next);
                    // The first keeps the space before it for the new one.
                    if index == 0 {
                        member.onto(&mut text);
                        text.extend([after.as_str(), ",", gap.as_str()]);
                        next.start()
                    } else {
                        text.push_str(&gap);
                        member.onto(&mut text);
                        text.extend([after.as_str(), ","]);
                        next.gap
                    }
                } else {
                    text.extend([after.as_str(), ",", gap.as_str()]);
                    member.onto(&mut text);
                    children.last().map_or(0, |last| self.slot(*last).span.end)
                };
                edits.replace(at..at, text);
            }
            Change::Remove { holder, children } => self.taken_out(holder, &children, &mut edits),
        }
        Ok(edits)
    }

    /// Takes `removed`, children of the value at `holder` in their order,
    /// out of the text, each run of them that are next to each other at
    /// once.
    fn taken_out(&self, holder: usize, removed: &[usize], edits: &mut Edits) {
        let holder = self.slot(holder);
        let children = self.children_of(holder);
        let beside = |one: &usize, next: &usize| {
            self.slot(*one).index.saturating_add(1) == self.slot(*next).index
        };
        // A run has a first and a last, which may be the same.
        let runs = removed.chunk_by(beside);
        for (from, to) in runs.filter_map(|run| Some((*run.first()?, *run.last()?))) {
            let (from, to) = (self.slot(from), self.slot(to));
            let next = children.get(to.index.saturating_add(1));
            let range = match (from.index, next.map(|next| self.slot(*next))) {
                (0, None) => holder.span.start.saturating_add(1)..to.span.end,
                (0, Some(next)) => from.start()..next.start(),
                (_, None) => from.gap.saturating_sub(1)..to.span.end,
                (_, Some(next)) => from.gap.saturating_sub(1)..next.gap.saturating_sub(1),
            };
            edits.replace(range, "");
        }
    }

    /// The value at `at` of the list. Every place an edit is planned at is
    /// one, so the `null` in no bytes stands for none.
    fn slot(&self, at: usize) -> &Slot {
        self.nodes.get(at).unwrap_or(&EMPTY)
    }
}

/// The bytes of `span` within its first and last: what is between quotes or
/// brackets.
fn inside(span: &Range<usize>) -> Range<usize> {
    span.start.saturating_add(1)..span.end.saturating_sub(1)
}

/// Each value by its place in the document's list.
impl Tree for Document<'_> {
    type At = usize;

    fn root(&self) -> usize {
        0
    }

    fn sort(&self, at: usize) -> Sort {
        match self.slot(at).what {
            What::Object(_) => Sort::Object,
            What::Array(_) => Sort::Array,
            What::String(_) => Sort::String,
            What::Null | What::Bool(_) | What::Number => Sort::Word,
        }
    }

    fn says(&self, at: usize, value: &New<'_>) -> bool {
        match (self.node(at).map(|node| node.value()), value) {
            (Some(Value::Null), New::Null) => true,
            (Some(Value::Bool(old)), New::Bool(new)) => old == *new,
            (Some(Value::Number(old)), New::Number(new)) => old == new.written(),
            (Some(Value::String(old)), New::String(new)) => old == *new,
            _ => false,
        }
    }

    fn width(&self, at: usize) -> usize {
        self.slot(at).span.len()
    }

    fn key_width(&self, at: usize) -> usize {
        self.slot(at).key.as_ref().map_or(0, |key| key.span.len())
    }

    fn count(&self, at: usize) -> usize {
        self.children_of(self.slot(at)).len()
    }

    fn child(&self, at: usize, index: usize) -> Option<usize> {
        self.children_of(self.slot(at)).get(index).copied()
    }

    fn members(&self, at: usize, key: &str) -> Cow<'_, [usize]> {
        let children = self.children_of(self.slot(at)).iter().copied();
        let has = |child: &usize| self.name(*child) == Some(key);
        Cow::Owned(children.filter(has).collect())
    }

    fn ordered(&self, at: usize, key: &str) -> usize {
        let children = self.children_of(self.slot(at));
        let keys: Vec<Option<&str>> = children.iter().map(|child| self.name(*child)).collect();
        if keys.len() > 1 && keys.is_sorted() {
            // A key the object has is refused before, so the search finds
            // where it goes.
            keys.binary_search(&Some(key)).unwrap_or_else(|at| at)
        } else {
            keys.len()
        }
    }

    fn gap(&self, at: usize) -> &str {
        let slot = self.slot(at);
        self.slice(slot.gap..slot.start())
    }

    fn after(&self, at: usize) -> &str {
        let slot = self.slot(at);
        let holder = slot.parent.map_or(&EMPTY, |holder| self.slot(holder));
        let next = self.children_of(holder).get(slot.index.saturating_add(1));
        next.map_or("", |next| {
            self.slice(slot.span.end..self.slot(*next).gap.saturating_sub(1))
        })
    }

    fn style(&self) -> Style<'_> {
        self.style
    }

    fn size(&self) -> usize {
        self.text.len()
    }

    fn limits(&self) -> Limits {
        self.limits
    }

    fn refuse(&self, kind: Kind, spot: Spot<usize>) -> Error {
        let at = match spot {
            Spot::Gap(at) => self.slot(at).gap,
            Spot::Start(at) => self.slot(at).start(),
            Spot::Key(at) => self.slot(at).start().saturating_add(1),
            Spot::Value(at) => self.slot(at).span.start,
            Spot::Inside(at) => self.slot(at).span.start.saturating_add(1),
            Spot::End(at) => self.slot(at).span.end,
        };
        Error::new(kind, self.text, at)
    }
}

impl Document<'_> {
    /// What the key of the member at `at` says.
    fn name(&self, at: usize) -> Option<&str> {
        let KeySlot { name, .. } = self.slot(at).key.as_ref()?;
        Some(self.string(*name))
    }
}

#[cfg(test)]
mod tests;
