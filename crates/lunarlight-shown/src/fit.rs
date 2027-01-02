//! Text held to the width of a terminal: cut with an ellipsis, or wrapped
//! into lines.
//!
//! Both are given bytes, as a command's output and a file's name are, and
//! write them as [`ShownBytes`] does before they count, so that what is
//! counted is what the terminal is sent: an escape is as many columns as it
//! has characters.
//!
//! A text is taken apart into pieces, none of which is broken where it need
//! not be: a grapheme cluster, so that no accent is taken from its letter,
//! or one escape, whose half would read as another text. Each byte is
//! looked at once, however the text is made.

use std::borrow::Cow;
use std::collections::VecDeque;
use std::fmt;

use lunarlight_unicode::{columns, grapheme};

use crate::{Shown, escaped};

/// What [`shown_within`] writes where it cuts a text short: `…`, one column
/// wide.
pub const ELLIPSIS: char = '\u{2026}';

/// The fewest columns [`wrapped`] wraps to, those of the widest character.
pub const LEAST_COLUMNS: usize = 2;

/// Bytes, such as a file's name, that should be text in UTF-8 and need not
/// be, written as [`Shown`] writes a value, with each byte that is no text
/// as `\x` and its two hexadecimal digits.
///
/// Nothing is replaced: two names that differ in a byte are shown as two
/// names, where `U+FFFD` in the place of each such byte would show them as
/// one.
///
/// ```
/// use lunarlight_shown::ShownBytes;
///
/// assert_eq!(ShownBytes(b"caf\xe9\n").to_string(), r"caf\xe9\n");
/// assert_eq!(ShownBytes("café".as_bytes()).to_string(), "café");
/// ```
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct ShownBytes<'a>(pub &'a [u8]);

impl fmt::Display for ShownBytes<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for chunk in self.0.utf8_chunks() {
            fmt::Display::fmt(&Shown(chunk.valid()), f)?;
            for byte in chunk.invalid() {
                f.write_str(&no_text(*byte))?;
            }
        }
        Ok(())
    }
}

impl fmt::Debug for ShownBytes<'_> {
    /// As text, not as a list of numbers, between quotes that a quote in the
    /// text cannot close.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "ShownBytes(\"{}\")",
            self.to_string().replace('"', "\\\"")
        )
    }
}

/// One value, such as a name or a path, written as [`ShownBytes`] writes it
/// and held to `most` columns of a terminal: as it is where it fits, and
/// otherwise cut, with [`ELLIPSIS`] after what is kept, counted in `most`.
/// [`Cut`] cuts one in the middle, or marks the cut otherwise.
///
/// The cut is never within a grapheme cluster or an escape, and white space
/// before it is left out. Where nothing fits beside the ellipsis it stands
/// alone, and in no columns at all nothing is written. The bound is on
/// columns: marks piled on one character take none, and are all kept.
///
/// ```
/// use lunarlight_shown::shown_within;
///
/// assert_eq!(shown_within("feature/login", 13), "feature/login");
/// assert_eq!(shown_within("feature/login", 9), "feature/…");
/// assert_eq!(shown_within("a\u{1b}[2J", 5), "a…");
/// ```
#[must_use]
pub fn shown_within(value: &(impl AsRef<[u8]> + ?Sized), most: usize) -> String {
    Cut::new(most).shown(value)
}

/// How a value too wide for its columns is cut: where, and what stands in
/// the place of what is left out.
///
/// ```
/// use lunarlight_shown::Cut;
///
/// let path = "/srv/media/library/film.mkv";
/// assert_eq!(Cut::new(12).shown(path), "/srv/media/…");
/// assert_eq!(Cut::new(12).middle().shown(path), "/srv/m…m.mkv");
/// assert_eq!(Cut::new(13).middle().mark("...").shown(path), "/srv/...m.mkv");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cut<'m> {
    most: usize,
    middle: bool,
    mark: Option<&'m str>,
}

impl<'m> Cut<'m> {
    /// A cut to `most` columns of a terminal, at the end of the value, with
    /// [`ELLIPSIS`] after what is kept: that of [`shown_within`].
    #[must_use]
    pub const fn new(most: usize) -> Self {
        Self {
            most,
            middle: false,
            mark: None,
        }
    }

    /// The same, in the middle of the value: its start and its end are kept,
    /// half of the columns each and the odd one the start's, as a path or an
    /// address is told by both.
    #[must_use]
    pub const fn middle(mut self) -> Self {
        self.middle = true;
        self
    }

    /// The same, with `mark` in the place of what is left out, such as `...`
    /// for a terminal that has no [`ELLIPSIS`]. It is written as the value
    /// is, and counted in the columns; where they are fewer than its own, as
    /// much of it is written as they hold.
    #[must_use]
    pub const fn mark(mut self, mark: &'m str) -> Self {
        self.mark = Some(mark);
        self
    }

    /// `value` written as [`ShownBytes`] writes it: as it is where it fits
    /// the columns, and otherwise cut.
    ///
    /// The cut is never within a grapheme cluster or an escape, and white
    /// space beside it is left out. A value cut at its end is read no
    /// further than its columns, and one cut in the middle once.
    #[must_use]
    pub fn shown(self, value: &(impl AsRef<[u8]> + ?Sized)) -> String {
        let (mark, marked) = self.marked();
        let room = self.most.saturating_sub(marked);
        let back = if self.middle { room.div_euclid(2) } else { 0 };
        let front = room.saturating_sub(back);
        let mut written = String::new();
        let mut taken = 0_usize;
        // Where what is kept of the start ends.
        let mut kept = 0_usize;
        // The last pieces that fit what is kept of the end, and the columns
        // of each and of all.
        let mut last = VecDeque::new();
        let mut held = 0_usize;
        for piece in pieces(value.as_ref()) {
            let wide = columns(&piece);
            taken = taken.saturating_add(wide);
            if taken <= self.most {
                written.push_str(&piece);
            } else if !self.middle {
                break;
            }
            if taken <= front {
                kept = written.len();
            }
            if self.middle {
                held = held.saturating_add(wide);
                last.push_back((piece, wide));
                while held > back
                    && let Some((_, wide)) = last.pop_front()
                {
                    held = held.saturating_sub(wide);
                }
            }
        }
        if taken <= self.most {
            return written;
        }
        written.truncate(kept);
        written.truncate(written.trim_end().len());
        written.push_str(&mark);
        let end: String = last.iter().map(|(piece, _)| &**piece).collect();
        written.push_str(end.trim_start());
        written
    }

    /// The mark as it is written, held to the columns, and how many it takes.
    fn marked(self) -> (String, usize) {
        let mark = self
            .mark
            .map_or_else(|| ELLIPSIS.to_string(), str::to_owned);
        let mut written = String::new();
        let mut taken = 0_usize;
        for piece in pieces(mark.as_bytes()) {
            let wide = taken.saturating_add(columns(&piece));
            if wide > self.most {
                break;
            }
            written.push_str(&piece);
            taken = wide;
        }
        (written, taken)
    }
}

/// Text of several lines, such as the output of a command, as lines of at
/// most `width` columns of a terminal, each written as [`ShownBytes`]
/// writes a value.
///
/// The text's own lines end where [`ShownLines`](crate::ShownLines) ends
/// them. One that is too wide is broken at the last space that leaves it
/// within the width, and the spaces at the break are left out. A word wider
/// than a line is broken between grapheme clusters and escapes, and one of
/// those wider than a line between its characters. The space a line starts
/// with is kept, and a line that goes on is given none.
///
/// The widest character is two columns, so a `width` below
/// [`LEAST_COLUMNS`] is read as that. No line is ever wider.
///
/// A line that goes on is not told from a line of the text, so a caller
/// whose own lines are to be told from a stranger's indents each of these.
///
/// ```
/// use lunarlight_shown::wrapped;
///
/// assert_eq!(wrapped("one two three\n  four", 8), ["one two", "three", "  four"]);
/// assert_eq!(wrapped("a\x1b[2J", 6), ["a", r"\u{1b}", "[2J"]);
/// ```
#[must_use]
pub fn wrapped(text: &(impl AsRef<[u8]> + ?Sized), width: usize) -> Vec<String> {
    lines_of(text.as_ref(), width, false)
}

/// Text of several lines, as [`wrapped`] breaks it, but for a word wider than
/// a line, which is left whole on a line of its own: an address or a path
/// broken in two is no longer one that can be opened or copied. Such a line
/// is wider than `width`, and is the only kind that is.
///
/// ```
/// use lunarlight_shown::wrapped_whole;
///
/// let text = "see https://example.com/guide for more";
/// assert_eq!(wrapped_whole(text, 12), ["see", "https://example.com/guide", "for more"]);
/// ```
#[must_use]
pub fn wrapped_whole(text: &(impl AsRef<[u8]> + ?Sized), width: usize) -> Vec<String> {
    lines_of(text.as_ref(), width, true)
}

/// The lines `text` is broken into at `width` columns, a word wider than one
/// of them left `whole` or broken.
fn lines_of(text: &[u8], width: usize, whole: bool) -> Vec<String> {
    let width = width.max(LEAST_COLUMNS);
    let mut lines = Vec::new();
    for line in text.split(|byte| *byte == b'\n') {
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        let mut wrap = Wrap::new(width, whole, &mut lines);
        for piece in pieces(line) {
            if !whole && columns(&piece) > width {
                for character in piece.chars() {
                    wrap.take(character.encode_utf8(&mut [0; 4]));
                }
            } else {
                wrap.take(&piece);
            }
        }
        wrap.end();
    }
    lines
}

/// One line of a text being wrapped.
struct Wrap<'l> {
    width: usize,
    /// Whether a word wider than a line is left whole.
    whole: bool,
    lines: &'l mut Vec<String>,
    /// The line as far as it is written, and its columns.
    line: String,
    taken: usize,
    /// Where the word being written starts, in bytes and in columns, where
    /// a space parts it from another before it on the line.
    word: Option<(usize, usize)>,
    /// Whether anything but spaces was written, so that a space parts two
    /// words.
    worded: bool,
    /// Whether the line goes on from the one before, whose break took the
    /// place of the spaces there.
    goes_on: bool,
    /// How many lines there were before the text's own line.
    before: usize,
}

impl<'l> Wrap<'l> {
    fn new(width: usize, whole: bool, lines: &'l mut Vec<String>) -> Self {
        Self {
            width,
            whole,
            before: lines.len(),
            lines,
            line: String::new(),
            taken: 0,
            word: None,
            worded: false,
            goes_on: false,
        }
    }

    /// Writes `piece`, no wider than a line but where a word is left whole, on
    /// this line or the next.
    fn take(&mut self, piece: &str) {
        let wide = columns(piece);
        let space = piece == " ";
        if space && self.goes_on && self.line.is_empty() {
            return;
        }
        if self.over(wide) {
            if space {
                self.next(0);
                return;
            }
            // The word goes to the next line whole, but where it does not fit
            // there with this piece, which then goes alone. A word left
            // whole goes there all the same, and stays where it starts the
            // line.
            let next = self.word.filter(|(_, before)| {
                let carried = self.taken.saturating_sub(*before);
                self.whole || carried.saturating_add(wide) <= self.width
            });
            if let Some((at, before)) = next {
                let word = self.line.split_off(at);
                self.next(self.taken.saturating_sub(before));
                self.line = word;
            } else if !self.whole {
                self.next(0);
            }
        }
        self.line.push_str(piece);
        self.taken = self.taken.saturating_add(wide);
        if space {
            if self.worded {
                self.word = Some((self.line.len(), self.taken));
            }
        } else {
            self.worded = true;
        }
    }

    /// Whether `wide` columns more pass the width.
    fn over(&self, wide: usize) -> bool {
        self.taken.saturating_add(wide) > self.width
    }

    /// Ends the line where it is broken, for one that starts with `taken`
    /// columns. One of spaces alone is no line of its own.
    fn next(&mut self, taken: usize) {
        let line = std::mem::take(&mut self.line);
        let line = line.trim_end_matches(' ');
        if !line.is_empty() {
            self.lines.push(line.to_owned());
        }
        self.taken = taken;
        self.word = None;
        self.goes_on = true;
    }

    /// Ends the line where the text's own does. An empty one is written
    /// where the text's line is, and not after a break that ended it.
    fn end(self) {
        if !self.line.is_empty() || self.lines.len() == self.before {
            self.lines.push(self.line);
        }
    }
}

/// `bytes` as they are shown, a piece at a time: a grapheme cluster, the
/// escape of a character or that of a byte.
fn pieces(bytes: &[u8]) -> impl Iterator<Item = Cow<'_, str>> {
    bytes.utf8_chunks().flat_map(|chunk| {
        let hidden = chunk.invalid().iter().copied().map(no_text);
        chunk
            .valid()
            .split_inclusive(escaped)
            .flat_map(run)
            .chain(hidden.map(Cow::Owned))
    })
}

/// The pieces of `run`, in which no character but the last is escaped.
fn run(run: &str) -> impl Iterator<Item = Cow<'_, str>> {
    let seen = run.strip_suffix(escaped).unwrap_or(run);
    let hidden = run.get(seen.len()..).unwrap_or_default();
    grapheme::clusters(seen)
        .map(Cow::Borrowed)
        .chain((!hidden.is_empty()).then(|| Cow::Owned(Shown(hidden).to_string())))
}

/// The escape of a byte that is no text.
fn no_text(byte: u8) -> String {
    format!("\\x{byte:02x}")
}

#[cfg(test)]
mod tests;
