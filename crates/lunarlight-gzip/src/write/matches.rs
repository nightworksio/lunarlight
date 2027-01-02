//! Where bytes are the same as some before them: a block's bytes as
//! literals and matches (RFC 1951, section 4).

use super::WINDOW;

/// The fewest bytes a match is of, and the most.
const LEAST: usize = 3;
const MOST_MATCH_BYTES: usize = 258;

/// How many bits a place is looked up by, and how many places before one
/// are tried. Bytes of one value are found at every place, so a stranger's
/// file would cost its length squared where every place is tried.
const HASH_BITS: u32 = 15;
const HASHES: usize = 1 << HASH_BITS;
const LOW_BITS: usize = HASHES - 1;
const MOST_TRIES: usize = 32;

/// A byte as it is, or bytes that are the same as some before them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Token {
    Literal(u8),
    /// As many bytes as `length`, from 3 to 258, that are the ones
    /// `distance` back, from 1 to 32 768.
    Match {
        length: u16,
        distance: u16,
    },
}

/// What the three bytes of `bytes` at `at` are looked up by, and nothing
/// where fewer are left.
fn hash(bytes: &[u8], at: usize) -> Option<usize> {
    let &[a, b, c] = bytes.get(at..)?.first_chunk::<LEAST>()?;
    let hash = (usize::from(a) << 10) ^ (usize::from(b) << 5) ^ usize::from(c);
    // The first byte's high bits are folded onto the low ones.
    Some((hash ^ (hash >> HASH_BITS)) & LOW_BITS)
}

/// The places of a window, each found by the three bytes at it.
///
/// They are kept from one block to the next, as the window is, so that each
/// byte is looked at once however few a block is of: a stream that flushes
/// each message it writes makes a block of a few bytes of each.
pub(super) struct Places {
    /// The last place each hash was at, as one more than it, and 0 where
    /// there was none.
    last: Vec<u32>,
    /// The place before each of the same hash, written the same way.
    before: Vec<u32>,
}

impl Places {
    pub(super) fn new() -> Self {
        Self {
            last: vec![0; HASHES],
            before: Vec::new(),
        }
    }

    /// Adds the next place of `bytes`, the one after those added before. One
    /// that fewer than three bytes are at is not added: it is the next again
    /// once more bytes are after it.
    fn add(&mut self, bytes: &[u8]) {
        let at = self.before.len();
        if let Some(last) = hash(bytes, at).and_then(|hash| self.last.get_mut(hash)) {
            // A window and a block are far below what a `u32` counts.
            let named = u32::try_from(at.saturating_add(1)).unwrap_or_default();
            self.before.push(std::mem::replace(last, named));
        }
    }

    /// Forgets the first `count` places, whose bytes the window lets go of,
    /// and counts those left from the first byte it keeps.
    pub(super) fn forget(&mut self, count: usize) {
        self.before.drain(..count);
        let count = u32::try_from(count).unwrap_or_default();
        for place in self.last.iter_mut().chain(&mut self.before) {
            *place = place.saturating_sub(count);
        }
    }

    /// The longest match for the bytes of `bytes` at `at`, the next place to
    /// be added, and the nearest of those as long.
    fn longest(&self, bytes: &[u8], at: usize) -> Option<Token> {
        let ahead = bytes.get(at..)?;
        let mut seen = self.last.get(hash(bytes, at)?).copied()?;
        // One shorter than the shortest there is, so that the first is
        // longer.
        let mut best = (LEAST.saturating_sub(1), 0);
        for _ in 0..MOST_TRIES {
            let place = usize::try_from(seen).ok()?.checked_sub(1);
            let near = place.filter(|place| at.saturating_sub(*place) <= WINDOW);
            let Some(place) = near else {
                break;
            };
            let there = bytes.get(place..).unwrap_or_default();
            // A match may run on into what it makes.
            let same = there.iter().zip(ahead).take(MOST_MATCH_BYTES);
            let length = same.take_while(|(one, other)| one == other).count();
            if length > best.0 {
                best = (length, at.saturating_sub(place));
            }
            seen = self.before.get(place).copied().unwrap_or_default();
        }
        let (length, distance) = best;
        if length < LEAST {
            return None;
        }
        Some(Token::Match {
            length: u16::try_from(length).ok()?,
            distance: u16::try_from(distance).ok()?,
        })
    }

    /// The bytes of the window `bytes` from `from` on, as literals and
    /// matches, each match the longest that is found where it starts. A
    /// match reaches back before `from`, and none reaches past the end.
    pub(super) fn tokens(&mut self, bytes: &[u8], from: usize) -> Vec<Token> {
        // The last places before `from` are added here, where the bytes
        // after them are there to be looked up by.
        for _ in self.before.len()..from {
            self.add(bytes);
        }
        let mut tokens = Vec::new();
        // The first byte no token holds yet.
        let mut next = from;
        for (at, byte) in bytes.iter().enumerate().skip(from) {
            if at == next {
                let token = self.longest(bytes, at).unwrap_or(Token::Literal(*byte));
                let length = match token {
                    Token::Literal(_) => 1,
                    Token::Match { length, .. } => usize::from(length),
                };
                next = next.saturating_add(length);
                tokens.push(token);
            }
            self.add(bytes);
        }
        tokens
    }
}

#[cfg(test)]
mod tests;
