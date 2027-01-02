//! How a text lays its collections out, and a value written the same way.

use super::events::Read;
use super::items::marked;
use super::places::{column, opens_flow};
use super::tree::Piece;
use super::{STEP, spell};
use crate::Quoting;
use saphyr_parser::Event;

/// How far past the `-` of an item what the item says starts: a mapping's
/// keys, or the `-` of a sequence's first item.
pub(super) const ITEM: usize = 2;

/// How far a text indents what its block mappings hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Layout {
    /// A block mapping within another, past the keys of the one around it.
    pub(super) step: usize,
    /// The `-` of a block sequence's items, past the key it is the value
    /// of: none for a text that writes them at the key's own column.
    pub(super) dash: usize,
}

/// A block collection that is open while a value is written.
#[derive(Clone, Copy)]
struct Level {
    mapping: bool,
    /// Where its keys or its items' `-` are.
    column: usize,
}

impl Layout {
    /// How `text`, which reads as `events`, lays out the first block mapping
    /// within another and the first block sequence under a key. A text that
    /// has none indents a mapping by two spaces, and a sequence as it does a
    /// mapping.
    pub(super) fn of(text: &str, events: &[Read<'_>]) -> Self {
        let (mut step, mut dash) = (None, None);
        // Each open collection: whether it is in brackets, and the column
        // of its keys where it is a block mapping.
        let mut open: Vec<(bool, Option<usize>)> = Vec::new();
        let mut before = 0;
        for read in events {
            match &read.event {
                Event::MappingStart(..) | Event::SequenceStart(..) => {
                    let (inside, around) = open.last().copied().unwrap_or_default();
                    let flow = inside || opens_flow(text, read.start, read.end);
                    let mapping = matches!(read.event, Event::MappingStart(..));
                    let keys = (mapping && !flow).then(|| column(text, read.end));
                    if let Some(around) = around {
                        if let Some(keys) = keys {
                            step = step.or_else(|| keys.checked_sub(around));
                        } else if !flow && dash.is_none() {
                            dash = dashed(text, before).and_then(|at| at.checked_sub(around));
                        }
                    }
                    open.push((flow, keys));
                }
                Event::MappingEnd | Event::SequenceEnd => {
                    open.pop();
                }
                _ => {}
            }
            before = read.last;
        }
        let step = step.unwrap_or(STEP);
        Self {
            step,
            dash: dash.unwrap_or(step),
        }
    }

    /// `pieces`, one whole value, as they are written on lines of their own
    /// from `column` on, or in brackets where there is none: what follows
    /// the margin of the first line, up to the end of the last, which has no
    /// line end.
    pub(super) fn written(
        self,
        pieces: &[Piece<'_>],
        column: Option<usize>,
        room: usize,
        end: &str,
        quoting: Quoting,
    ) -> String {
        match (pieces, column) {
            ([Piece::Scalar(value)], _) => spell::scalar(*value, None, column.is_none(), quoting),
            ([Piece::Open { empty: false, .. }, ..], Some(column)) => {
                self.block(pieces, column, room, end, quoting)
            }
            _ => flow(pieces, quoting),
        }
    }

    /// `pieces`, a mapping or a sequence that holds something, as a block
    /// whose keys or `-` are at `column`, its lines parted by `end`.
    ///
    /// A line is indented by as much as the text indents, so what is written
    /// can be far more than what it says: it stops once it is longer than
    /// `room`, the most the text may hold. The whole
    /// is refused for its bytes once it is read back, at the same byte, as
    /// what comes before that byte is written all the same.
    pub(super) fn block(
        self,
        pieces: &[Piece<'_>],
        column: usize,
        room: usize,
        end: &str,
        quoting: Quoting,
    ) -> String {
        let mut written = String::new();
        let mut open: Vec<Level> = Vec::new();
        // Whether the next key or `-` stands where what is written ends: the
        // first, and the first of a collection that is an item itself.
        let mut beside = true;
        for piece in pieces {
            if written.len() > room {
                break;
            }
            let level = open.last().copied();
            let item = level.is_some_and(|level| !level.mapping);
            let entry = match piece {
                Piece::Key(_) => true,
                Piece::Close { .. } => false,
                Piece::Open { .. } | Piece::Scalar(_) => item,
            };
            if let Some(level) = level
                && entry
            {
                if !beside {
                    written.push_str(end);
                    written.push_str(&" ".repeat(level.column));
                }
                beside = false;
                if item {
                    written.push('-');
                }
            }
            match *piece {
                Piece::Key(name) => {
                    written.push_str(&spell::key(name, false, quoting));
                    written.push(':');
                }
                Piece::Scalar(value) => {
                    written.push(' ');
                    written.push_str(&spell::scalar(value, None, false, quoting));
                }
                Piece::Open { mapping, empty } => {
                    if empty {
                        written.push_str(if mapping { " {}" } else { " []" });
                    } else if item {
                        written.push(' ');
                        beside = true;
                    }
                    open.push(Level {
                        mapping,
                        column: level.map_or(column, |around| self.within(around, mapping)),
                    });
                }
                Piece::Close { .. } => {
                    open.pop();
                }
            }
        }
        written
    }

    /// Where the keys, or the items' `-`, of a collection that `around` holds
    /// are, a `mapping` or a sequence.
    const fn within(self, around: Level, mapping: bool) -> usize {
        let past = match (around.mapping, mapping) {
            (false, _) => ITEM,
            (true, true) => self.step,
            (true, false) => self.dash,
        };
        around.column.saturating_add(past)
    }
}

/// The column of the `-` that follows the `:` of the key that ends at
/// `key`, where no anchor stands between them.
fn dashed(text: &str, key: usize) -> Option<usize> {
    let colon = marked(text, key, ':')?;
    let dash = marked(text, colon.saturating_add(1), '-')?;
    Some(column(text, dash))
}

/// `pieces`, one whole value, on one line, its collections in brackets and
/// braces, as it is written inside some or where it holds nothing.
pub(super) fn flow(pieces: &[Piece<'_>], quoting: Quoting) -> String {
    let mut written = String::new();
    let mut open: Vec<bool> = Vec::new();
    // Whether the next entry is the first of what holds it.
    let mut first = true;
    for piece in pieces {
        let entry = match piece {
            Piece::Key(_) => true,
            Piece::Close { .. } => false,
            Piece::Open { .. } | Piece::Scalar(_) => open.last() == Some(&false),
        };
        if entry {
            if !first {
                written.push_str(", ");
            }
            first = false;
        }
        match *piece {
            Piece::Key(name) => {
                written.push_str(&spell::key(name, true, quoting));
                written.push_str(": ");
            }
            Piece::Scalar(value) => {
                written.push_str(&spell::scalar(value, None, true, quoting));
            }
            Piece::Open { mapping, .. } => {
                written.push(if mapping { '{' } else { '[' });
                open.push(mapping);
                first = true;
            }
            Piece::Close { mapping } => {
                written.push(if mapping { '}' } else { ']' });
                open.pop();
                first = false;
            }
        }
    }
    written
}

#[cfg(test)]
mod tests;
