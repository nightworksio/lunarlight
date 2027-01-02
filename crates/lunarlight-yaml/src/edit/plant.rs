//! A mapping or a sequence written over a scalar, as a block.
//!
//! A block is lines of its own, and a scalar stands beside its key or its
//! `-`, so the two do not take the same place. A scalar on a line of its own
//! gives the block its column. So does an item, whose block starts right
//! after its `-`, unless a comment stands beside it. Anywhere else the block
//! starts on the next line, and what stood beside the scalar, a comment, is
//! left where it is, beside the key or the `-`.

use std::ops::Range;

use super::block::{Header, Mark};
use super::layout::{ITEM, Layout};
use super::places::{column, dash, line_end, line_start, line_stop};
use super::tree::Piece;
use super::{Around, Target};
use crate::Options;
use crate::read::own;

/// `text` with the bytes `range` of the scalar `target`, or the place where
/// one written as nothing would be, as `pieces`, a mapping or a sequence
/// that holds something.
pub(super) fn planted(
    text: &str,
    target: &Target,
    range: &Range<usize>,
    pieces: &[Piece<'_>],
    layout: Layout,
    options: &Options,
) -> String {
    let before = text.get(..range.start).unwrap_or_default();
    // What stands beside the scalar on its line, which stays, and where the
    // text goes on: a block's comment is after its mark, before its lines.
    let header = Mark::of(target.style)
        .and_then(|mark| Header::read(text, own(text, target.start), mark))
        .map(|header| header.end);
    let from = header.unwrap_or(range.end);
    let stop = line_stop(text, from);
    let beside = text
        .get(from..stop)
        .unwrap_or_default()
        .trim_end_matches([' ', '\t']);
    let after = text.get(stop.max(range.end)..).unwrap_or_default();
    let end = line_end(text);
    let quoting = options.quoting;
    let room = options.limits.most_bytes();
    let item = target.around == Around::Sequence;
    let on_line = text
        .get(line_start(text, range.start)..range.start)
        .unwrap_or_default();
    let alone = on_line
        .trim_start_matches('\u{feff}')
        .trim_start_matches(' ')
        .is_empty();
    if alone || (item && beside.is_empty()) {
        let gap = if alone || before.ends_with(' ') {
            ""
        } else {
            " "
        };
        let column = column(text, range.start).saturating_add(gap.len());
        let lines = layout.block(pieces, column, room, end, quoting);
        return format!("{before}{gap}{lines}{beside}{after}");
    }
    let mapping = matches!(pieces, [Piece::Open { mapping: true, .. }, ..]);
    let column = if item {
        dash(text, range.start)
            .unwrap_or_default()
            .saturating_add(ITEM)
    } else {
        // The document's own value has nothing around it, and stands beside
        // its `---` alone.
        target.holder.map_or(0, |keys| {
            keys.saturating_add(if mapping { layout.step } else { layout.dash })
        })
    };
    let before = before.trim_end_matches([' ', '\t']);
    let margin = " ".repeat(column);
    let lines = layout.block(pieces, column, room, end, quoting);
    format!("{before}{beside}{end}{margin}{lines}{after}")
}

#[cfg(test)]
mod tests;
