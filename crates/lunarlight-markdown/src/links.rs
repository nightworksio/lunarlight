//! The links of a document: where each is written, where it leads, and the
//! definitions its references are read from.
//!
//! A tool that checks a translation holds it to the links of its source: a
//! link may move, and none may vanish or appear. What a link is, and where
//! it leads, is what the parser reads, so every link here is a node of the
//! tree [`parse`] hands back, and nothing is read from the text that the
//! parser did not read as a link first. The text only says how a node is
//! written: with which brackets, and where the text between them ends.
//!
//! The guard that looks for a JSX element across a link's bracket reads
//! those places through [`place`] too, so a bracket is where both say.

use std::collections::BTreeMap;
use std::fmt;
use std::ops::Range;
use std::sync::Arc;

use markdown::mdast::{Node, ReferenceKind};

use crate::tree::{self, span};
use crate::{Error, Options, parse};

/// How a link is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum LinkKind {
    /// With its destination after its text: `[text](destination "title")`.
    Inline,
    /// By the label of a definition, after its text: `[text][label]`.
    Full,
    /// By its text as the label of a definition, before `[]`: `[text][]`.
    Collapsed,
    /// By its text alone as the label of a definition: `[text]`.
    Shortcut,
    /// As an address between angle brackets: `<https://example.com>`, or
    /// `<name@example.com>`.
    Autolink,
    /// As a bare address in the text, which GitHub's additions read as a
    /// link: `www.example.com`, `https://example.com` or
    /// `name@example.com`.
    Literal,
}

impl LinkKind {
    /// The kind's name, in lower case: what a caller logs and matches on,
    /// and what a vector expects.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Inline => "inline",
            Self::Full => "full",
            Self::Collapsed => "collapsed",
            Self::Shortcut => "shortcut",
            Self::Autolink => "autolink",
            Self::Literal => "literal",
        }
    }

    /// Whether the link leads where a definition says: a full, a collapsed
    /// or a shortcut reference.
    #[must_use]
    pub const fn is_reference(self) -> bool {
        matches!(self, Self::Full | Self::Collapsed | Self::Shortcut)
    }

    /// Whether the link's text is written between square brackets, as that
    /// of every kind but an address is.
    pub(crate) const fn bracketed(self) -> bool {
        !matches!(self, Self::Autolink | Self::Literal)
    }
}

/// A link or an image of a document.
#[derive(Clone, PartialEq, Eq)]
pub struct Link {
    kind: LinkKind,
    image: bool,
    destination: Arc<str>,
    title: Option<Arc<str>>,
    label: Option<String>,
    span: Range<usize>,
    text: Option<Range<usize>>,
}

impl Link {
    /// How it is written. An image is written as a link is, after a `!`,
    /// inline or by any of the three references.
    #[must_use]
    pub const fn kind(&self) -> LinkKind {
        self.kind
    }

    /// Whether it is an image: its text is a description, and its
    /// destination is what is shown.
    #[must_use]
    pub const fn is_image(&self) -> bool {
        self.image
    }

    /// Where it leads, as the parser reads it: with each backslash escape
    /// and character reference read, and nothing else changed. A reference
    /// leads where its definition says. The destination of an address
    /// written as a mailbox starts with `mailto:`, and that of a bare
    /// address that starts with `www.` starts with `http://`.
    #[must_use]
    pub fn destination(&self) -> &str {
        &self.destination
    }

    /// Its title, read as the destination is, where it has one. A
    /// reference has its definition's.
    #[must_use]
    pub fn title(&self) -> Option<&str> {
        self.title.as_deref()
    }

    /// The label of the definition a reference leads by, as
    /// [`Definition::label`] gives it, and nothing for any other kind.
    #[must_use]
    pub fn label(&self) -> Option<&str> {
        self.label.as_deref()
    }

    /// Where all of it is written, in bytes from the start of the text, on
    /// a character's boundary: from its first bracket, or the `!` of an
    /// image, to the end of its destination, label or last bracket.
    #[must_use]
    pub fn span(&self) -> Range<usize> {
        self.span.clone()
    }

    /// Where its text is written, in bytes, within [`Link::span`]: what is
    /// between its square brackets, or an image's description. The text of
    /// an address between angle brackets is the address, and that of a
    /// bare address is all of it.
    ///
    /// Nothing for an image written with its destination whose bytes hold
    /// `](` more than once, as `![a [b](c)](d)` does. The parser keeps a
    /// description as its text alone, so where it ends is told by the one
    /// `](` there is, and is not guessed at among several.
    #[must_use]
    pub fn text(&self) -> Option<Range<usize>> {
        self.text.clone()
    }
}

impl fmt::Debug for Link {
    /// How it is written and where, and not where it leads or what it is
    /// titled: an address may hold a credential, as `https://name:word@host`
    /// does.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Link")
            .field("kind", &self.kind)
            .field("image", &self.image)
            .field("span", &self.span)
            .finish_non_exhaustive()
    }
}

/// A link reference definition: `[label]: destination "title"`.
#[derive(Clone, PartialEq, Eq)]
pub struct Definition {
    label: String,
    destination: Arc<str>,
    title: Option<Arc<str>>,
    span: Range<usize>,
}

impl Definition {
    /// Its label as the parser matches a reference with it: without the
    /// space around it, each run of spaces, tabs and line ends within it
    /// one space, and its letters folded to one case, in lower case. A
    /// backslash is kept as it is written. Two labels that name one
    /// definition are the same text here, however each is written.
    ///
    /// The parser leaves out the first space within a label that starts
    /// with no space, so `Foo Bar baz` is `foobar baz` here, and it leads
    /// a reference written `[foobar baz]` by that definition too.
    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    /// Where it leads, read as [`Link::destination`] is.
    #[must_use]
    pub fn destination(&self) -> &str {
        &self.destination
    }

    /// Its title, where it has one.
    #[must_use]
    pub fn title(&self) -> Option<&str> {
        self.title.as_deref()
    }

    /// Where it is written, in bytes from the start of the text, without
    /// the end of its last line.
    #[must_use]
    pub fn span(&self) -> Range<usize> {
        self.span.clone()
    }
}

impl fmt::Debug for Definition {
    /// Where it is written, and not where it leads, as a [`Link`] is
    /// shown.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Definition")
            .field("span", &self.span)
            .finish_non_exhaustive()
    }
}

/// The links and the definitions of a document, each in the order they
/// are written.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Linked {
    links: Vec<Link>,
    definitions: Vec<Definition>,
}

impl Linked {
    /// Every link and image, in the order they start. An image in a
    /// link's text is listed after the link. A link never holds a link,
    /// and what an image's description holds is its text alone, so a link
    /// or an image written there is not listed.
    #[must_use]
    pub fn links(&self) -> &[Link] {
        &self.links
    }

    /// Every definition, those no reference leads by and those of a label
    /// that is defined before among them. A reference leads by the first
    /// of its label. A footnote's definition is none.
    #[must_use]
    pub fn definitions(&self) -> &[Definition] {
        &self.definitions
    }
}

/// Reads `text` as `options` say, as [`parse`] does, and finds its links
/// and its link reference definitions.
///
/// A link is what the parser reads as one. So a bracket behind a
/// backslash, a code span, a code block and an HTML block hold none, a
/// reference whose label is not defined is none, and a bare address is one
/// with GitHub's additions and text without them. MDX reads no address
/// between angle brackets. A footnote's reference is no link.
///
/// A translation that drops a definition unlinks every reference to it
/// without a link being taken out, which is why the definitions are listed
/// beside the links.
///
/// A text is read within the [`Limits`](crate::Limits) of `options`, which
/// bound its bytes and how deep its tree goes. It holds a link in three
/// bytes at the least, so there are at most a third as many as bytes. After
/// the parser, the tree is walked twice and each byte of a link is read at
/// most once more, to find where its text ends, so finding the links takes
/// time that grows with the text, and with the number of definitions times
/// its logarithm. A reference shares its definition's destination, so what
/// is handed back grows with the text too, however many references lead by
/// one long definition. Brackets that are never closed, as in `[[[[` or
/// `[a](` written over and over, are text to the parser and cost nothing
/// here.
///
/// # Errors
///
/// What [`parse`] refuses, as it refuses it.
pub fn links(text: &str, options: &Options) -> Result<Linked, Error> {
    let root = parse(text, options)?.into_tree();
    let linked = read(text, &root);
    tree::release(root);
    Ok(linked)
}

/// Where a link leads, its title, and the label it leads by.
type Leads = (Arc<str>, Option<Arc<str>>, Option<String>);

/// The links and the definitions of the tree `root`, which `text` was
/// read into.
fn read(text: &str, root: &Node) -> Linked {
    let mut definitions = Vec::new();
    let mut first: BTreeMap<&str, usize> = BTreeMap::new();
    tree::walk(root, |node, _| {
        if let (Node::Definition(defined), Some(span)) = (node, span(node)) {
            first
                .entry(defined.identifier.as_str())
                .or_insert(definitions.len());
            definitions.push(Definition {
                label: defined.identifier.clone(),
                destination: Arc::from(defined.url.as_str()),
                title: defined.title.as_deref().map(Arc::from),
                span,
            });
        }
    });
    let led = |identifier: &str| -> Option<Leads> {
        let defined: &Definition = definitions.get(*first.get(identifier)?)?;
        Some((
            Arc::clone(&defined.destination),
            defined.title.clone(),
            Some(defined.label.clone()),
        ))
    };
    let mut links = Vec::new();
    tree::walk(root, |node, _| {
        let leads: Option<Leads> = match node {
            Node::Link(link) => Some((
                Arc::from(link.url.as_str()),
                link.title.as_deref().map(Arc::from),
                None,
            )),
            Node::Image(image) => Some((
                Arc::from(image.url.as_str()),
                image.title.as_deref().map(Arc::from),
                None,
            )),
            Node::LinkReference(reference) => led(&reference.identifier),
            Node::ImageReference(reference) => led(&reference.identifier),
            _ => None,
        };
        if let (Some(place), Some((destination, title, label))) = (place(text, node), leads) {
            links.push(Link {
                kind: place.kind,
                image: place.image,
                destination,
                title,
                label,
                text: place.text(),
                span: place.span,
            });
        }
    });
    Linked { links, definitions }
}

/// How a link or an image is written, and where.
pub(crate) struct Place {
    /// How it is written.
    pub(crate) kind: LinkKind,
    /// Whether it is an image.
    pub(crate) image: bool,
    /// Where all of it is.
    pub(crate) span: Range<usize>,
    /// Where its text ends: at the bracket that closes it, or where an
    /// address does. One place, but for an image written with its
    /// destination, which has one for each `](` in its bytes, the bracket
    /// that closes its description among them.
    ends: Vec<usize>,
}

impl Place {
    /// Where its text is, where it ends at one place: after the bracket
    /// that opens it, which a bare address has none of and an image has a
    /// `!` before.
    pub(crate) fn text(&self) -> Option<Range<usize>> {
        let [end] = self.ends.as_slice() else {
            return None;
        };
        let start = self
            .span
            .start
            .saturating_add(usize::from(self.kind != LinkKind::Literal))
            .saturating_add(usize::from(self.image));
        (start <= *end).then_some(start..*end)
    }

    /// All of it, and then its text with its brackets, once for each place
    /// the text may end at: every range a bracket of it may be an edge of.
    pub(crate) fn brackets(&self) -> impl Iterator<Item = Range<usize>> + '_ {
        let labels = self
            .ends
            .iter()
            .map(|end| self.span.start..end.saturating_add(1));
        std::iter::once(self.span.clone()).chain(labels)
    }
}

/// How `node` is written in `text` and where, if it is a link or an image
/// with a place.
///
/// The tree says what the node is and where it starts and ends, and the
/// text says the rest. A link's text ends at the first `]` after the last
/// node it holds, since nothing but space is between them. A reference's
/// ends where its kind says, counted from its end. An image holds no
/// nodes, so its description ends at a `](`: the bracket that closes it
/// has the destination straight after it.
pub(crate) fn place(text: &str, node: &Node) -> Option<Place> {
    let span = span(node)?;
    let bytes = text.as_bytes();
    let (kind, image, ends) = match node {
        Node::Link(link) => match bytes.get(span.start) {
            Some(b'[') => {
                let last = link.children.last().and_then(tree::span);
                let from = last.map_or(span.start.saturating_add(1), |last| last.end);
                let closes = bytes.get(from..span.end).unwrap_or_default();
                let close = closes.iter().position(|byte| *byte == b']');
                let ends = close.map(|at| from.saturating_add(at));
                (LinkKind::Inline, false, ends.into_iter().collect())
            }
            Some(b'<') => (LinkKind::Autolink, false, vec![span.end.saturating_sub(1)]),
            _ => (LinkKind::Literal, false, vec![span.end]),
        },
        Node::Image(_) => (LinkKind::Inline, true, resources(bytes, &span)),
        Node::LinkReference(reference) => {
            let (kind, ends) = referred(bytes, &span, reference.reference_kind);
            (kind, false, ends)
        }
        Node::ImageReference(reference) => {
            let (kind, ends) = referred(bytes, &span, reference.reference_kind);
            (kind, true, ends)
        }
        _ => return None,
    };
    Some(Place {
        kind,
        image,
        span,
        ends,
    })
}

/// Where each `]` with a `(` straight after it is, in the image at `span`,
/// after the `![` that opens it.
fn resources(bytes: &[u8], span: &Range<usize>) -> Vec<usize> {
    let from = span.start.saturating_add(2);
    let within = bytes.get(from..span.end).unwrap_or_default();
    within
        .windows(2)
        .enumerate()
        .filter(|(_, pair)| *pair == b"](")
        .map(|(at, _)| from.saturating_add(at))
        .collect()
}

/// The kind of the reference at `span`, and where its text ends: one
/// before its end as a shortcut, three before it as a collapsed one, which
/// ends with `][]`, and one before the bracket that opens its label as a
/// full one.
fn referred(bytes: &[u8], span: &Range<usize>, kind: ReferenceKind) -> (LinkKind, Vec<usize>) {
    match kind {
        ReferenceKind::Shortcut => (LinkKind::Shortcut, vec![span.end.saturating_sub(1)]),
        ReferenceKind::Collapsed => (LinkKind::Collapsed, vec![span.end.saturating_sub(3)]),
        ReferenceKind::Full => (
            LinkKind::Full,
            before_label(bytes, span).into_iter().collect(),
        ),
    }
}

/// Where the text of the full reference at `span` ends: one before the
/// last `[` in it that no backslash escapes, which opens its label, since
/// a label holds no bracket but behind a backslash.
fn before_label(bytes: &[u8], span: &Range<usize>) -> Option<usize> {
    let within = bytes.get(span.clone())?;
    let opens = within
        .iter()
        .enumerate()
        .rev()
        .find(|(at, byte)| **byte == b'[' && !escaped(within, *at))
        .map(|(at, _)| at)?;
    span.start.saturating_add(opens).checked_sub(1)
}

/// Whether the byte at `at` is behind a backslash that escapes it: an odd
/// number of them is straight before it, each two before the last being a
/// backslash written as itself.
pub(crate) fn escaped(bytes: &[u8], at: usize) -> bool {
    let before = bytes.get(..at).unwrap_or_default();
    let backslashes = before.iter().rev().take_while(|byte| **byte == b'\\');
    backslashes.count() & 1 == 1
}

#[cfg(test)]
mod tests;
