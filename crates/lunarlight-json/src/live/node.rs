//! One value of an edited text: where each part of it is kept.

use std::borrow::Borrow;
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::sync::Arc;

use zeroize::Zeroizing;

use super::extent::Extent;
use super::order::Links;

/// Bytes of the store, which holds the text as it was given and what the
/// edits added.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Span {
    pub(super) start: usize,
    pub(super) end: usize,
}

impl Span {
    /// No bytes.
    pub(super) const NONE: Self = Self { start: 0, end: 0 };

    /// The one byte at `at`.
    pub(super) const fn byte(at: usize) -> Self {
        Self {
            start: at,
            end: at.saturating_add(1),
        }
    }

    pub(super) const fn len(self) -> usize {
        self.end.saturating_sub(self.start)
    }
}

/// Space between two values, measured once: it may be as long as the text,
/// and many an edit may come by it.
#[derive(Debug, Clone, Copy)]
pub(super) struct Space {
    pub(super) span: Span,
    pub(super) extent: Extent,
}

impl Space {
    /// No space.
    pub(super) const NONE: Self = Self {
        span: Span::NONE,
        extent: Extent::NONE,
    };
}

/// What a key says: a copy apart from the text, wiped when the
/// last that holds it lets go of it.
#[derive(Clone)]
pub(super) struct Name(Arc<Zeroizing<String>>);

impl Name {
    pub(super) fn new(text: &str) -> Self {
        Self(Arc::new(Zeroizing::new(text.to_owned())))
    }

    pub(super) fn text(&self) -> &str {
        &self.0
    }
}

/// Names are looked up by what they say, and ordered by it.
impl Borrow<str> for Name {
    fn borrow(&self) -> &str {
        self.text()
    }
}

impl PartialEq for Name {
    fn eq(&self, other: &Self) -> bool {
        self.text() == other.text()
    }
}

impl Eq for Name {}

impl PartialOrd for Name {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Name {
    fn cmp(&self, other: &Self) -> Ordering {
        self.text().cmp(other.text())
    }
}

/// Text between two quotes, each of which an edit leaves where it is.
#[derive(Debug, Clone, Copy)]
pub(super) struct Quoted {
    pub(super) open: usize,
    pub(super) inside: Span,
    pub(super) close: usize,
}

impl Quoted {
    /// The text of `span`, which starts and ends with a quote.
    pub(super) const fn of(span: Span) -> Self {
        let close = span.end.saturating_sub(1);
        Self {
            open: span.start,
            inside: Span {
                start: span.start.saturating_add(1),
                end: close,
            },
            close,
        }
    }

    /// How many bytes it is, with its quotes.
    pub(super) const fn len(self) -> usize {
        self.inside.len().saturating_add(2)
    }

    /// The parts it is in, in order.
    pub(super) const fn spans(self) -> [Span; 3] {
        [Span::byte(self.open), self.inside, Span::byte(self.close)]
    }
}

/// The key of a member.
pub(super) struct Key {
    pub(super) quoted: Quoted,
    pub(super) name: Name,
    /// What is between it and the value, the colon included.
    pub(super) colon: Span,
}

/// What a value is.
pub(super) enum What {
    /// `null`, a bool or a number.
    Word(Span),
    String(Quoted),
    /// An array or object.
    Holder(Box<Holder>),
}

/// An array or object.
pub(super) struct Holder {
    pub(super) object: bool,
    pub(super) open: usize,
    pub(super) close: usize,
    /// The space before its closing bracket, the last part of it first: what
    /// was after a member goes before the rest when all after that member is
    /// taken out.
    pub(super) end: Vec<Span>,
    /// What that space comes to.
    pub(super) room: Extent,
    /// The topmost of what it has.
    pub(super) top: Option<usize>,
    /// Its members by their keys, those of one key in the order they are
    /// written.
    pub(super) names: BTreeMap<Name, Vec<usize>>,
    /// How many of its members have a key before that of the one before
    /// them.
    pub(super) falls: usize,
}

/// A value, and what is around it up to its neighbours.
pub(super) struct Node {
    pub(super) links: Links,
    /// Whether it is the first of its array or object.
    pub(super) first: bool,
    /// The space before it, or before its key, after the bracket or comma
    /// before it.
    pub(super) gap: Space,
    /// Its key, when it is a member's value.
    pub(super) key: Option<Box<Key>>,
    pub(super) what: What,
    /// What its key, the colon and it come to, or of an array or object
    /// its opening bracket.
    pub(super) opening: Extent,
    /// The space after it, before the comma. The last has none: that before
    /// the closing bracket is its array's or object's.
    pub(super) after: Span,
    /// The comma after it, which the last has not.
    pub(super) comma: Option<usize>,
    /// What the two come to.
    pub(super) tail: Extent,
}

impl Node {
    /// A `null` in no bytes.
    pub(super) const NONE: &Self = &Self {
        links: Links::NONE,
        first: false,
        gap: Space::NONE,
        key: None,
        what: What::Word(Span::NONE),
        opening: Extent::NONE,
        after: Span::NONE,
        comma: None,
        tail: Extent::NONE,
    };

    /// What its key says.
    pub(super) fn name(&self) -> Option<&str> {
        Some(self.key.as_ref()?.name.text())
    }

    /// How many of its bytes are in its [`opening`](Self::opening).
    pub(super) fn opened(&self) -> usize {
        match &self.what {
            What::Word(span) => span.len(),
            What::String(quoted) => quoted.len(),
            What::Holder(_) => 1,
        }
    }

    /// Makes it `what`, in place of what it was.
    pub(super) fn become_value(&mut self, what: What) {
        let old = self.opened();
        self.what = what;
        self.opening = self.opening.resized(old, self.opened());
    }

    /// Puts `after` and the comma at `comma` after it.
    pub(super) fn separate(&mut self, after: Space, comma: usize) {
        self.after = after.span;
        self.comma = Some(comma);
        self.tail = after.extent.then(Extent::plain(1));
    }

    /// What the space before its closing bracket and the bracket come to,
    /// where it is an array or object.
    pub(super) fn closing(&self) -> Extent {
        match &self.what {
            What::Word(_) | What::String(_) => Extent::NONE,
            What::Holder(holder) => holder.room.then(Extent::plain(1)),
        }
    }

    /// Changes it where it is an array or object.
    pub(super) fn hold(&mut self, change: impl FnOnce(&mut Holder)) {
        if let What::Holder(holder) = &mut self.what {
            change(holder);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_looked_up_and_ordered_by_what_it_says() {
        let (a, b) = (Name::new("a"), Name::new("b"));
        assert!(a == Name::new("a") && a != b);
        assert_eq!(a.partial_cmp(&b), Some(Ordering::Less));
        assert_eq!(b.cmp(&a), Ordering::Greater);
        let names = BTreeMap::from([(b, 2), (a, 1)]);
        assert_eq!(names.get("b"), Some(&2));
        assert!(names.values().is_sorted());
    }
}
