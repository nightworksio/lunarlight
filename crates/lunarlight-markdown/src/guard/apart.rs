//! Where the cheaper parses of an MDX document may read its text otherwise
//! than the parser reads it, so that what they say of its JSX and its links
//! is of another document.
//!
//! The parse that finds the JSX reads no links, so what a link leads by is
//! text to it: a backtick, a brace or a `<` in a destination, a title or a
//! label may start something there that goes on past the link, over a tag.
//! The parse that finds the links reads no JSX, so an address in an
//! attribute's value is one written bare to it, and goes on past the tag,
//! over a bracket. An address in what a link leads by goes on in the same
//! way.
//!
//! What such a start hides is not told here, which would be the parser's
//! work over again. A text with one is refused, and where it cannot be told
//! whether a link leads by it, as behind a backslash, it is taken to.

use std::ops::Range;

/// The most parentheses open at once in a destination the parser reads.
const MOST_PARENTHESES: usize = 32;

/// What may start something in text that goes on past a link.
const STARTS: &[u8] = b"<{`";

/// What an address may not go on over past a tag's value: a bracket, and
/// what may start something, a backslash among it, that hides one.
const HIDDEN: &[u8] = b"[]{`\\";

/// Where the first bracket is, in one of `blocks` of `text` that may hold a
/// tag, after which a link may lead by what starts something in text.
/// `addresses` says whether the parser reads an address written bare.
pub(super) fn led(text: &str, blocks: &[Range<usize>], addresses: bool) -> Option<usize> {
    blocks.iter().find_map(|block| {
        let written = text.as_bytes().get(block.clone()).unwrap_or_default();
        let found = written
            .contains(&b'<')
            .then(|| bracket(written, addresses))?;
        found.map(|at| block.start.saturating_add(at))
    })
}

/// Whether the address that the value at `value` of `text` may end in goes
/// on over a bracket or over what may hide one, once no tag is read.
pub(super) fn leaks(text: &str, value: &Range<usize>) -> bool {
    let bytes = text.as_bytes();
    // The mark that ends the value is one an address goes on over.
    addressed(bytes, value) && goes_over(bytes, value.end.saturating_add(1), HIDDEN)
}

/// The first bracket of `block` that [`led`] looks for.
fn bracket(block: &[u8], addresses: bool) -> Option<usize> {
    let last = block.iter().rposition(|byte| STARTS.contains(byte))?;
    let untold = |(at, pair): (usize, &[u8])| {
        let from = at.saturating_add(2);
        let lead = match pair {
            b"](" => resource(block, from),
            b"][" => label(block, from),
            _ => return None,
        };
        let untold = match lead {
            Lead::None => false,
            Lead::Unclear => from <= last,
            Lead::To(end) => {
                addresses
                    && addressed(block, &(from..end.saturating_sub(1)))
                    && goes_over(block, end, STARTS)
            }
        };
        untold.then_some(at)
    };
    block.windows(2).enumerate().find_map(untold)
}

/// What a link may lead by after a bracket.
#[derive(Debug, PartialEq, Eq)]
enum Lead {
    /// No link leads by it.
    None,
    /// It ends here, after its own closing mark, and holds nothing that
    /// starts anything.
    To(usize),
    /// It may hold what starts something, or may end elsewhere.
    Unclear,
}

/// What is written from `from` as a destination and a title, after a `](`.
fn resource(block: &[u8], from: usize) -> Lead {
    let mut at = blanks(block, from);
    // One in angle brackets, or after the mark of a block quote.
    if matches!(block.get(at), Some(b'<' | b'>')) {
        return Lead::Unclear;
    }
    let mut open = 0_usize;
    loop {
        match block.get(at) {
            Some(b'\\' | b'<' | b'{' | b'`') => return Lead::Unclear,
            Some(b')') if open == 0 => return Lead::To(at.saturating_add(1)),
            Some(b')') => open = open.saturating_sub(1),
            Some(b'(') if open == MOST_PARENTHESES => return Lead::None,
            Some(b'(') => open = open.saturating_add(1),
            Some(byte) if byte.is_ascii_whitespace() => break,
            Some(_) => {}
            None => return Lead::None,
        }
        at = at.saturating_add(1);
    }
    let mark = blanks(block, at);
    match block.get(mark) {
        Some(quote @ (b'"' | b'\'')) => title(block, mark.saturating_add(1), *quote),
        _ => closed(block, mark),
    }
}

/// What is written from `from` as a title that `quote` ends, and the `)`
/// after it.
fn title(block: &[u8], from: usize, quote: u8) -> Lead {
    let rest = block.get(from..).unwrap_or_default();
    let end = rest
        .iter()
        .position(|byte| *byte == quote || matches!(byte, b'\\' | b'<' | b'{' | b'`'));
    match end.map(|end| from.saturating_add(end)) {
        Some(end) if block.get(end) == Some(&quote) => {
            closed(block, blanks(block, end.saturating_add(1)))
        }
        Some(_) => Lead::Unclear,
        None => Lead::None,
    }
}

/// What a link leads by where only its `)` may be left, at `at`. A `>` may
/// be the mark of a block quote, and a `(` opens a title of its own.
fn closed(block: &[u8], at: usize) -> Lead {
    match block.get(at) {
        Some(b')') => Lead::To(at.saturating_add(1)),
        Some(b'>' | b'(') => Lead::Unclear,
        _ => Lead::None,
    }
}

/// What is written from `from` as a label, after a `][`.
fn label(block: &[u8], from: usize) -> Lead {
    let rest = block.get(from..).unwrap_or_default();
    let end = rest
        .iter()
        .position(|byte| matches!(byte, b'[' | b']' | b'\\' | b'<' | b'{' | b'`'))
        .map(|end| from.saturating_add(end));
    match end.and_then(|end| Some((end, block.get(end)?))) {
        Some((end, b']')) => Lead::To(end.saturating_add(1)),
        Some((_, b'[')) | None => Lead::None,
        Some(_) => Lead::Unclear,
    }
}

/// Where the blanks and line ends from `from` on end.
fn blanks(block: &[u8], from: usize) -> usize {
    let rest = block.get(from..).unwrap_or_default();
    let run = rest.iter().take_while(|byte| byte.is_ascii_whitespace());
    from.saturating_add(run.count())
}

/// Whether the last word of `bytes` at `within` may hold the start of an
/// address written bare: a scheme's `://`, or `www.` in any case.
fn addressed(bytes: &[u8], within: &Range<usize>) -> bool {
    let word = bytes
        .get(within.clone())
        .and_then(|written| written.rsplit(u8::is_ascii_whitespace).next())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let holds = |mark: &[u8]| word.windows(mark.len()).any(|run| run == mark);
    holds(b"://") || holds(b"www.")
}

/// Whether an address written bare that is read on from `from` goes on over
/// one of `marks`. It ends before a blank, a `<`, and a `]` with a blank or
/// what a link leads by after it.
fn goes_over(bytes: &[u8], from: usize, marks: &[u8]) -> bool {
    let rest = bytes.get(from..).unwrap_or_default();
    for (at, byte) in rest.iter().enumerate() {
        let after = rest.get(at.saturating_add(1));
        let link = after.is_none_or(|after| after.is_ascii_whitespace() || b"([".contains(after));
        if byte.is_ascii_whitespace() || *byte == b'<' || (*byte == b']' && link) {
            return false;
        }
        if marks.contains(byte) {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests;
