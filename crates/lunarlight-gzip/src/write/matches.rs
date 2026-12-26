//! Where bytes are the same as some before them: a block's bytes as
//! literals and matches (RFC 1951, section 4).

use super::WINDOW;

/// The fewest bytes a match is of, and the most.
const LEAST: usize = 3;
const MOST: usize = 258;

/// How many bits a place is looked up by, and how many places before one
/// are tried. Bytes of one value are found at every place, so a stranger's
/// file would cost its length squared where every place is tried.
const HASH_BITS: u32 = 15;
const HASHES: usize = 1 << HASH_BITS;
const LOW_BITS: usize = HASHES - 1;
const TRIES: usize = 32;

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

/// The places before one, each found by the three bytes at it.
struct Places<'b> {
    bytes: &'b [u8],
    /// The last place each hash was at, as one more than it, and 0 where
    /// there was none.
    last: Vec<u32>,
    /// The place before each of the same hash, written the same way.
    before: Vec<u32>,
}

impl<'b> Places<'b> {
    fn new(bytes: &'b [u8]) -> Self {
        Self {
            bytes,
            last: vec![0; HASHES],
            before: Vec::with_capacity(bytes.len()),
        }
    }

    /// What the three bytes at `at` are looked up by, and nothing where
    /// fewer are left.
    fn hash(&self, at: usize) -> Option<usize> {
        let &[a, b, c] = self.bytes.get(at..)?.first_chunk::<LEAST>()?;
        let hash = (usize::from(a) << 10) ^ (usize::from(b) << 5) ^ usize::from(c);
        // The first byte's high bits are folded onto the low ones.
        Some((hash ^ (hash >> HASH_BITS)) & LOW_BITS)
    }

    /// Adds the next place, the one after those added before.
    fn add(&mut self) {
        let at = self.before.len();
        let before = self.hash(at).and_then(|hash| self.last.get_mut(hash));
        // A window and a block are 64 KiB, which a `u32` counts.
        let named = u32::try_from(at.saturating_add(1)).unwrap_or_default();
        let before = before.map(|last| std::mem::replace(last, named));
        self.before.push(before.unwrap_or_default());
    }

    /// The longest match for the bytes at `at`, the next place to be added,
    /// and the nearest of those as long.
    fn longest(&self, at: usize) -> Option<Token> {
        let ahead = self.bytes.get(at..)?;
        let mut seen = self.last.get(self.hash(at)?).copied()?;
        // One shorter than the shortest there is, so that the first is
        // longer.
        let mut best = (LEAST.saturating_sub(1), 0);
        for _ in 0..TRIES {
            let place = usize::try_from(seen).ok()?.checked_sub(1);
            let near = place.filter(|place| at.saturating_sub(*place) <= WINDOW);
            let Some(place) = near else {
                break;
            };
            let there = self.bytes.get(place..).unwrap_or_default();
            // A match may run on into what it makes.
            let same = there.iter().zip(ahead).take(MOST);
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
}

/// The bytes of `bytes` from `from` on, as literals and matches, each match
/// the longest that is found where it starts. A match reaches back before
/// `from`, and none reaches past the end.
pub(super) fn tokens(bytes: &[u8], from: usize) -> Vec<Token> {
    let mut places = Places::new(bytes);
    let mut tokens = Vec::new();
    // The first byte no token holds yet.
    let mut next = from;
    for (at, byte) in bytes.iter().enumerate() {
        if at == next {
            let token = places.longest(at).unwrap_or(Token::Literal(*byte));
            let length = match token {
                Token::Literal(_) => 1,
                Token::Match { length, .. } => usize::from(length),
            };
            next = next.saturating_add(length);
            tokens.push(token);
        }
        places.add();
    }
    tokens
}

#[cfg(test)]
mod tests;
