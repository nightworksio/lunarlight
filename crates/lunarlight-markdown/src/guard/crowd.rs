//! A document of a size that is allowed, and of a shape the parser takes
//! far longer for than its size.
//!
//! The parser's time grows with the square of some counts, and a text of a
//! quarter of a megabyte can hold a quarter of a million of each. Two
//! bounds keep that time to a second or two:
//!
//! - How many lines a document has, a line that opens more than one list
//!   item or block quote counting once for each. Every block the parser
//!   reads is looked at again for each line after it.
//! - How much there is to read in text. At each bracket, asterisk,
//!   underscore, tilde, backtick, `<` and line end, the parser may start
//!   something, read on to the end of the paragraph to find that it never
//!   ends, and look through all it found before. So the time of a
//!   paragraph grows with its marks times its length. The cells of every
//!   table are looked through together, so their time grows with the square
//!   of all the cells of a document.
//!
//! Both are far past what is written by hand or by a tool. Of some 4,500
//! documents that are published with packages, up to 360 KB long, the one
//! with the most lines has 8,000 of them. Of those of a size allowed by
//! default, none has more than 2,800 `|`s in its tables, and no paragraph
//! has more than 250 marks.

use std::ops::Range;

use lunarlight_lines::Ends;
use markdown::ParseOptions;
use markdown::mdast::Node;

use super::{opened, parsed, without_text};
use crate::line;
use crate::tree::{self, span};
use crate::{Error, Kind, Limits, Options};

/// How many lines a document may have for each kilobyte of the size
/// allowed.
const LINES: usize = 40;

/// How many cells and rows its tables may have together for each kilobyte of
/// the size allowed.
const CELLS: usize = 24;

/// How much there is to read in text for each byte of the size allowed, in
/// marks times bytes.
const WORK: usize = 256;

/// The most tags of an MDX document open at once.
const TAGS: usize = 2048;

/// The most of what grows with a text's size, as `bytes` says for a size.
/// A caller that allows less than the size allowed by default allows no
/// less of it, since a shorter text holds less.
fn most(limits: Limits, bytes: impl Fn(usize) -> usize) -> usize {
    bytes(limits.most_bytes().max(Limits::new().most_bytes()))
}

/// Refuses a text of more lines than the parser reads in time, or with
/// more to read in its text than that.
pub(crate) fn crowded(
    text: &str,
    parser: &dyn Fn() -> ParseOptions,
    options: &Options,
) -> Result<(), Error> {
    let limit = most(options.limits, |bytes| (bytes / 1024).saturating_mul(LINES));
    lines(text, limit, parser().constructs.gfm_footnote_definition)?;
    if options.mdx {
        open(text)?;
    }
    let work = Work {
        text,
        left: most(options.limits, |bytes| bytes.saturating_mul(WORK)),
        cells: most(options.limits, |bytes| (bytes / 1024).saturating_mul(CELLS)),
    };
    // Nearly every document is told from its lines alone.
    let mut whole = work.clone();
    let mut runs = runs(text).into_iter();
    if runs.all(|run| whole.read(&run).and_then(|()| whole.cells(&run)).is_ok()) {
        return Ok(());
    }
    // To a parser that reads no table and none of MDX's blocks, each is a
    // paragraph.
    let plain = || {
        let mut parser = without_text(parser());
        let constructs = &mut parser.constructs;
        for read in [
            &mut constructs.gfm_table,
            &mut constructs.mdx_esm,
            &mut constructs.mdx_expression_flow,
            &mut constructs.mdx_jsx_flow,
        ] {
            *read = false;
        }
        parser
    };
    let mut cells = work.clone();
    each(text, &plain, options, |part| cells.cells(part))?;
    let mut inner = work;
    each(text, &|| without_text(parser()), options, |part| {
        inner.read(part)
    })
}

/// Gives `check` each paragraph, heading and cell of a table in `text`.
fn each(
    text: &str,
    parser: &dyn Fn() -> ParseOptions,
    options: &Options,
    mut check: impl FnMut(&Range<usize>) -> Result<(), Error>,
) -> Result<(), Error> {
    let root = parsed(text, parser, options)?;
    let mut checked = Ok(());
    tree::walk(&root, |node, _| {
        if let (Node::Paragraph(_) | Node::Heading(_) | Node::TableCell(_), true) =
            (node, checked.is_ok())
        {
            checked = check(&span(node).unwrap_or_default());
        }
    });
    tree::release(root);
    checked
}

/// Refuses a text of more than `limit` lines, each counting once for every
/// container it may open after its first.
fn lines(text: &str, limit: usize, notes: bool) -> Result<(), Error> {
    let mut count = 0_usize;
    for line in lunarlight_lines::split(text, Ends::All) {
        let opened = opened(text.get(line.content).unwrap_or_default(), notes);
        count = count.saturating_add(opened.max(1));
        if count > limit {
            return Err(Error::new(
                Kind::TooManyLines { limit },
                text,
                line.whole.start,
            ));
        }
    }
    Ok(())
}

/// Refuses an MDX document with more tags open at once than the parser
/// reads in time, whatever its depth is held to once it is read.
///
/// Every `<` is taken for a tag, and every `</` and `/>` closes one.
fn open(text: &str) -> Result<(), Error> {
    let bytes = text.as_bytes();
    let mut open = 0_usize;
    for (at, pair) in bytes.windows(2).enumerate() {
        open = match pair {
            b"</" | b"/>" => open.saturating_sub(1),
            [b'<', _] => open.saturating_add(1),
            _ => open,
        };
        if open > TAGS {
            return Err(Error::new(Kind::TooManyMarks, text, at));
        }
    }
    Ok(())
}

/// Each run of lines of `text` with no blank line in it. Nothing in text
/// goes on past one.
fn runs(text: &str) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let mut from = 0;
    for line in lunarlight_lines::split(text, Ends::All) {
        if line::blank(text.get(line.content).unwrap_or_default()) {
            found.push(from..line.whole.start);
            from = line.whole.end;
        }
    }
    found.push(from..text.len());
    found
}

/// What is left to read in the text of a document.
#[derive(Clone)]
struct Work<'t> {
    text: &'t str,
    /// In marks times bytes.
    left: usize,
    /// In cells of its tables.
    cells: usize,
}

impl Work<'_> {
    /// Takes what the parser does at each mark of `part` off what is left.
    fn read(&mut self, part: &Range<usize>) -> Result<(), Error> {
        let marks = self.count(part, b"[*_~`<\n\r");
        self.left = self.without(part, self.left, marks.saturating_mul(part.len()))?;
        Ok(())
    }

    /// Takes each cell and each tag of `part` off what is left, where it is
    /// a table or a block of tags. A row has a cell more than the `|`s
    /// between them, so its line end counts as one.
    fn cells(&mut self, part: &Range<usize>) -> Result<(), Error> {
        let row = self.count(part, b"|") > 0;
        let cells = self.count(part, if row { b"|<\n\r" } else { b"<" });
        self.cells = self.without(part, self.cells, cells)?;
        Ok(())
    }

    fn count(&self, part: &Range<usize>, marks: &[u8]) -> usize {
        let bytes = self.text.as_bytes().get(part.clone()).unwrap_or_default();
        bytes.iter().filter(|byte| marks.contains(byte)).count()
    }

    /// `left` without `taken`, or why `part` is refused.
    fn without(&self, part: &Range<usize>, left: usize, taken: usize) -> Result<usize, Error> {
        left.checked_sub(taken)
            .ok_or_else(|| Error::new(Kind::TooManyMarks, self.text, part.start))
    }
}

#[cfg(test)]
mod tests;
