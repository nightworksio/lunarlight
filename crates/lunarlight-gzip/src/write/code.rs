//! The prefix codes a block is packed by: how long each symbol's code is
//! made, and the bits it is written as.

use crate::huffman::MOST_BITS;

/// How long the code of each symbol is, in bits, that packs symbols which
/// occur as often as `counts` says into the fewest bits, with no code
/// longer than `most`: 0 for a symbol that does not occur.
///
/// It is the package-merge of Larmore and Hirschberg, "A fast algorithm for
/// optimal length-limited Huffman codes" (1990). Of a symbol alone the code
/// is one bit, as deflate writes one. Of symbols as frequent as each other
/// the later ones are the shorter, so that every implementation gives the
/// same code.
pub(super) fn lengths(counts: &[u32], most: usize) -> Vec<u8> {
    let mut symbols: Vec<(u32, usize)> = counts
        .iter()
        .copied()
        .zip(0..)
        .filter(|(count, _)| *count > 0)
        .collect();
    symbols.sort_unstable();
    let mut lengths = vec![0_u8; counts.len()];
    if let [(_, symbol)] = symbols.as_slice() {
        if let Some(length) = lengths.get_mut(*symbol) {
            *length = 1;
        }
        return lengths;
    }
    // A row for each bit a code may have. The first holds every symbol by
    // its count, and each after it those again among the packages, the
    // pairs of the row before by what the two weigh together. A package
    // sorts after a symbol that weighs the same.
    let alone: Vec<(u32, bool)> = symbols.iter().map(|(count, _)| (*count, false)).collect();
    let mut rows = vec![alone.clone()];
    for _ in 1..most {
        let packages = rows
            .last()
            .into_iter()
            .flat_map(|row| row.as_chunks::<2>().0)
            .map(|pair| (pair.iter().map(|(weight, _)| *weight).sum::<u32>(), true));
        let mut row: Vec<(u32, bool)> = alone.iter().copied().chain(packages).collect();
        row.sort_unstable();
        rows.push(row);
    }
    // The lightest of the last row, two for each symbol but one, are taken
    // apart row by row: a symbol's code is as long as the times it is met.
    let mut taken = symbols.len().saturating_sub(1).saturating_mul(2);
    for row in rows.iter().rev() {
        let packages = row.iter().take(taken).filter(|(_, package)| *package);
        let packages = packages.count();
        for (_, symbol) in symbols.iter().take(taken.saturating_sub(packages)) {
            if let Some(length) = lengths.get_mut(*symbol) {
                *length = length.saturating_add(1);
            }
        }
        taken = packages.saturating_mul(2);
    }
    lengths
}

/// A code as it is written: of each symbol its bits, the first the lowest,
/// and how many there are.
pub(super) struct Written(Vec<(u16, u8)>);

impl Written {
    /// The code in which each symbol's is as long as `lengths` says, the
    /// codes of one length counting up in the order of their symbols (RFC
    /// 1951, section 3.2.2).
    pub(super) fn new(lengths: &[u8]) -> Self {
        let mut codes = vec![(0, 0); lengths.len()];
        let mut code: u16 = 0;
        for (length, _) in (1_u8..).zip(0..MOST_BITS) {
            code <<= 1;
            for (written, _) in codes
                .iter_mut()
                .zip(lengths)
                .filter(|(_, symbol)| **symbol == length)
            {
                // A code is written from its highest bit, and every other
                // number from its lowest: turned around, it is a number.
                let bits = code.reverse_bits() >> 16_u8.saturating_sub(length);
                *written = (bits, length);
                code = code.wrapping_add(1);
            }
        }
        Self(codes)
    }

    /// The bits `symbol` is written as, and how many.
    pub(super) fn of(&self, symbol: usize) -> (u16, u8) {
        self.0.get(symbol).copied().unwrap_or_default()
    }
}

#[cfg(test)]
mod tests;
