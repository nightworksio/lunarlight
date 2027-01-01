//! A list item that starts where a block of an item before it is still
//! open.
//!
//! A fenced code block, and an HTML block that ends only at its own closing
//! mark (a comment, an instruction, a declaration, a `CDATA` section, or
//! `<script>`, `<pre>`, `<style>` and `<textarea>`), goes on to the end of
//! what holds it. Where a list item holds one and a line starts a new item
//! at a lower indent, the item ends with the block open, and the parser
//! puts the end of the first list after the start of the second. Two lists
//! of one kind then read as one within the other. An ordered and an
//! unordered one cannot, and the parser stops the process, as on
//! `1. ~~~` over `-`.
//!
//! Which lines continue which item is the parser's to say, so the lines are
//! only asked whether a document could be one of these. Most cannot. For
//! one that could, the parser's HTML, which it writes without stopping,
//! shows whether its lists close in the order they open. The item that
//! ends the block continues nothing that holds it: it starts its line, and
//! the two lists are at the top of the document, where the HTML has them
//! whatever else it leaves out.

use lunarlight_lines::Ends;
use markdown::{CompileOptions, Constructs, ParseOptions, to_html_with_options};

use super::block::{Blocks, ends_fence, fence};
use crate::line::{self, Mark, opener};
use crate::{Error, Kind};

/// Refuses a text in which a list ends within another that opens after it.
///
/// The error is at the first line that starts a list item where a block may
/// be open, which is the line itself where the text has one such line.
pub(crate) fn open(text: &str, parser: ParseOptions) -> Result<(), Error> {
    let Some(at) = candidate(text, &parser.constructs) else {
        return Ok(());
    };
    let options = markdown::Options {
        parse: parser,
        compile: CompileOptions::default(),
    };
    match to_html_with_options(text, &options) {
        Ok(html) if !nests(&html) => Err(Error::new(Kind::OpenBlock, text, at)),
        // What the parser refuses here it refuses for the tree as well,
        // before it builds either.
        _ => Ok(()),
    }
}

/// Where the first line of `text` is that starts a list item which could
/// end an open block, as the parser reads `constructs`, if a line does.
pub(super) fn candidate(text: &str, constructs: &Constructs) -> Option<usize> {
    if !constructs.list_item {
        return None;
    }
    let mut lines = Lines::new(constructs);
    lunarlight_lines::split(text, Ends::All).find_map(|line| {
        let content = text.get(line.content).unwrap_or_default();
        lines.read(content).then_some(line.whole.start)
    })
}

/// A fence that opens a block for certain, and is still open.
#[derive(Debug, Clone, Copy)]
struct Fence<'t> {
    /// Every byte of its line before it: spaces, tabs and `>`.
    before: &'t str,
    /// The character it is made of.
    mark: u8,
    /// How many of them it is.
    length: usize,
}

impl Fence<'_> {
    /// The column it is at, or every column where a `>` or a tab comes
    /// before it.
    fn column(&self) -> usize {
        if self.before.bytes().all(|byte| byte == b' ') {
            self.before.len()
        } else {
            usize::MAX
        }
    }
}

/// What may be open after the lines read so far.
///
/// It never holds less than is open. A block that may be open is forgotten
/// only on a line that closes it if it is open, and a line that could open
/// one is taken to.
struct Lines<'t> {
    /// What the parser reads: fenced code, HTML blocks and footnotes'
    /// definitions each make a difference here.
    constructs: &'t Constructs,
    /// The fence that is open for certain. Every line that starts as its
    /// line does is within it, whatever it holds.
    fence: Option<Fence<'t>>,
    /// The column below which a list item may end a fenced block that may
    /// be open: that of the fence furthest in, or every column where one
    /// stands after a `>` or a tab.
    below: Option<usize>,
    /// The same, for each kind of HTML block.
    blocks: Blocks,
    /// Whether a line since the last blank one starts with `<`: an HTML
    /// block that ends at a blank line may be open, and a fence within it
    /// opens nothing.
    tagged: bool,
}

impl<'t> Lines<'t> {
    const fn new(constructs: &'t Constructs) -> Self {
        Self {
            constructs,
            fence: None,
            below: None,
            blocks: Blocks::new(),
            tagged: false,
        }
    }

    /// Whether a fence can be told to open a block from its own line: only
    /// where a line indented by four is code, and no MDX is read, whose
    /// expressions and tags hold lines the parser reads as their own.
    const fn told(&self) -> bool {
        let mdx = self.constructs.mdx_esm
            || self.constructs.mdx_expression_flow
            || self.constructs.mdx_jsx_flow;
        self.constructs.code_indented && !mdx
    }

    /// Reads a line, and says whether it starts a list item that could end
    /// an open block.
    fn read(&mut self, content: &'t str) -> bool {
        if line::blank(content) {
            self.tagged = false;
            // A blank line with no `>` ends a block quote, and the fence
            // within it.
            if let Some(fence) = self.fence.take_if(|fence| fence.column() == usize::MAX) {
                self.loosen(fence.column());
            }
            return false;
        }
        if self.within(content) {
            return false;
        }
        let start = Markers::of(content, self.constructs.gfm_footnote_definition);
        let found = start
            .item
            .zip(self.limit())
            .is_some_and(|(item, below)| item < below);
        let rest = content.get(start.length..).unwrap_or_default();
        let column = if start.wild { usize::MAX } else { start.length };
        self.blocks.close(rest);
        self.opened(content, &start, rest, column);
        self.tagged |= rest.starts_with('<');
        found
    }

    /// Whether the line is within the fence that is open for certain, or
    /// closes it. A line that does neither, or that may do either, leaves
    /// the fence as one that may be open.
    fn within(&mut self, content: &str) -> bool {
        let Some(fence) = self.fence else {
            return false;
        };
        let column = fence.column();
        let Some(after) = content.strip_prefix(fence.before) else {
            // The line may leave what holds the fence, and so close it.
            self.fence = None;
            self.loosen(column);
            return false;
        };
        let inner = after.trim_start_matches([' ', '\t']);
        if ends_fence(inner, fence.mark, fence.length) {
            self.fence = None;
            // Indented further than the fence, it is a closing fence only
            // if it is not indented by four, which the fence's line cannot
            // tell.
            if after.len() != inner.len() {
                self.loosen(column);
            }
        }
        true
    }

    /// Takes a fenced block to be possibly open, with its fence at
    /// `column`.
    fn loosen(&mut self, column: usize) {
        self.below = Some(self.below.map_or(column, |below| below.max(column)));
    }

    /// The column below which a list item may end a block that may be
    /// open, if one may be.
    fn limit(&self) -> Option<usize> {
        self.blocks.below().max(self.below)
    }

    /// Takes what the line may open: an HTML block that its own line does
    /// not close, or a fenced block.
    fn opened(&mut self, content: &'t str, start: &Markers, rest: &'t str, column: usize) {
        if self.constructs.html_flow && self.blocks.open(rest, column) {
            return;
        }
        let Some((mark, length)) = fence(rest).filter(|_| self.constructs.code_fenced) else {
            return;
        };
        let alone = self.limit().is_none() && !self.tagged && !start.marked;
        if self.told() && alone {
            let before = content.get(..start.length).unwrap_or_default();
            self.fence = Some(Fence {
                before,
                mark,
                length,
            });
        } else {
            self.loosen(column);
        }
    }
}

/// The spaces and markers a line starts with, before its text.
struct Markers {
    /// How many bytes its spaces and markers are.
    length: usize,
    /// The column of the list marker it starts with after nothing but its
    /// indent, or the first column where a tab is in that indent. A marker
    /// after a `>` or after what opens a footnote's definition is of an
    /// item within what that holds, which ends nothing before it.
    item: Option<usize>,
    /// Whether it has a list marker or opens a footnote's definition.
    marked: bool,
    /// Whether a `>` or a tab is among them, so that a byte's place is not
    /// its column within what holds the line.
    wild: bool,
}

impl Markers {
    fn of(content: &str, notes: bool) -> Self {
        let bytes = content.as_bytes();
        // Whether the line so far is its indent alone, and whether a tab
        // is in it.
        let (mut indent, mut tabbed) = (true, false);
        let mut start = Self {
            length: 0,
            item: None,
            marked: false,
            wild: false,
        };
        while let Some((length, mark)) =
            opener(bytes.get(start.length..).unwrap_or_default(), notes)
        {
            match mark {
                Mark::Space => tabbed |= bytes.get(start.length) == Some(&b'\t'),
                Mark::Quote => start.wild = true,
                Mark::Item if indent => {
                    start.item = Some(if tabbed { 0 } else { start.length });
                }
                Mark::Item | Mark::Note => {}
            }
            indent &= mark == Mark::Space;
            start.marked |= matches!(mark, Mark::Item | Mark::Note);
            start.length = start.length.saturating_add(length);
        }
        start.wild |= tabbed;
        start
    }
}

/// Whether the lists of the parser's HTML close in the order they open.
///
/// Every `<` of a document's own is written as `&lt;` there, so each
/// `<ol`, `<ul`, `</ol>` and `</ul>` is a list's.
pub(super) fn nests(html: &str) -> bool {
    let mut open = Vec::new();
    for (at, _) in html.match_indices('<') {
        let tag = html.get(at..).unwrap_or_default();
        for (ordered, opens, closes) in [(true, "<ol", "</ol>"), (false, "<ul", "</ul>")] {
            if tag.starts_with(opens) {
                open.push(ordered);
            } else if tag.starts_with(closes) && open.pop() != Some(ordered) {
                return false;
            }
        }
    }
    true
}

#[cfg(test)]
mod tests;
