//! One block of deflate written: stored, by the code every reader knows, or
//! by a code of its own, whichever is the fewest bits.

use super::code::{Written, lengths};
use super::matches::{Places, Token};
use super::put::Put;
use crate::huffman::MOST_BITS;
use crate::inflate::{
    DISTANCES, END, FIRST_LENGTH, LENGTHS, MOST_DISTANCES, MOST_LITERALS, ORDER, fixed_distances,
    fixed_literals,
};

/// The types of a block, as its header says them.
const STORED: u16 = 0;
const FIXED: u16 = 1;
const OWN: u16 = 2;

/// The longest code the lengths of a block's codes are written in.
const MOST_ORDER_BITS: usize = 7;

/// The most bits a stored block is beside its bytes: its header, what fills
/// the byte it ends in, and its length twice.
const MOST_STORED_BITS: usize = 3 + 7 + 32;

/// A symbol, and the bits that follow it: their value and how many.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Step {
    symbol: usize,
    extra: u16,
    bits: u8,
}

impl Step {
    /// `symbol`, with no bits after it.
    const fn alone(symbol: usize) -> Self {
        Self {
            symbol,
            extra: 0,
            bits: 0,
        }
    }
}

/// `value` as the last symbol of `table` that starts at or below it, and
/// how far above it is.
fn step(table: &[(u16, u8)], value: u16) -> Step {
    let found = table.iter().rposition(|(base, _)| *base <= value);
    let symbol = found.unwrap_or_default();
    let (base, bits) = table.get(symbol).copied().unwrap_or_default();
    Step {
        symbol,
        extra: value.saturating_sub(base),
        bits,
    }
}

/// The code lengths `lengths`, literals and then distances, as a block
/// writes them: a length, a repeat of the one before (16), and a run of
/// nothing, short (17) or long (18) (RFC 1951, section 3.2.7).
fn runs(lengths: &[u8]) -> Vec<Step> {
    let alone = |length: &u8| Step::alone(usize::from(*length));
    // How many times a run is, above the fewest its symbol says. No run
    // cut below is longer than 138.
    let again = |symbol, run: &[u8], least: usize, bits| Step {
        symbol,
        extra: u16::try_from(run.len().saturating_sub(least)).unwrap_or_default(),
        bits,
    };
    let mut steps = Vec::new();
    for run in lengths.chunk_by(|one, other| one == other) {
        // A run of nothing is said whole; any other says its length first.
        let (first, longest) = match run {
            [0, ..] => (0, 138),
            _ => (1, 6),
        };
        let (first, rest) = run.split_at(first);
        steps.extend(first.iter().map(alone));
        for part in rest.chunks(longest) {
            match (part, part.len()) {
                (_, ..=2) => steps.extend(part.iter().map(alone)),
                ([0, ..], 3..=10) => steps.push(again(17, part, 3, 3)),
                ([0, ..], _) => steps.push(again(18, part, 11, 7)),
                _ => steps.push(again(16, part, 3, 2)),
            }
        }
    }
    steps
}

/// How many of `lengths` are written, at least `least`: those after the
/// last that is not 0 are left out.
fn written(lengths: &[u8], least: usize) -> usize {
    let end = lengths.iter().rposition(|length| *length != 0);
    end.map_or(0, |end| end.saturating_add(1)).max(least)
}

/// Counts one more of `symbol`.
fn count(counts: &mut [u32], symbol: usize) {
    if let Some(counted) = counts.get_mut(symbol) {
        *counted = counted.saturating_add(1);
    }
}

/// How many bits symbols that occur as `counts` says are in the code of
/// `lengths`.
fn bits(counts: &[u32], lengths: &[u8]) -> usize {
    let each = counts.iter().zip(lengths);
    each.map(|(count, length)| {
        let count = usize::try_from(*count).unwrap_or(usize::MAX);
        count.saturating_mul(usize::from(*length))
    })
    .sum()
}

/// A block's own code as its header writes it.
struct Header {
    /// How many literals' lengths, how many distances' and how many of the
    /// lengths of the code they are written in, each less the fewest there
    /// are.
    counts: [(u16, u8); 3],
    /// The lengths of the code the lengths are written in, in deflate's
    /// order.
    order: Vec<u8>,
    steps: Vec<Step>,
    code: Written,
    /// How many bits all of it is.
    bits: usize,
}

impl Header {
    fn new(literals: &[u8], distances: &[u8]) -> Self {
        let first = usize::from(FIRST_LENGTH);
        let literals = literals.get(..written(literals, first)).unwrap_or_default();
        let distances = distances.get(..written(distances, 1)).unwrap_or_default();
        let steps = runs(&[literals, distances].concat());
        let mut counts = [0; ORDER.len()];
        for step in &steps {
            count(&mut counts, step.symbol);
        }
        let own = lengths(&counts, MOST_ORDER_BITS);
        let order: Vec<u8> = ORDER
            .iter()
            .map(|symbol| own.get(*symbol).copied().unwrap_or_default())
            .collect();
        let order = order.get(..written(&order, 4)).unwrap_or_default();
        let less = |there: usize, least: usize| {
            u16::try_from(there.saturating_sub(least)).unwrap_or_default()
        };
        let extra: usize = steps.iter().map(|step| usize::from(step.bits)).sum();
        Self {
            counts: [
                (less(literals.len(), first), 5),
                (less(distances.len(), 1), 5),
                (less(order.len(), 4), 4),
            ],
            order: order.to_vec(),
            code: Written::new(&own),
            bits: order
                .len()
                .saturating_mul(3)
                .saturating_add(14)
                .saturating_add(bits(&counts, &own))
                .saturating_add(extra),
            steps,
        }
    }

    fn put(&self, put: &mut Put) {
        for (count, bits) in self.counts {
            put.bits(count, bits);
        }
        for length in &self.order {
            put.bits(u16::from(*length), 3);
        }
        for step in &self.steps {
            symbol(put, &self.code, *step);
        }
    }
}

/// Writes `step`'s symbol in `code`, and the bits after it.
fn symbol(put: &mut Put, code: &Written, step: Step) {
    let (bits, count) = code.of(step.symbol);
    put.bits(bits, count);
    put.bits(step.extra, step.bits);
}

/// Writes the header of a block of `kind`, the `last` one or not.
fn header(put: &mut Put, kind: u16, last: bool) {
    put.bits(u16::from(last), 1);
    put.bits(kind, 2);
}

/// Writes `bytes`, at most 65 535 of them, as a stored block.
pub(super) fn stored(put: &mut Put, bytes: &[u8], last: bool) {
    header(put, STORED, last);
    put.align();
    let length = u16::try_from(bytes.len()).unwrap_or_default();
    put.bytes(&length.to_le_bytes());
    put.bytes(&(!length).to_le_bytes());
    put.bytes(bytes);
}

/// Writes the bytes of `window` from `from` on as one block, the `last` one
/// or not, whose matches reach back into those before, found by `places`,
/// which are the window's.
///
/// Where two ways to write it are as many bits, the plainer is taken: a
/// stored block, then the code every reader knows.
pub(super) fn write(put: &mut Put, places: &mut Places, window: &[u8], from: usize, last: bool) {
    let steps: Vec<(Step, Option<Step>)> = places
        .tokens(window, from)
        .into_iter()
        .map(|token| match token {
            Token::Literal(byte) => (Step::alone(usize::from(byte)), None),
            Token::Match { length, distance } => {
                let length = step(&LENGTHS, length);
                let symbol = length.symbol.saturating_add(usize::from(FIRST_LENGTH));
                (Step { symbol, ..length }, Some(step(&DISTANCES, distance)))
            }
        })
        .chain([(Step::alone(usize::from(END)), None)])
        .collect();

    let mut literals = [0; MOST_LITERALS];
    let mut distances = [0; MOST_DISTANCES];
    // The bits that follow the symbols, which no code changes.
    let mut extra: usize = 0;
    for (literal, distance) in &steps {
        count(&mut literals, literal.symbol);
        extra = extra.saturating_add(usize::from(literal.bits));
        if let Some(distance) = distance {
            count(&mut distances, distance.symbol);
            extra = extra.saturating_add(usize::from(distance.bits));
        }
    }
    let cost = |by: &[u8], back: &[u8]| {
        bits(&literals, by)
            .saturating_add(bits(&distances, back))
            .saturating_add(extra)
            .saturating_add(3)
    };

    let known = (fixed_literals(), fixed_distances());
    let own = (
        lengths(&literals, MOST_BITS),
        lengths(&distances, MOST_BITS),
    );
    let own_header = Header::new(&own.0, &own.1);
    let by_known = cost(&known.0, &known.1);
    let by_own = cost(&own.0, &own.1).saturating_add(own_header.bits);

    let bytes = window.get(from..).unwrap_or_default();
    let as_is = bytes
        .len()
        .saturating_mul(8)
        .saturating_add(MOST_STORED_BITS);
    if as_is <= by_known.min(by_own) {
        stored(put, bytes, last);
        return;
    }
    let (literals, distances) = if by_known <= by_own {
        header(put, FIXED, last);
        known
    } else {
        header(put, OWN, last);
        own_header.put(put);
        own
    };
    let (literals, distances) = (Written::new(&literals), Written::new(&distances));
    for (literal, distance) in steps {
        symbol(put, &literals, literal);
        if let Some(distance) = distance {
            symbol(put, &distances, distance);
        }
    }
}

#[cfg(test)]
mod tests;
