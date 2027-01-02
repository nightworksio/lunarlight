//! A JSON text while it is edited: a tree each edit changes in place.
//!
//! A [`Session`](crate::Session) plans each edit on the text as the edits
//! before it left it. Reading the text again for each would take time for
//! all of it each time, however small the edit, so what is read once is kept
//! here and changed: an edit takes time for what it writes and what it takes
//! out, and for the depth of the value it is made at.
//!
//! No byte is ever moved. A [`Live`] text has one store, the text as it was
//! given with what the edits added after it, and each value knows where in
//! the store each part of it is. Whether a byte was in the text as it was
//! given is where it is in the store.

mod extent;
mod node;
mod order;

use std::borrow::Cow;
use std::collections::BTreeMap;

use lunarlight_lines::Refusal;
use zeroize::Zeroizing;

use crate::document::{Document, What as Read};
use crate::new::New;
use crate::plan::{Change, Member, Sort, Spot, Tree};
use crate::scan;
use crate::style::{Marks, Shown, Style, Tally};
use crate::{Error, Kind, Limits, Options, parse};
use extent::Extent;
use node::{Holder, Key, Name, Node, Quoted, Space, Span, What};
use order::{Links, Nodes, Side};

/// A JSON text that is edited in place.
pub(crate) struct Live {
    /// The text as it was given, and after it each text an edit added. It is
    /// wiped when it is let go of, and when it is moved to more room.
    store: Zeroizing<String>,
    /// How much of the store is the text as it was given.
    given: usize,
    /// Every value, the document's own first.
    nodes: Nodes,
    /// What the strings in the text show of how it writes them.
    tally: Tally,
    options: Options,
}

impl Live {
    /// `document`, read with `options`, to be edited.
    pub(crate) fn new(document: &Document<'_>, options: &Options) -> Self {
        let text = document.text();
        let mut live = Self {
            store: Zeroizing::new(text.to_owned()),
            given: text.len(),
            nodes: Nodes::default(),
            tally: Tally::default(),
            options: *options,
        };
        let root = document.root().span();
        // The space around the document's own value is no other's, a byte
        // order mark with that before it.
        let gap = Span {
            start: 0,
            end: root.start,
        };
        let mut node = live.node(true, live.space(gap), None);
        let after = live.space(Span {
            start: root.end,
            end: text.len(),
        });
        (node.after, node.tail) = (after.span, after.extent);
        live.nodes.push(node);
        live.write(live.root(), document, 0);
        live
    }

    /// How many bytes it holds: the text as it was given, and each text an
    /// edit added.
    pub(crate) fn held(&self) -> usize {
        self.store.len()
    }

    /// The text as it was given.
    pub(crate) fn given(&self) -> &str {
        self.store.get(..self.given).unwrap_or_default()
    }

    /// Each part of the text in order, as its bytes and, where it is of the
    /// text as it was given, where it is in that.
    pub(crate) fn parts<'l>(&'l self, mut visit: impl FnMut(&'l str, Option<usize>)) {
        let mut part = |span: Span| {
            // No bytes are nowhere in the text as it was given.
            if span.len() > 0 {
                let kept = span.start < self.given;
                visit(self.slice(span), kept.then_some(span.start));
            }
        };
        self.walk(self.root(), |_, node, step| {
            if step != Step::Out {
                part(node.gap.span);
                if let Some(key) = &node.key {
                    key.quoted.spans().into_iter().for_each(&mut part);
                    part(key.colon);
                }
                match &node.what {
                    What::Word(span) => part(*span),
                    What::String(quoted) => quoted.spans().into_iter().for_each(&mut part),
                    What::Holder(holder) => part(Span::byte(holder.open)),
                }
            }
            if step != Step::Into {
                if let What::Holder(holder) = &node.what {
                    holder.end.iter().rev().copied().for_each(&mut part);
                    part(Span::byte(holder.close));
                }
                part(node.after);
                if let Some(comma) = node.comma {
                    part(Span::byte(comma));
                }
            }
        });
    }

    /// Makes `change`, which was planned on the text as it is now.
    pub(crate) fn make(&mut self, change: Change<usize>) -> Result<(), Error> {
        match change {
            Change::None => {}
            Change::Value { at, text } => {
                self.count(at, false, Tally::remove);
                self.read(at, &text)?;
                self.nodes.changed(at);
            }
            Change::String { at, text } => {
                self.count(at, false, Tally::remove);
                let inside = self.keep(&text);
                self.nodes.with(at, |node| {
                    if let What::String(quoted) = node.what {
                        node.become_value(What::String(Quoted { inside, ..quoted }));
                    }
                });
                self.count(at, false, Tally::add);
                self.nodes.changed(at);
            }
            Change::Key { at, text, name } => self.rename(at, &text, &name),
            Change::Fill {
                object,
                gap,
                member,
                after,
            } => {
                let space = self.added(&after);
                self.nodes.with(object, |node| {
                    node.hold(|holder| {
                        holder.end = vec![space.span];
                        holder.room = space.extent;
                    });
                });
                let gap = self.added(&gap);
                self.attach(object, None, gap, &member)?;
            }
            Change::Insert {
                object,
                index,
                gap,
                member,
                after,
            } => {
                let next = self.nodes.nth(object, index);
                let previous = index
                    .checked_sub(1)
                    .and_then(|index| self.nodes.nth(object, index));
                let gap = self.added(&gap);
                // The first takes the space of the one it goes before.
                let (gap, moved) = match (previous, next) {
                    (None, Some(first)) => (self.nodes.get(first).gap, Some((first, gap))),
                    _ => (gap, None),
                };
                let new = self.attach(object, previous, gap, &member)?;
                // What goes before the comma is after the earlier of the two
                // it is between.
                let (earlier, later) = match (previous, next) {
                    (Some(last), None) => (last, new),
                    (_, next) => (new, next.unwrap_or(new)),
                };
                let after = self.added(&after);
                let comma = self.keep(",");
                self.nodes
                    .with(earlier, |node| node.separate(after, comma.start));
                if let Some((first, gap)) = moved {
                    self.nodes.with(first, |node| {
                        node.first = false;
                        node.gap = gap;
                    });
                }
                self.nodes.changed(earlier);
                self.nodes.changed(later);
            }
            Change::Remove { holder, children } => {
                for at in children {
                    self.take_out(holder, at);
                }
            }
        }
        Ok(())
    }

    /// The bytes of `span`.
    fn slice(&self, span: Span) -> &str {
        self.store.get(span.start..span.end).unwrap_or_default()
    }

    /// Puts `text` after what the store has.
    ///
    /// A store with no room for it is moved to twice the room, and the old
    /// one wiped, which a string that grows by itself does not do. So each
    /// byte is moved about once, however many texts are added.
    fn keep(&mut self, text: &str) -> Span {
        let start = self.store.len();
        let end = start.saturating_add(text.len());
        if end > self.store.capacity() {
            let room = String::with_capacity(end.saturating_mul(2));
            let old = std::mem::replace(&mut self.store, Zeroizing::new(room));
            self.store.push_str(&old);
        }
        self.store.push_str(text);
        Span { start, end }
    }

    /// The space `text`, put after what the store has.
    fn added(&mut self, text: &str) -> Space {
        Space {
            span: self.keep(text),
            extent: Extent::of(text),
        }
    }

    /// The bytes `span` of the store, as space.
    fn space(&self, span: Span) -> Space {
        Space {
            span,
            extent: Extent::of(self.slice(span)),
        }
    }

    /// Reads `text`, one value as an edit writes it, as the value at `at`.
    fn read(&mut self, at: usize, text: &str) -> Result<(), Error> {
        // The plan has held it to the limits, with what it is put in.
        let limits = Limits::default().bytes(usize::MAX).depth(usize::MAX);
        let document = parse(text, &Options::new().limits(limits))?;
        let from = self.keep(text).start;
        self.write(at, &document, from);
        Ok(())
    }

    /// Makes the value at `at` that of `document`, whose text is in the
    /// store from `from`, and counts what its strings show.
    fn write(&mut self, at: usize, document: &Document<'_>, from: usize) {
        let base = self.nodes.len();
        // The document's own value is the one at `at`, and the rest are new.
        let place = |index: usize| {
            index
                .checked_sub(1)
                .map_or(at, |rest| base.saturating_add(rest))
        };
        let span = |start: usize, end: usize| Span {
            start: from.saturating_add(start),
            end: from.saturating_add(end),
        };
        for (index, slot) in document.nodes.iter().enumerate() {
            let what = match slot.what {
                Read::Object(_) | Read::Array(_) => {
                    let children = document.children_of(slot);
                    let last = children.last().and_then(|last| document.nodes.get(*last));
                    let open = slot.span.start.saturating_add(1);
                    let close = slot.span.end.saturating_sub(1);
                    let end = span(last.map_or(open, |last| last.span.end), close);
                    What::Holder(Box::new(Holder {
                        object: matches!(slot.what, Read::Object(_)),
                        open: from.saturating_add(slot.span.start),
                        close: from.saturating_add(close),
                        end: vec![end],
                        room: Extent::of(self.slice(end)),
                        top: None,
                        names: BTreeMap::new(),
                        falls: 0,
                    }))
                }
                Read::String(_) => What::String(Quoted::of(span(slot.span.start, slot.span.end))),
                Read::Null | Read::Bool(_) | Read::Number => {
                    What::Word(span(slot.span.start, slot.span.end))
                }
            };
            if index == 0 {
                self.nodes.with(at, |node| node.become_value(what));
                continue;
            }
            let key = slot.key.as_ref().map(|key| {
                Box::new(Key {
                    quoted: Quoted::of(span(key.span.start, key.span.end)),
                    name: Name::new(document.string(key.name)),
                    colon: span(key.span.end, slot.span.start),
                })
            });
            let gap = span(slot.gap, slot.start());
            let mut node = self.node(slot.index == 0, self.space(gap), key);
            node.become_value(what);
            let after = document.after(index).len();
            let holder = slot.parent.unwrap_or_default();
            let next = document.child(holder, slot.index.saturating_add(1));
            if next.is_some() {
                let comma = slot.span.end.saturating_add(after);
                let after = self.space(span(slot.span.end, comma));
                node.separate(after, from.saturating_add(comma));
            }
            self.nodes.push(node);
        }
        // Each is whole before it is put in what holds it.
        for (index, slot) in document.nodes.iter().enumerate().rev() {
            let holder = place(index);
            let mut previous = None;
            for child in document.children_of(slot) {
                let child = place(*child);
                self.put_in(holder, previous, child);
                previous = Some(child);
            }
        }
        self.count(at, false, Tally::add);
    }

    /// A value in nothing, of no bytes, with `gap` before it and `key`.
    fn node(&self, first: bool, gap: Space, key: Option<Box<Key>>) -> Node {
        let opening = key.as_ref().map_or(Extent::NONE, |key| {
            Extent::plain(key.quoted.len()).then(Extent::of(self.slice(key.colon)))
        });
        Node {
            links: Links::NONE,
            first,
            gap,
            key,
            what: What::Word(Span::NONE),
            opening,
            after: Span::NONE,
            comma: None,
            tail: Extent::NONE,
        }
    }

    /// Puts the value at `at` in the array or object at `holder`, after the
    /// one at `previous`, or first.
    fn put_in(&mut self, holder: usize, previous: Option<usize>, at: usize) {
        self.nodes.insert(holder, previous, at);
        let next = self.nodes.beside(at, Side::After);
        let falls = self
            .falls(previous, Some(at))
            .saturating_add(self.falls(Some(at), next));
        let fell = self.falls(previous, next);
        let name = self.nodes.get(at).key.as_ref().map(|key| key.name.clone());
        self.nodes.with(holder, |node| {
            node.hold(|holder| {
                holder.falls = holder.falls.saturating_sub(fell).saturating_add(falls);
                if let Some(name) = name {
                    holder.names.entry(name).or_default().push(at);
                }
            });
        });
    }

    /// One where the member at `next` has a key before that of the one at
    /// `previous`, and otherwise none.
    fn falls(&self, previous: Option<usize>, next: Option<usize>) -> usize {
        let name = |at: Option<usize>| self.nodes.get(at?).name();
        let next = name(next);
        usize::from(next.is_some() && next < name(previous))
    }

    /// Adds `member` to the object at `object`, after the one at `previous`,
    /// or first, with `gap` before it, and answers where it is.
    fn attach(
        &mut self,
        object: usize,
        previous: Option<usize>,
        gap: Space,
        member: &Member,
    ) -> Result<usize, Error> {
        let quoted = Quoted::of(self.keep(&member.key));
        let key = Key {
            quoted,
            name: Name::new(&member.name),
            colon: self.keep(&member.colon),
        };
        let at = self.nodes.len();
        let node = self.node(previous.is_none(), gap, Some(Box::new(key)));
        self.nodes.push(node);
        self.read(at, &member.value)?;
        self.tally.add(&self.marks(quoted));
        self.put_in(object, previous, at);
        Ok(at)
    }

    /// Writes `text`, which says `name`, between the quotes of the key of
    /// the member at `at`.
    fn rename(&mut self, at: usize, text: &str, name: &str) {
        let inside = self.keep(text);
        let name = Name::new(name);
        let holder = self.nodes.holder(at).unwrap_or(self.root());
        let around = |live: &Self| {
            let (before, after) = (Some(at), Some(at));
            live.falls(live.nodes.beside(at, Side::Before), before)
                .saturating_add(live.falls(after, live.nodes.beside(at, Side::After)))
        };
        let fell = around(self);
        let mut old = None;
        self.nodes.with(at, |node| {
            if let Some(key) = &mut node.key {
                let quoted = key.quoted;
                key.quoted.inside = inside;
                node.opening = node.opening.resized(quoted.len(), key.quoted.len());
                old = Some((quoted, std::mem::replace(&mut key.name, name.clone())));
            }
        });
        let falls = around(self);
        if let Some((quoted, was)) = old {
            self.tally.remove(&self.marks(quoted));
            self.tally.add(&self.marks(Quoted { inside, ..quoted }));
            self.nodes.with(holder, |node| {
                node.hold(|holder| {
                    holder.falls = holder.falls.saturating_sub(fell).saturating_add(falls);
                    holder.names.remove(&was);
                    holder.names.insert(name, vec![at]);
                });
            });
        }
        self.nodes.changed(at);
    }

    /// Takes the value at `at` out of the array or object at `holder`, with
    /// one comma and the space between it and its neighbour.
    fn take_out(&mut self, holder: usize, at: usize) {
        let previous = self.nodes.beside(at, Side::Before);
        let next = self.nodes.beside(at, Side::After);
        self.count(at, true, Tally::remove);
        let falls = self.falls(previous, next);
        let fell = self
            .falls(previous, Some(at))
            .saturating_add(self.falls(Some(at), next));
        let node = self.nodes.get(at);
        let (gap, comma) = (node.gap, node.comma);
        let name = node.key.as_ref().map(|key| key.name.clone());
        self.nodes.remove(at);
        self.nodes.with(holder, |node| {
            node.hold(|holder| {
                holder.falls = holder.falls.saturating_sub(fell).saturating_add(falls);
                // Every member of the key goes with it.
                if let Some(name) = name {
                    holder.names.remove(&name);
                }
            });
        });
        match (previous, next) {
            // The space before it is that of what is first after it.
            (None, Some(next)) => {
                self.nodes.with(next, |node| {
                    node.first = true;
                    node.gap = gap;
                });
                self.nodes.changed(next);
            }
            // The comma after it is that of the one before.
            (Some(previous), Some(_)) => {
                self.nodes.with(previous, |node| node.comma = comma);
            }
            // The space after the one before is before the bracket.
            (Some(previous), None) => {
                let after = self.space(self.nodes.get(previous).after);
                self.nodes.with(previous, |node| {
                    node.after = Span::NONE;
                    node.comma = None;
                    node.tail = Extent::NONE;
                });
                self.nodes.with(holder, |node| {
                    node.hold(|holder| {
                        holder.end.push(after.span);
                        holder.room = after.extent.then(holder.room);
                    });
                });
                self.nodes.changed(previous);
            }
            (None, None) => {}
        }
    }

    /// Counts what each string in the value at `at` shows with `tally`, the
    /// value's own key among them where it is `keyed`.
    fn count(&mut self, at: usize, keyed: bool, tally: fn(&mut Tally, &Marks)) {
        let mut counted = std::mem::take(&mut self.tally);
        self.walk(at, |index, node, step| {
            if step == Step::Out {
                return;
            }
            if let Some(key) = node.key.as_ref().filter(|_| keyed || index != at) {
                tally(&mut counted, &self.marks(key.quoted));
            }
            if let What::String(quoted) = node.what {
                tally(&mut counted, &self.marks(quoted));
            }
        });
        self.tally = counted;
    }

    /// What `quoted` shows of how the text writes its strings.
    fn marks(&self, quoted: Quoted) -> Marks {
        self.scanned(quoted, |_, marks| marks)
    }

    /// `with` what `quoted` says, and what it shows of how the text writes
    /// its strings.
    fn scanned<T>(&self, quoted: Quoted, with: impl FnOnce(&str, Marks) -> T) -> T {
        // The quotes may be apart from what is between them in the store.
        let text = Zeroizing::new(["\"", self.slice(quoted.inside), "\""].concat());
        let mut marks = Marks::default();
        // It was read as a string before it was put in the text.
        let said = scan::string(&text, 0, &mut marks).map(|(_, said)| said);
        with(said.as_deref().unwrap_or_default(), marks)
    }

    /// Visits the value at `from` and everything in it in the order they
    /// are written: an array or an object on the way into it and on the way
    /// out, and any other value once.
    fn walk<'l>(&'l self, from: usize, mut visit: impl FnMut(usize, &'l Node, Step)) {
        let mut next = Some((from, Step::Into));
        // No value is come to more than twice, so the walk ends however the
        // list is linked.
        for _ in 0..self.nodes.len().saturating_mul(2) {
            let Some((at, step)) = next else {
                return;
            };
            let node = self.nodes.get(at);
            let leaf = !matches!(node.what, What::Holder(_));
            let step = if leaf { Step::Leaf } else { step };
            visit(at, node, step);
            next = match step {
                Step::Into => Some(match self.nodes.first(at) {
                    Some(first) => (first, Step::Into),
                    None => (at, Step::Out),
                }),
                Step::Out | Step::Leaf if at == from => None,
                Step::Out | Step::Leaf => match self.nodes.beside(at, Side::After) {
                    Some(after) => Some((after, Step::Into)),
                    None => self.nodes.holder(at).map(|holder| (holder, Step::Out)),
                },
            };
        }
    }
}

/// Whether a walk comes to an array or an object before what is in it or
/// after, or to a value with nothing in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Into,
    Out,
    Leaf,
}

/// Each value by its place in the list.
impl Tree for Live {
    type At = usize;

    /// The document's own value is the first in the list.
    fn root(&self) -> usize {
        0
    }

    fn sort(&self, at: usize) -> Sort {
        match &self.nodes.get(at).what {
            What::Word(_) => Sort::Word,
            What::String(_) => Sort::String,
            What::Holder(holder) if holder.object => Sort::Object,
            What::Holder(_) => Sort::Array,
        }
    }

    fn says(&self, at: usize, value: &New<'_>) -> bool {
        match (&self.nodes.get(at).what, value) {
            (What::String(quoted), New::String(value)) => {
                self.scanned(*quoted, |said, _| said == *value)
            }
            (What::Word(word), New::Null) => self.slice(*word) == "null",
            (What::Word(word), New::Bool(true)) => self.slice(*word) == "true",
            (What::Word(word), New::Bool(false)) => self.slice(*word) == "false",
            (What::Word(word), New::Number(value)) => self.slice(*word) == value.written(),
            _ => false,
        }
    }

    fn width(&self, at: usize) -> usize {
        let node = self.nodes.get(at);
        node.opened()
            .saturating_add(self.nodes.within(at).extent.bytes)
            .saturating_add(node.closing().bytes)
    }

    fn key_width(&self, at: usize) -> usize {
        let key = self.nodes.get(at).key.as_ref();
        key.map_or(0, |key| key.quoted.len())
    }

    fn count(&self, at: usize) -> usize {
        self.nodes.within(at).count
    }

    fn child(&self, at: usize, index: usize) -> Option<usize> {
        self.nodes.nth(at, index)
    }

    fn members(&self, at: usize, key: &str) -> Cow<'_, [usize]> {
        let named = match &self.nodes.get(at).what {
            What::Holder(holder) => holder.names.get(key),
            What::Word(_) | What::String(_) => None,
        };
        named.map_or(Cow::Borrowed(&[]), |named| Cow::Borrowed(named))
    }

    fn ordered(&self, at: usize, key: &str) -> usize {
        let count = self.count(at);
        match &self.nodes.get(at).what {
            What::Holder(holder) if holder.falls == 0 && count > 1 => self.nodes.rank(at, key),
            _ => count,
        }
    }

    fn gap(&self, at: usize) -> &str {
        self.slice(self.nodes.get(at).gap.span)
    }

    fn after(&self, at: usize) -> &str {
        self.slice(self.nodes.get(at).after)
    }

    fn style(&self) -> Style<'_> {
        let colon = self.nodes.seek(self.root(), |total| total.keyed);
        let comma = self.nodes.seek(self.root(), |total| total.inline);
        let shown = Shown {
            end: self.nodes.whole(self.root()).extent.end,
            space: self.nodes.first(self.root()).map(|first| self.gap(first)),
            colon: colon
                .and_then(|at| self.nodes.get(at).key.as_ref())
                .map(|key| self.slice(key.colon)),
            comma: comma.map(|at| self.gap(at)),
        };
        Style::of(shown, &self.tally.marks(), &self.options)
    }

    fn size(&self) -> usize {
        self.nodes.whole(self.root()).extent.bytes
    }

    fn limits(&self) -> Limits {
        self.options.limits
    }

    fn refuse(&self, kind: Kind, spot: Spot<usize>) -> Error {
        let before = match spot {
            Spot::Gap(at) => self.nodes.ahead(at),
            Spot::Start(at) => self.start(at),
            Spot::Key(at) => self.start(at).then(Extent::plain(1)),
            Spot::Value(at) => self.value(at),
            Spot::Inside(at) => self.value(at).then(Extent::plain(1)),
            // A member that is asked for so is the last, with nothing after
            // it before the bracket.
            Spot::End(at) => self.nodes.ahead(at).then(self.nodes.whole(at).extent),
        };
        Refusal::on(kind, before.place())
    }
}

impl Live {
    /// The text before the member or element at `at`, its key among it.
    fn start(&self, at: usize) -> Extent {
        self.nodes.ahead(at).then(self.nodes.get(at).gap.extent)
    }

    /// The text before the value at `at`.
    fn value(&self, at: usize) -> Extent {
        let node = self.nodes.get(at);
        let opening = self.start(at).then(node.opening);
        opening.resized(node.opened(), 0)
    }
}

#[cfg(test)]
impl Live {
    /// How often a value was looked at: the work the edits took.
    pub(crate) fn looked(&self) -> usize {
        self.nodes.looked.load(std::sync::atomic::Ordering::Relaxed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn live(text: &str) -> Live {
        let options = Options::new();
        Live::new(&parse(text, &options).expect("it is JSON"), &options)
    }

    /// The store is moved where there is no room, to twice what it needs,
    /// and is never let grow by itself, which would leave the old one
    /// unwiped.
    #[test]
    fn the_store_is_moved_only_where_a_text_has_no_room_in_it() {
        let mut live = live("[1]");
        assert_eq!(live.keep("ab"), Span { start: 3, end: 5 });
        assert_eq!(live.store.capacity(), 10);
        let place = live.store.as_ptr();
        live.keep("cdefg");
        assert_eq!((live.store.capacity(), live.store.as_ptr()), (10, place));
        live.keep("h");
        assert_eq!(live.store.capacity(), 22);
        assert_eq!((live.store.as_str(), live.given()), ("[1]abcdefgh", "[1]"));
    }

    /// An element has no key and a value with nothing in it no members: a
    /// rename of the one changes only what it comes to, and the other is
    /// asked for none.
    #[test]
    fn what_has_no_key_or_no_members_is_passed_over() {
        let mut live = live("[1]");
        let element = live.child(live.root(), 0).expect("it has one");
        let (tally, size) = (live.tally.clone(), live.size());
        live.rename(element, "a", "a");
        assert_eq!((live.tally.clone(), live.size()), (tally, size));
        assert!(live.members(element, "a").is_empty());
    }

    /// What the strings show is counted as often as they show it, so that
    /// after every string is taken out nothing is left.
    #[test]
    fn what_a_string_shows_goes_with_the_last_that_shows_it() {
        let mut live = live("{\"/\": \"\\/\", \"b\": [{\"\\u00e9\": \"/é\"}], \"c\": \"/\"}");
        let shown = live.tally.clone();
        for key in ["b", "/", "c"] {
            let children = live.members(live.root(), key).into_owned();
            let change = Change::Remove {
                holder: live.root(),
                children,
            };
            assert_ne!(live.tally, Tally::default());
            live.make(change).expect("it is made");
        }
        assert_ne!(shown, Tally::default());
        assert_eq!(live.tally, Tally::default());
    }
}
