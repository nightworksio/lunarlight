//! The elements open while HTML is read, with what the rules ask of them
//! kept as each element opens and closes.
//!
//! A tag asks which element it ends or sets the rules for: the innermost
//! open element of a name, unless an element that bounds the search is
//! open inside it, or the innermost that sets the insertion mode. Walked
//! back over the elements open, each answer costs the depth, and a page of
//! a few hundred elements left open and millions of tags after them costs
//! billions of steps. So each element keeps where the innermost element of
//! each kind that bounds a search is open, it included, and the innermost
//! open element of each name is kept in a map: every answer is a lookup.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use crate::html::names::{self, Name, Space};
use crate::html::rules::Mode;

/// An element that is open.
#[derive(Debug)]
pub(super) struct Open<'t> {
    /// Its name as written, which an end tag of a name HTML does not treat
    /// apart is matched against.
    pub(super) written: &'t str,
    pub(super) name: Name,
    pub(super) space: Space,
    /// Whether it is a `MathML` `annotation-xml` whose encoding is HTML, in
    /// which HTML is read.
    point: bool,
    /// The bytes of text it holds directly.
    pub(super) held: usize,
    /// Where the element of its space and name that was innermost before it
    /// opened is open, which is the innermost again once it closes.
    below: Option<usize>,
    /// What the elements open at and below it make innermost.
    innermost: Innermost,
}

impl Open<'_> {
    /// Whether it is the HTML element `name`, which is folded.
    pub(super) fn is(&self, name: &str) -> bool {
        self.space == Space::Html && self.name.as_str() == name
    }

    /// Whether what it holds is read as HTML although it is in SVG or
    /// `MathML`: WHATWG's HTML integration point.
    pub(super) fn integrates(&self) -> bool {
        self.point
            || (self.space == Space::Svg
                && matches!(self.name.as_str(), "foreignobject" | "desc" | "title"))
    }
}

/// Where the innermost element of each kind a search stops at is open,
/// among the elements open at and below one.
#[derive(Debug, Clone, Copy, Default)]
struct Innermost {
    /// The insertion mode the innermost HTML element that sets one puts a
    /// browser in, and the rules of the body where none does.
    mode: Mode,
    /// An HTML element.
    html: Option<usize>,
    /// An element past which no scope but a table's looks.
    boundary: Option<usize>,
    /// An element WHATWG calls special, past which an end tag with no rule
    /// of its own does not look.
    special: Option<usize>,
    /// A special element other than an `address`, a `div` or a `p`, past
    /// which a list item does not look for the one before it.
    item: Option<usize>,
}

/// A name as written, ordered without regard to ASCII case, as HTML
/// compares names.
#[derive(Debug, Clone, Copy)]
struct Folded<'t>(&'t str);

impl Folded<'_> {
    fn bytes(&self) -> impl Iterator<Item = u8> + '_ {
        self.0.bytes().map(|byte| byte.to_ascii_lowercase())
    }
}

impl Ord for Folded<'_> {
    fn cmp(&self, other: &Self) -> Ordering {
        self.bytes().cmp(other.bytes())
    }
}

impl PartialOrd for Folded<'_> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for Folded<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.0.eq_ignore_ascii_case(other.0)
    }
}

impl Eq for Folded<'_> {}

/// The elements open, the innermost last.
#[derive(Debug, Default)]
pub(super) struct Elements<'t> {
    open: Vec<Open<'t>>,
    /// Where the innermost open element of each space and name is.
    named: BTreeMap<(Space, Folded<'t>), usize>,
}

impl<'t> Elements<'t> {
    /// Opens an element inside the innermost.
    pub(super) fn push(&mut self, written: &'t str, name: Name, space: Space, point: bool) {
        let index = self.open.len();
        let here = Some(index);
        let mut innermost = self
            .open
            .last()
            .map(|open| open.innermost)
            .unwrap_or_default();
        if space == Space::Html {
            innermost.html = here;
            if let Some(mode) = Mode::of(name) {
                innermost.mode = mode;
            }
        }
        if names::is_boundary(name, space) {
            innermost.boundary = here;
        }
        if names::is_special(name, space) {
            innermost.special = here;
            let passed = space == Space::Html && matches!(name.as_str(), "address" | "div" | "p");
            if !passed {
                innermost.item = here;
            }
        }
        let below = self.named.insert((space, Folded(written)), index);
        self.open.push(Open {
            written,
            name,
            space,
            point,
            held: 0,
            below,
            innermost,
        });
    }

    /// Closes the innermost element, where one is open.
    pub(super) fn pop(&mut self) -> Option<Open<'t>> {
        let open = self.open.pop()?;
        let key = (open.space, Folded(open.written));
        match open.below {
            Some(below) => {
                self.named.insert(key, below);
            }
            None => {
                self.named.remove(&key);
            }
        }
        Some(open)
    }

    pub(super) fn last(&self) -> Option<&Open<'t>> {
        self.open.last()
    }

    pub(super) fn last_mut(&mut self) -> Option<&mut Open<'t>> {
        self.open.last_mut()
    }

    pub(super) fn len(&self) -> usize {
        self.open.len()
    }

    pub(super) fn is_empty(&self) -> bool {
        self.open.is_empty()
    }

    fn innermost(&self) -> Innermost {
        self.open
            .last()
            .map(|open| open.innermost)
            .unwrap_or_default()
    }

    /// The insertion mode the elements open put a browser in.
    pub(super) fn mode(&self) -> Mode {
        self.innermost().mode
    }

    /// Where the innermost HTML element is open.
    pub(super) fn html(&self) -> Option<usize> {
        self.innermost().html
    }

    /// Where the innermost element past which no scope but a table's looks
    /// is open.
    pub(super) fn boundary(&self) -> Option<usize> {
        self.innermost().boundary
    }

    /// Where the innermost special element is open.
    pub(super) fn special(&self) -> Option<usize> {
        self.innermost().special
    }

    /// Where the innermost special element other than an `address`, a `div`
    /// or a `p` is open.
    pub(super) fn item(&self) -> Option<usize> {
        self.innermost().item
    }

    /// Where the innermost element of `space` named `name`, in any case, is
    /// open.
    pub(super) fn named(&self, space: Space, name: &str) -> Option<usize> {
        // The map's names live as long as the text; one looked for may live
        // shorter, and the map is read as one of names that live as long.
        let named: &BTreeMap<(Space, Folded<'_>), usize> = &self.named;
        named.get(&(space, Folded(name))).copied()
    }

    /// Where the innermost element of SVG or `MathML` named `name`, in any
    /// case, is open, where no HTML element is open inside it: where the
    /// innermost HTML element at or below it is the innermost of all.
    pub(super) fn foreign(&self, name: &str) -> Option<usize> {
        let index = [Space::Svg, Space::Math]
            .into_iter()
            .filter_map(|space| self.named(space, name))
            .max()?;
        let open = self.open.get(index)?;
        (open.innermost.html == self.html()).then_some(index)
    }

    /// Where the innermost of the HTML elements `names` is open.
    pub(super) fn any_named(&self, names: &[&str]) -> Option<usize> {
        names
            .iter()
            .filter_map(|name| self.named(Space::Html, name))
            .max()
    }
}

#[cfg(test)]
mod tests;
