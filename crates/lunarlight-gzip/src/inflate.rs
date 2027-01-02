//! Deflate read: the blocks of RFC 1951, each stored as it is, packed by
//! the code every reader knows, or by a code of its own.

use crate::Kind;
use crate::bits::{Bits, Source};
use crate::huffman::Code;
use crate::table::{DISTANCE_BITS, LITERAL_BITS, ORDER_BITS, Table};

/// The symbol that ends a block.
pub(crate) const END: u16 = 256;

/// The first symbol that is a match's length.
pub(crate) const FIRST_LENGTH: u16 = 257;

/// The length each symbol from [`FIRST_LENGTH`] starts at, and how many
/// bits after the symbol are added to it.
pub(crate) const LENGTHS: [(u16, u8); 29] = [
    (3, 0),
    (4, 0),
    (5, 0),
    (6, 0),
    (7, 0),
    (8, 0),
    (9, 0),
    (10, 0),
    (11, 1),
    (13, 1),
    (15, 1),
    (17, 1),
    (19, 2),
    (23, 2),
    (27, 2),
    (31, 2),
    (35, 3),
    (43, 3),
    (51, 3),
    (59, 3),
    (67, 4),
    (83, 4),
    (99, 4),
    (115, 4),
    (131, 5),
    (163, 5),
    (195, 5),
    (227, 5),
    (258, 0),
];

/// The distance each distance symbol starts at, and how many bits after
/// the symbol are added to it.
pub(crate) const DISTANCES: [(u16, u8); 30] = [
    (1, 0),
    (2, 0),
    (3, 0),
    (4, 0),
    (5, 1),
    (7, 1),
    (9, 2),
    (13, 2),
    (17, 3),
    (25, 3),
    (33, 4),
    (49, 4),
    (65, 5),
    (97, 5),
    (129, 6),
    (193, 6),
    (257, 7),
    (385, 7),
    (513, 8),
    (769, 8),
    (1025, 9),
    (1537, 9),
    (2049, 10),
    (3073, 10),
    (4097, 11),
    (6145, 11),
    (8193, 12),
    (12289, 12),
    (16385, 13),
    (24577, 13),
];

/// The order the lengths of the code that code lengths are written in
/// come in: the ones most often used first, so that the rest are left out.
pub(crate) const ORDER: [usize; 19] = [
    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
];

/// The most symbols a block's own code has for literals and lengths, and
/// for distances.
pub(crate) const MOST_LITERALS: usize = 286;
pub(crate) const MOST_DISTANCES: usize = 30;

/// What is read out, and how much of it there may be.
pub(crate) struct Out {
    /// The bytes read out and kept: those a match may reach back to, and
    /// after them those not yet handed on.
    pub(crate) bytes: Vec<u8>,
    /// How many bytes were read out before the first that is kept.
    pub(crate) gone: usize,
    /// Where this member's bytes start among those kept: no match reaches
    /// before it.
    pub(crate) start: usize,
    /// The most bytes there may be, those gone with them.
    pub(crate) most: usize,
    /// What one more is refused as.
    pub(crate) refusal: Kind,
    /// How many blocks read so far held nothing, and the most that may.
    pub(crate) empty: usize,
    pub(crate) most_empty: usize,
}

impl Out {
    /// How many bytes were read out, those gone and those kept.
    pub(crate) const fn made(&self) -> usize {
        self.gone.saturating_add(self.bytes.len())
    }

    /// Holds `more` bytes to what there may be, before they are made.
    fn room(&self, more: usize) -> Result<(), Kind> {
        if self.made().saturating_add(more) > self.most {
            return Err(self.refusal);
        }
        Ok(())
    }

    /// Reads out `length` bytes again from `distance` back: a byte at a
    /// time, or in `runs`, which makes the same bytes in fewer steps.
    ///
    /// A match may reach into what it is making. A byte at a time, each
    /// byte is there when it is read again. A run is all that is made
    /// from where the match starts, so it is twice as long each time.
    fn again(&mut self, length: usize, distance: usize, runs: bool) -> Result<(), Kind> {
        let made = self.bytes.len().saturating_sub(self.start);
        // No distance is 0, so every step below makes a byte at least.
        if !(1..=made).contains(&distance) {
            return Err(Kind::Distance);
        }
        self.room(length)?;
        let from = self.bytes.len().saturating_sub(distance);
        let end = self.bytes.len().saturating_add(length);
        // A pass makes a byte at least, so a match takes no more of them
        // than it is long, and a run that is nothing left to make ends it.
        for _ in 0..length {
            let made = self.bytes.len();
            let (start, run) = if runs {
                (
                    from,
                    end.saturating_sub(made).min(made.saturating_sub(from)),
                )
            } else {
                (made.saturating_sub(distance), 1)
            };
            if run == 0 {
                break;
            }
            self.bytes
                .extend_from_within(start..start.saturating_add(run));
        }
        Ok(())
    }
}

/// A stored block: its length, the same with every bit turned, and that
/// many bytes as they are.
pub(crate) fn stored(bits: &mut Bits<'_>, out: &mut Out) -> Result<(), Kind> {
    bits.align();
    let length = bits.short()?;
    if bits.short()? != !length {
        return Err(Kind::StoredLength);
    }
    let length = usize::from(length);
    out.room(length)?;
    out.bytes.extend_from_slice(bits.bytes(length)?);
    Ok(())
}

/// The next symbol of a block packed by `literals` and `distances`, and
/// what it makes: a byte, a match, or the end of the block, which is
/// answered `true`.
///
/// Every bit of a symbol is read before a byte of it is made, so one the
/// input ends in the middle of makes nothing, and is read again whole once
/// the rest of it has come.
pub(crate) fn symbol<'i, S: Source<'i>>(
    source: &mut S,
    out: &mut Out,
    literals: &Table,
    distances: &Table,
) -> Result<bool, Kind> {
    let symbol = source.symbol(literals)?;
    if symbol == END {
        return Ok(true);
    }
    if let Ok(byte) = u8::try_from(symbol) {
        out.room(1)?;
        out.bytes.push(byte);
        return Ok(false);
    }
    let (base, extra) = LENGTHS
        .get(usize::from(symbol.saturating_sub(FIRST_LENGTH)))
        .ok_or(Kind::Symbol)?;
    let length = usize::from(*base).saturating_add(usize::from(source.number(*extra)?));
    let (base, extra) = DISTANCES
        .get(usize::from(source.symbol(distances)?))
        .ok_or(Kind::Symbol)?;
    let distance = usize::from(*base).saturating_add(usize::from(source.number(*extra)?));
    out.again(length, distance, S::RUNS)?;
    Ok(false)
}

/// How long each code every reader knows is, of the literals and the
/// lengths: 288 of them, the last two no symbol's a block holds.
pub(crate) fn fixed_literals() -> Vec<u8> {
    (0..288)
        .map(|symbol| match symbol {
            0..=143 | 280..=287 => 8,
            144..=255 => 9,
            _ => 7,
        })
        .collect()
}

/// How long each code every reader knows is, of the distances: thirty-two
/// of five bits, the last two of them no distance's.
pub(crate) fn fixed_distances() -> Vec<u8> {
    vec![5; 32]
}

/// The codes every reader knows, which a block of type 1 is packed by:
/// made once for all that is read, since a block of that type may hold
/// nothing and there may be as many as there are bytes.
pub(crate) fn fixed() -> (Table, Table) {
    (
        Table::new(Code::of(&fixed_literals()), LITERAL_BITS),
        Table::new(Code::of(&fixed_distances()), DISTANCE_BITS),
    )
}

/// The codes a block of type 2 says it is packed by: how many lengths of
/// each kind, the code those lengths are written in, and the lengths.
pub(crate) fn own<'i>(source: &mut impl Source<'i>) -> Result<(Table, Table), Kind> {
    let literals = usize::from(source.number(5)?).saturating_add(257);
    let distances = usize::from(source.number(5)?).saturating_add(1);
    let written = usize::from(source.number(4)?).saturating_add(4);
    if literals > MOST_LITERALS || distances > MOST_DISTANCES {
        return Err(Kind::Lengths);
    }
    let mut read = Vec::with_capacity(written);
    for _ in 0..written {
        // A number of three bits is its own low byte.
        let [length, _] = source.number(3)?.to_le_bytes();
        read.push(length);
    }
    // Each symbol's length is the one read at its place in the order, and
    // a symbol whose place was not written has no code.
    let order: Vec<u8> = (0..ORDER.len())
        .map(|symbol| {
            let place = ORDER.iter().position(|of| *of == symbol);
            let length = place.and_then(|place| read.get(place));
            length.copied().unwrap_or_default()
        })
        .collect();
    let order = Table::new(Code::new(&order, true)?, ORDER_BITS);
    let all = literals.saturating_add(distances);
    let mut lengths: Vec<u8> = Vec::with_capacity(all);
    while lengths.len() < all {
        let symbol = source.symbol(&order)?;
        let (length, times) = match symbol {
            16 => {
                let last = lengths.last().copied().ok_or(Kind::Lengths)?;
                (last, source.number(2)?.saturating_add(3))
            }
            17 => (0, source.number(3)?.saturating_add(3)),
            18 => (0, source.number(7)?.saturating_add(11)),
            length => {
                // A length is a symbol below 16: its own low byte.
                let [length, _] = length.to_le_bytes();
                (length, 1)
            }
        };
        let times = usize::from(times);
        if lengths.len().saturating_add(times) > all {
            return Err(Kind::Lengths);
        }
        lengths.resize(lengths.len().saturating_add(times), length);
    }
    if lengths
        .get(usize::from(END))
        .is_none_or(|length| *length == 0)
    {
        return Err(Kind::Lengths);
    }
    let distances = lengths.split_off(literals.min(lengths.len()));
    Ok((
        Table::new(Code::new(&lengths, false)?, LITERAL_BITS),
        Table::new(Code::new(&distances, false)?, DISTANCE_BITS),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What `again` makes of `bytes` a byte at a time, which a match read
    /// out by run makes too.
    fn again(bytes: &[u8], start: usize, most: usize, length: usize, distance: usize) -> Vec<u8> {
        let read = |runs: bool| {
            let mut out = Out {
                bytes: bytes.to_vec(),
                gone: 0,
                start,
                most,
                refusal: Kind::TooLarge { most: 7 },
                empty: 0,
                most_empty: 0,
            };
            out.again(length, distance, runs).map(|()| out.bytes)
        };
        let by_byte = read(false);
        assert_eq!(read(true), by_byte, "{length} from {distance} back");
        by_byte.unwrap_or_else(|kind| format!("{kind:?}").into_bytes())
    }

    #[test]
    fn bytes_handed_on_count_toward_the_bound_and_are_not_reached_back_to() {
        let mut out = Out {
            bytes: b"ab".to_vec(),
            gone: 5,
            start: 0,
            most: 9,
            refusal: Kind::TooLarge { most: 9 },
            empty: 0,
            most_empty: 0,
        };
        assert_eq!(out.made(), 7);
        assert_eq!(out.room(2), Ok(()));
        assert_eq!(out.room(3), Err(Kind::TooLarge { most: 9 }));
        assert_eq!(out.again(3, 1, true), Err(Kind::TooLarge { most: 9 }));
        assert_eq!(out.again(2, 3, true), Err(Kind::Distance));
        assert_eq!(out.again(2, 2, true), Ok(()));
        assert_eq!((out.bytes.as_slice(), out.made()), (&b"abab"[..], 9));
    }

    #[test]
    fn a_match_is_the_same_bytes_by_run_as_a_byte_at_a_time() {
        // One that ends before what it makes starts.
        assert_eq!(again(b"abcdef", 0, 99, 3, 6), b"abcdefabc");
        assert_eq!(again(b"abcdef", 0, 99, 3, 3), b"abcdefdef");
        assert_eq!(again(b"abcdef", 0, 99, 2, 3), b"abcdefde");
        // One that reaches into what it makes: the last byte over and
        // over, and the last two, a whole number of times and not.
        assert_eq!(again(b"ab", 0, 99, 5, 1), b"abbbbbb");
        assert_eq!(again(b"ab", 0, 99, 4, 2), b"ababab");
        assert_eq!(again(b"ab", 0, 99, 5, 2), b"abababa");
        assert_eq!(again(b"abc", 0, 99, 4, 3), b"abcabca");
        assert_eq!(again(b"abc", 0, 99, 1, 3), b"abca");
        assert_eq!(again(b"abc", 0, 99, 0, 3), b"abc");
        // The longest there is, from one byte and from three.
        let long = again(b"xyz", 0, 999, 258, 1);
        assert_eq!((long.len(), long.last()), (261, Some(&b'z')));
        let long = again(b"xyz", 0, 999, 258, 3);
        assert_eq!(long, b"xyz".repeat(87));
        // No further back than the member's first byte, which is not
        // always the first there is, and no distance of nothing.
        assert_eq!(again(b"abc", 0, 99, 1, 4), b"Distance");
        assert_eq!(again(b"abc", 1, 99, 1, 3), b"Distance");
        assert_eq!(again(b"abc", 1, 99, 1, 2), b"abcb");
        assert_eq!(again(b"abc", 3, 99, 1, 1), b"Distance");
        assert_eq!(again(b"abc", 0, 99, 1, 0), b"Distance");
        // No more than there may be, and nothing made where there would
        // be: a match that ends at the bound is whole, and one that ends
        // a byte past it is refused before its first byte.
        assert_eq!(again(b"ab", 0, 7, 5, 1), b"abbbbbb");
        assert_eq!(again(b"ab", 0, 6, 5, 1), b"TooLarge { most: 7 }");
        assert_eq!(again(b"ab", 0, 6, 5, 2), b"TooLarge { most: 7 }");
        // What a match is too far back for is said before what it is too
        // long for.
        assert_eq!(again(b"ab", 0, 2, 5, 3), b"Distance");
    }
}
