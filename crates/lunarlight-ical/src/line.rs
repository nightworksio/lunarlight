//! Content lines: folded at 75 octets when written, and joined again when
//! read.
//!
//! RFC 5545 holds a line to 75 octets, its line end not counted, and folds
//! a longer one by breaking it with a line end and a space; a reader takes
//! out every line end that a space or a tab follows, and that one space or
//! tab with it. The octets are of UTF-8, so a writer that counts characters
//! writes lines too long, and one that counts bytes without looking can cut
//! a character in two. Writers that do the second exist, so a reader joins
//! the bytes of a line before it reads them as text.

use crate::error::{Error, Kind};

/// The most octets of UTF-8 a written line holds, its line end not counted,
/// as RFC 5545 asks; a fold's leading space is one of them.
pub const MOST_LINE_OCTETS: usize = 75;

/// `line` folded as RFC 5545 folds a content line: broken before the
/// character that would take a piece past [`MOST_LINE_OCTETS`] octets of
/// UTF-8, each break a `\r\n` and a space, which counts toward the piece it
/// starts. A character is never cut in two.
///
/// ```
/// let folded = lunarlight_ical::fold(&format!("DESCRIPTION:{}", "é".repeat(40)));
/// let pieces: Vec<&str> = folded.split("\r\n").collect();
/// assert_eq!(pieces.len(), 2);
/// assert_eq!(pieces[0].len(), 74);
/// assert!(pieces[1].starts_with(' '));
/// ```
#[must_use]
pub fn fold(line: &str) -> String {
    let mut folded = String::with_capacity(line.len());
    let mut held = 0_usize;
    for character in line.chars() {
        let octets = character.len_utf8();
        if held.saturating_add(octets) > MOST_LINE_OCTETS {
            folded.push_str("\r\n ");
            held = 1;
        }
        folded.push(character);
        held = held.saturating_add(octets);
    }
    folded
}

/// A content line once its folds are joined, with the line it starts on.
pub(crate) struct Joined {
    /// Its bytes, without the line ends and the space or tab of each fold.
    pub(crate) bytes: Vec<u8>,
    /// The line it starts on, counted from one.
    pub(crate) line: usize,
}

/// The content lines of `bytes`, each with its folds joined, held to
/// `most_bytes` each, and handed to `each` in order. A line with nothing
/// on it is passed over, and so is a byte order mark at the start.
///
/// # Errors
///
/// [`Kind::LineTooLong`] for a line past `most_bytes`, [`Kind::Syntax`]
/// for a fold before any line, and whatever `each` answers.
pub(crate) fn joined(
    bytes: &[u8],
    most_bytes: usize,
    mut each: impl FnMut(Joined) -> Result<(), Error>,
) -> Result<(), Error> {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    let mut held: Option<Joined> = None;
    for (index, physical) in physical(bytes).enumerate() {
        let number = index.saturating_add(1);
        match physical.split_first() {
            Some((b' ' | b'\t', rest)) => {
                let Some(open) = held.as_mut() else {
                    // A fold of nothing but blanks adds nothing, before a
                    // line as anywhere else.
                    if rest.iter().all(|byte| matches!(byte, b' ' | b'\t')) {
                        continue;
                    }
                    return Err(Error::on(Kind::Syntax, number));
                };
                if open.bytes.len().saturating_add(rest.len()) > most_bytes {
                    return Err(Error::on(Kind::LineTooLong { most: most_bytes }, open.line));
                }
                open.bytes.extend_from_slice(rest);
            }
            Some(_) => {
                if let Some(done) = held.take() {
                    each(done)?;
                }
                if physical.len() > most_bytes {
                    return Err(Error::on(Kind::LineTooLong { most: most_bytes }, number));
                }
                held = Some(Joined {
                    bytes: physical.to_vec(),
                    line: number,
                });
            }
            None => {
                if let Some(done) = held.take() {
                    each(done)?;
                }
            }
        }
    }
    held.map_or(Ok(()), each)
}

/// The lines of `bytes` as they are written, each without its end: `\r\n`,
/// `\n`, or a `\r` alone. A file that ends with a line end has no empty
/// line after it.
fn physical(bytes: &[u8]) -> impl Iterator<Item = &[u8]> {
    let mut rest = bytes;
    std::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        let end = rest
            .iter()
            .position(|byte| matches!(byte, b'\r' | b'\n'))
            .unwrap_or(rest.len());
        let (line, after) = rest.split_at(end);
        rest = match after {
            [b'\r', b'\n', tail @ ..] | [b'\r' | b'\n', tail @ ..] => tail,
            [..] => after,
        };
        Some(line)
    })
}

#[cfg(test)]
mod tests;
