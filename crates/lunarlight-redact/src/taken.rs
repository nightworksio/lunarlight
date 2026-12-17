//! Where each marker a redactor writes stands in the text it was given.
//!
//! A text is read again after what a reading removed, up to
//! [`READINGS`](crate::rules::READINGS) times, and a later reading may take a
//! marker of an earlier one into one of its own. So what a marker stands for
//! is followed back through every reading to the text as it was given.

use std::ops::Range;

/// A marker a reading writes: where it stands in what was read, the rule it
/// is counted for, and whether a rule took what it stands for, rather than
/// it being a marker that was there already and is written back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Mark {
    pub(crate) range: Range<usize>,
    pub(crate) order: usize,
    pub(crate) taken: bool,
    pub(crate) shown: Shown,
    /// The quote in what was read that the marker is written between, where
    /// it stands for a number, or a list or an object that its bracket
    /// closes, after a quoted key.
    pub(crate) quote: Option<Range<usize>>,
}

/// Which marker a mark is written as, by the known values it stands for,
/// where the redactor names them.
///
/// A name says which secret was withheld, so a marker is named only where
/// every known value it stands for has that one name. What a key or a shape
/// takes beside them changes nothing: the value is still the named one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Shown {
    /// No known value of a name is in it: the marker.
    Open,
    /// Every known value in it has the name of the named marker at this
    /// place.
    Named(usize),
    /// Known values of different names are in it, or one of none: the
    /// marker, as a name would say less than is so.
    Plain,
}

impl Shown {
    /// How a mark of `self` is written once `other` is in it as well.
    pub(crate) fn and(self, other: Self) -> Self {
        match (self, other) {
            (Self::Open, other) | (other, Self::Open) => other,
            (Self::Named(one), Self::Named(another)) if one == another => self,
            _ => Self::Plain,
        }
    }
}

/// A run of the text as it reads now, and where it came from in the text as
/// it was given: the same bytes, or a marker that stands for `given`.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Piece {
    now: Range<usize>,
    given: Range<usize>,
    taken: bool,
}

/// Where each part of a text as it reads now came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Places(Vec<Piece>);

impl Places {
    /// A text of `length` bytes that nothing has been read in yet.
    pub(crate) fn new(length: usize) -> Self {
        Self(vec![Piece {
            now: 0..length,
            given: 0..length,
            taken: false,
        }])
    }

    /// The places after a reading of the text as it reads now, `length`
    /// bytes, wrote `marks`, each a marker as many bytes long as `marker`
    /// answers for it. A mark that was a marker already is the same bytes
    /// again.
    pub(crate) fn read(&mut self, marks: &[Mark], length: usize, marker: impl Fn(&Mark) -> usize) {
        let mut pieces = Vec::with_capacity(self.0.len().saturating_add(marks.len()));
        let mut at = 0;
        // Where the next piece starts in what the reading writes: each sum is
        // at most the length of what it writes.
        let mut written = 0;
        for mark in marks {
            written = self.copied(at..mark.range.start, written, &mut pieces);
            if mark.taken {
                let end = written.saturating_add(marker(mark));
                pieces.push(Piece {
                    now: written..end,
                    given: self.start(mark.range.start)..self.end(mark.range.end),
                    taken: true,
                });
                written = end;
            } else {
                written = self.copied(mark.range.clone(), written, &mut pieces);
            }
            at = mark.range.end;
        }
        self.copied(at..length, written, &mut pieces);
        self.0 = pieces;
    }

    /// The ranges of the text as it was given that a marker in the text as
    /// it reads now stands for, in order.
    ///
    /// A marker written between quotes is read again as a marker, a wall
    /// within them, which cuts it in three pieces. Pieces that follow one
    /// another and stand for the same text are the one marker they were
    /// cut from.
    pub(crate) fn taken(self) -> Vec<Range<usize>> {
        let mut taken: Vec<Piece> = Vec::new();
        for piece in self.0.into_iter().filter(|piece| piece.taken) {
            match taken.last_mut() {
                Some(last) if last.now.end == piece.now.start && last.given == piece.given => {
                    last.now.end = piece.now.end;
                }
                _ => taken.push(piece),
            }
        }
        taken.into_iter().map(|piece| piece.given).collect()
    }

    /// Adds the pieces that `range` of the text as it reads now is copied
    /// as, from `written` on, and answers where what follows them starts.
    fn copied(&self, range: Range<usize>, written: usize, pieces: &mut Vec<Piece>) -> usize {
        let first = self.0.partition_point(|piece| piece.now.end <= range.start);
        let mut written = written;
        for piece in self.0.iter().skip(first) {
            if piece.now.start >= range.end {
                break;
            }
            let now = range.start.max(piece.now.start)..range.end.min(piece.now.end);
            let length = now.end.saturating_sub(now.start);
            if length == 0 {
                continue;
            }
            let given = if piece.taken {
                piece.given.clone()
            } else {
                let start = piece
                    .given
                    .start
                    .saturating_add(now.start.saturating_sub(piece.now.start));
                start..start.saturating_add(length)
            };
            let end = written.saturating_add(length);
            pieces.push(Piece {
                now: written..end,
                given,
                taken: piece.taken,
            });
            written = end;
        }
        written
    }

    /// Where in the text as it was given what starts at `at` now starts.
    fn start(&self, at: usize) -> usize {
        let piece = self
            .0
            .get(self.0.partition_point(|piece| piece.now.end <= at));
        piece.map_or(at, |piece| {
            if piece.taken {
                piece.given.start
            } else {
                let past = at.saturating_sub(piece.now.start);
                piece.given.start.saturating_add(past)
            }
        })
    }

    /// Where in the text as it was given what ends at `at` now ends.
    fn end(&self, at: usize) -> usize {
        let piece = self
            .0
            .get(self.0.partition_point(|piece| piece.now.end < at));
        piece.map_or(at, |piece| {
            if piece.taken {
                piece.given.end
            } else {
                let past = at.saturating_sub(piece.now.start);
                piece.given.start.saturating_add(past)
            }
        })
    }
}

#[cfg(test)]
mod tests;
