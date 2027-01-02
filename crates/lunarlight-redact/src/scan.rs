//! Looking along a line, in time that grows with the line and no faster.
//!
//! A line is untrusted input, and a rule that looks ahead from every place it
//! could start reads a line of nothing but such places once for each of them.
//! So whatever reads keys keeps to this:
//!
//! - a look **back** ends at the separator before it, so no two overlap;
//! - a look **ahead** that may answer "no value" ends where another start
//!   cannot be, or after [`MOST_LOOK`] bytes;
//! - what is longer than that **is** a value. It is read to its end and
//!   removed, and nothing starts within it again.
//!
//! Every look goes through [`run`], [`back`], [`window`], [`closing`] or
//! [`balanced`], which is what lets a test count them.

use std::ops::Range;

/// The furthest a look may go and still find no value. No word, placeholder or
/// note about a value is as long.
pub(crate) const MOST_LOOK: usize = 128;

/// Whether `byte` is space within a line: a space or a tab. A line's end is
/// not, since every rule here reads one line.
pub(crate) fn is_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t')
}

/// Counts what is looked at, in this crate's own tests.
pub(crate) fn looked(bytes: usize) {
    #[cfg(test)]
    crate::testing::LOOKED
        .with(|looked| looked.set(looked.get().saturating_add(bytes).saturating_add(1)));
    #[cfg(not(test))]
    let _ = bytes;
}

/// How many bytes at the start of `text` are `like` that.
pub(crate) fn run(text: &[u8], like: impl Fn(u8) -> bool) -> usize {
    let length = text
        .iter()
        .position(|byte| !like(*byte))
        .unwrap_or(text.len());
    looked(length);
    length
}

/// Where the bytes at the end of `text` that are `like` that begin.
pub(crate) fn back(text: &[u8], like: impl Fn(u8) -> bool) -> usize {
    let start = text
        .iter()
        .rposition(|byte| !like(*byte))
        .map_or(0, |last| last.saturating_add(1));
    looked(text.len().saturating_sub(start));
    start
}

/// As much of the start of `text` as a pattern may look at.
pub(crate) fn window(text: &[u8]) -> &[u8] {
    let window = text.get(..MOST_LOOK).unwrap_or(text);
    looked(window.len());
    window
}

/// What a string is closed by, as the quote it begins with says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Quote {
    byte: u8,
    /// How many backslashes are before the quote: those of the strings it is
    /// written in.
    level: usize,
    /// Whether it is three quotes, as Python and TOML begin a string of
    /// several lines.
    triple: bool,
    /// Whether two of the quote within it are one that is written, as YAML has
    /// them.
    doubled: bool,
    /// Whether no backslash within it escapes it, as a shell reads one between
    /// single quotes.
    plain: bool,
}

impl Quote {
    /// Whether it is that of no string that is in another.
    pub(crate) const fn is_outer(self) -> bool {
        self.level == 0
    }

    pub(crate) const fn is_backtick(self) -> bool {
        self.byte == b'`'
    }
}

/// What is known of the string that may begin somewhere.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Around {
    /// Whether an apostrophe before it is open, which the next one may close.
    pub(crate) apostrophe: bool,
    /// Whether a backtick begins a string there, as it does in code and not in
    /// prose.
    pub(crate) backtick: bool,
    /// Whether a string between single quotes ends where a shell has it end.
    pub(crate) short: bool,
}

/// What a string may have before its quote: the letters of Python, C, SQL and
/// Swift, in small letters where they may be either, and the signs of a shell
/// and of C#.
pub(crate) const PREFIXES: &[&str] = &[
    "b", "r", "u", "f", "br", "rb", "fr", "rf", "u8", "L", "N", "E", "X", "$", "@", "$@", "@$",
];

/// How many bytes `text` begins with are before the quote of a string that
/// begins there.
fn prefixed(text: &[u8]) -> usize {
    let start = text.get(..2).unwrap_or(text);
    let length = run(start, |byte| {
        byte.is_ascii_alphabetic() || matches!(byte, b'8' | b'$' | b'@')
    });
    let prefix = start.get(..length).unwrap_or_default();
    let small = prefix.to_ascii_lowercase();
    let known = |given: &[u8]| PREFIXES.iter().any(|one| one.as_bytes() == given);
    if known(prefix) || known(&small) {
        length
    } else {
        0
    }
}

/// The quote `text` begins with, or has after what a string may have before it,
/// and where what is in its string starts.
pub(crate) fn opening(text: &[u8], around: Around) -> Option<(Quote, usize)> {
    let before = prefixed(text);
    let text = text.get(before..)?;
    let level = run(text, |byte| byte == b'\\');
    let from = text.get(level..)?;
    let byte = *from
        .first()
        .filter(|byte| matches!(byte, b'"' | b'\'') || (around.backtick && **byte == b'`'))?;
    let triple = level == 0 && byte != b'`' && from.starts_with(&[byte; 3]);
    let plain = around.short && byte == b'\'' && !triple;
    let quote = Quote {
        byte,
        level,
        triple,
        doubled: level == 0 && byte == b'\'' && !triple && !around.apostrophe && !plain,
        plain,
    };
    let start = before.saturating_add(level);
    Some((quote, start.saturating_add(if triple { 3 } else { 1 })))
}

/// Where the string that `quote` began, and that goes on at the start of
/// `text`, ends: where what is in it does, up to past its closing quote.
/// Nothing where it does not.
///
/// In JSON within a string every quote has backslashes before it, and one that
/// is part of a value has more, at any depth. So the first quote says what the
/// others are measured by.
pub(crate) fn closing(text: &[u8], quote: Quote) -> Option<Range<usize>> {
    let Quote {
        byte,
        level,
        triple,
        doubled,
        plain,
    } = quote;
    let mut escapes = 0_usize;
    let mut written = false;
    for (at, this) in text.iter().enumerate() {
        if *this == b'\\' {
            escapes = escapes.saturating_add(1);
            continue;
        }
        // The second of two that are one says nothing more.
        if !std::mem::take(&mut written) && *this == byte && (plain || closes(escapes, level)) {
            let after = text.get(at.saturating_add(1)..).unwrap_or_default();
            if doubled && after.starts_with(&[byte]) {
                written = true;
            } else if !triple || after.starts_with(&[byte; 2]) {
                looked(at);
                let end = at.saturating_sub(escapes.min(level));
                return Some(end..at.saturating_add(if triple { 3 } else { 1 }));
            }
        }
        escapes = 0;
    }
    looked(text.len());
    None
}

/// What is between the quotes `text` begins with, or after the first where no
/// other follows, where that is something.
pub(crate) fn quoted(text: &[u8], around: Around) -> Option<Range<usize>> {
    let (quote, start) = opening(text, around)?;
    let content = text.get(start..)?;
    let end = closing(content, quote).map_or(content.len(), |end| end.start);
    (end > 0).then(|| start..start.saturating_add(end))
}

/// What ends a word, as a blank does.
const APART: &[u8] = b" \t,;)]}&|<>";

/// Whether `byte` ends a word, as the end of a line does, which is none.
pub(crate) fn is_apart(byte: Option<&u8>) -> bool {
    byte.is_none_or(|byte| APART.contains(byte))
}

/// How long the word is that a shell reads at the start of `text`, where there is
/// no more than one reading of it: a word with no quote, no backslash, no
/// backtick and no `$` but that of a name alone, or one string that closes on the
/// line, and the word with it, with no backslash and no command in it. Nothing
/// tells of any other.
pub(crate) fn plain_word(text: &[u8]) -> Option<usize> {
    if let [quote @ (b'"' | b'\''), rest @ ..] = text {
        let literal = *quote == b'\'';
        let length = run(rest, |byte| {
            byte != *quote && byte != b'\\' && (literal || byte != b'`')
        });
        let content = rest.get(..length)?;
        let after = rest.get(length..)?;
        let command = !literal && content.windows(2).any(|two| two == b"$(");
        let closed = after.first() == Some(quote) && ends_word(after.get(1..)?);
        return (closed && !command).then(|| length.saturating_add(2));
    }
    let Some(name) = text.strip_prefix(b"$") else {
        return ends_at(text, word_end(text));
    };
    let of_name = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'_';
    let Some(braced) = name.strip_prefix(b"{") else {
        let length = run(name, of_name);
        return ends_at(text, length.saturating_add(1)).filter(|_| length > 0);
    };
    let length = run(braced, of_name);
    let closed = length > 0 && braced.get(length) == Some(&b'}');
    ends_at(text, length.saturating_add(3)).filter(|_| closed)
}

/// How many bytes at the start of `text` say nothing in a word but themselves.
pub(crate) fn word_end(text: &[u8]) -> usize {
    run(text, |byte| !b" \t\"'\\`$".contains(&byte))
}

/// Whether the word of a shell ends where `text` starts, or what it is listed in
/// does: a shell reads on through a `,`, a `]` and a `}`, so nothing but closing marks
/// may be between one of them and a blank.
fn ends_word(text: &[u8]) -> bool {
    let closing = run(text, |byte| matches!(byte, b',' | b')' | b']' | b'}'));
    matches!(text.first(), Some(b';' | b'|' | b'&' | b')' | b'<' | b'>'))
        || text.get(closing).copied().is_none_or(is_space)
}

/// `length`, where a blank or nothing is after as much of `text`.
fn ends_at(text: &[u8], length: usize) -> Option<usize> {
    text.get(length)
        .is_none_or(|byte| is_space(*byte))
        .then_some(length)
}

/// The quote that is open where a command line ends, and `open` is where it
/// starts. A backslash escapes the next byte, in single quotes only where that is
/// not read the `short` way.
pub(crate) fn quoting(line: &[u8], open: Option<u8>, short: bool) -> Option<u8> {
    let mut quote = open;
    let mut escaped = false;
    for byte in line {
        if escaped {
            escaped = false;
        } else if *byte == b'\\' && !(short && quote == Some(b'\'')) {
            escaped = true;
        } else if quote == Some(*byte) {
            quote = None;
        } else if quote.is_none() && matches!(byte, b'"' | b'\'') {
            quote = Some(*byte);
        }
    }
    looked(line.len());
    quote
}

/// Whether a quote with `escapes` before it is one of those that stand around a
/// value at `level`, or around the string that value is written in.
fn closes(escapes: usize, level: usize) -> bool {
    escapes
        .checked_sub(level)
        .is_none_or(|more| more.checked_rem(level.saturating_add(1).saturating_mul(2)) == Some(0))
}

/// Where the list or the object `text` begins with ends, or all of `text` where
/// it does not, and whether its bracket closes it there. Where the string it
/// is written in ends first, or `text` does, it does not.
///
/// One look at each byte and two numbers to remember, so how deep it goes costs
/// nothing. A bracket in a string does not count.
///
/// `level` is how many escapes the quotes of the strings in it have, as the
/// quote of its key says. Where nothing says, the first quote does, but a
/// list that does not close before the string around it does has none, and
/// the quote that ends that string would be taken for one.
pub(crate) fn balanced(text: &[u8], mut level: Option<usize>) -> (usize, bool) {
    let mut depth = 0_usize;
    let mut escapes = 0_usize;
    let mut within = None;
    let mut end = text.len();
    let mut closed = false;
    for (at, byte) in text.iter().enumerate() {
        match byte {
            b'\\' => {
                escapes = escapes.saturating_add(1);
                continue;
            }
            b'"' | b'\'' if within.is_none_or(|quote| quote == byte) => {
                let level = *level.get_or_insert(escapes);
                if *byte == b'"' && escapes < level {
                    // The string that all of this is in ends here.
                    end = at.saturating_sub(escapes);
                    break;
                }
                if closes(escapes, level) && escapes >= level {
                    within = within.is_none().then_some(byte);
                }
            }
            b'[' | b'{' if within.is_none() => depth = depth.saturating_add(1),
            b']' | b'}' if within.is_none() => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    end = at.saturating_add(1);
                    closed = true;
                    break;
                }
            }
            _ => {}
        }
        escapes = 0;
    }
    looked(end);
    (end, closed)
}

#[cfg(test)]
mod tests;
