//! A heading whose text leaves a JSX element open.
//!
//! The parser reads what ends a heading, its underline or its closing `#`s,
//! before it ends the heading itself. Where an element in the heading's
//! text is still open there, it finds the element where it looks for the
//! heading, and stops the process, as on `a <X>` over `--`, or on
//! `# a <X> #`. A heading with no closing `#`s ends with its line, and the
//! parser refuses an element open there as it does at a paragraph's end.
//!
//! Which lines end a heading is the parser's to say. A line of `-` may
//! underline the paragraph before it or be a line of that paragraph, as
//! the first of `--` over `a <X>` over `--` is, and a `#` may close a
//! heading or open one, as in `- #`. JSX and expressions in text are read
//! once each block is, and change no block, so a parse that reads nothing
//! in text shows where each heading is and cannot stop on one. Its text is
//! what the heading's text is read from, without the markers of what holds
//! it.
//!
//! An underline cannot be taken out of the document to look: a line after
//! it that continues no container is read on into the heading's container,
//! as after a line of a paragraph, and after a blank line it is not. So
//! the text of a heading with an underline is read on its own, as one
//! paragraph, which the parser refuses an open element in. A heading's
//! closing `#`s can be taken out, written as text: the heading is then
//! one that ends with its line, and no line after it is read otherwise. A
//! closing sequence read as blank would not do, as the heading's text may
//! end in `#`s of its own after a space, as in `# a <X> # #`, which then
//! close it.

use std::borrow::Cow;
use std::ops::Range;

use lunarlight_lines::Ends;
use markdown::mdast::Node;

use super::parsed;
use crate::line::ruled;
use crate::tree::{self, span};
use crate::{Error, Options};

/// Refuses an MDX document with a heading whose underline is under text
/// that leaves a JSX element open, and gives where the closing `#`s of
/// each other heading that may leave one open are, to be read as text.
///
/// Only a text with a line that could end a heading is parsed, and only a
/// heading with a `<` in it may hold an element. The parse is refused as
/// the document would be: the two read every block alike. The text of a
/// heading with an underline is read as a paragraph of a document of its
/// own, with what the document would read it as, but for what reads its
/// lines as other than a paragraph's: an underline, a table, a definition,
/// and an import or an export. None of these is within a heading's text,
/// and a line the heading's container reads on into, which no underline
/// or table can be, may be one where nothing holds it. Links are not read,
/// as the document's own definitions are not there; a link that hides a
/// closing tag crosses the element, which [`super::jsx`] refuses. An error
/// is at the end of the heading's text, the line before its underline.
pub(super) fn closings(text: &str, options: &Options) -> Result<Vec<Range<usize>>, Error> {
    if !could_end(text) {
        return Ok(Vec::new());
    }
    let blocks = || {
        let mut parser = options.parser();
        let constructs = &mut parser.constructs;
        for read in [
            &mut constructs.attention,
            &mut constructs.character_escape,
            &mut constructs.character_reference,
            &mut constructs.code_text,
            &mut constructs.gfm_autolink_literal,
            &mut constructs.gfm_label_start_footnote,
            &mut constructs.gfm_strikethrough,
            &mut constructs.hard_break_escape,
            &mut constructs.hard_break_trailing,
            &mut constructs.label_end,
            &mut constructs.label_start_image,
            &mut constructs.label_start_link,
            &mut constructs.mdx_expression_text,
            &mut constructs.mdx_jsx_text,
        ] {
            *read = false;
        }
        parser
    };
    let root = parsed(text, &blocks, options)?;
    let mut closed = Vec::new();
    let mut underlined = Vec::new();
    tree::walk(&root, |node, _| {
        let (Node::Heading(_), Some(whole)) = (node, span(node)) else {
            return;
        };
        let written = text.get(whole.clone()).unwrap_or_default();
        if !written.contains('<') {
            return;
        }
        if written.contains(['\n', '\r']) {
            let children = node.children().map(Vec::as_slice).unwrap_or_default();
            let end = children
                .last()
                .and_then(span)
                .map_or(whole.start, |last| last.end);
            underlined.push((node.to_string(), end));
        } else if let Some(end) = closing(written) {
            closed.push(whole.start.saturating_add(end.start)..whole.start.saturating_add(end.end));
        }
    });
    tree::release(root);
    let paragraph = || {
        let mut parser = options.parser();
        let constructs = &mut parser.constructs;
        for read in [
            &mut constructs.definition,
            &mut constructs.gfm_table,
            &mut constructs.heading_setext,
            &mut constructs.label_end,
            &mut constructs.label_start_image,
            &mut constructs.label_start_link,
            &mut constructs.gfm_label_start_footnote,
            &mut constructs.mdx_esm,
        ] {
            *read = false;
        }
        parser
    };
    for (heading, end) in underlined {
        parsed(&heading, &paragraph, options).map_err(|error| error.moved(text, end))?;
    }
    Ok(closed)
}

/// `text` with each closing sequence of `#`s of `closed` written as `x`s,
/// which close nothing. Each byte is ASCII and stays one byte, so what is
/// left is text, and every byte is where it was. `closed` is in the order
/// it is written, as [`closings`] gives it.
pub(super) fn unheaded<'t>(text: &'t str, closed: &[Range<usize>]) -> Cow<'t, str> {
    if closed.is_empty() {
        return Cow::Borrowed(text);
    }
    let mut written = String::with_capacity(text.len());
    let mut at = 0;
    for sequence in closed {
        written.push_str(text.get(at..sequence.start).unwrap_or_default());
        written.extend(std::iter::repeat_n('x', sequence.len()));
        at = sequence.end;
    }
    written.push_str(text.get(at..).unwrap_or_default());
    Cow::Owned(written)
}

/// Where the closing `#`s of a heading `written` on one line are, if it
/// has them: the `#`s it ends in, after a space or a tab, with more of the
/// heading than its indent before them.
fn closing(written: &str) -> Option<Range<usize>> {
    let trimmed = written.trim_end_matches([' ', '\t']);
    let before = trimmed.trim_end_matches('#');
    let opened = !before.trim_start_matches([' ', '\t']).is_empty();
    (before.len() < trimmed.len() && before.ends_with([' ', '\t']) && opened)
        .then_some(before.len()..trimmed.len())
}

/// Whether a line of `text` could end a heading: whether one is nothing
/// but `=` or `-` after its indent and its `>`s and before the spaces it
/// ends in, or ends in a space or a tab and `#`s.
///
/// A line is taken whatever it is in, so a thematic break or a comment in
/// a code block is taken too. A text with no such line has no heading that
/// could leave an element open, and is not parsed for its headings.
fn could_end(text: &str) -> bool {
    lunarlight_lines::split(text, Ends::All).any(|line| {
        let content = text.get(line.content).unwrap_or_default();
        let body = content.trim_start_matches([' ', '\t', '>']);
        let written = body.trim_end_matches([' ', '\t']);
        ruled(written) || written.trim_end_matches('#').ends_with([' ', '\t'])
    })
}

#[cfg(test)]
mod tests;
