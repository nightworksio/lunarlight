//! What is refused before the parser runs, because the parser would stop
//! the process on it, or take far longer than its length.
//!
//! On wasm a panic cannot be caught, and a stack that overflows cannot be
//! caught anywhere, so nothing here waits for the parser to fail: each
//! guard reads the text, or a cheaper parse of it, first.

mod open;
mod underline;

use std::borrow::Cow;
use std::ops::Range;

use lunarlight_lines::Ends;
use markdown::mdast::Node;
use markdown::{ParseOptions, to_mdast};

use crate::tree::{self, span};
use crate::{Error, Kind, Options};

/// Refuses a text the parser would stop the process on whatever it is read
/// as: an underline that underlines nothing before text with an underline
/// of its own, as [`Kind::LooseUnderline`], and a list item that ends an
/// open block of an item of the other kind of list, as
/// [`Kind::OpenBlock`].
///
/// Every text handed to the parser is held to this first, the texts the
/// other guards make for their cheaper parses too. `parser` builds the
/// parser's options the text is about to be read with, which cannot be
/// copied.
pub(crate) fn stops(text: &str, parser: &dyn Fn() -> ParseOptions) -> Result<(), Error> {
    let parser = parser();
    underline::underline(text, parser.constructs.gfm_footnote_definition)?;
    open::open(text, parser)
}

/// Whether `text` has an underline that may underline nothing before text
/// with an underline of its own, read with no footnotes, which is when the
/// most lines may be one: a text that [`stops`] refuses as
/// [`Kind::LooseUnderline`] whatever the parser reads.
#[cfg(feature = "html")]
pub(crate) fn loose(text: &str) -> bool {
    underline::underline(text, false).is_err()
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
        let mut rest = text.as_bytes().get(line.content).unwrap_or_default();
        let mut count = 0_usize;
        while let Some(opener) = opener(rest, options.gfm) {
            count = count.saturating_add(usize::from(opener.mark != Mark::Space));
            rest = rest.get(opener.length..).unwrap_or_default();
        }
        if count > depth {
            let start = line.whole.start;
            return Err(Error::new(Kind::TooDeep { limit: depth }, text, start));
        }
    }
    Ok(())
}

/// What may start a line before its text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mark {
    /// A space or a tab.
    Space,
    /// The `>` of a block quote.
    Quote,
    /// The marker of a list item.
    Item,
    /// `[^label]:`, which opens a footnote's definition.
    Note,
}

/// What starts a line: a marker that may open a container, or space before
/// one.
struct Opener {
    /// How many bytes it is.
    length: usize,
    /// What it is.
    mark: Mark,
}

/// The marker or the space at the start of `rest`, if it is either. A
/// footnote's definition is one only where `notes` says the parser reads
/// them.
fn opener(rest: &[u8], notes: bool) -> Option<Opener> {
    // A list marker is followed by a space, a tab or the line's end.
    let spaced = |at: usize| rest.get(at).is_none_or(u8::is_ascii_whitespace);
    let digits = rest.iter().take_while(|byte| byte.is_ascii_digit()).count();
    let (length, mark) = match rest.first()? {
        b' ' | b'\t' => (1, Mark::Space),
        b'>' => (1, Mark::Quote),
        b'-' | b'*' | b'+' if spaced(1) => (1, Mark::Item),
        b'0'..=b'9'
            if digits <= 9
                && matches!(rest.get(digits), Some(b'.' | b')'))
                && spaced(digits.saturating_add(1)) =>
        {
            (digits.saturating_add(1), Mark::Item)
        }
        b'[' if notes && rest.get(1) == Some(&b'^') => (note(rest)?, Mark::Note),
        _ => return None,
    };
    Some(Opener { length, mark })
}

/// How long `[^label]:` at the start of `rest` is: up to the first `]`
/// that no backslash escapes, where a `:` follows it.
///
/// The parser asks more of a label, that it holds no space for one. What
/// it takes as one is taken as one here, which is what the guards need: a
/// line may be read as opening more than it does, and never less.
fn note(rest: &[u8]) -> Option<usize> {
    let mut escaped = false;
    for (at, byte) in rest.iter().enumerate().skip(2) {
        match byte {
            _ if escaped => escaped = false,
            b'\\' => escaped = true,
            b']' => {
                return (rest.get(at.saturating_add(1)) == Some(&b':'))
                    .then_some(at.saturating_add(2));
            }
            _ => {}
        }
    }
    None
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
/// Cheaper parses find both. The first reads no links, and reads each
/// line that could end a heading, a closing `#` sequence or a line of `=`
/// or `-`, as blank: a heading is then a paragraph, which the parser
/// refuses an open element in, and it finds where each element is. Without
/// such a line or a bracket, nothing is parsed. A text that this parse
/// would stop the process on, as [`stops`] tells, is refused as it is
/// there, whatever the document itself is. An element that holds no
/// bracket cannot cross one, and most documents end there. Where one does,
/// the second parse reads no JSX, and finds where each link and its text
/// is. Neither can meet what stops the process in what it does not read.
///
/// A JSX tag hides what is in its attribute values from the real parse,
/// and the second parse reads them as text. A bracket, a backtick or a
/// brace in a value would make the two see different links, so where one
/// is in a tag beside an element that holds a bracket, the document is
/// refused rather than guessed about.
pub(crate) fn jsx(text: &str, options: &Options) -> Result<(), Error> {
    let bytes = text.as_bytes();
    if !options.mdx || !bytes.contains(&b'<') {
        return Ok(());
    }
    let headings = endings(text);
    let bracketed = bytes.contains(&b'[');
    if headings.is_empty() && !bracketed {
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
    let unheaded = blanked(text, &headings);
    let root = parsed(&unheaded, &without_links, options)?;
    let elements = elements(&root);
    tree::release(root);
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
    for element in &elements {
        let beside = risky.iter().any(|risky| risky.within == element.within);
        let hiding = element.tags.iter().find_map(|tag| hidden(text, tag));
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

/// Where each line that could end a heading has what ends it: a line of
/// nothing but `=` or `-` after its indent and its `>`s, or the closing
/// `#` sequence of a line that ends in a space or a tab and `#`s.
///
/// A line is taken whatever it is in, so a thematic break or a comment in
/// a code block is taken too. Each is read as blank only by the parse
/// that looks for elements, which needs no more of them than that they
/// end a paragraph, and they still do.
fn endings(text: &str) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    for line in lunarlight_lines::split(text, Ends::All) {
        let start = line.content.start;
        let content = text.get(line.content).unwrap_or_default();
        let body = content.trim_start_matches([' ', '\t', '>']);
        let from = start
            .saturating_add(content.len())
            .saturating_sub(body.len());
        let written = body.trim_end_matches([' ', '\t']);
        let underline = ruled(written);
        // `written` ends in no space or tab, so where what is left before
        // its last `#`s does, there was at least one `#` to take.
        let unclosed = written.trim_end_matches('#');
        if underline {
            found.push(from..from.saturating_add(written.len()));
        } else if unclosed.ends_with([' ', '\t']) {
            found.push(from.saturating_add(unclosed.len())..from.saturating_add(written.len()));
        }
    }
    found
}

/// Whether `written` is nothing but `=` or nothing but `-`, and at least
/// one: what a heading's underline is, between its indent and the spaces
/// it ends in.
fn ruled(written: &str) -> bool {
    ["=", "-"]
        .into_iter()
        .any(|mark| !written.is_empty() && written.trim_start_matches(mark).is_empty())
}

/// `text` with each byte of `ranges` a space. Each is ASCII, so what is
/// left is text, and every byte is where it was.
fn blanked<'t>(text: &'t str, ranges: &[Range<usize>]) -> Cow<'t, str> {
    if ranges.is_empty() {
        return Cow::Borrowed(text);
    }
    let mut written = String::with_capacity(text.len());
    let mut at = 0;
    for range in ranges {
        written.push_str(text.get(at..range.start).unwrap_or_default());
        written.extend(std::iter::repeat_n(' ', range.len()));
        at = range.end;
    }
    written.push_str(text.get(at..).unwrap_or_default());
    Cow::Owned(written)
}

/// The tree of `text` read with what `parser` builds, held to the depth
/// `options` allow, or why it was refused. A text the parser would stop
/// the process on is refused first, as [`stops`] refuses it.
fn parsed(text: &str, parser: &dyn Fn() -> ParseOptions, options: &Options) -> Result<Node, Error> {
    stops(text, parser)?;
    let root = to_mdast(text, &parser()).map_err(|message| Error::parser(text, &message))?;
    tree::bounded(root, text, options.limits.most_depth())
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
/// bracket, a backtick or a brace, if one does.
///
/// A value in braces is an expression, which the parser hides in the same
/// way whether it reads JSX or not, so only a value between quotes is read.
fn hidden(text: &str, tag: &Range<usize>) -> Option<usize> {
    let written = text.as_bytes().get(tag.clone())?;
    let mut quote = None;
    let mut braces = 0_usize;
    for (at, byte) in written.iter().enumerate() {
        match (quote, byte) {
            (Some(open), _) if open == *byte => quote = None,
            (Some(_), b'[' | b']' | b'`' | b'{' | b'}') => {
                return Some(tag.start.saturating_add(at));
            }
            (None, b'{') => braces = braces.saturating_add(1),
            (None, b'}') => braces = braces.saturating_sub(1),
            (None, b'"' | b'\'') if braces == 0 => quote = Some(*byte),
            _ => {}
        }
    }
    None
}

/// Where each link, image and footnote reference written with brackets
/// is, and where its text in brackets is.
fn links(text: &str, root: &Node) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    tree::walk(root, |node, _| {
        let Some(range) = span(node) else {
            return;
        };
        let opens = text.as_bytes().get(range.start).copied();
        let children = node.children().map(Vec::as_slice).unwrap_or_default();
        let label = match (node, opens) {
            (Node::Link(_) | Node::LinkReference(_), Some(b'[')) => {
                let end = children
                    .last()
                    .and_then(span)
                    .map_or(range.start.saturating_add(1), |last| last.end);
                Some(range.start..end.saturating_add(1))
            }
            (Node::Image(_) | Node::ImageReference(_), Some(b'!')) => {
                let written = text.get(range.clone()).unwrap_or_default();
                Some(
                    range.start
                        ..range
                            .start
                            .saturating_add(3)
                            .saturating_add(description(written)),
                )
            }
            (Node::FootnoteReference(_), Some(b'[')) => Some(range.clone()),
            _ => None,
        };
        if let Some(label) = label {
            found.push(range);
            found.push(label);
        }
    });
    found
}

/// How long an image's description is, in `![description]…`: up to the
/// bracket that closes the first.
fn description(written: &str) -> usize {
    let inside = written.get(2..).unwrap_or_default();
    let mut depth = 1_usize;
    let mut escaped = false;
    let close = inside.char_indices().find(|(_, char)| {
        let closes = !escaped && *char == ']' && depth == 1;
        match char {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            '[' => depth = depth.saturating_add(1),
            ']' => depth = depth.saturating_sub(1),
            _ => {}
        }
        closes
    });
    close.map_or(inside.len(), |(at, _)| at)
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
