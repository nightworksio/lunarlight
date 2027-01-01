//! What is refused before the parser runs, because the parser would stop
//! the process on it, or take far longer than its length.
//!
//! On wasm a panic cannot be caught, and a stack that overflows cannot be
//! caught anywhere, so nothing here waits for the parser to fail: each
//! guard reads the text, or a cheaper parse of it, first.
//!
//! Behind the guards, [`mdast`] runs the parser so that a shape none of
//! them knows yet does not end a server's process: where a panic unwinds,
//! as it does on a native target by default, the panic is caught and the
//! text refused. Where it aborts, on wasm and in a build with `panic = "abort"`,
//! the guards are all that stands.

mod apart;
mod block;
mod crowd;
mod heading;
mod open;
mod table;
mod unfinished;

use std::ops::Range;

pub(crate) use crowd::crowded;
use lunarlight_lines::Ends;
use markdown::mdast::Node;
use markdown::message::Message;
use markdown::{ParseOptions, to_mdast};

use crate::line::{self, Mark, opener};
use crate::links::{Place, place};
use crate::tree::{self, span};
use crate::{Error, Kind, Options};

/// Refuses a text the parser would stop the process on whatever it is read
/// as: an underline that underlines nothing before text with an underline
/// of its own, as [`Kind::LooseUnderline`], a line that opens a container
/// straight after a table and that the parser reads on past the end of, as
/// [`Kind::UnendedTable`], a list item that ends an open block of an item
/// of the other kind of list, as [`Kind::OpenBlock`], and a character
/// reference in an attribute's value or a `CDATA` section that is begun and
/// not written whole, as [`Kind::Unfinished`].
///
/// Every text handed to the parser is held to this first, the texts the
/// other guards make for their cheaper parses too. `parser` builds the
/// parser's options the text is about to be read with, which cannot be
/// copied.
pub(crate) fn stops(text: &str, parser: &dyn Fn() -> ParseOptions) -> Result<(), Error> {
    let parser = parser();
    unfinished::unfinished(text, &parser.constructs)?;
    line::underline(text, parser.constructs.gfm_footnote_definition)?;
    table::unended(text, &parser.constructs)?;
    open::open(text, parser)
}

/// Refuses a line that opens more block quotes, list items and footnote
/// definitions at its start than the depth allows.
///
/// The parser takes time that grows faster than the square of their number
/// when they are opened on one line, as in `- - - - x`: sixteen kilobytes
/// of them take it seconds. A tree that deep is refused after the parse
/// anyway, so refusing the line first loses nothing. What is counted is
/// every marker that could open one, so a line may count more than it
/// opens, and never fewer. A line ends at `\n`, `\r\n` or `\r`, as
/// Markdown's lines do.
pub(crate) fn markers(text: &str, options: &Options) -> Result<(), Error> {
    let depth = options.limits.most_depth();
    for line in lunarlight_lines::split(text, Ends::All) {
        let content = text.get(line.content).unwrap_or_default();
        if opened(content, options.gfm) > depth {
            let start = line.whole.start;
            return Err(Error::new(Kind::TooDeep { limit: depth }, text, start));
        }
    }
    Ok(())
}

/// How many containers a line of `content` may open at its start, footnote
/// definitions among them where `notes` says the parser reads them.
fn opened(content: &str, notes: bool) -> usize {
    let mut rest = content.as_bytes();
    let mut count = 0_usize;
    while let Some((length, mark)) = opener(rest, notes) {
        count = count.saturating_add(usize::from(mark != Mark::Space));
        rest = rest.get(length..).unwrap_or_default();
    }
    count
}

/// Refuses an MDX document whose JSX the parser would stop the process on.
///
/// It does so on two shapes. A JSX element and a link's bracket that cross,
/// one starting on one side of the bracket and ending on the other, as in
/// `[<X>a](b)</X>` or `<X>[a</X>](b)`, are refused as [`Kind::Crossing`].
/// An element still open where a heading ends, as in `# <X>a #` or `<X>a`
/// over a line of `=`, is refused as [`Kind::Syntax`], as it is in a
/// paragraph.
///
/// Cheaper parses find both. The first reads nothing in text, and finds
/// each heading, as [`heading`] tells: the text of each with an underline
/// and a `<` in it is read on its own, as a paragraph. Without a line that
/// could end a heading, it is not made. The second reads no links, and
/// reads the closing `#`s of each heading with a `<` in it as text: the
/// heading then ends with its line, where the parser refuses an open
/// element, and it finds where each element is. Without such a heading or
/// a bracket, nothing more is parsed. A text that one of these parses
/// would stop the process on, as [`stops`] tells, is refused as it is
/// there, whatever the document itself is. An element that holds no
/// bracket cannot cross one, and most documents end there. Where one does,
/// the third parse reads no JSX, and finds where each link and its text
/// is. None of them can meet what stops the process in what it does not
/// read.
///
/// A JSX tag hides what is in its attribute values from the real parse,
/// and the second parse reads them as text. A bracket, a backtick or a
/// brace in a value would make the two see different links, so where one
/// is in a tag beside an element that holds a bracket, the document is
/// refused rather than guessed about. An address in a value is one to the
/// third parse, with GitHub's additions, so a tag it goes on past over a
/// bracket is refused in the same way.
///
/// The second parse reads what a link leads by as text. So a document with
/// a tag in a block where a link may lead by a backtick, a brace or a `<`,
/// each of which may hide a tag from that parse, is refused, as [`apart`]
/// tells.
///
/// An image keeps its description as text alone, so where its bracket
/// closes is read from its bytes: at a `](`. Where they hold more than
/// one, an element across any of them is refused, as [`links`] tells.
pub(crate) fn jsx(text: &str, options: &Options) -> Result<(), Error> {
    let bytes = text.as_bytes();
    if !options.mdx || !bytes.contains(&b'<') {
        return Ok(());
    }
    let closed = heading::closings(text, options)?;
    let bracketed = bytes.contains(&b'[');
    if closed.is_empty() && !bracketed {
        return Ok(());
    }
    let without_links = || {
        let mut parser = options.parser();
        parser.constructs.label_start_image = false;
        parser.constructs.label_start_link = false;
        parser.constructs.label_end = false;
        parser.constructs.gfm_label_start_footnote = false;
        parser
    };
    let unheaded = heading::unheaded(text, &closed);
    let root = parsed(&unheaded, &without_links, options)?;
    let elements = elements(&root);
    let blocks = tree::blocks(&root);
    tree::release(root);
    crossing(text, options, &elements)?;
    match apart::led(text, &blocks, options.gfm) {
        Some(at) => Err(Error::new(Kind::Crossing, text, at)),
        None => Ok(()),
    }
}

/// Refuses a text in which one of `elements`, those of its JSX, may cross a
/// link's bracket, as [`jsx`] tells.
fn crossing(text: &str, options: &Options, elements: &[Element]) -> Result<(), Error> {
    let bytes = text.as_bytes();
    let holds = |range: &Range<usize>| {
        bytes
            .get(range.start.saturating_add(1)..range.end.saturating_sub(1))
            .is_some_and(|inside| inside.iter().any(|byte| matches!(byte, b'[' | b']')))
    };
    let risky: Vec<&Element> = elements
        .iter()
        .filter(|element| holds(&element.whole))
        .collect();
    if risky.is_empty() {
        return Ok(());
    }
    for element in elements {
        let beside = risky.iter().any(|risky| risky.within == element.within);
        let hiding = element
            .tags
            .iter()
            .find_map(|tag| hidden(text, tag, options.gfm));
        if let (true, Some(at)) = (beside, hiding) {
            return Err(Error::new(Kind::Crossing, text, at));
        }
    }
    let without_jsx = || {
        let mut parser = options.parser();
        parser.constructs.mdx_jsx_text = false;
        parser
    };
    let root = parsed(text, &without_jsx, options)?;
    let links = links(text, &root);
    tree::release(root);
    match risky.iter().find(|element| crosses(&element.whole, &links)) {
        Some(element) => Err(Error::new(Kind::Crossing, text, element.whole.start)),
        None => Ok(()),
    }
}

/// The tree of `text` read with what `parser` builds, held to the depth
/// `options` allow, or why it was refused. A text the parser would stop
/// the process on is refused first, as [`stops`] refuses it.
pub(crate) fn parsed(
    text: &str,
    parser: &dyn Fn() -> ParseOptions,
    options: &Options,
) -> Result<Node, Error> {
    stops(text, parser)?;
    read(text, parser, options)
}

/// The tree of `text` as [`parsed`] reads it, for a text that is known to
/// pass [`stops`].
pub(crate) fn read(
    text: &str,
    parser: &dyn Fn() -> ParseOptions,
    options: &Options,
) -> Result<Node, Error> {
    let root = mdast(text, || to_mdast(text, &parser()))?;
    tree::bounded(root, text, options.limits.most_depth())
}

/// The tree `read` answers for `text`, or why it was refused: as the parser
/// refused it, or, where the parser panicked on a shape the guards do not
/// know, as [`Kind::Syntax`] at the start with no rule.
///
/// The panic is caught only where it unwinds. The process's panic hook
/// still runs first: the default one prints the parser's message to the
/// standard error, and the message may quote the text, so a server that
/// keeps its logs free of what strangers write sets a hook of its own.
pub(crate) fn mdast(
    text: &str,
    read: impl FnOnce() -> Result<Node, Message>,
) -> Result<Node, Error> {
    match caught(text, read)? {
        Ok(root) => Ok(root),
        Err(message) => Err(Error::parser(text, &message)),
    }
}

/// What `read` answers, or [`Kind::Syntax`] where it panicked.
///
/// Nothing `read` changes outlives it: the parser's options, and the state
/// its guard of imports and exports keeps, are built for the one parse and
/// dropped with it, and the text is only read. So a panic leaves nothing
/// half changed behind it, which is what unwind safety asks. Where a panic
/// aborts, there is none to catch and the process ends there.
fn caught<T>(text: &str, read: impl FnOnce() -> T) -> Result<T, Error> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(read))
        .map_err(|_| Error::new(Kind::Syntax, text, 0))
}

/// The options of `parser` with nothing in text read, for a parse that
/// shows where each block is. What is in text changes no block, and the
/// parser stops on nothing of it that it does not read.
pub(crate) fn without_text(mut parser: ParseOptions) -> ParseOptions {
    let constructs = &mut parser.constructs;
    for read in [
        &mut constructs.attention,
        &mut constructs.autolink,
        &mut constructs.character_escape,
        &mut constructs.character_reference,
        &mut constructs.code_text,
        &mut constructs.gfm_autolink_literal,
        &mut constructs.gfm_label_start_footnote,
        &mut constructs.gfm_strikethrough,
        &mut constructs.hard_break_escape,
        &mut constructs.hard_break_trailing,
        &mut constructs.html_text,
        &mut constructs.label_end,
        &mut constructs.label_start_image,
        &mut constructs.label_start_link,
        &mut constructs.mdx_expression_text,
        &mut constructs.mdx_jsx_text,
    ] {
        *read = false;
    }
    parser
}

/// A JSX element written within a paragraph, a heading or a table cell.
struct Element {
    /// Where it is, its tags included.
    whole: Range<usize>,
    /// Where its tags are: the opening and the closing one, or one range
    /// over both when nothing is between them.
    tags: Vec<Range<usize>>,
    /// Where the block it is written in starts. A link is never in two.
    within: usize,
}

/// Every JSX element written within text.
fn elements(root: &Node) -> Vec<Element> {
    let mut found = Vec::new();
    // The start of the block each depth is in.
    let mut blocks: Vec<usize> = Vec::new();
    tree::walk(root, |node, depth| {
        blocks.truncate(depth.saturating_sub(1));
        let start = span(node).map_or(0, |span| span.start);
        let phrasing = matches!(
            node,
            Node::MdxJsxTextElement(_) | Node::Emphasis(_) | Node::Strong(_) | Node::Delete(_)
        );
        let within = match blocks.last() {
            Some(block) if phrasing => *block,
            _ => start,
        };
        blocks.push(within);
        if let (Node::MdxJsxTextElement(_), Some(whole)) = (node, span(node)) {
            let children = node.children().map(Vec::as_slice).unwrap_or_default();
            let inner = children
                .first()
                .and_then(span)
                .zip(children.last().and_then(span));
            let tags = match inner {
                Some((first, last)) => vec![whole.start..first.start, last.end..whole.end],
                None => vec![whole.clone()],
            };
            found.push(Element {
                whole,
                tags,
                within,
            });
        }
    });
    found
}

/// Where in the tag at `tag` an attribute value between quotes holds a
/// bracket, a backtick or a brace, or, where `addresses` says the parser
/// reads one written bare, ends in an address that goes on past the tag over
/// one of them, if one does.
///
/// A value in braces is an expression, which the parser hides in the same
/// way whether it reads JSX or not, so only a value between quotes is read.
fn hidden(text: &str, tag: &Range<usize>, addresses: bool) -> Option<usize> {
    let written = text.as_bytes().get(tag.clone())?;
    let mut quote = None;
    let mut braces = 0_usize;
    for (at, byte) in written.iter().enumerate() {
        let at = tag.start.saturating_add(at);
        match (quote, byte) {
            (Some((open, from)), _) if open == *byte => {
                if addresses && apart::leaks(text, &(from..at)) {
                    return Some(at);
                }
                quote = None;
            }
            (Some(_), b'[' | b']' | b'`' | b'{' | b'}') => return Some(at),
            (None, b'{') => braces = braces.saturating_add(1),
            (None, b'}') => braces = braces.saturating_sub(1),
            (None, b'"' | b'\'') if braces == 0 => {
                quote = Some((*byte, at.saturating_add(1)));
            }
            _ => {}
        }
    }
    None
}

/// Every range a bracket of a link, an image or a footnote reference is
/// an edge of: where each is, and where it is up to the bracket that
/// closes its text, as [`place`] finds it.
///
/// An image written with its destination may hold `](` more than once,
/// and which of them ends its description is not told. Each is taken as
/// an end, the true one among them, so an element across it is never
/// missed, and one across another of them is refused beside it.
fn links(text: &str, root: &Node) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    tree::walk(root, |node, _| {
        let opens = |range: &Range<usize>| text.as_bytes().get(range.start) == Some(&b'[');
        match (node, span(node)) {
            (Node::FootnoteReference(_), Some(range)) if opens(&range) => {
                found.push(range.clone());
                found.push(range);
            }
            _ => found.extend(
                place(text, node)
                    .filter(|place| place.kind.bracketed())
                    .iter()
                    .flat_map(Place::brackets),
            ),
        }
    });
    found
}

/// Whether one of `ranges` starts before `element` and ends within it, or
/// starts within it and ends after it.
fn crosses(element: &Range<usize>, ranges: &[Range<usize>]) -> bool {
    ranges.iter().any(|range| {
        (range.start < element.start && element.start < range.end && range.end < element.end)
            || (element.start < range.start && range.start < element.end && element.end < range.end)
    })
}

#[cfg(test)]
mod tests;
