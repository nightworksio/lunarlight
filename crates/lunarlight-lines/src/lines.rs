//! The lines of a text, indexed once and asked many times.

use std::cmp::Ordering;
use std::fmt;

use crate::error::Error;
use crate::position::{Position, Unit};
use crate::split::{Ends, Line, split};

/// How many bytes one step of the counts covers.
const STEP: usize = 64;

/// How many bytes, characters and UTF-16 code units start before a step.
#[derive(Debug, Clone, Copy, Default)]
struct Counts {
    bytes: usize,
    chars: usize,
    units: usize,
}

impl Counts {
    const fn of(self, unit: Unit) -> usize {
        match unit {
            Unit::Byte => self.bytes,
            Unit::Char => self.chars,
            Unit::Utf16 => self.units,
        }
    }
}

/// The lines of a text, which turn a byte offset into a line and a column
/// and a line and a column back into the offset.
///
/// Built once, in one pass over the text. A line is found by a binary
/// search, and a column by counting at most a step of bytes, so a text that
/// is one long line answers as fast as one of many short ones.
///
/// ```
/// use lunarlight_lines::{Lines, Position, Unit};
///
/// let lines = Lines::new("let a = 1;\nlet 👩 = \"é\";\n");
/// let at = lines.text().find('"').unwrap_or_default();
/// assert_eq!(lines.position(at, Unit::Byte), Ok(Position::new(2, 12)));
/// assert_eq!(lines.position(at, Unit::Char), Ok(Position::new(2, 9)));
/// assert_eq!(lines.position(at, Unit::Utf16), Ok(Position::new(2, 10)));
/// assert_eq!(lines.offset(Position::new(2, 10), Unit::Utf16), Ok(at));
/// assert_eq!(lines.count(), 3);
/// ```
#[derive(Clone)]
pub struct Lines<'text> {
    text: &'text str,
    ends: Ends,
    /// The first byte of each line.
    starts: Vec<usize>,
    /// What starts before each [`STEP`] of bytes. Without it a column is
    /// counted from the start of its line, and a text that is one long line
    /// takes the square of its length.
    steps: Vec<Counts>,
}

impl<'text> Lines<'text> {
    /// The lines of `text`, ended by `\n`, `\r\n` and a lone `\r`, as an
    /// editor shows them ([`Ends::All`]).
    #[must_use]
    pub fn new(text: &'text str) -> Self {
        Self::with_ends(text, Ends::All)
    }

    /// The lines of `text`, ended as `ends` says.
    #[must_use]
    pub fn with_ends(text: &'text str, ends: Ends) -> Self {
        let starts = split(text, ends).map(|line| line.whole.start).collect();
        let mut before = Counts::default();
        let mut steps = vec![before];
        // Every count is of the text's own bytes or fewer, and a text in
        // memory is shorter than `usize::MAX`, so none of them saturates.
        for chunk in text.as_bytes().chunks(STEP) {
            before.bytes = before.bytes.saturating_add(chunk.len());
            before.chars = before.chars.saturating_add(counted(Unit::Char, chunk));
            before.units = before.units.saturating_add(counted(Unit::Utf16, chunk));
            steps.push(before);
        }
        Self {
            text,
            ends,
            starts,
            steps,
        }
    }

    /// The text.
    #[must_use]
    pub const fn text(&self) -> &'text str {
        self.text
    }

    /// The line ends that end its lines.
    #[must_use]
    pub const fn ends(&self) -> Ends {
        self.ends
    }

    /// How many lines the text has: one more than its line ends, so never
    /// none.
    #[must_use]
    pub fn count(&self) -> usize {
        self.starts.len()
    }

    /// The line numbered `number`, from 1, or `None` when the text has no
    /// such line.
    #[must_use]
    pub fn line(&self, number: usize) -> Option<Line> {
        let start = *self.starts.get(number.checked_sub(1)?)?;
        let end = self.starts.get(number).copied();
        let whole = start..end.unwrap_or(self.text.len());
        let content = start..self.ends.content_end(self.text.as_bytes(), &whole);
        Some(Line {
            number,
            content,
            whole,
        })
    }

    /// The line `offset` is on, counted from 1.
    ///
    /// A line end is on the line it ends. A byte inside a character is on
    /// the character's line. An offset past the end of the text is on the
    /// last line, where the text ends, so every offset has a line; ask
    /// [`position`](Self::position) for an answer that refuses it.
    #[must_use]
    pub fn line_of(&self, offset: usize) -> usize {
        self.starts.partition_point(|start| *start <= offset)
    }

    /// Where `offset` is: its line, and its column counted in `unit`.
    ///
    /// # Errors
    ///
    /// [`Error::PastEnd`] when `offset` is past the end of the text. The end
    /// itself has a position, after the last character. With a column in
    /// characters or UTF-16, [`Error::InsideCharacter`] when `offset` is a
    /// byte that continues a character, which has no column in either.
    pub fn position(&self, offset: usize, unit: Unit) -> Result<Position, Error> {
        let length = self.text.len();
        if offset > length {
            return Err(Error::PastEnd { offset, length });
        }
        if !unit.names(self.text, offset) {
            let start = self.text.floor_char_boundary(offset);
            return Err(Error::InsideCharacter { start });
        }
        let line = self.line_of(offset);
        let start = self.start(line);
        Ok(Position {
            line,
            // The line starts at or before the offset, so the first count
            // is the larger, and a column is one past what precedes it.
            column: self
                .count_to(unit, offset)
                .saturating_sub(self.count_to(unit, start))
                .saturating_add(1),
        })
    }

    /// The offset of `position`, its column counted in `unit`.
    ///
    /// The columns of a line run from its first byte to the last byte of
    /// its line end, or to the end of the text on the last line. So
    /// [`position`](Self::position) and this undo each other.
    ///
    /// # Errors
    ///
    /// [`Error::NoLine`] when the text has no such line, and
    /// [`Error::NoColumn`] when the line has no such column, column 0
    /// included. With a column in UTF-16, [`Error::InsideCharacter`] when
    /// the column is the second half of a surrogate pair.
    pub fn offset(&self, position: Position, unit: Unit) -> Result<usize, Error> {
        let Position { line, column } = position;
        let no_line = Error::NoLine {
            line,
            lines: self.count(),
        };
        let start = *line
            .checked_sub(1)
            .and_then(|index| self.starts.get(index))
            .ok_or(no_line)?;
        let no_column = Error::NoColumn { line, column };
        // The last offset of the line: the last byte of its line end, or
        // the end of the text.
        let last = self
            .starts
            .get(line)
            .map_or(self.text.len(), |next| next.saturating_sub(1));
        let target = column
            .checked_sub(1)
            .and_then(|before| before.checked_add(self.count_to(unit, start)))
            .ok_or(no_column)?;
        // The answer is in the last step that starts with no more counted
        // than the target, or after the line's start if that is later. The
        // last count is at the end of the text, which a step of bytes may
        // not reach.
        let step = self
            .steps
            .partition_point(|counts| counts.of(unit) <= target)
            .saturating_sub(1);
        let from = start.max(step.saturating_mul(STEP).min(self.text.len()));
        self.find(unit, from, last, target).ok_or(no_column)?
    }

    /// The offset from `from` to `last` before which `target` of `unit`
    /// have started, or the error for a target inside a character. `None`
    /// when the line ends first.
    ///
    /// No more than `target` start before `from`, and less than a step of
    /// bytes lies between them.
    fn find(
        &self,
        unit: Unit,
        from: usize,
        last: usize,
        target: usize,
    ) -> Option<Result<usize, Error>> {
        let bytes = self.text.as_bytes();
        let mut counted = self.count_to(unit, from);
        let mut character = from;
        for at in from..=last {
            if unit.names(self.text, at) {
                match counted.cmp(&target) {
                    Ordering::Equal => return Some(Ok(at)),
                    Ordering::Greater => {
                        return Some(Err(Error::InsideCharacter { start: character }));
                    }
                    Ordering::Less => character = at,
                }
            }
            let weight = bytes.get(at).map_or(0, |byte| unit.weight(*byte));
            counted = counted.saturating_add(weight);
        }
        None
    }

    /// The first byte of the line `line`, which exists.
    fn start(&self, line: usize) -> usize {
        let index = line.saturating_sub(1);
        self.starts.get(index).copied().unwrap_or_default()
    }

    /// How many of `unit` start before the byte at `offset`, which is not
    /// past the end.
    fn count_to(&self, unit: Unit, offset: usize) -> usize {
        let step = offset / STEP;
        let before = self.steps.get(step).copied().unwrap_or_default();
        let rest = self.text.as_bytes().get(step.saturating_mul(STEP)..offset);
        before
            .of(unit)
            .saturating_add(counted(unit, rest.unwrap_or_default()))
    }
}

/// How many of `unit` start in `bytes`.
fn counted(unit: Unit, bytes: &[u8]) -> usize {
    bytes.iter().map(|byte| unit.weight(*byte)).sum()
}

/// Says how many lines and bytes there are and never what the text says:
/// a text may hold anything its author wrote, a credential included.
impl fmt::Debug for Lines<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Lines")
            .field("lines", &self.count())
            .field("bytes", &self.text.len())
            .field("ends", &self.ends)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests;
