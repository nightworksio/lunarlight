//! Each edit of a PHP file, as the text it makes: the bytes it is about
//! rewritten, and every other byte as it was.

use std::ops::Range;

use super::layout::{Layout, Style};
use super::literal::{self, Quote};
use super::read::{Array, Item, Node, Numbers};
use super::write::{Place, Writer};
use super::{MOST_DEPTH, Reason, Value};
use crate::{Error, Kind};

/// An edit of the file `text`, whose array is `root`, which writes no
/// further than the `most` bytes the file may have.
pub(super) struct Edit<'t> {
    layout: Layout<'t>,
    root: &'t Array,
    style: Style,
    most: usize,
}

/// Where a path leads.
enum Walk<'t> {
    /// To the empty path's array, the file's own.
    Root,
    /// To the element at an index of an array.
    Found(&'t Array, usize, &'t Item),
    /// To an array that lacks the step at a depth of the path.
    Missing(&'t Array, usize),
    /// Into the value of an element that is no array.
    Blocked(&'t Item),
}

/// Bytes to put in place of others.
type Splice = (Range<usize>, String);

/// Where an element is added to an array.
enum Spot {
    /// On a line of its own, which starts at `at` and with `indent`, with a
    /// comma after it or not; and the end of the element before it, which
    /// is given the comma it lacks.
    Line {
        at: usize,
        indent: String,
        comma: bool,
        missing: Option<usize>,
    },
    /// In place of `range`, with what goes before it and after it.
    Inline {
        range: Range<usize>,
        before: &'static str,
        after: &'static str,
    },
}

impl<'t> Edit<'t> {
    pub(super) fn new(text: &'t str, root: &'t Array, most: usize) -> Self {
        let layout = Layout::new(text);
        let style = layout.style(root);
        Self {
            layout,
            root,
            style,
            most,
        }
    }

    const fn writer(&self) -> Writer<'_> {
        Writer {
            style: &self.style,
            most: self.most,
        }
    }

    /// The error of `kind` at `at`, about `steps`.
    fn refusal(&self, kind: Kind, at: usize, steps: &[&str]) -> Error {
        let error = Error::new(kind, self.layout.text(), at);
        // The file's own array is no setting, so its refusal names none.
        if steps.is_empty() {
            error
        } else {
            error.about(steps)
        }
    }

    fn walk(&self, steps: &[&str]) -> Walk<'t> {
        let mut array = self.root;
        let last = steps.len().saturating_sub(1);
        for (depth, step) in steps.iter().enumerate() {
            let Some((index, item)) = array.get(step) else {
                return Walk::Missing(array, depth);
            };
            if depth == last {
                return Walk::Found(array, index, item);
            }
            match &item.value {
                Node::Array(inner) => array = inner,
                _ => return Walk::Blocked(item),
            }
        }
        Walk::Root
    }

    /// The element at `steps`, or the refusal of a path that names none.
    fn found(&self, steps: &[&str]) -> Result<(&'t Array, usize, &'t Item), Error> {
        match self.walk(steps) {
            Walk::Found(array, index, item) => Ok((array, index, item)),
            Walk::Root => Err(self.refusal(Kind::NoPath, self.root.at.start, steps)),
            Walk::Missing(array, _) => Err(self.refusal(Kind::NoPath, array.at.start, steps)),
            Walk::Blocked(item) => Err(self.blocked(item, steps)),
        }
    }

    fn blocked(&self, item: &Item, steps: &[&str]) -> Error {
        self.refusal(Kind::Mismatch, item.value.at().start, steps)
    }

    /// Refuses `value` written at a path of `deep` steps where the file
    /// would then nest arrays past [`MOST_DEPTH`]: the element is in an
    /// array `deep` deep, and each level of the value's arrays is one more.
    /// Such a file is refused when it is read back, but writing the value,
    /// and comparing it with the one there, take a call for each level, so
    /// a value or a path deep enough would use up the stack first. The
    /// value is the reason, not the file, so the refusal is at no place.
    pub(super) fn within(deep: usize, value: &Value, steps: &[&str]) -> Result<(), Error> {
        match MOST_DEPTH.checked_sub(deep) {
            Some(left) if !nested_past(value, left) => Ok(()),
            _ => {
                let error = Error::asked(Kind::TooDeep { limit: MOST_DEPTH });
                // The file's own array is no setting, so its refusal names none.
                Err(if steps.is_empty() {
                    error
                } else {
                    error.about(steps)
                })
            }
        }
    }

    pub(super) fn set(&self, steps: &[&str], value: &Value) -> Result<Option<String>, Error> {
        Self::within(steps.len(), value, steps)?;
        let (array, index, item) = self.found(steps)?;
        self.written(array, index, item, value, steps)
    }

    pub(super) fn put(&self, steps: &[&str], value: &Value) -> Result<Option<String>, Error> {
        Self::within(steps.len(), value, steps)?;
        let Walk::Missing(array, depth) = self.walk(steps) else {
            return self.set(steps, value);
        };
        let (key, rest) = steps.get(depth..).and_then(<[&str]>::split_first).unzip();
        let rest = rest.unwrap_or_default();
        let wrapped = rest.iter().rev().fold(value.clone(), |inner, step| {
            Value::Array(vec![(Some((*step).to_owned()), inner)])
        });
        let index = array.items.len();
        self.added(array, index, key.unwrap_or(&""), &wrapped, steps)
            .map(Some)
    }

    pub(super) fn insert(
        &self,
        steps: &[&str],
        index: Option<usize>,
        key: &str,
        value: &Value,
    ) -> Result<Option<String>, Error> {
        let mut path = steps.to_vec();
        path.push(key);
        Self::within(path.len(), value, &path)?;
        let array = match self.walk(steps) {
            Walk::Root => self.root,
            Walk::Found(_, _, item) => match &item.value {
                Node::Array(inner) => inner,
                node => return Err(self.refusal(Kind::Mismatch, node.at().start, steps)),
            },
            Walk::Missing(array, _) => {
                return Err(self.refusal(Kind::NoPath, array.at.start, steps));
            }
            Walk::Blocked(item) => return Err(self.blocked(item, steps)),
        };
        if let Some((_, there)) = array.get(key) {
            let at = there.key.as_ref().map_or(there.at.start, |key| key.start);
            return Err(self.refusal(Kind::KeyExists, at, &path));
        }
        let index = index.unwrap_or(array.items.len());
        if index > array.items.len() {
            return Err(self.refusal(Kind::NoPath, array.at.start, &path));
        }
        self.added(array, index, key, value, &path).map(Some)
    }

    /// The text with `value` written over the value of the element at
    /// `index` of `array`; nothing where it says `value` already.
    fn written(
        &self,
        array: &Array,
        index: usize,
        item: &Item,
        value: &Value,
        steps: &[&str],
    ) -> Result<Option<String>, Error> {
        let old = &item.value;
        if &super::node_value(old) == value {
            return Ok(None);
        }
        let at = old.at();
        let written = self.layout.text().get(at.clone()).unwrap_or_default();
        let changed = match (old, value) {
            (Node::Text { quote, .. }, Value::Text(new)) if keeps(*quote, new) => {
                literal::changed(written, new)
            }
            _ => None,
        };
        let new = changed.map_or_else(|| self.fresh(array, index, item, value, steps), Ok)?;
        Ok(Some(spliced(self.layout.text(), vec![(at, new)])))
    }

    /// `value` written afresh over the value of `item`, the element at
    /// `index` of `array`: as the array it is written over is, or else as
    /// `array` is.
    fn fresh(
        &self,
        array: &Array,
        index: usize,
        item: &Item,
        value: &Value,
        steps: &[&str],
    ) -> Result<String, Error> {
        let layout = self.layout;
        let start = item.at.start;
        let place = if let Node::Array(inner) = &item.value {
            Place {
                indent: layout.indent(start).to_owned(),
                lined: layout.lined(inner),
                long: inner.long,
                aligned: layout.aligned(inner, 0..inner.items.len()).is_some(),
            }
        } else {
            Place {
                indent: layout.indent(start).to_owned(),
                lined: layout.lined(array),
                long: array.long,
                aligned: layout.aligned(array, layout.group(array, index)).is_some(),
            }
        };
        self.value(value, &place, steps)
    }

    /// `value` written at `place`, or the refusal of an expression.
    fn value(&self, value: &Value, place: &Place, steps: &[&str]) -> Result<String, Error> {
        self.writer()
            .value(value, place)
            .ok_or_else(|| Error::asked(Kind::Php(Reason::Expression)).about(steps))
    }

    /// The text with the key `key` and `value` added to `array` at `index`
    /// among its elements.
    fn added(
        &self,
        array: &Array,
        index: usize,
        key: &str,
        value: &Value,
        steps: &[&str],
    ) -> Result<String, Error> {
        let items = &array.items;
        // An array that writes no key, added to after its last element
        // with the key PHP gives it there, is written with none.
        let listed = items.iter().all(|item| item.key.is_none())
            && index == items.len()
            && key == items.len().to_string();
        let name = key;
        let key = (!listed).then_some(key);
        let spot = self.spot(array, index);
        let (mut splices, column) = match &spot {
            Spot::Line { indent, .. } => self.aligned(array, index, key, indent),
            Spot::Inline { .. } => (Vec::new(), None),
        };
        let indent = match &spot {
            Spot::Line { indent, .. } => indent.clone(),
            Spot::Inline { .. } => String::new(),
        };
        let place = Place {
            indent: indent.clone(),
            lined: matches!(spot, Spot::Line { .. }),
            long: array.long,
            aligned: column.is_some(),
        };
        let written = self.value(value, &place, steps)?;
        let width = indent.chars().count();
        let element = self.writer().element(key, &written, width, column);
        let end = self.style.end;
        match spot {
            Spot::Line {
                at,
                indent,
                comma,
                missing,
            } => {
                if let Some(missing) = missing {
                    splices.push((missing..missing, ",".to_owned()));
                }
                let comma = if comma { "," } else { "" };
                splices.push((at..at, format!("{indent}{element}{comma}{end}")));
            }
            Spot::Inline {
                range,
                before,
                after,
            } => splices.push((range, format!("{before}{element}{after}"))),
        }
        let (before, after) = items.split_at_checked(index).unwrap_or_default();
        splices.extend(self.kept(before, Some(name), after));
        Ok(spliced(self.layout.text(), splices))
    }

    /// The key PHP gave each of the elements `after` that is written with
    /// none, written before it where PHP would number it otherwise once an
    /// edit leaves `before` ahead of them and, where it writes one, the
    /// key `edited` after those: an edit moves no key but its own.
    ///
    /// A key PHP gives is an integer, written as one. One after a key PHP
    /// works out when it runs is not known, so none is written for it.
    fn kept(&self, before: &[Item], edited: Option<&str>, after: &[Item]) -> Vec<Splice> {
        let mut numbers = Numbers::NONE;
        for item in before {
            numbers.take(item.name.as_deref());
        }
        if let Some(edited) = edited {
            numbers.take(Some(edited));
        }
        let mut splices = Vec::new();
        for item in after {
            if let (None, Some(had)) = (&item.key, &item.name)
                && numbers.given().as_ref() != Some(had)
            {
                let key = super::write::key_of(had, self.style.quote);
                let start = item.at.start;
                splices.push((start..start, format!("{key} => ")));
            }
            numbers.take(item.name.as_deref());
        }
        splices
    }

    /// Where an element added to `array` at `index` goes.
    fn spot(&self, array: &Array, index: usize) -> Spot {
        let layout = self.layout;
        let items = &array.items;
        let lined = layout.lined(array);
        let at = items.get(index);
        let last = index.checked_sub(1).and_then(|before| items.get(before));
        let inline = |at: usize, before: &'static str, after: &'static str| Spot::Inline {
            range: at..at,
            before,
            after,
        };
        match (at, last) {
            (Some(item), _) if lined && layout.heads(item.at.start) => Spot::Line {
                at: layout.block_start(array, index, item),
                indent: layout.indent(item.at.start).to_owned(),
                comma: true,
                missing: None,
            },
            (Some(item), _) => inline(item.at.start, "", ", "),
            (None, Some(item)) => {
                let tail = layout.tail(item);
                match tail.line.filter(|_| lined) {
                    Some(line) => Spot::Line {
                        at: line,
                        indent: layout.indent(item.at.start).to_owned(),
                        comma: tail.comma.is_some(),
                        missing: tail.comma.is_none().then_some(item.at.end),
                    },
                    None => inline(item.at.end, ", ", ""),
                }
            }
            (None, None) if lined && layout.heads(array.close()) => Spot::Line {
                at: layout.line_start(array.close()),
                indent: format!("{}{}", layout.indent(array.close()), self.style.unit),
                comma: self.style.trailing,
                missing: None,
            },
            (None, None) => {
                let inside = layout
                    .text()
                    .get(array.open..array.close())
                    .unwrap_or_default();
                if blank(inside) {
                    Spot::Inline {
                        range: array.open..array.close(),
                        before: "",
                        after: "",
                    }
                } else {
                    inline(array.close(), "", "")
                }
            }
        }
    }

    /// The column the `=>` of an element of `array` with `key`, on a line
    /// that starts with `indent`, is written in, where the array's are
    /// aligned, and the space before the others' to keep them so where the
    /// key is too wide for their column.
    fn aligned(
        &self,
        array: &Array,
        index: usize,
        key: Option<&str>,
        indent: &str,
    ) -> (Vec<Splice>, Option<usize>) {
        let layout = self.layout;
        // The element joins the group of the one it is written above, or
        // of the one it is written below where it goes last.
        let near = if index < array.items.len() {
            index
        } else {
            index.saturating_sub(1)
        };
        let group = layout.group(array, near);
        let (Some(column), Some(key)) = (layout.aligned(array, group.clone()), key) else {
            return (Vec::new(), None);
        };
        let written = super::write::key_of(key, self.style.quote);
        let width = indent
            .chars()
            .count()
            .saturating_add(written.chars().count());
        if width < column {
            return (Vec::new(), Some(column));
        }
        let wider = width.saturating_add(1);
        (self.realigned(array, group, wider, None), Some(wider))
    }

    /// The space before the `=>` of each element `group` of `array`, but
    /// the one at `skip`, written so that each is in `column`.
    fn realigned(
        &self,
        array: &Array,
        group: Range<usize>,
        column: usize,
        skip: Option<usize>,
    ) -> Vec<Splice> {
        let layout = self.layout;
        let mut splices = Vec::new();
        // The column is as far out as the caller's key is wide, and each
        // element of the group is padded out to it, so the pads stop once
        // they pass the bytes the file may have: the file holds each pad
        // written, so it is refused for its bytes once it is read back, at
        // a byte before the elements left as they were.
        let mut padded = 0_usize;
        let items = array.items.iter().enumerate();
        for (index, item) in items.take(group.end).skip(group.start) {
            let (Some(key), Some(arrow)) = (&item.key, item.arrow) else {
                continue;
            };
            if Some(index) == skip {
                continue;
            }
            if padded > self.most {
                break;
            }
            let width = layout.column(key.end);
            let pad = column.saturating_sub(width).max(1);
            padded = padded.saturating_add(pad);
            splices.push((key.end..arrow, " ".repeat(pad)));
        }
        splices
    }

    pub(super) fn remove(&self, steps: &[&str]) -> Result<Option<String>, Error> {
        let (array, index, item) = self.found(steps)?;
        let layout = self.layout;
        let items = &array.items;
        let before = index.checked_sub(1).and_then(|before| items.get(before));
        let after = items.get(index.saturating_add(1));
        let tail = layout.tail(item);
        let mut splices = Vec::new();
        let range = match (layout.heads(item.at.start), tail.line, before, after) {
            (true, Some(line), _, _) => {
                // The comma before an element that was last with none
                // after it goes too, so that the array still has none.
                let comma = before.and_then(|before| layout.tail(before).comma);
                if let (None, None, Some(comma)) = (after, tail.comma, comma) {
                    splices.push((comma..comma.saturating_add(1), String::new()));
                }
                layout.block_start(array, index, item)..line
            }
            (_, None, _, Some(next)) | (false, Some(_), None, Some(next)) => {
                item.at.start..next.at.start
            }
            (_, _, Some(before), _) => before.at.end..item.at.end,
            (_, _, None, None) => array.open..array.close(),
        };
        // An array left with nothing but space in it is written empty.
        let text = layout.text();
        let left = [array.open..range.start, range.end..array.close()];
        let empty = items.len() == 1
            && left
                .iter()
                .all(|part| text.get(part.clone()).is_some_and(blank));
        splices.push(if empty {
            (array.open..array.close(), String::new())
        } else {
            (range, String::new())
        });
        // An element written with no key is taken out of a list, which
        // closes up behind it as PHP numbers a list; the elements after one
        // written with a key keep theirs.
        if item.key.is_some() {
            let (before, rest) = items.split_at_checked(index).unwrap_or_default();
            let after = rest.get(1..).unwrap_or_default();
            splices.extend(self.kept(before, None, after));
        }
        Ok(Some(spliced(text, splices)))
    }

    pub(super) fn rename(&self, steps: &[&str], key: &str) -> Result<Option<String>, Error> {
        let (array, index, item) = self.found(steps)?;
        let layout = self.layout;
        if item.name.as_deref() == Some(key) {
            return Ok(None);
        }
        if let Some((_, there)) = array.get(key) {
            let at = there.key.as_ref().map_or(there.at.start, |key| key.start);
            return Err(self.refusal(Kind::KeyExists, at, steps));
        }
        let text = layout.text();
        let old = item.key.as_ref().and_then(|at| text.get(at.clone()));
        let written = match old.and_then(literal::said) {
            Some((quote, _)) => super::write::text(key, quote),
            None => super::write::key_of(key, self.style.quote),
        };
        let start = item.key.as_ref().map_or(item.at.start, |at| at.start);
        let group = layout.group(array, index);
        let column = layout.aligned(array, group.clone());
        let width = layout.column(start).saturating_add(written.chars().count());
        let mut splices = Vec::new();
        let pad = match column {
            Some(column) if width < column => column.saturating_sub(width),
            Some(_) => {
                splices = self.realigned(array, group, width.saturating_add(1), Some(index));
                1
            }
            None => 1,
        };
        let spaced = format!("{written}{}", " ".repeat(pad));
        splices.push(match (&item.key, item.arrow) {
            (Some(at), Some(arrow)) if column.is_some() => (at.start..arrow, spaced),
            (Some(at), _) => (at.clone(), written),
            _ => (start..start, format!("{spaced}=> ")),
        });
        let (before, rest) = array.items.split_at_checked(index).unwrap_or_default();
        let after = rest.get(1..).unwrap_or_default();
        splices.extend(self.kept(before, Some(key), after));
        Ok(Some(spliced(text, splices)))
    }
}

/// Whether a text written over a string in `quote` keeps them: where they
/// are double, or `new` holds no control character but the tab.
fn keeps(quote: Quote, new: &str) -> bool {
    quote == Quote::Double || !super::write::controlled(new)
}

/// Whether the arrays of `value` are nested more than `most` deep, an
/// array in no other one deep: found on a stack of its own, and never
/// looked for past `most`, so that no value is too deep to be asked about.
fn nested_past(value: &Value, most: usize) -> bool {
    let mut open = vec![(value, 0_usize)];
    while let Some((value, depth)) = open.pop() {
        if let Value::Array(entries) = value {
            let depth = depth.saturating_add(1);
            if depth > most {
                return true;
            }
            open.extend(entries.iter().map(|(_, inner)| (inner, depth)));
        }
    }
    false
}

/// Whether `text` is nothing but spaces, tabs and line ends.
fn blank(text: &str) -> bool {
    text.trim_matches([' ', '\t', '\n', '\r']).is_empty()
}

/// `text` with each of `splices`, which do not overlap, made: written from
/// the first byte on, so that the text is copied once however many there
/// are, as an aligned group of many elements makes one for each.
fn spliced(text: &str, mut splices: Vec<Splice>) -> String {
    splices.sort_by_key(|(range, _)| range.start);
    let mut out = String::with_capacity(text.len());
    let mut from = 0;
    for (range, with) in splices {
        if let (Some(kept), Some(_)) = (text.get(from..range.start), text.get(range.clone())) {
            out.push_str(kept);
            out.push_str(&with);
            from = range.end;
        }
    }
    out.push_str(text.get(from..).unwrap_or_default());
    out
}

#[cfg(test)]
mod tests;
