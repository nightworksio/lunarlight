//! A prefix code as deflate gives one: by the length of each symbol's
//! code alone, the codes of one length counting up in the order of their
//! symbols.

use crate::Kind;
use crate::bits::Bits;

/// The longest code deflate writes, in bits.
pub(crate) const MOST_BITS: usize = 15;

/// A code, ready to read symbols by.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Code {
    /// How many symbols have a code of each length up to [`MOST_BITS`]:
    /// none has one of no bits.
    counts: [u16; MOST_BITS + 1],
    /// The symbols that have a code, in the order of their codes.
    symbols: Vec<u16>,
}

impl Code {
    /// The code in which the symbol at each place of `lengths` has a code
    /// of that many bits, and none where that is 0.
    ///
    /// A code is `whole` where every run of bits is some symbol's, as the
    /// code that code lengths are written in must be. Any other may also
    /// have no symbol at all, as the distances of a block with no match
    /// have, or one symbol of one bit.
    ///
    /// # Errors
    ///
    /// [`Kind::OverSubscribed`] where the lengths give more codes than
    /// their bits hold, and [`Kind::Incomplete`] where they leave some
    /// that are no symbol's and may not.
    pub(crate) fn new(lengths: &[u8], whole: bool) -> Result<Self, Kind> {
        let code = Self::of(lengths);
        // How many codes of each length are left once those of the lengths
        // before it are given out: twice what the length before left.
        let mut left: u32 = 1;
        for count in code.counts.iter().skip(1) {
            left = left
                .saturating_mul(2)
                .checked_sub(u32::from(*count))
                .ok_or(Kind::OverSubscribed)?;
        }
        let given: u32 = code
            .counts
            .iter()
            .skip(1)
            .map(|count| u32::from(*count))
            .sum();
        let one = given == 1 && code.counts.get(1) == Some(&1);
        if left > 0 && (whole || !(given == 0 || one)) {
            return Err(Kind::Incomplete);
        }
        Ok(code)
    }

    /// The code of `lengths`, whatever codes they give: for lengths held
    /// already, and for the code every reader knows.
    ///
    /// The symbols are put in the order of their codes a length at a
    /// time: those of one bit as they stand, then those of two, up to the
    /// longest there is. A length no code has, 0 or one past the longest,
    /// is asked for by none of the passes, so a symbol of one has no
    /// place. A block is read in time that grows with its lengths alone.
    pub(crate) fn of(lengths: &[u8]) -> Self {
        let mut counts = [0_u16; MOST_BITS + 1];
        let mut symbols = Vec::new();
        for (bits, count) in (0_u8..).zip(&mut counts).skip(1) {
            let before = symbols.len();
            // No code of deflate's has more symbols than a `u16` counts.
            let of_length = (0_u16..)
                .zip(lengths)
                .filter(|(_, length)| **length == bits)
                .map(|(symbol, _)| symbol);
            symbols.extend(of_length);
            let added = symbols.len().saturating_sub(before);
            *count = u16::try_from(added).unwrap_or(u16::MAX);
        }
        Self { counts, symbols }
    }

    /// How many symbols have a code of each length up to [`MOST_BITS`].
    pub(crate) const fn counts(&self) -> &[u16; MOST_BITS + 1] {
        &self.counts
    }

    /// The symbols that have a code, in the order of their codes.
    pub(crate) fn symbols(&self) -> &[u16] {
        &self.symbols
    }

    /// The next symbol of `bits`, read a bit at a time.
    ///
    /// # Errors
    ///
    /// [`Kind::Symbol`] where the bits are no symbol's code, which is
    /// told once fifteen of them are read, and [`Kind::Truncated`] where
    /// they end.
    pub(crate) fn read(&self, bits: &mut Bits<'_>) -> Result<u16, Kind> {
        self.told(|| bits.bit())
    }

    /// The symbol whose code the bits of `window` start with, its first
    /// bit the lowest, and how many bits that code is; nothing where
    /// fifteen of them are no symbol's code.
    ///
    /// It is told as [`read`](Self::read) tells it, so a reader that looks
    /// at bits ahead answers what one that reads them one at a time does.
    pub(crate) fn walk(&self, window: u16) -> Option<(u16, u8)> {
        let mut read: u8 = 0;
        let symbol = self.told(|| {
            let bit = (window >> read) & 1 == 1;
            read = read.saturating_add(1);
            Ok(bit)
        });
        Some((symbol.ok()?, read))
    }

    /// The symbol whose code the bits `bit` answers are, one after the
    /// other.
    fn told(&self, mut bit: impl FnMut() -> Result<bool, Kind>) -> Result<u16, Kind> {
        // The code read so far, the first code of its length, and how many
        // symbols have a shorter one.
        let mut code: usize = 0;
        let mut first: usize = 0;
        let mut before: usize = 0;
        for count in self.counts.iter().skip(1) {
            // Twice a code ends in a bit that is clear, which the next
            // bit is added as.
            code = code.saturating_add(usize::from(bit()?));
            let count = usize::from(*count);
            let after = first.saturating_add(count);
            if code < after {
                let place = before.saturating_add(code.saturating_sub(first));
                return self.symbols.get(place).copied().ok_or(Kind::Symbol);
            }
            before = before.saturating_add(count);
            first = after.saturating_mul(2);
            code = code.saturating_mul(2);
        }
        Err(Kind::Symbol)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The symbols `code` reads from `input`, until it is refused.
    fn read(code: &Code, input: &[u8]) -> (Vec<u16>, Kind) {
        let mut bits = Bits::new(input);
        let mut symbols = Vec::new();
        // A symbol is a bit at least, so no input holds more of them than
        // it has bits.
        let most = input.len().saturating_mul(8);
        let kind = (0..=most).find_map(|_| match code.read(&mut bits) {
            Ok(symbol) => {
                symbols.push(symbol);
                None
            }
            Err(kind) => Some(kind),
        });
        assert_ne!(kind, None, "more symbols than {input:?} has bits");
        (symbols, kind.unwrap_or(Kind::Truncated))
    }

    #[test]
    fn symbols_are_read_by_codes_that_count_up_within_a_length() {
        // RFC 1951's own: A, B, C and D of 2, 1, 3 and 3 bits are 10, 0,
        // 110 and 111. A code is read from its highest bit.
        let code = Code::new(&[2, 1, 3, 3], true).unwrap();
        assert_eq!(code.symbols, [1, 0, 2, 3]);
        assert_eq!(code.counts[..4], [0, 1, 1, 2]);
        // B A C D B: 0 10 110 111 0, lowest bit first, and six bits of 0
        // that are six times B before the bits end.
        let packed = [0b1101_1010, 0b0000_0001];
        assert_eq!(
            read(&code, &packed),
            (vec![1, 0, 2, 3, 1, 1, 1, 1, 1, 1, 1], Kind::Truncated)
        );
        // A symbol with no code is passed over, wherever it stands.
        let code = Code::new(&[0, 2, 0, 1, 3, 0, 3], true).unwrap();
        assert_eq!(code.symbols, [3, 1, 4, 6]);
        assert_eq!(read(&code, &packed).0[..4], [3, 1, 4, 6]);
        // The longest code there is, of fifteen bits.
        let mut lengths = vec![1_u8, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 15];
        let code = Code::new(&lengths, true).unwrap();
        // Fifteen bits of 1, or fourteen and a 0, and then a 0, which is
        // the code of one bit.
        assert_eq!(read(&code, &[0xFF, 0x7F]), (vec![15, 0], Kind::Truncated));
        assert_eq!(read(&code, &[0xFF, 0x3F]), (vec![14, 0], Kind::Truncated));
        lengths.push(15);
        assert_eq!(Code::new(&lengths, true), Err(Kind::OverSubscribed));
    }

    #[test]
    fn a_code_of_any_lengths_has_its_symbols_in_the_order_of_their_codes() {
        // Unheld lengths are taken as they are: these leave codes over.
        let code = Code::of(&[3, 0, 1, 3, 0, 2]);
        assert_eq!(code.symbols, [2, 5, 0, 3]);
        // A symbol with no code is counted at no length.
        assert_eq!(code.counts[..4], [0, 1, 1, 2]);
        assert_eq!(Code::of(&[]).symbols, Vec::<u16>::new());
        assert_eq!(Code::of(&[0, 0]).symbols, Vec::<u16>::new());
        // The same code as the one that is held.
        let lengths = [4, 4, 0, 3, 3, 2, 15, 15, 1];
        assert_eq!(Code::new(&[2, 1, 3, 3], true), Ok(Code::of(&[2, 1, 3, 3])));
        let code = Code::of(&lengths);
        assert_eq!(code.symbols, [8, 5, 3, 4, 0, 1, 6, 7]);
        assert_eq!(code.counts[15], 2);
        // A length past the longest is no code's: its symbol has no place
        // and is not counted, and the others stand as they did.
        let code = Code::of(&[2, 16, 1, 255, 2]);
        assert_eq!(code.symbols, [2, 0, 4]);
        assert_eq!(code.counts.iter().sum::<u16>(), 3);
    }

    #[test]
    fn a_window_of_bits_is_walked_to_the_symbol_a_bit_at_a_time_reads() {
        let code = Code::new(&[2, 1, 3, 3], true).unwrap();
        // B is 0, A is 10, C is 110 and D is 111, the first bit lowest.
        assert_eq!(code.walk(0b0), Some((1, 1)));
        assert_eq!(code.walk(0b111_1110), Some((1, 1)));
        assert_eq!(code.walk(0b01), Some((0, 2)));
        assert_eq!(code.walk(0b011), Some((2, 3)));
        assert_eq!(code.walk(0b111), Some((3, 3)));
        assert_eq!(code.walk(0x7fff), Some((3, 3)));
        // A code of fifteen bits is read from fifteen, and the sixteenth
        // bit of a window is never one of them.
        let lengths = [1_u8, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 15];
        let long = Code::new(&lengths, true).unwrap();
        assert_eq!(long.walk(0x7fff), Some((15, 15)));
        assert_eq!(long.walk(0xffff), Some((15, 15)));
        assert_eq!(long.walk(0x3fff), Some((14, 15)));
        assert_eq!(long.walk(0x01ff), Some((9, 10)));
        assert_eq!(long.walk(0x00ff), Some((8, 9)));
        // Where no symbol has the code, fifteen bits say so.
        let one = Code::new(&[0, 0, 1], false).unwrap();
        assert_eq!(one.walk(0b0), Some((2, 1)));
        assert_eq!(one.walk(0b10), Some((2, 1)));
        assert_eq!(one.walk(0b1), None);
        assert_eq!(Code::new(&[0], false).unwrap().walk(0), None);
        assert_eq!(
            code.counts(),
            &[0, 1, 1, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]
        );
        assert_eq!(code.symbols(), [1, 0, 2, 3]);
    }

    #[test]
    fn lengths_that_give_too_many_codes_or_leave_some_are_refused() {
        let over: [&[u8]; 4] = [&[1, 1, 1], &[1, 2, 2, 2], &[2, 2, 2, 2, 15], &[1, 1, 0, 3]];
        for lengths in over {
            assert_eq!(Code::new(lengths, true), Err(Kind::OverSubscribed));
            assert_eq!(Code::new(lengths, false), Err(Kind::OverSubscribed));
        }
        // Left with a code that is no symbol's.
        let short: [&[u8]; 5] = [&[1, 2], &[2, 2, 2], &[1, 0, 3, 3, 3], &[1, 15], &[2, 2]];
        for lengths in short {
            assert_eq!(
                Code::new(lengths, true),
                Err(Kind::Incomplete),
                "{lengths:?}"
            );
            assert_eq!(
                Code::new(lengths, false),
                Err(Kind::Incomplete),
                "{lengths:?}"
            );
        }
        for lengths in [&[1_u8, 1][..], &[2, 2, 2, 2], &[1, 2, 3, 3]] {
            assert!(Code::new(lengths, true).is_ok());
            assert!(Code::new(lengths, false).is_ok());
        }
    }

    #[test]
    fn a_code_of_no_symbol_or_of_one_bit_is_taken_where_it_need_not_be_whole() {
        for lengths in [&[0_u8; 0][..], &[0, 0, 0], &[0, 1], &[1], &[0, 0, 1, 0]] {
            assert_eq!(
                Code::new(lengths, true),
                Err(Kind::Incomplete),
                "{lengths:?}"
            );
            assert!(Code::new(lengths, false).is_ok(), "{lengths:?}");
        }
        // One symbol of two bits is not one of one bit.
        assert_eq!(Code::new(&[2], false), Err(Kind::Incomplete));
        assert_eq!(Code::new(&[0, 2], false), Err(Kind::Incomplete));

        // No bits are a symbol's where there is none.
        let none = Code::new(&[0, 0], false).unwrap();
        assert_eq!(read(&none, &[0, 0]), (vec![], Kind::Symbol));
        assert_eq!(read(&none, &[0xFF, 0xFF]), (vec![], Kind::Symbol));
        assert_eq!(read(&none, &[0xFF]), (vec![], Kind::Truncated));
        // The one symbol's code is a 0, and a 1 starts no code.
        let single = Code::new(&[0, 0, 1], false).unwrap();
        assert_eq!(read(&single, &[0b0000_0000]).0, [2; 8]);
        assert_eq!(
            read(&single, &[0b0000_1000, 0xFF, 0xFF]),
            (vec![2; 3], Kind::Symbol)
        );
    }
}
