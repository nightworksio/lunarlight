//! A line that opens a container straight after a row of a table, read
//! as the table's row.
//!
//! A line that opens a block quote, a list item or a footnote's definition
//! ends a table before it, and the parser knows so while it reads the line
//! whole. Where it must read on past the line's end to know what the line
//! starts, it forgets that the line opened a container, and takes the line
//! as a row of the table, within the new container. The tree it then
//! builds has the table end inside the container, and the parser stops the
//! process on it, as on `a` over `-|` over `><` with nothing after it. Its
//! HTML is built from the same events, and overflows a count on them.
//!
//! The parser reads on past the end of the text where the line is the last
//! and starts with what may open HTML, a fence or a thematic break that
//! the end leaves unfinished. It reads on past the line's end, onto the
//! lines after it, where MDX reads a JSX tag or an expression that the line
//! starts. Which of these the parser does read on for is its own to say,
//! and a line whose content may be one is taken to be one. A row that
//! starts such a tag is read on into the lines after it in the same way,
//! and read as a row again when the tag is none, with what the last of
//! them says of the containers: there, a row that may leave the table's
//! containers is refused, and any line after it that may open one.
//!
//! The line before must be a row of a table for the parser to stop. A
//! table opens at a delimiter row under a header with as many cells, and
//! each line after it is a row until one is blank, starts another block
//! (a heading, a fence, a thematic break, indented code), opens a container
//! or leaves the table's. A fence at the top of a document holds lines that
//! are none of these. Each is read without the parser, where a line may be
//! read more ways than one: a line is taken to be a row wherever one of
//! them makes it one, and a table to end only where every one ends it. A
//! line may be refused that the parser would have read, and none it stops
//! on is let through.

mod code;
mod pending;
mod row;
mod start;

use std::ops::RangeInclusive;

use lunarlight_lines::Ends;
use markdown::Constructs;

use self::code::Code;
use self::pending::Pending;
use self::start::{Start, taken};
use crate::line::{Mark, opener};
use crate::{Error, Kind};

/// Refuses a line that opens a container straight after a row of a table
/// and starts with what the parser may read on past its end for, as
/// [`Kind::UnendedTable`], at the first such line.
pub(super) fn unended(text: &str, constructs: &Constructs) -> Result<(), Error> {
    match line(text, constructs) {
        Some(at) => Err(Error::new(Kind::UnendedTable, text, at)),
        None => Ok(()),
    }
}

/// Where the first line of `text` starts that may open a container right
/// after a row of a table, and that the parser may read on past the end
/// of, as it reads `constructs`, if a line does.
fn line(text: &str, constructs: &Constructs) -> Option<usize> {
    if !constructs.gfm_table {
        return None;
    }
    let mdx = constructs.mdx_jsx_flow || constructs.mdx_expression_flow;
    let mut code = Code::new(constructs);
    let mut table: Option<Table> = None;
    // The line before, where it may be a table's header.
    let mut header: Option<&[u8]> = None;
    // In MDX, the table open before a line that may be its row and starts
    // a tag or an expression it does not close: the parser reads on past
    // that line for as long as the tag or the expression goes on, and may
    // then read the line as the row after all, and the lines after it,
    // with what the last line it read says of the containers.
    let mut carried: Option<Carried> = None;
    for line in lunarlight_lines::split(text, Ends::All) {
        let content = text.get(line.content.clone()).unwrap_or_default();
        if code.within(content) {
            (table, header) = (None, None);
            // What the line holds is not read, so where the tag or the
            // expression ends is no longer told.
            if let Some(held) = carried.as_mut() {
                held.pending = None;
            }
            continue;
        }
        let bytes = content.as_bytes();
        let start = Start::of(bytes, constructs);
        let last = line.whole.end == line.content.end;
        let spaced = start.spaced || (start.marks == 0 && start.indent > 0);
        let reads_on =
            |open: &Table| open.pierced(&start) && unfinished(start.rest, spaced, last, constructs);
        if table.as_ref().is_some_and(reads_on)
            || carried.is_some_and(|held| held.table.pierced(&start))
        {
            return Some(line.whole.start);
        }
        if carried.as_mut().is_some_and(|held| held.closes(start.rest)) {
            carried = None;
        }
        if let Some(open) = table.filter(|_| mdx && unclosed(start.rest, spaced)) {
            // Read again from this line, the line is read as a row with
            // what the last line read on into says of the containers, so
            // it is let through only where it is in the table's for
            // certain.
            if !open.holds(&start) {
                return Some(line.whole.start);
            }
            carried = Carried::with(carried, open, Pending::of(start.rest));
        }
        let row = table.filter(|open| !open.ended(&start, constructs));
        let head = header.and_then(|header| Table::head(header, bytes, constructs));
        table = Table::either(row, head);
        let rest = content
            .get(content.len().saturating_sub(start.rest.len())..)
            .unwrap_or_default();
        let fenced = code.read(content, rest);
        header = (!fenced && !heads_nothing(&start, constructs)).then_some(bytes);
    }
    None
}

/// A table whose row starts a tag or an expression the parser reads on
/// into the lines after it.
#[derive(Debug, Clone, Copy)]
struct Carried {
    /// The table, as it may be open before the row.
    table: Table,
    /// Where the tag or the expression is read to, where that is told:
    /// where it is not, it is read to the end of the text.
    pending: Option<Pending>,
}

impl Carried {
    /// What is carried once a row of `open` starts what `pending` leaves
    /// open, with what `carried` already was. Where the row is within what
    /// a row before it opened, and leaves open what it starts too, the two
    /// end where neither can be told to.
    fn with(carried: Option<Self>, open: Table, pending: Option<Pending>) -> Option<Self> {
        match carried {
            Some(held) => Some(Self {
                table: Table::either(Some(held.table), Some(open)).unwrap_or(open),
                pending: held.pending.filter(|_| pending.is_none()),
            }),
            None => pending.map(|pending| Self {
                table: open,
                pending: Some(pending),
            }),
        }
    }

    /// Whether the tag or the expression closes on a line whose text after
    /// its markers is `rest`. The markers of a line read on into here are
    /// spaces and the `>`s of the table's block quotes, as one of any other
    /// is refused first, so none of them hides a quote or a brace.
    fn closes(&mut self, rest: &[u8]) -> bool {
        self.pending
            .as_mut()
            .is_some_and(|pending| pending.read(rest))
    }
}

/// A table that may be open after a line.
#[derive(Debug, Clone, Copy)]
struct Table {
    /// How many block quotes hold it and nothing else, where its delimiter
    /// row tells: the row starts with that many `>`, each with a space
    /// after it or none, and nothing else before it, and is read as a
    /// delimiter row there alone. Where the row starts otherwise, as with
    /// spaces that may continue a list item, what holds the table is not
    /// told.
    quotes: Option<usize>,
}

impl Table {
    /// The table that may be open where either may: one whose containers
    /// are told where both tell the same, or neither is open.
    fn either(one: Option<Self>, other: Option<Self>) -> Option<Self> {
        match (one, other) {
            (Some(one), Some(other)) if one.quotes != other.quotes => Some(Self { quotes: None }),
            (one, other) => one.or(other),
        }
    }

    /// The table that `delimiter`, a line's content, opens under `header`,
    /// the line before's, if it may open one.
    ///
    /// Each line is read after each of the markers it may start with, and
    /// the two open a table where a reading of the one is a delimiter row
    /// with as many cells as a reading of the other has as a header. A
    /// reading after spaces stands for a container that takes them, so
    /// the four columns of indent that make a row code instead are not
    /// asked about.
    fn head(header: &[u8], delimiter: &[u8], constructs: &Constructs) -> Option<Self> {
        // A line that starts a list item or a footnote's definition is in
        // it, and no container opens on a delimiter row: where the parser
        // does not take the marker, the row starts with it, and is none.
        if Start::of(delimiter, constructs).opening {
            return None;
        }
        let headers: Vec<usize> = readings(header, constructs)
            .filter_map(|(_, row)| row::header(row))
            .collect();
        let mut opens = readings(delimiter, constructs)
            .filter(|(_, row)| row::delimiter(row).is_some_and(|cells| headers.contains(&cells)));
        let (at, _) = opens.next()?;
        let (quotes, after) = quoted(delimiter, constructs);
        let told = after.contains(&at) && opens.all(|(at, _)| after.contains(&at));
        Some(Self {
            quotes: told.then_some(quotes),
        })
    }

    /// Whether a line that starts as `start` says may open a container
    /// that does not hold the table: a marker past the `>`s of those that
    /// do, or any marker where those are not told.
    fn pierced(&self, start: &Start) -> bool {
        match self.quotes {
            Some(quotes) => start.marks > start.leading.min(quotes),
            None => start.marks > 0,
        }
    }

    /// Whether a line that starts as `start` says is in the containers that
    /// hold the table, and opens none: where block quotes alone hold it,
    /// as many `>` and no other marker.
    fn holds(&self, start: &Start) -> bool {
        self.quotes
            .is_some_and(|quotes| start.marks == quotes && start.leading == quotes)
    }

    /// Whether a line that starts as `start` says ends the table for
    /// certain, so that it is no row of it.
    ///
    /// It does where what follows the markers the parser takes is blank or
    /// starts another block, and where it opens a container: a list item
    /// or a footnote's definition, or, where the table is held by block
    /// quotes alone, a line with more `>` or fewer, which opens one or
    /// leaves one. A line at the top of a document indented by four is
    /// code where code is read so.
    fn ended(&self, start: &Start, constructs: &Constructs) -> bool {
        let block = blank(start.certain) || starts_block(start.certain, constructs);
        let left = match self.quotes {
            Some(quotes) => {
                start.quotes != quotes
                    || (quotes == 0 && constructs.code_indented && start.indent >= 4)
            }
            None => false,
        };
        block || start.opening || left
    }
}

/// Each reading of a line: what follows each of the markers it may start
/// with, from none of them to all, with where it starts, and what follows
/// each run of spaces and tabs. A marker the parser never takes, a list
/// marker before anything but a space or a tab, or a footnote's label it
/// refuses, is the last: what follows it is the line's text.
///
/// Within a run of spaces, a reading is the one at the run's end with
/// spaces before it, which each reading of a row passes over, so only the
/// run's start and its end are read: a line of many spaces is read twice,
/// not once for each of them.
fn readings<'t>(
    content: &'t [u8],
    constructs: &Constructs,
) -> impl Iterator<Item = (usize, &'t [u8])> {
    let notes = constructs.gfm_footnote_definition;
    let mut next = Some(0_usize);
    // Whether the reading at `next` follows a space.
    let mut spaced = false;
    std::iter::from_fn(move || {
        loop {
            let at = next?;
            let rest = content.get(at..).unwrap_or_default();
            let found = opener(rest, notes)
                .filter(|(length, mark)| taken(rest, *length, *mark, constructs));
            next = found.map(|(length, _)| at.saturating_add(length));
            let within = spaced && matches!(found, Some((_, Mark::Space)));
            spaced = matches!(found, Some((_, Mark::Space)));
            if !within {
                return Some((at, rest));
            }
        }
    })
}

/// How many `>` a line starts with, each with one space after it or none,
/// and where a row after them may start: after the last `>`, or after the
/// space that follows it, which the `>` may take or the row. Where block
/// quotes are not read, none.
fn quoted(content: &[u8], constructs: &Constructs) -> (usize, RangeInclusive<usize>) {
    let (mut quotes, mut at, mut after) = (0_usize, 0_usize, 0_usize);
    while constructs.block_quote && content.get(at) == Some(&b'>') {
        quotes = quotes.saturating_add(1);
        at = at.saturating_add(1);
        after = at;
        if content.get(at) == Some(&b' ') {
            at = at.saturating_add(1);
        }
    }
    (quotes, after..=at)
}

/// Whether a line that starts as `start` says can be no table's header in
/// any reading: one with nothing but spaces before what is blank or
/// starts another block, which the parser reads first.
fn heads_nothing(start: &Start, constructs: &Constructs) -> bool {
    start.marks == 0 && (blank(start.rest) || starts_block(start.rest, constructs))
}

/// Whether `rest` starts a block that the parser reads before a table's
/// row: an ATX heading, a fence, or a thematic break.
fn starts_block(rest: &[u8], constructs: &Constructs) -> bool {
    let text = std::str::from_utf8(rest).unwrap_or_default();
    (constructs.heading_atx && heading(rest))
        || (constructs.code_fenced && crate::guard::open::fence(text).is_some())
        || (constructs.thematic_break && thematic(rest))
}

/// Whether `rest` opens an ATX heading: one to six `#`, then a space, a
/// tab or the line's end.
fn heading(rest: &[u8]) -> bool {
    let hashes = rest.iter().take_while(|byte| **byte == b'#').count();
    (1..=6).contains(&hashes) && matches!(rest.get(hashes), None | Some(b' ' | b'\t'))
}

/// Whether `rest` is a thematic break: three or more of one of `*`, `-`
/// and `_`, with nothing but spaces and tabs beside them.
fn thematic(rest: &[u8]) -> bool {
    let Some(&mark) = rest
        .first()
        .filter(|byte| matches!(byte, b'*' | b'-' | b'_'))
    else {
        return false;
    };
    let marks = tally(rest, mark);
    marks >= 3
        && rest
            .iter()
            .all(|byte| *byte == mark || matches!(byte, b' ' | b'\t'))
}

/// Whether the parser may read on past the end of a line whose content is
/// `rest`, after spaces or tabs of its own where `spaced` says so, the last
/// line of the text with no line end where `last` says so, as the parser
/// reads `constructs`, and then read it as a table's row.
///
/// The parser tries what a line may start by its first character, and a
/// line that starts with `*`, `_`, a backtick, `~`, `#` or `{` that is not
/// what it tries for is read as a paragraph, never as a row. A line that
/// starts with a space or a tab, a `-` or a `<` is tried for each block in
/// turn, the table's row the last of them. Past the line's end, MDX reads
/// on for a JSX tag, a `<`, and an expression, a `{`. Past the text's end,
/// the parser reads on for HTML, a `<`, and for a fence, a fence of math
/// or a thematic break that is not yet long enough.
fn unfinished(rest: &[u8], spaced: bool, last: bool, constructs: &Constructs) -> bool {
    let mdx = constructs.mdx_jsx_flow || constructs.mdx_expression_flow;
    let math = constructs.math_flow;
    match rest.first() {
        None => false,
        Some(b'<') => mdx || last,
        Some(b'{') => mdx && spaced,
        Some(b'-') => last && short(rest, math),
        Some(_) => last && spaced && short(rest, math),
    }
}

/// Whether `rest`, in MDX, starts a JSX tag that the parser may read on
/// past its line for, or, after spaces or tabs of its own where `spaced`
/// says so, an expression.
///
/// A line is told to close what it opens only where nothing on it can
/// hide a `>` or a `}`: no string and no template, in a tag no expression,
/// and in an expression no comment. JSX takes no comment in a tag. A tag
/// then ends at the line's last `>`, and an expression at its last `}`,
/// with as many `{` before it.
fn unclosed(rest: &[u8], spaced: bool) -> bool {
    let end = rest
        .iter()
        .rposition(|byte| !matches!(byte, b' ' | b'\t'))
        .and_then(|at| rest.get(at));
    let holds = |marks: &[u8]| rest.iter().any(|byte| marks.contains(byte));
    let count = |mark: u8| tally(rest, mark);
    match rest.first() {
        Some(b'<') => end != Some(&b'>') || holds(b"\"'`{}"),
        Some(b'{') => {
            spaced && !(end == Some(&b'}') && !holds(b"\"'`/") && count(b'{') == count(b'}'))
        }
        _ => false,
    }
}

/// Whether `rest` is a thematic break or a fence the end of the text
/// leaves too short, which the parser waits on until the end and then
/// reads as something else: one or two of `-`, `*` or `_`, with spaces
/// and tabs beside them, or one or two backticks or `~` alone, or, where
/// `math` says math is read, one `$` alone. Three make one, two of `$`
/// do, and a run of marks broken by another is told to be none before
/// the end.
fn short(rest: &[u8], math: bool) -> bool {
    let Some(&mark) = rest.first() else {
        return false;
    };
    let count = tally(rest, mark);
    let (alone, least) = match mark {
        b'-' | b'*' | b'_' => (
            rest.iter()
                .all(|byte| *byte == mark || matches!(byte, b' ' | b'\t')),
            3,
        ),
        b'`' | b'~' => (count == rest.len(), 3),
        b'$' => (math && count == rest.len(), 2),
        _ => (false, 3),
    };
    alone && count < least
}

/// How many of `bytes` are `mark`.
fn tally(bytes: &[u8], mark: u8) -> usize {
    bytes.iter().fold(0_usize, |count, byte| {
        count.saturating_add(usize::from(*byte == mark))
    })
}

/// Whether a line's content after its markers is blank.
fn blank(rest: &[u8]) -> bool {
    rest.iter().all(|byte| matches!(byte, b' ' | b'\t'))
}

#[cfg(test)]
mod tests;
