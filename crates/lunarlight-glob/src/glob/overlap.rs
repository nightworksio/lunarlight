//! Whether one path matches two globs: the two walked side by side, a
//! row of pairs of places at a time.

use std::cmp::Ordering;
use std::collections::VecDeque;

use super::class::{ANY, SLASH_RANGE, without};
use super::{Glob, Token};

impl Glob {
    /// Whether a path matches both this glob and `other`, worked out by a
    /// sweep over every pair of places, one in each glob, that a path can
    /// reach in both at once.
    ///
    /// Every step leads from a pair to one no lower in either glob: a
    /// token that takes nothing to a place after it, and a character
    /// taken to the same place or the next. So the pairs are swept row by
    /// row, a row being every place in `other` beside one place in this
    /// glob, and each row from its first place to its last; every pair
    /// that leads to one is swept before it. A row is a bitset, and only
    /// the rows a step can still reach are held: the one swept, and those
    /// as far ahead as a deep segment leaps. A row that holds no pair is
    /// swept at once, so the sweep goes on to the end of this glob.
    pub(super) fn meets(&self, other: &Self) -> bool {
        let (ours, theirs) = (self.sets(), other.sets());
        let width = other.tokens.len().saturating_add(1);
        // How many rows past its own a step from one may reach.
        let reach = self
            .tokens
            .iter()
            .enumerate()
            .map(|(at, token)| match *token {
                Token::Skip(past) => past.saturating_sub(at),
                _ => 1,
            })
            .max()
            .unwrap_or(1);
        let mut rows: VecDeque<Row> = (0..=reach).map(|_| Row::new(width)).collect();
        if let Some(first) = rows.front_mut() {
            first.mark(0);
        }
        let last = (self.tokens.len(), other.tokens.len());
        for at in 0..=self.tokens.len() {
            // There are `reach + 1` rows, one of them at least, and each is
            // put back once it is swept.
            let mut row = rows.pop_front().unwrap_or_default();
            let mut from = 0;
            while let Some(on) = row.next(from) {
                from = on.saturating_add(1);
                if (at, on) == last {
                    return true;
                }
                // A token that may take nothing is passed over, by either
                // glob alone: `other`'s within this row, ahead of `on`.
                for ahead in other.empty(on) {
                    row.mark(ahead);
                }
                for below in self.empty(at) {
                    ahead_of(&mut rows, at, below, on);
                }
                // Past the last token of either glob, nothing more is taken;
                // each token has its set.
                let (Some(token), Some(their_token), Some(set), Some(their_set)) = (
                    self.tokens.get(at),
                    other.tokens.get(on),
                    ours.get(at),
                    theirs.get(on),
                ) else {
                    continue;
                };
                if meet(set, their_set) {
                    let (below, ahead) = (after(*token, at), after(*their_token, on));
                    if below == at {
                        // A run of this glob's leads within its row, to
                        // `on` itself where `other` takes a run too.
                        row.mark(ahead);
                    } else {
                        ahead_of(&mut rows, at, below, ahead);
                    }
                }
            }
            row.clear();
            rows.push_back(row);
        }
        false
    }

    /// The characters each token takes, as ranges of scalar values in
    /// order: none for a token that takes nothing.
    fn sets(&self) -> Vec<Vec<(u32, u32)>> {
        let any = || ANY.to_vec();
        let wild = || {
            if self.segments {
                without(&ANY, &[SLASH_RANGE])
            } else {
                any()
            }
        };
        self.tokens
            .iter()
            .map(|token| match *token {
                Token::Char(character) => vec![(u32::from(character), u32::from(character))],
                Token::One | Token::Star | Token::Slot(_) | Token::Word(_) => wild(),
                Token::Rest => any(),
                Token::Skip(_) => Vec::new(),
                Token::Class(at) => self
                    .classes
                    .get(at)
                    .map(|class| class.set(self.segments))
                    .unwrap_or_default(),
            })
            .collect()
    }

    /// The places a path at the place `at` reaches without taking a
    /// character: past a token that may take nothing.
    fn empty(&self, at: usize) -> impl Iterator<Item = usize> {
        let (next, leap) = match self.tokens.get(at) {
            Some(Token::Star | Token::Rest | Token::Slot(_) | Token::Word(_)) => {
                (Some(at.saturating_add(1)), None)
            }
            Some(Token::Skip(past)) => (Some(at.saturating_add(1)), Some(*past)),
            _ => (None, None),
        };
        next.into_iter().chain(leap)
    }
}

/// Whether two sets of ranges, each in order as
/// [`normal`](super::class::normal) writes them, share a value.
fn meet(one: &[(u32, u32)], other: &[(u32, u32)]) -> bool {
    let (mut at, mut on) = (0, 0);
    while let (Some(&(low, high)), Some(&(other_low, other_high))) = (one.get(at), other.get(on)) {
        if low <= other_high && other_low <= high {
            return true;
        }
        // The range that ends first meets no later range of the other. Two
        // that end alike met above.
        match high.cmp(&other_high) {
            Ordering::Less => at = at.saturating_add(1),
            Ordering::Equal | Ordering::Greater => on = on.saturating_add(1),
        }
    }
    false
}

/// The bits of a word of a row.
const WORD: usize = 64;

/// One row of the sweep of [`Glob::meets`]: a bit for each place of the
/// other glob, set where the pair is reached, and the first and the last
/// place set, so that a sweep and a clearing read no more of the row than
/// holds a pair. Two globs that walk side by side reach a few places of
/// each row, and a row is as long as a glob.
#[derive(Default)]
struct Row {
    bits: Vec<u64>,
    marked: Option<(usize, usize)>,
}

impl Row {
    /// A row of `width` places, none reached.
    fn new(width: usize) -> Self {
        Self {
            bits: vec![0; width.div_ceil(WORD)],
            marked: None,
        }
    }

    /// Marks the place `on` as reached.
    fn mark(&mut self, on: usize) {
        if let Some(word) = self.bits.get_mut(on / WORD) {
            *word |= 1_u64.rotate_left(bit(on));
            self.marked = Some(match self.marked {
                Some((low, high)) => (low.min(on), high.max(on)),
                None => (on, on),
            });
        }
    }

    /// The first place at `from` or past it that is reached.
    fn next(&self, from: usize) -> Option<usize> {
        let (low, high) = self.marked?;
        let from = from.max(low);
        let first = from / WORD;
        // The words from the one `from` is in to the last that holds a
        // place, the bits of the first below `from` left out.
        let words = self.bits.get(first..=high / WORD)?;
        let below = u64::MAX.checked_shl(bit(from)).unwrap_or_default();
        words.iter().enumerate().find_map(|(at, word)| {
            let word = if at == 0 { word & below } else { *word };
            let found = usize::try_from(word.trailing_zeros()).unwrap_or_default();
            (word != 0).then(|| {
                first
                    .saturating_add(at)
                    .saturating_mul(WORD)
                    .saturating_add(found)
            })
        })
    }

    /// Unmarks every place, reading only the words that hold one.
    fn clear(&mut self) {
        if let Some((low, high)) = self.marked.take() {
            let words = self.bits.get_mut(low / WORD..=high / WORD);
            words.into_iter().flatten().for_each(|word| *word = 0);
        }
    }
}

/// The bit of its word that holds the place `on`.
fn bit(on: usize) -> u32 {
    u32::try_from(on % WORD).unwrap_or_default()
}

/// Marks the place `on` of the row `below` as reached, from the row `at`
/// whose rows ahead `rows` holds, the next first.
fn ahead_of(rows: &mut VecDeque<Row>, at: usize, below: usize, on: usize) {
    let ahead = below.saturating_sub(at).saturating_sub(1);
    if let Some(row) = rows.get_mut(ahead) {
        row.mark(on);
    }
}

/// The place a token at `at` leads to once it takes a character: itself,
/// for a token that takes any run, and the next place otherwise.
const fn after(token: Token, at: usize) -> usize {
    match token {
        Token::Star | Token::Rest | Token::Slot(_) | Token::Word(_) => at,
        Token::Char(_) | Token::One | Token::Class(_) | Token::Skip(_) => at.saturating_add(1),
    }
}

#[cfg(test)]
mod tests;
