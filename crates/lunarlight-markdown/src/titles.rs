//! The title of a link or an image written over more than one line.
//!
//! The parser stops the process on a title with a space or a tab before one
//! of its line ends, as in `[a](b "c ` over `d")`. Wrapping a paragraph
//! writes such a title, so it is read rather than refused. The parser
//! leaves those blanks out of every title it reads, so it is handed the
//! text without them, and each place in the tree is then put where it is in
//! the text as written.
//!
//! What may be a title is found in the bytes, and may be none: the same
//! bytes in code, or after a bracket that closes nothing. There a blank
//! counts, as two that end a line of text break it. So a text with what may
//! be such a title is read twice:
//!
//! 1. Without the blanks of everything that may be a title, which tells
//!    what is one. No title in it has such a blank, whatever the parser
//!    takes it for and whichever of its constructs are on, so this is also
//!    the text every guard that reads links is handed.
//! 2. Without the blanks of what is a title alone, which is the answer.
//!    Where nothing else had one, the first tree is that already.
//!
//! The second text is only safe if the two are read alike, and they are.
//! Within a paragraph a line end is a blank itself. Every construct that
//! takes one takes the blanks before it too, and every one that stops at a
//! line end stops at a blank, or, as a destination in `<>`, meets the line
//! end just after. So each starts and ends where it would, and only what it
//! holds differs: a break, or what is in code, in a tag or in an
//! expression. What may be a title is only looked for within a paragraph or
//! a heading, as a parse that reads nothing in text tells them, since a
//! blank that ends a line of MDX's `import` is no part of a text.
//!
//! Three things are not told that way, and a document that turns on one is
//! refused as [`Kind::UnclearTitle`]:
//!
//! - An image keeps its description as text alone, so whether what may be a
//!   title within it is one is not in the tree, nor which of two `](` ends
//!   the description where the image's own title could start after either.
//! - The parser reads no label longer than 999 bytes, blanks that end a
//!   line among them, so one that holds what may be a title might be a
//!   label only once its blanks are left out.
//! - With GitHub's additions, the parser looks for email addresses in an
//!   image's title too, and stops the process on one in a title over more
//!   than one line, whatever its blanks are. So what may be such a title is
//!   refused where an image may start before it in its paragraph. A link's
//!   title is not searched, and an image's on one line is read.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::ops::Range;

use markdown::ParseOptions;
use markdown::mdast::{AttributeContent, AttributeValue, Node};
use markdown::unist::Position;

use crate::guard::{parsed, without_text};
use crate::tree::{self, span};
use crate::{Error, Kind, Options};

/// The longest label the parser reads, in bytes.
const LABEL: usize = 999;

/// What may be a title, after what may be the bracket that closes a link's
/// text and its destination.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Title {
    /// Where the `]` is.
    label: usize,
    /// Where the link or the image ends, after the `)`.
    end: usize,
    /// Where it is, from the mark that opens it to the one that closes it.
    written: Range<usize>,
    /// Which of the blanks that end a line are in it, by their number.
    blanks: Range<usize>,
}

/// What may be each title of a text.
#[derive(Debug)]
pub(crate) struct Titles<'t> {
    text: &'t str,
    /// Where the blanks are that end each line that ends in any.
    blanks: Vec<Range<usize>>,
    /// In the order of the brackets before them.
    found: Vec<Title>,
}

impl<'t> Titles<'t> {
    /// What may be a title in `text`, to be read by the parser's options
    /// `parser` builds. It is none where no blank ends a line of any.
    ///
    /// # Errors
    ///
    /// What the blocks of `text` are refused for, as the document is, and
    /// [`Kind::UnclearTitle`] at a label that is one only without blanks,
    /// or at the bracket before what may be an image's title over more than
    /// one line with an email address in it.
    pub(crate) fn find(
        text: &'t str,
        parser: &dyn Fn() -> ParseOptions,
        options: &Options,
    ) -> Result<Self, Error> {
        let blanks = ending(text);
        let mut titles = Self {
            text,
            found: titles(text, &blanks),
            blanks,
        };
        let addressed = if parser().constructs.gfm_autolink_literal {
            addressed(text, &titles.found)
        } else {
            Vec::new()
        };
        if titles.doubtful() || !addressed.is_empty() {
            let blocks = blocks(text, parser, options)?;
            let images: Vec<usize> = text.match_indices("![").map(|(at, _)| at).collect();
            let image = |title: &&&Title| {
                block(&blocks, title).is_some_and(|block| {
                    let before = block.start..title.label;
                    !numbers(&images, |at| *at, &before).is_empty()
                })
            };
            if let Some(title) = addressed.iter().find(image) {
                return Err(Error::new(Kind::UnclearTitle, text, title.label));
            }
            titles.found.retain(|title| block(&blocks, title).is_some());
        }
        if !titles.doubtful() {
            titles.found.clear();
        }
        match overlong(text, &titles.without(titles.found.iter())) {
            Some(at) => Err(Error::new(Kind::UnclearTitle, text, at)),
            None => Ok(titles),
        }
    }

    /// Whether a blank ends a line of what may be a title.
    fn doubtful(&self) -> bool {
        self.found.iter().any(|title| !title.blanks.is_empty())
    }

    /// The text without the blanks that end a line of what may be a title.
    pub(crate) fn cut(&self) -> Cut<'t> {
        Cut::of(self.text, self.without(self.found.iter()))
    }

    /// The text without the blanks that end a line of what is a title, as
    /// `root` tells, the tree of [`Self::cut`], or none where that is the
    /// same text.
    ///
    /// # Errors
    ///
    /// [`Kind::UnclearTitle`] at the bracket before what may be a title of
    /// a link in an image's description, or one of two of the image.
    pub(crate) fn told(&self, root: &Node, cut: &Cut<'_>) -> Result<Option<Cut<'t>>, Error> {
        let mut ending: BTreeMap<usize, Vec<&Title>> = BTreeMap::new();
        for title in &self.found {
            ending.entry(title.end).or_default().push(title);
        }
        let mut real = Vec::new();
        let mut unclear = None;
        tree::walk(root, |node, _| {
            let whole = cut.written(&span(node).unwrap_or_default());
            let own = |from: usize| {
                let titles = ending.get(&whole.end).into_iter().flatten();
                titles.copied().filter(move |title| title.label >= from)
            };
            match node {
                Node::Link(link) => {
                    // Its text ends at the first bracket after all it holds.
                    let text = link.children.last().and_then(span);
                    let from = text.map_or(whole.start, |text| cut.written(&text).end);
                    real.extend(own(from).next());
                }
                Node::Image(_) | Node::ImageReference(_) => {
                    let titled = matches!(node, Node::Image(image) if image.title.is_some());
                    let mut owns = own(whole.start).filter(|_| titled);
                    let described = match (owns.next(), owns.next()) {
                        (Some(title), None) => {
                            real.push(title);
                            title.label
                        }
                        _ => whole.end,
                    };
                    let inside = whole.start..described;
                    let held = numbers(&self.found, |title| title.label, &inside);
                    let mut held = self.found.get(held).into_iter().flatten();
                    let held =
                        held.find(|title| title.end <= whole.end && !title.blanks.is_empty());
                    unclear = unclear.or(held.map(|title| title.label));
                }
                _ => {}
            }
        });
        if let Some(at) = unclear {
            return Err(Error::new(Kind::UnclearTitle, self.text, at));
        }
        let told = self.without(real.into_iter());
        Ok((told.len() < cut.left_out.len()).then(|| Cut::of(self.text, told)))
    }

    /// Where the blanks are that end a line of `titles`, each once and in
    /// the order they are written, whichever of `titles` overlap.
    fn without<'a>(&self, titles: impl Iterator<Item = &'a Title>) -> Vec<Range<usize>> {
        let mut numbers: Vec<Range<usize>> = titles.map(|title| title.blanks.clone()).collect();
        numbers.sort_unstable_by_key(|blanks| blanks.start);
        let mut found = Vec::new();
        let mut next = 0;
        for blanks in numbers {
            let left = next.max(blanks.start)..blanks.end;
            found.extend(self.blanks.get(left).into_iter().flatten().cloned());
            next = next.max(blanks.end);
        }
        found
    }
}

/// A text without some of its blanks, each of which ended a line.
#[derive(Debug)]
pub(crate) struct Cut<'t> {
    text: Cow<'t, str>,
    /// Where each run of blanks was in what is left, and how many bytes are
    /// left out up to the end of it.
    left_out: Vec<(usize, usize)>,
}

impl<'t> Cut<'t> {
    /// `text` without `blanks`, which are in order.
    fn of(text: &'t str, blanks: Vec<Range<usize>>) -> Self {
        if blanks.is_empty() {
            return Self {
                text: Cow::Borrowed(text),
                left_out: Vec::new(),
            };
        }
        let mut left = String::with_capacity(text.len());
        let mut left_out = Vec::with_capacity(blanks.len());
        let mut from = 0;
        for run in blanks {
            left.push_str(text.get(from..run.start).unwrap_or_default());
            from = run.end;
            left_out.push((left.len(), from.saturating_sub(left.len())));
        }
        left.push_str(text.get(from..).unwrap_or_default());
        Self {
            text: Cow::Owned(left),
            left_out,
        }
    }

    /// The text that is left, which the parser is handed.
    pub(crate) fn text(&self) -> &str {
        &self.text
    }

    /// Where the byte at `at` of what is left is in the text as written.
    fn place(&self, at: usize) -> usize {
        let before = self.left_out.partition_point(|(cut, _)| *cut <= at);
        let last = self.left_out.get(..before).and_then(<[_]>::last);
        at.saturating_add(last.map_or(0, |(_, length)| *length))
    }

    /// Where the bytes at `span` of what is left are in the text as
    /// written, without the blanks left out straight after them.
    fn written(&self, span: &Range<usize>) -> Range<usize> {
        let last = self.place(span.end.saturating_sub(1));
        self.place(span.start)..last.saturating_add(1)
    }

    /// `error`, of what is left, as the error of `text`.
    pub(crate) fn error(&self, error: Error, text: &str) -> Error {
        let at = self.place(error.at());
        error.moved(text, at)
    }

    /// Puts each node of `root`, the tree of what is left, where it is in
    /// the text as written.
    ///
    /// Only a title has blanks left out, where no node starts or ends, and
    /// they end their line. So no line, and no column of a node, is another.
    pub(crate) fn restore(&self, root: &mut Node) {
        if self.left_out.is_empty() {
            return;
        }
        let mut pending = vec![root];
        while let Some(node) = pending.pop() {
            if let Some(Position { start, end }) = node.position_mut() {
                start.offset = self.place(start.offset);
                end.offset = self.place(end.offset);
            }
            for (_, at) in stops(node) {
                *at = self.place(*at);
            }
            pending.extend(node.children_mut().into_iter().flatten());
        }
    }
}

/// Where each slice of an expression or an import of `node` is, beside
/// where it is in the value.
fn stops(node: &mut Node) -> Vec<&mut (usize, usize)> {
    match node {
        Node::MdxjsEsm(esm) => esm.stops.iter_mut().collect(),
        Node::MdxFlowExpression(expression) => expression.stops.iter_mut().collect(),
        Node::MdxTextExpression(expression) => expression.stops.iter_mut().collect(),
        Node::MdxJsxFlowElement(element) => held(&mut element.attributes),
        Node::MdxJsxTextElement(element) => held(&mut element.attributes),
        _ => Vec::new(),
    }
}

/// The same, of each expression among a tag's attributes.
fn held(attributes: &mut [AttributeContent]) -> Vec<&mut (usize, usize)> {
    attributes
        .iter_mut()
        .flat_map(|attribute| match attribute {
            AttributeContent::Expression(expression) => expression.stops.as_mut_slice(),
            AttributeContent::Property(property) => match &mut property.value {
                Some(AttributeValue::Expression(expression)) => expression.stops.as_mut_slice(),
                _ => &mut [],
            },
        })
        .collect()
}

/// Where each paragraph and heading of `text` is, in the order they are
/// written.
///
/// Nothing in text is read, so the parser cannot stop on a title, and no
/// construct in text changes where a block is.
fn blocks(
    text: &str,
    parser: &dyn Fn() -> ParseOptions,
    options: &Options,
) -> Result<Vec<Range<usize>>, Error> {
    let root = parsed(text, &|| without_text(parser()), options)?;
    let mut found = Vec::new();
    tree::walk(&root, |node, _| {
        if matches!(node, Node::Paragraph(_) | Node::Heading(_)) {
            found.extend(span(node));
        }
    });
    tree::release(root);
    Ok(found)
}

/// Which of `blocks`, which are in order, `title` is in, with the bracket
/// before it and the one after.
fn block<'b>(blocks: &'b [Range<usize>], title: &Title) -> Option<&'b Range<usize>> {
    let after = blocks.partition_point(|block| block.start <= title.label);
    let block = blocks.get(..after)?.last()?;
    (title.end <= block.end).then_some(block)
}

/// Each of `titles` that is over more than one line of `text` and holds
/// what may be an email address written bare: an `@` after what may end
/// the name before it.
fn addressed<'a>(text: &str, titles: &'a [Title]) -> Vec<&'a Title> {
    let named = |at: &usize| {
        let name = text.as_bytes().get(..*at).and_then(<[_]>::last);
        name.is_some_and(|byte| byte.is_ascii_alphanumeric() || b"+-._".contains(byte))
    };
    let found = |(at, _)| at;
    let addresses: Vec<usize> = text.match_indices('@').map(found).filter(named).collect();
    let lines: Vec<usize> = text.match_indices(['\n', '\r']).map(found).collect();
    let holds = |places, title: &Title| !numbers(places, |at| *at, &title.written).is_empty();
    titles
        .iter()
        .filter(|title| holds(&addresses, title) && holds(&lines, title))
        .collect()
}

/// Which of `sorted` are in `range`, by their number, where `at` says where
/// each is and they are in that order.
fn numbers<T>(sorted: &[T], at: impl Fn(&T) -> usize, range: &Range<usize>) -> Range<usize> {
    let first = sorted.partition_point(|one| at(one) < range.start);
    let after = sorted.partition_point(|one| at(one) < range.end);
    first..after
}

/// Where the blanks are that end each line of `text` that ends in any.
fn ending(text: &str) -> Vec<Range<usize>> {
    text.match_indices(['\n', '\r'])
        .filter_map(|(at, _)| {
            let line = text.get(..at).unwrap_or_default();
            let shown = line.trim_end_matches([' ', '\t']).len();
            (shown < at).then_some(shown..at)
        })
        .collect()
}

/// Where the first bracket is that may open a label of `text` the parser
/// reads only without `blanks`, which are in order, if one may.
///
/// A label goes on to the first bracket no backslash escapes, and may open
/// at one that a backslash does, where that is an address's own. The first
/// of these holds all that the others do.
fn overlong(text: &str, blanks: &[Range<usize>]) -> Option<usize> {
    let mut opened = None;
    let mut escaped = false;
    for (at, byte) in text.bytes().enumerate() {
        match byte {
            b'[' if !escaped => opened = Some(at),
            b'[' => opened = opened.or(Some(at)),
            b']' if !escaped => {
                let label = opened.take().map(|start| start..at).filter(|label| {
                    label.len() > LABEL.saturating_add(1)
                        && !numbers(blanks, |run| run.start, label).is_empty()
                });
                if let Some(label) = label {
                    return Some(label.start);
                }
            }
            _ => {}
        }
        escaped = byte == b'\\' && !escaped;
    }
    None
}

/// What may be each title in `text`, whose lines end in `blanks`, in the
/// order of the brackets before them: after a `](`, a destination and a
/// blank, from the mark that opens it to the one that closes it before the
/// `)`.
///
/// A backslash before the bracket makes it no other: an address written
/// bare may end in the backslash, and the bracket is then a link's.
fn titles(text: &str, blanks: &[Range<usize>]) -> Vec<Title> {
    let bytes = text.as_bytes();
    let mut found = Vec::new();
    let mut read = Read::default();
    for (label, bracket) in text.match_indices("](") {
        let [first, second] = read.opened(bytes, label.saturating_add(bracket.len()));
        for opened in [first, second].into_iter().flatten() {
            let Some((closed, end)) = read.closed(bytes, opened) else {
                continue;
            };
            let written = opened..closed;
            found.push(Title {
                label,
                end,
                blanks: numbers(blanks, |run| run.start, &written),
                written,
            });
        }
    }
    found
}

/// What was read for the title looked at last, so that many that one blank
/// or one mark ends are not each read up to it.
#[derive(Debug, Default)]
struct Read {
    /// Where the last destination not in `<>` was read from and ends.
    destination: Range<usize>,
    /// The mark after it, if it may open a title.
    mark: Option<usize>,
    double: Closed,
    single: Closed,
    paren: Closed,
}

/// Where the last title of a kind of mark closes.
#[derive(Debug, Default)]
struct Closed {
    /// Where it was read from, and up to its mark or the end of the text.
    read: Range<usize>,
    /// Where the `)` after the mark ends, if there is one.
    end: Option<usize>,
}

impl Read {
    /// Where the marks are that may open the title of a link whose
    /// destination is written from `at`.
    ///
    /// A `>` that starts a line is a block quote's, or the destination
    /// itself where the line is indented too far for one, so a mark after
    /// it may open the title or start the destination.
    fn opened(&mut self, bytes: &[u8], at: usize) -> [Option<usize>; 2] {
        let start = blanks(bytes, at);
        let quoted = bytes.get(at..start).is_some_and(|run| run.contains(&b'>'));
        let itself = Some(start).filter(|start| quoted && marks(bytes, *start));
        let after = if bytes.get(start) == Some(&b'<') {
            enclosed(bytes, start).and_then(|end| after(bytes, end))
        } else {
            if !self.destination.contains(&start) {
                let rest = bytes.get(start..).unwrap_or_default();
                let length = rest.iter().take_while(|byte| !byte.is_ascii_whitespace());
                self.destination = start..start.saturating_add(length.count());
                self.mark = after(bytes, self.destination.end);
            }
            self.mark
        };
        [itself, after]
    }

    /// Where the title closes that the mark at `opened` opens, and where
    /// the `)` after it ends, if there are both.
    ///
    /// It may close past a blank line, where it is no title: a paragraph
    /// ends there, and [`block`] holds each title to one.
    fn closed(&mut self, bytes: &[u8], opened: usize) -> Option<(usize, usize)> {
        let (close, last) = match bytes.get(opened)? {
            b'"' => (b'"', &mut self.double),
            b'\'' => (b'\'', &mut self.single),
            _ => (b')', &mut self.paren),
        };
        if !last.read.contains(&opened) {
            let closed = closing(bytes, opened.saturating_add(1), close);
            let end = blanks(bytes, closed.saturating_add(1));
            *last = Closed {
                read: opened..closed,
                end: (bytes.get(end) == Some(&b')')).then(|| end.saturating_add(1)),
            };
        }
        last.end.map(|end| (last.read.end, end))
    }
}

/// Where the destination in `<>` that starts at `start` ends, if it does:
/// before a line end and before another `<`.
fn enclosed(bytes: &[u8], start: usize) -> Option<usize> {
    let mut escaped = false;
    for (at, byte) in bytes.iter().enumerate().skip(start.saturating_add(1)) {
        match byte {
            b'>' if !escaped => return Some(at.saturating_add(1)),
            b'<' if !escaped => return None,
            b'\n' | b'\r' => return None,
            _ => escaped = *byte == b'\\' && !escaped,
        }
    }
    None
}

/// Where the mark is that may open a title after the destination that ends
/// at `end`, if one does after a blank.
fn after(bytes: &[u8], end: usize) -> Option<usize> {
    let mark = blanks(bytes, end);
    (mark > end && marks(bytes, mark)).then_some(mark)
}

/// Whether the byte at `at` may open a title.
fn marks(bytes: &[u8], at: usize) -> bool {
    matches!(bytes.get(at), Some(b'"' | b'\'' | b'('))
}

/// Where the blanks from `at` end, with the one line end that may be among
/// them, and what starts the line after it in a block quote.
fn blanks(bytes: &[u8], at: usize) -> usize {
    let skipped = |from: usize, skips: fn(&u8) -> bool| {
        let rest = bytes.get(from..).unwrap_or_default();
        from.saturating_add(rest.iter().take_while(|byte| skips(byte)).count())
    };
    let line = skipped(at, |byte| matches!(byte, b' ' | b'\t'));
    let next = line.saturating_add(line_end(bytes, line));
    if next == line {
        return line;
    }
    skipped(next, |byte| matches!(byte, b' ' | b'\t' | b'>'))
}

/// How long the line end at `at` is, and nothing where none is.
fn line_end(bytes: &[u8], at: usize) -> usize {
    match bytes.get(at..).unwrap_or_default() {
        [b'\r', b'\n', ..] => 2,
        [b'\r' | b'\n', ..] => 1,
        _ => 0,
    }
}

/// Where the first `close` from `from` on is that no backslash escapes, or
/// the end of the text.
fn closing(bytes: &[u8], from: usize, close: u8) -> usize {
    let mut escaped = false;
    for (at, byte) in bytes.iter().enumerate().skip(from) {
        if *byte == close && !escaped {
            return at;
        }
        escaped = *byte == b'\\' && !escaped;
    }
    bytes.len()
}

#[cfg(test)]
mod tests;
