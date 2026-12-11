//! A heading's underline that underlines nothing, before text that has an
//! underline of its own.
//!
//! A line of `=` or of `-` under a paragraph makes it a heading. The parser
//! takes such a line as an underline after a definition and after another
//! underline too, where no paragraph is left for it, and then reads it as
//! the first line of the paragraph that follows. Where that paragraph has
//! an underline, the parser makes a heading of what it has taken apart, and
//! stops the process, as on `[a]: b` over `---`, a line of text and `---`.
//!
//! The parser's HTML stops on the same lines, so nothing can show which of
//! these it would get through: every text of the shape is refused.

use lunarlight_lines::Ends;

use super::{opener, ruled};
use crate::{Error, Kind};

/// Refuses a text with an underline that may underline nothing, straight
/// before lines of text that end at another underline.
///
/// The error is at the first of the two. It may underline nothing where
/// the line before it is an underline with a line before it, or where a
/// line among those before it starts with `[` and `]:` comes after that, as
/// a definition does. No blank line is between any of them.
///
/// `notes` says whether the parser reads footnotes: where it does, the
/// `[^label]:` of a footnote's definition holds what follows it, and is no
/// definition itself.
pub(crate) fn underline(text: &str, notes: bool) -> Result<(), Error> {
    // How many lines there are since the last blank one.
    let mut lines = 0_usize;
    // Whether the line before is an underline, whether a line since the
    // last blank one may start a definition, and whether one may have
    // ended since.
    let (mut under, mut bracket, mut defined) = (false, false, false);
    // Where the underline that may underline nothing is, and whether a
    // line of text follows it.
    let mut loose: Option<(usize, bool)> = None;
    for line in lunarlight_lines::split(text, Ends::All) {
        let content = text.get(line.content).unwrap_or_default();
        if content.trim_matches([' ', '\t']).is_empty() {
            (lines, under, bracket, defined, loose) = (0, false, false, false, None);
            continue;
        }
        let here = is_underline(content);
        if here {
            if let Some((at, true)) = loose {
                return Err(Error::new(Kind::LooseUnderline, text, at));
            }
            if (under && lines >= 2) || defined {
                loose = Some((line.whole.start, false));
            }
        } else {
            loose = loose.map(|(at, _)| (at, true));
            bracket |= starts_with_bracket(content, notes);
            defined |= bracket && content.contains("]:");
        }
        under = here;
        lines = lines.saturating_add(1);
    }
    Ok(())
}

/// Whether a line is nothing but `=` or nothing but `-`, after its indent
/// and its `>`s and before the spaces it ends in.
fn is_underline(content: &str) -> bool {
    ruled(
        content
            .trim_start_matches([' ', '\t', '>'])
            .trim_end_matches([' ', '\t']),
    )
}

/// Whether a line's text starts with `[`, after its indent and the markers
/// of what holds it. With `notes`, what opens a footnote's definition is
/// such a marker.
fn starts_with_bracket(content: &str, notes: bool) -> bool {
    let mut rest = content.as_bytes();
    loop {
        let length = match opener(rest, false) {
            Some((length, _)) => length,
            None if notes => note(rest),
            None => 0,
        };
        if length == 0 {
            return rest.first() == Some(&b'[');
        }
        rest = rest.get(length..).unwrap_or_default();
    }
}

/// The longest label of a footnote the parser reads, in bytes.
const LABEL: usize = 999;

/// How long `[^label]:` at the start of `rest` is where the parser is
/// certain to read it as the start of a footnote's definition, and
/// otherwise nothing.
///
/// The parser takes a label of a byte to 999 with no space, tab or `[` in
/// it, and reads the pairs a backslash makes. A label with a backslash or a
/// `]` in it is left as it is here: `[^a b]:` and its like are definitions
/// to the parser, and taking one for a footnote would hide it.
fn note(rest: &[u8]) -> usize {
    let Some(label) = rest.strip_prefix(b"[^") else {
        return 0;
    };
    let length = label
        .iter()
        .take_while(|byte| !matches!(byte, b' ' | b'\t' | b'[' | b']' | b'\\'))
        .count();
    let closed = label
        .get(length..)
        .is_some_and(|end| end.starts_with(b"]:"));
    if closed && (1..=LABEL).contains(&length) {
        length.saturating_add(4)
    } else {
        0
    }
}

#[cfg(test)]
#[cfg(feature = "parse")]
mod tests;
