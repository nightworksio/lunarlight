//! A fence and the HTML blocks that go on past a blank line, read from the
//! line that opens one and the line that closes it.
//!
//! The guard of a list item that ends an open block and the guard of a
//! table each follow what may be open from line to line, and each has a
//! document the parser stops on where it takes a line for another. So what
//! opens a block and what closes it is said here, once for both.

use crate::line;

/// How many kinds of HTML block end only at a closing mark of their own.
const KINDS: usize = 5;

/// The HTML blocks that may be open after the lines read so far, one of
/// each kind: where each is, as the column below which a list item may end
/// it.
pub(super) struct Blocks([Option<usize>; KINDS]);

impl Blocks {
    /// None is open.
    pub(super) const fn new() -> Self {
        Self([None; KINDS])
    }

    /// The column furthest in of those that may be open, if one may be.
    pub(super) fn below(&self) -> Option<usize> {
        self.0.iter().copied().flatten().max()
    }

    /// Forgets each block that `rest`, what a line holds after its markers,
    /// closes if it is open.
    pub(super) fn close(&mut self, rest: &str) {
        for (kind, open) in self.0.iter_mut().enumerate() {
            if open.is_some() && closes(kind, rest) {
                *open = None;
            }
        }
    }

    /// Says whether `rest` may open a block, and takes one it does not
    /// close on the same line to be open at `column`, or where one of its
    /// kind is further in already.
    pub(super) fn open(&mut self, rest: &str, column: usize) -> bool {
        let Some((kind, after)) = block(rest) else {
            return false;
        };
        if !closes(kind, after)
            && let Some(open) = self.0.get_mut(kind)
        {
            *open = Some(open.map_or(column, |open| open.max(column)));
        }
        true
    }
}

/// Whether `inner`, a line without its indent, closes a fence of `length`
/// of `mark`: as many of them or more, and nothing but blanks after them.
pub(super) fn ends_fence(inner: &str, mark: u8, length: usize) -> bool {
    let run = inner.bytes().take_while(|byte| *byte == mark).count();
    run >= length && line::blank(inner.get(run..).unwrap_or_default())
}

/// The fence `rest` starts with, as its character and how many of them it
/// is: three or more `~`, or three or more backticks with no backtick after
/// them on the line.
pub(super) fn fence(rest: &str) -> Option<(u8, usize)> {
    let mark = rest
        .bytes()
        .next()
        .filter(|byte| matches!(byte, b'`' | b'~'))?;
    let length = rest.bytes().take_while(|byte| *byte == mark).count();
    let info = rest.get(length..).unwrap_or_default();
    (length >= 3 && !(mark == b'`' && info.contains('`'))).then_some((mark, length))
}

/// What opens each kind of HTML block that ends only at its own closing
/// mark, in the order the kinds are kept. The longer of two that start
/// alike comes first.
const OPENS: [&str; KINDS] = ["<!--", "<![CDATA[", "<?", "<!", "<"];

/// What closes each kind, in the same order.
const CLOSES: [&[&str]; KINDS] = [
    &["-->"],
    &["]]>"],
    &["?>"],
    &[">"],
    &["</script>", "</pre>", "</style>", "</textarea>"],
];

/// The elements whose block ends only at a closing tag.
const RAW: [&str; 4] = ["script", "pre", "style", "textarea"];

/// The kind of HTML block `rest` may open, and what follows its opening
/// mark on the line.
fn block(rest: &str) -> Option<(usize, &str)> {
    let (kind, after) = OPENS
        .iter()
        .enumerate()
        .find_map(|(kind, open)| Some((kind, rest.strip_prefix(open)?)))?;
    let named = || {
        let name = after.get(..after.len().min(8)).unwrap_or(after);
        RAW.iter().any(|raw| {
            name.get(..raw.len())
                .is_some_and(|start| start.eq_ignore_ascii_case(raw))
        })
    };
    // A declaration starts with a letter, and the last kind with one of
    // its elements' names.
    let opens = match kind {
        3 => after.starts_with(|char: char| char.is_ascii_alphabetic()),
        4 => named(),
        _ => true,
    };
    opens.then_some((kind, after))
}

/// Whether `rest` holds what closes the HTML block of `kind`.
fn closes(kind: usize, rest: &str) -> bool {
    let marks = CLOSES.get(kind).copied().unwrap_or_default();
    if kind == 4 {
        let lower = rest.to_ascii_lowercase();
        return marks.iter().any(|mark| lower.contains(mark));
    }
    marks.iter().any(|mark| rest.contains(mark))
}
