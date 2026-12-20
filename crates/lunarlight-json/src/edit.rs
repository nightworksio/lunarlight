//! Edits planned on a document by path, each as the bytes it replaces.
//!
//! Each edit touches only the bytes it must: a new value replaces the old
//! one's bytes and no others, a member that is added or taken out takes one
//! comma and the space beside it, and a key that is renamed keeps its
//! quotes. What is added is written in the document's own style, which
//! [`Style`](crate::style::Style) reads from it. An edit that would make a
//! text the document's limits refuse is refused instead, so every edit
//! gives a text that reads again.

use crate::document::{Document, Node, Slot, Step, Value};
use crate::new::New;
use crate::style::{Style, line};
use crate::{Edits, Error, Kind, Limits, Options, parse};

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
        let node = self.resolve(path)?;
        let at = node.span().start;
        self.check(value, node.depth(), at)?;
        if same(node, value) {
            return Ok(Edits::new());
        }
        let mut edits = Edits::new();
        let span = node.span();
        if let (Value::String(_), New::String(text)) = (node.value(), value) {
            let mut inside = String::new();
            self.style.escape(text, &mut inside);
            edits.replace(
                span.start.saturating_add(1)..span.end.saturating_sub(1),
                inside,
            );
        } else {
            let mut spelled = String::new();
            self.style
                .spell(value, &self.lead(node.slot()), &mut spelled);
            edits.replace(span, spelled);
        }
        self.bounded(edits)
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
        let mut node = self.root();
        for (taken, step) in path.iter().enumerate() {
            match step_into(node, *step) {
                Ok(next) => node = next,
                Err(Kind::NoPath) => {
                    let at = node.span().start;
                    let Step::Key(key) = step else {
                        return Err(self.error(Kind::NoPath, at));
                    };
                    let rest = path.get(taken.saturating_add(1)..).unwrap_or_default();
                    let keys: Option<Vec<&str>> = rest
                        .iter()
                        .map(|step| match step {
                            Step::Key(key) => Some(*key),
                            Step::Index(_) => None,
                        })
                        .collect();
                    let keys = keys.ok_or_else(|| self.error(Kind::NoPath, at))?;
                    self.check(
                        value,
                        node.depth().saturating_add(1).saturating_add(keys.len()),
                        at,
                    )?;
                    let place = ordered(node, key);
                    return self.add(node, place, key, |style, lead, out| {
                        style.chain(&keys, value, lead, out);
                    });
                }
                Err(kind) => return Err(self.error(kind, node.span().start)),
            }
        }
        self.set(path, value)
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
        let object = self.object(path, key)?;
        self.insert_into(object, ordered(object, key), key, value)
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
        let object = self.object(path, key)?;
        if index > self.children_of(object.slot()).len() {
            return Err(self.error(Kind::NoPath, object.span().start));
        }
        self.insert_into(object, index, key, value)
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
        let node = self.resolve(path)?;
        let Some(parent) = node.parent() else {
            return Err(self.error(Kind::NoPath, node.span().start));
        };
        let name = node.key().map(|key| key.name());
        let slots: Vec<&Slot> = parent.children().map(|child| child.slot()).collect();
        let removed: Vec<bool> = parent
            .children()
            .map(|child| match name {
                Some(name) => child.key().is_some_and(|key| key.name() == name),
                None => child.index() == node.index(),
            })
            .collect();
        let open = parent.span().start.saturating_add(1);
        let mut edits = Edits::new();
        // A run is of places among the children, each of which has a slot.
        let ran = runs(&removed).into_iter().filter_map(|(first, last)| {
            let after = slots.get(last.saturating_add(1));
            Some((first, slots.get(first)?, slots.get(last)?, after))
        });
        for (first, from, to, after) in ran {
            let range = match (first, after) {
                (0, None) => open..to.span.end,
                (0, Some(next)) => from.start()..next.start(),
                (_, None) => from.gap.saturating_sub(1)..to.span.end,
                (_, Some(next)) => from.gap.saturating_sub(1)..next.gap.saturating_sub(1),
            };
            edits.replace(range, "");
        }
        Ok(edits)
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
        let node = self.resolve(path)?;
        let at = node.span().start;
        let (Some(old), Some(parent)) = (node.key(), node.parent()) else {
            let kind = if node.parent().is_some() {
                Kind::Mismatch
            } else {
                Kind::NoPath
            };
            return Err(self.error(kind, at));
        };
        if old.name() == key {
            return Ok(Edits::new());
        }
        // The parent of a member is an object, whose every child has a key.
        let siblings = parent.children().filter(|sibling| *sibling != node);
        for other in siblings.filter_map(|sibling| sibling.key()) {
            if other.name() == key {
                return Err(self.error(Kind::KeyExists, other.span().start));
            }
            if other.name() == old.name() {
                return Err(self.error(Kind::DuplicateKey, other.span().start));
            }
        }
        let span = old.span();
        let mut inside = String::new();
        self.style.escape(key, &mut inside);
        let mut edits = Edits::new();
        edits.replace(
            span.start.saturating_add(1)..span.end.saturating_sub(1),
            inside,
        );
        self.bounded(edits)
    }

    /// The value `path` names.
    fn resolve(&self, path: &[Step<'_>]) -> Result<Node<'_>, Error> {
        path.iter().try_fold(self.root(), |node, step| {
            step_into(node, *step).map_err(|kind| self.error(kind, node.span().start))
        })
    }

    /// The object `path` names, which has no member of `key`.
    fn object(&self, path: &[Step<'_>], key: &str) -> Result<Node<'_>, Error> {
        let node = self.resolve(path)?;
        let Value::Object(object) = node.value() else {
            return Err(self.error(Kind::Mismatch, node.span().start));
        };
        if let Some(member) = object.get(key) {
            let at = member
                .key()
                .map_or(member.span().start, |key| key.span().start);
            return Err(self.error(Kind::KeyExists, at));
        }
        Ok(node)
    }

    /// Adds a member of `key` and `value` at `index` of `object`.
    fn insert_into(
        &self,
        object: Node<'_>,
        index: usize,
        key: &str,
        value: &New<'_>,
    ) -> Result<Edits, Error> {
        self.check(value, object.depth().saturating_add(1), object.span().start)?;
        self.add(object, index, key, |style, lead, out| {
            style.spell(value, lead, out);
        })
    }

    /// Adds a member of `key` at `index` of `object`, whose value `write`
    /// writes where the space before the member is the lead it is given.
    fn add(
        &self,
        object: Node<'_>,
        index: usize,
        key: &str,
        write: impl FnOnce(&Style, &str, &mut String),
    ) -> Result<Edits, Error> {
        let style = &self.style;
        let member = |lead: &str| {
            let mut member = style.quote(key);
            member.push_str(&style.colon);
            write(style, lead, &mut member);
            member
        };
        let slots: Vec<&Slot> = object.children().map(|child| child.slot()).collect();
        let span = object.span();
        let mut edits = Edits::new();
        let (Some(first), Some(last)) = (slots.first(), slots.last()) else {
            let lead = self.lead(object.slot());
            let inside = style.inside(&lead);
            let text = inside.clone() + &member(&inside) + style.end(&lead);
            edits.replace(
                span.start.saturating_add(1)..span.end.saturating_sub(1),
                text,
            );
            return self.bounded(edits);
        };
        let (after, before) = self.separator(&slots, index);
        if index >= slots.len() {
            let text = format!("{after},{before}{}", member(&before));
            edits.replace(last.span.end..last.span.end, text);
        } else if index == 0 {
            let lead = line(self.slice(first.gap..first.start()));
            let text = format!("{}{after},{before}", member(lead));
            edits.replace(first.start()..first.start(), text);
        } else if let Some(next) = slots.get(index) {
            let text = format!("{before}{}{after},", member(&before));
            edits.replace(next.gap..next.gap, text);
        }
        self.bounded(edits)
    }

    /// The space after and before the comma nearest `index` among `slots`,
    /// each from its last line on. Where there is no comma, there is none
    /// after, and the space before is that after the opening bracket, or,
    /// where that is on one line, what follows the document's first comma
    /// on one line.
    fn separator(&self, slots: &[&Slot], index: usize) -> (String, String) {
        let at = index.clamp(1, slots.len().saturating_sub(1).max(1));
        if let (Some(previous), Some(next)) = (slots.get(at.saturating_sub(1)), slots.get(at)) {
            let after = self.slice(previous.span.end..next.gap.saturating_sub(1));
            let before = self.slice(next.gap..next.start());
            (line(after).to_owned(), line(before).to_owned())
        } else {
            let before = slots
                .first()
                .map(|first| line(self.slice(first.gap..first.start())))
                .unwrap_or_default();
            let before = match &self.style.comma {
                Some(comma) if !before.contains('\n') => comma.clone(),
                _ => before.to_owned(),
            };
            (String::new(), before)
        }
    }

    /// What is before the member or element whose value is at `slot`, from
    /// its last line on. For the document's own value, which has none, the
    /// document's line end, or nothing where it is one line.
    fn lead(&self, slot: &Slot) -> String {
        if slot.parent.is_none() {
            return self.style.lead.clone();
        }
        line(self.slice(slot.gap..slot.start())).to_owned()
    }

    /// Refuses `value` where it is no JSON, or would nest deeper than the
    /// limits allow with `around` arrays and objects around it.
    ///
    /// A raw value is read as a document of its own, with the room in depth
    /// its place leaves, and must be one value with nothing around it, not
    /// even space: what is added is laid out by this document, and a raw
    /// value's inside is the only layout it keeps.
    fn check(&self, value: &New<'_>, around: usize, at: usize) -> Result<(), Error> {
        let measure = value.measure();
        if !measure.spelled {
            return Err(self.error(Kind::Spelling, at));
        }
        let limit = self.limits.most_depth();
        if around.saturating_add(measure.depth) > limit {
            return Err(self.error(Kind::TooDeep { limit }, at));
        }
        for (text, depth) in measure.raw {
            // The check above holds `around + depth` within the limit,
            // since a raw value is within `depth` of the arrays and objects
            // the value has.
            let room = limit.saturating_sub(around.saturating_add(depth));
            let limits = Limits::default()
                .bytes(self.limits.most_bytes())
                .depth(room);
            let kind = match parse(text, &Options::new().limits(limits)) {
                Ok(read) if read.root().span() == (0..text.len()) => continue,
                Ok(_) => Kind::Spelling,
                Err(error) => match error.reason() {
                    Kind::TooDeep { .. } => Kind::TooDeep { limit },
                    Kind::TooLarge { limit } => Kind::TooLarge { limit },
                    _ => Kind::Spelling,
                },
            };
            return Err(self.error(kind, at));
        }
        Ok(())
    }

    /// `edits`, unless they make the text longer than the limits allow.
    fn bounded(&self, edits: Edits) -> Result<Edits, Error> {
        let limit = self.limits.most_bytes();
        if edits.length_after(self.text.len()) > limit {
            let at = edits
                .replacements()
                .first()
                .map_or(0, |replacement| replacement.range().start);
            return Err(self.error(Kind::TooLarge { limit }, at));
        }
        Ok(edits)
    }

    fn error(&self, kind: Kind, at: usize) -> Error {
        Error::new(kind, self.text, at)
    }
}

/// The value one `step` into `node`, or what is wrong with the step.
fn step_into<'a>(node: Node<'a>, step: Step<'_>) -> Result<Node<'a>, Kind> {
    match (step, node.value()) {
        (Step::Key(key), Value::Object(object)) => object.get(key).ok_or(Kind::NoPath),
        (Step::Index(index), Value::Array(array)) => array.get(index).ok_or(Kind::NoPath),
        _ => Err(Kind::Mismatch),
    }
}

/// Where a member of `key` goes among those of `object`: where it belongs
/// when there are more than one and their keys are in order, and otherwise
/// after the last.
fn ordered(object: Node<'_>, key: &str) -> usize {
    let keys: Vec<&str> = object.children().map(|child| child.name()).collect();
    if keys.len() > 1 && keys.is_sorted() {
        // The key is none of theirs, so a search for it ends where it
        // belongs among them.
        match keys.binary_search(&key) {
            Ok(at) | Err(at) => at,
        }
    } else {
        keys.len()
    }
}

/// Whether `node` already says what `value` says.
fn same(node: Node<'_>, value: &New<'_>) -> bool {
    match (node.value(), value) {
        (Value::Null, New::Null) => true,
        (Value::Bool(old), New::Bool(new)) => old == *new,
        (Value::Number(old), New::Number(new)) | (Value::String(old), New::String(new)) => {
            old == *new
        }
        _ => false,
    }
}

/// Each run of `true` in `marks`, as its first and last index.
fn runs(marks: &[bool]) -> Vec<(usize, usize)> {
    let mut runs: Vec<(usize, usize)> = Vec::new();
    for (index, marked) in marks.iter().enumerate() {
        if !*marked {
            continue;
        }
        match runs.last_mut() {
            Some((_, last)) if last.saturating_add(1) == index => *last = index,
            _ => runs.push((index, index)),
        }
    }
    runs
}

#[cfg(test)]
mod tests;
