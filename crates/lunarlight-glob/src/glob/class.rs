//! A glob's classes, `[a-z]` and `[!.]`: how one is read, what it takes,
//! and the characters it takes as ranges of scalar values, which is how
//! two globs are found to meet.

use std::str::Chars;

use super::{CLOSE, ESCAPE, SLASH};

/// A class, `[a-z]` or `[!.]`: the characters it is written with, each a
/// range, and whether it takes those or every other.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct Class {
    negated: bool,
    pub(super) ranges: Vec<(char, char)>,
}

impl Class {
    /// Whether it takes `character`: never a `/` where the glob is read
    /// over segments.
    pub(super) fn takes(&self, character: char, segments: bool) -> bool {
        let member = self
            .ranges
            .iter()
            .any(|&(low, high)| (low..=high).contains(&character));
        !(segments && character == SLASH) && member != self.negated
    }

    /// The characters it takes, as ranges of scalar values in order, none
    /// touching another: [`Class::takes`] as a set.
    pub(super) fn set(&self, segments: bool) -> Vec<(u32, u32)> {
        let members = normal(
            self.ranges
                .iter()
                .map(|&(low, high)| (u32::from(low), u32::from(high))),
        );
        let taken = if self.negated {
            without(&ANY, &members)
        } else {
            // A range written across the surrogates, `[\u{D7FF}-\u{E000}]`,
            // holds no more than the characters on either side of them: a
            // path is text, and holds no surrogate.
            without(&members, &[SURROGATES])
        };
        if segments {
            without(&taken, &[SLASH_RANGE])
        } else {
            taken
        }
    }

    /// The class `characters` hold after its `[`, up to its `]`, and the
    /// characters after it; `None` where it never closes.
    pub(super) fn read(mut characters: Chars<'_>, escapes: bool) -> Option<(Self, Chars<'_>)> {
        let mut ahead = characters.clone();
        let negated = matches!(ahead.next(), Some('!' | '^'));
        if negated {
            characters = ahead;
        }
        let mut ranges = Vec::new();
        let mut first = true;
        loop {
            let written = characters.next()?;
            if written == CLOSE && !first {
                return Some((Self { negated, ranges }, characters));
            }
            first = false;
            let low = escaped(written, &mut characters, escapes)?;
            let mut ahead = characters.clone();
            let high = match (ahead.next(), ahead.next()) {
                (Some('-'), Some(end)) if end != CLOSE => {
                    let high = escaped(end, &mut ahead, escapes)?;
                    characters = ahead;
                    high
                }
                _ => low,
            };
            ranges.push((low, high));
        }
    }
}

/// The character `written` stands for in a class: where it is an escape,
/// the one after it, which `characters` give; `None` where there is none.
fn escaped(written: char, characters: &mut Chars<'_>, escapes: bool) -> Option<char> {
    if escapes && written == ESCAPE {
        characters.next()
    } else {
        Some(written)
    }
}

/// The largest Unicode scalar value.
pub(super) const LAST: u32 = 0x0010_FFFF;
/// The code points that are no character, which no text holds: the halves
/// of a pair in UTF-16.
const SURROGATES: (u32, u32) = (0xD800, 0xDFFF);
/// Every character, as ranges of scalar values: every code point but the
/// surrogates, so that a wildcard and a negated class meet another only
/// where a path can.
pub(super) const ANY: [(u32, u32); 2] = [(0, 0xD7FF), (0xE000, LAST)];
/// A `/`, as a range of scalar values.
pub(super) const SLASH_RANGE: (u32, u32) = (SLASH as u32, SLASH as u32);

/// `ranges` in order, each joined with any it touches, and none whose end
/// is below its start: those hold nothing.
pub(super) fn normal(ranges: impl Iterator<Item = (u32, u32)>) -> Vec<(u32, u32)> {
    let mut sorted: Vec<(u32, u32)> = ranges.filter(|(low, high)| low <= high).collect();
    sorted.sort_unstable();
    let mut joined: Vec<(u32, u32)> = Vec::with_capacity(sorted.len());
    for (low, high) in sorted {
        match joined.last_mut() {
            Some(last) if low <= last.1.saturating_add(1) => last.1 = last.1.max(high),
            _ => joined.push((low, high)),
        }
    }
    joined
}

/// The values of `from` that are not in `taken`, both in order as
/// [`normal`] writes them.
pub(super) fn without(from: &[(u32, u32)], taken: &[(u32, u32)]) -> Vec<(u32, u32)> {
    let mut left = Vec::with_capacity(from.len().saturating_add(taken.len()));
    for &(low, high) in from {
        let mut start = low;
        for &(cut_low, cut_high) in taken {
            if cut_high < start || cut_low > high {
                continue;
            }
            if cut_low > start {
                left.push((start, cut_low.saturating_sub(1)));
            }
            // Once `start` is past `high`, every cut after this one begins
            // past it too, as `taken` is in order and none of its ranges
            // touches another: those cuts are passed over above.
            start = cut_high.saturating_add(1);
        }
        if start <= high {
            left.push((start, high));
        }
    }
    left
}
