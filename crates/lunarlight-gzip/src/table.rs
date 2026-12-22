//! A code with the symbols of its shorter codes at hand: one look at the
//! bits ahead tells a symbol that most of what is packed is made of.

use crate::Kind;
use crate::huffman::Code;
use crate::window::Window;

/// How many bits ahead are looked up for a literal or a length, for a
/// distance, and for the length of a code. The codes a packer gives what
/// is common are no longer than these, and a table of them is filled in
/// less time than the block that brings it takes to read.
pub(crate) const LITERAL_BITS: u8 = 9;
pub(crate) const DISTANCE_BITS: u8 = 6;
pub(crate) const ORDER_BITS: u8 = 7;

/// The symbol some bits ahead start with, and how many of them are its
/// code: none where no code that short starts them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Short {
    symbol: u16,
    length: u8,
}

/// A code, and what each run of its first bits ahead says.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Table {
    code: Code,
    /// What the bits ahead say, by the number their first ones are.
    short: Vec<Short>,
    /// The bits of that number.
    mask: u16,
}

impl Table {
    /// The table of `code` that looks `bits` bits ahead, which are no
    /// more than fifteen. The code gives no more codes than its bits
    /// hold, as every one that is held and the one every reader knows do.
    ///
    /// A code of `length` bits is the start of one run in every
    /// `2^length`, so it is written at each of those: the table is filled
    /// in time that grows with its size alone, whatever the code.
    pub(crate) fn new(code: Code, bits: u8) -> Self {
        let mut short = vec![Short::default(); 1_usize << bits];
        let mut symbols = code.symbols().iter();
        // The first code of each length, as deflate counts them: from its
        // highest bit.
        let mut first: u16 = 0;
        for (length, count) in (1..=bits).zip(code.counts().iter().skip(1)) {
            let of_length = symbols.by_ref().take(usize::from(*count));
            for (symbol, word) in of_length.zip(first..) {
                // The bits ahead are read lowest first, so the code is
                // turned round to be the number they are.
                let turned = word.reverse_bits() >> 16_u8.saturating_sub(length);
                let entry = Short {
                    symbol: *symbol,
                    length,
                };
                short
                    .iter_mut()
                    .skip(usize::from(turned))
                    .step_by(1_usize << length)
                    .for_each(|slot| *slot = entry);
            }
            first = first.saturating_add(*count).saturating_mul(2);
        }
        let mask = (1_u16 << bits).wrapping_sub(1);
        Self { code, short, mask }
    }

    /// The code itself, for a reader that takes it a bit at a time.
    pub(crate) const fn code(&self) -> &Code {
        &self.code
    }

    /// The next symbol of `window`.
    ///
    /// A code longer than the table looks ahead, and bits that are no
    /// code at all, are told a bit at a time from the same bits: what is
    /// rare costs what it cost, and what is common costs one look.
    ///
    /// # Errors
    ///
    /// [`Kind::Symbol`] where the bits are no symbol's code, and
    /// [`Kind::Truncated`] where they end.
    pub(crate) fn read(&self, window: &mut Window<'_, '_>) -> Result<u16, Kind> {
        let ahead = window.ahead();
        let found = self
            .short
            .get(usize::from(ahead & self.mask))
            .filter(|short| short.length != 0)
            .map_or_else(
                || self.code.walk(ahead),
                |short| Some((short.symbol, short.length)),
            );
        window.told(found)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bits::Bits;

    /// What `table` says of every run of bits it looks ahead at: what a
    /// walk of the code says, where the code is short enough.
    fn agrees(table: &Table, bits: u8) {
        assert_eq!(table.short.len(), 1 << bits);
        assert_eq!(usize::from(table.mask), table.short.len().saturating_sub(1));
        for (ahead, short) in (0_u16..).zip(&table.short) {
            let walked = table.code.walk(ahead).filter(|found| found.1 <= bits);
            let looked = (short.length > 0).then_some((short.symbol, short.length));
            assert_eq!(looked, walked, "{ahead:#b} of {bits} bits");
        }
    }

    /// The most symbols `input` holds: a symbol is a bit at least.
    const fn most(input: &[u8]) -> usize {
        input.len().saturating_mul(8)
    }

    /// The symbols `table` reads from `input`, until it is refused, and
    /// where the reader stood then.
    fn read(table: &Table, input: &[u8]) -> (Vec<u16>, Kind, usize) {
        let mut bits = Bits::new(input);
        let mut window = Window::new(&mut bits);
        let mut symbols = Vec::new();
        let kind = (0..=most(input)).find_map(|_| match table.read(&mut window) {
            Ok(symbol) => {
                symbols.push(symbol);
                None
            }
            Err(kind) => Some(kind),
        });
        window.leave();
        assert_ne!(kind, None, "more symbols than {input:?} has bits");
        (symbols, kind.unwrap_or(Kind::Truncated), bits.place())
    }

    /// The same, read a bit at a time.
    fn read_by_bit(table: &Table, input: &[u8]) -> (Vec<u16>, Kind, usize) {
        let mut bits = Bits::new(input);
        let mut symbols = Vec::new();
        let kind = (0..=most(input)).find_map(|_| match table.code().read(&mut bits) {
            Ok(symbol) => {
                symbols.push(symbol);
                None
            }
            Err(kind) => Some(kind),
        });
        assert_ne!(kind, None, "more symbols than {input:?} has bits");
        (symbols, kind.unwrap_or(Kind::Truncated), bits.place())
    }

    #[test]
    fn a_table_says_of_every_run_of_bits_what_a_walk_of_its_code_says() {
        let lengths: [&[u8]; 8] = [
            &[2, 1, 3, 3],
            &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 15],
            &[0, 0, 1],
            &[0],
            &[3, 3, 3, 3, 3, 3, 3, 3],
            &[3, 0, 3, 3],
            &[5; 32],
            &[9, 9, 8, 2, 2, 2, 7, 6, 5, 4, 3],
        ];
        for lengths in lengths {
            for bits in [1, 2, 3, 6, 7, 9, 15] {
                agrees(&Table::new(Code::of(lengths), bits), bits);
            }
        }
        // One by hand: B is 0, A is 10, C is 110 and D is 111, and two
        // bits ahead tell A and B only.
        let table = Table::new(Code::of(&[2, 1, 3, 3]), 2);
        let b = Short {
            symbol: 1,
            length: 1,
        };
        let a = Short {
            symbol: 0,
            length: 2,
        };
        assert_eq!(table.short, [b, a, b, Short::default()]);
        assert_eq!(table.mask, 0b11);
        assert_eq!(table.code(), &Code::of(&[2, 1, 3, 3]));
        // A code as long as the table looks ahead is in it, and one a bit
        // longer is not.
        let table = Table::new(Code::of(&[1, 2, 3, 3]), 2);
        assert_eq!(table.short.get(1).map(|short| short.symbol), Some(1));
        assert_eq!(table.short.get(3), Some(&Short::default()));
        let table = Table::new(Code::of(&[1, 2, 3, 3]), 3);
        assert_eq!(table.short.get(3).map(|short| short.symbol), Some(2));
        assert_eq!(table.short.get(7).map(|short| short.symbol), Some(3));
    }

    #[test]
    fn symbols_are_read_from_a_table_as_they_are_a_bit_at_a_time() {
        // Codes of one bit to fifteen: a table of nine bits holds the
        // first nine of them and the others are walked.
        let lengths = [1_u8, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 15];
        let inputs: [&[u8]; 9] = [
            // Fifteen bits of 1, and the code of one bit.
            &[0xFF, 0x7F],
            // Fourteen and a 0.
            &[0xFF, 0x3F],
            // Nine bits of the table's width, and ten of one past it.
            &[0xFF, 0x00],
            &[0xFF, 0x01],
            &[0xFF, 0xFD, 0xFF, 0xFB, 0x00, 0x12, 0x34, 0x56, 0x78, 0x9A],
            // Ones that end before a code does.
            &[0xFF],
            &[0xFF, 0xFF, 0xFF, 0xFF, 0x3F],
            &[],
            &[0x00],
        ];
        for bits in [1, 2, 8, 9, 10, 14, 15] {
            let table = Table::new(Code::new(&lengths, true).unwrap(), bits);
            for input in inputs {
                assert_eq!(read(&table, input), read_by_bit(&table, input));
            }
        }
        let table = Table::new(Code::new(&lengths, true).unwrap(), LITERAL_BITS);
        assert_eq!(
            read(&table, &[0xFF, 0x7F]),
            (vec![15, 0], Kind::Truncated, 2)
        );
        assert_eq!(
            read(&table, &[0xFF, 0x00]),
            (vec![8, 0, 0, 0, 0, 0, 0, 0], Kind::Truncated, 2)
        );
        assert_eq!(
            read(&table, &[0xFF, 0x01]),
            (vec![9, 0, 0, 0, 0, 0, 0], Kind::Truncated, 2)
        );
        assert_eq!(read(&table, &[0xFF]), (vec![], Kind::Truncated, 1));
    }

    #[test]
    fn bits_that_are_no_code_are_refused_once_fifteen_are_read() {
        // One symbol of one bit: a 1 starts no code.
        let table = Table::new(Code::new(&[0, 0, 1], false).unwrap(), DISTANCE_BITS);
        // A 0, and then a 1 with fourteen bits after it: fifteen are
        // read, so the reader stands in the third byte.
        let input = [0b0000_0010, 0, 0, 0];
        assert_eq!(read(&table, &input), (vec![2], Kind::Symbol, 2));
        assert_eq!(read_by_bit(&table, &input), (vec![2], Kind::Symbol, 2));
        // Fifteen bits and no more are enough to tell.
        let input = [0b0000_0010, 0xFF];
        assert_eq!(read(&table, &input), (vec![2], Kind::Symbol, 2));
        assert_eq!(read_by_bit(&table, &input), (vec![2], Kind::Symbol, 2));
        // With fourteen left, or seven, the bits end first.
        let input = [0b0000_0100, 0];
        assert_eq!(read(&table, &input), (vec![2, 2], Kind::Truncated, 2));
        assert_eq!(
            read_by_bit(&table, &input),
            (vec![2, 2], Kind::Truncated, 2)
        );
        assert_eq!(read(&table, &[0b10]), (vec![2], Kind::Truncated, 1));
        // A code of no symbol at all.
        let none = Table::new(Code::new(&[0], false).unwrap(), DISTANCE_BITS);
        assert_eq!(read(&none, &[0, 0]), (vec![], Kind::Symbol, 1));
        assert_eq!(read_by_bit(&none, &[0, 0]), (vec![], Kind::Symbol, 1));
        assert_eq!(read(&none, &[0]), (vec![], Kind::Truncated, 1));
    }
}
