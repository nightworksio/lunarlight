//! A line that opens a container straight after a table, read as the
//! table's row.
//!
//! A line that opens a block quote, a list item or a footnote's definition
//! ends a table before it, and the parser knows so while it reads the line
//! whole. Where it must read on past the line's end to know what the line
//! starts, it forgets that the line opened a container, and takes the line
//! as a row of the table, within the new container. The tree it then
//! builds has the table end inside the container, and the parser stops the
//! process on it, as on `a` over `-|` over `><` with nothing after it.
//!
//! The parser reads on past the end of the text where the line is the last
//! and starts with what may open HTML, a fence or a thematic break that
//! the end leaves unfinished. It reads on past the line's end, onto the
//! lines after it, where MDX reads a JSX tag or an expression that the line
//! starts. Which of these the parser does read on for is its own to say,
//! and a line whose content may be one is taken to be one: a line may be
//! refused that the parser would have read, and none it stops on is let
//! through. A blank line after the table ends it, and the parser then
//! reads every one of them.

use lunarlight_lines::Ends;
use markdown::Constructs;

use crate::line::{Mark, opener};
use crate::{Error, Kind};

/// Refuses a line that opens a container straight after a line of a table
/// and starts with what the parser may read on past its end for, as
/// [`Kind::UnendedTable`], at the first such line.
pub(super) fn unended(text: &str, constructs: &Constructs) -> Result<(), Error> {
    match line(text, constructs) {
        Some(at) => Err(Error::new(Kind::UnendedTable, text, at)),
        None => Ok(()),
    }
}

/// Where the first line of `text` starts that opens a container while a
/// table may be open, and that the parser may read on past the end of, as
/// it reads `constructs`, if a line does.
///
/// A table may be open from a line that could be its delimiter row until a
/// blank line, which is more lines than it is open on, and never fewer.
fn line(text: &str, constructs: &Constructs) -> Option<usize> {
    if !constructs.gfm_table {
        return None;
    }
    let mdx = constructs.mdx_jsx_flow || constructs.mdx_expression_flow;
    let mut table = false;
    for line in lunarlight_lines::split(text, Ends::All) {
        let content = text.get(line.content.clone()).unwrap_or_default();
        let (opens, rest) = start(content.as_bytes(), constructs.gfm_footnote_definition);
        let last = line.whole.end == line.content.end;
        if table && opens && unfinished(rest, last, mdx) {
            return Some(line.whole.start);
        }
        table = (table && !blank(rest)) || delimiter(rest);
    }
    None
}

/// Whether a line opens a container, and what follows the markers and
/// the spaces it starts with.
fn start(content: &[u8], notes: bool) -> (bool, &[u8]) {
    let mut rest = content;
    let mut opens = false;
    while let Some((length, mark)) = opener(rest, notes) {
        opens |= mark != Mark::Space;
        rest = rest.get(length..).unwrap_or_default();
    }
    (opens, rest)
}

/// Whether the parser may read on past the end of a line whose content is
/// `rest`, the last line of the text with no line end where `last` says
/// so, and MDX where `mdx` does.
///
/// Past the line's end, MDX reads on for a JSX tag, a `<`, and an
/// expression, a `{`. Past the text's end, the parser reads on for HTML,
/// a `<`, and for a fence or a thematic break that is not yet long enough,
/// a line of nothing but `-`, `*`, `_`, backticks, `~`, spaces and tabs.
fn unfinished(rest: &[u8], last: bool, mdx: bool) -> bool {
    let tagged = match rest.first() {
        None => return false,
        Some(b'<') => true,
        Some(b'{') => mdx,
        Some(_) => false,
    };
    let marks = || {
        rest.iter()
            .all(|byte| matches!(byte, b'-' | b'*' | b'_' | b'`' | b'~' | b' ' | b'\t'))
    };
    (mdx && tagged) || (last && (tagged || marks()))
}

/// Whether a line's content after its markers is blank.
fn blank(rest: &[u8]) -> bool {
    rest.iter().all(|byte| matches!(byte, b' ' | b'\t'))
}

/// Whether a line's content after its markers could be a table's
/// delimiter row: `-`, `:` and `|` alone, with spaces and tabs, and at
/// least one `-` and one `:` or `|`.
fn delimiter(rest: &[u8]) -> bool {
    rest.contains(&b'-')
        && rest.iter().any(|byte| matches!(byte, b':' | b'|'))
        && rest
            .iter()
            .all(|byte| matches!(byte, b'-' | b':' | b'|' | b' ' | b'\t'))
}

#[cfg(test)]
mod tests;
