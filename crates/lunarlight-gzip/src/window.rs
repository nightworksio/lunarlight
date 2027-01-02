//! The input read many bits at once: bytes are taken ahead into a number
//! that holds the bits not yet read, and what is read comes off its low
//! end.

use crate::Kind;
use crate::bits::{Bits, Source};
use crate::table::Table;

/// The most bits held that leave room for one more byte.
const MOST_BITS_BEFORE_A_BYTE: u8 = 56;

/// The most bits held that leave room for four more bytes.
const MOST_BITS_BEFORE_FOUR: u8 = 32;

/// How many bits are read before bits that are no code are refused: the
/// longest code there is.
const MOST_CODE_BITS: u8 = 15;

/// The bits ahead of where a [`Bits`] is read to.
///
/// It answers what the `Bits` answers a bit at a time, and stands where
/// it would: a bit it has taken and not read is handed back by
/// [`leave`](Self::leave), so whoever reads on reads from the bit this
/// stopped at.
pub(crate) struct Window<'b, 'i> {
    /// The input, read as far as the last byte taken.
    bits: &'b mut Bits<'i>,
    /// The bits taken and not read, the next one lowest, with nothing
    /// above them.
    hold: u64,
    /// How many those are.
    held: u8,
}

impl<'b, 'i> Window<'b, 'i> {
    /// A window on `bits`, which stand at a whole byte.
    pub(crate) const fn new(bits: &'b mut Bits<'i>) -> Self {
        Self {
            bits,
            hold: 0,
            held: 0,
        }
    }

    /// Takes bytes until no more fit or none are left: four at once where
    /// there is room and there are four, so that most of what is read
    /// costs one step, and one at a time up to the input's last.
    fn fill(&mut self) {
        let chunk = if self.held <= MOST_BITS_BEFORE_FOUR {
            self.bits.chunk()
        } else {
            None
        };
        if let Some(chunk) = chunk {
            // Nothing is held above the bits that are, so what is taken
            // is added above them.
            let taken = u64::from(u32::from_le_bytes(chunk)) << self.held;
            self.hold = self.hold.saturating_add(taken);
            self.held = self.held.saturating_add(32);
        }
        while self.held <= MOST_BITS_BEFORE_A_BYTE {
            let Ok(byte) = self.bits.byte() else {
                break;
            };
            self.hold = self.hold.saturating_add(u64::from(byte) << self.held);
            self.held = self.held.saturating_add(8);
        }
    }

    /// The next sixteen bits, the first of them lowest, without reading
    /// them. Fifteen of them are the input's wherever it has as many, and
    /// those past its end are 0.
    pub(crate) fn ahead(&mut self) -> u16 {
        if self.held < MOST_CODE_BITS {
            self.fill();
        }
        let [low, high, ..] = self.hold.to_le_bytes();
        u16::from_le_bytes([low, high])
    }

    /// Reads `count` bits, which are no more than fifteen.
    ///
    /// # Errors
    ///
    /// [`Kind::Truncated`] where the input has fewer, with all it has
    /// read, as a reader that takes them one at a time leaves it.
    fn take(&mut self, count: u8) -> Result<(), Kind> {
        if self.held < count {
            self.fill();
        }
        if self.held < count {
            self.hold = 0;
            self.held = 0;
            return Err(Kind::Truncated);
        }
        self.hold >>= count;
        self.held = self.held.saturating_sub(count);
        Ok(())
    }

    /// Reads the code that was `found` in the bits ahead, a symbol and
    /// how many bits it is, and answers the symbol.
    ///
    /// # Errors
    ///
    /// [`Kind::Symbol`] where none was found and there are fifteen bits to
    /// say so, which are read; [`Kind::Truncated`] where there are fewer,
    /// or fewer than the code that was found has. A code found in bits
    /// past the input's end is one the input ends in the middle of: had a
    /// shorter one started its bits, that one would have been found.
    pub(crate) fn told(&mut self, found: Option<(u16, u8)>) -> Result<u16, Kind> {
        let (symbol, length) = match found {
            Some((symbol, length)) => (Ok(symbol), length),
            None => (Err(Kind::Symbol), MOST_CODE_BITS),
        };
        self.take(length)?;
        symbol
    }

    /// Hands back to the input the bits taken and not read, so that it
    /// stands where this is read to.
    pub(crate) fn leave(&mut self) {
        self.bits.back(self.held);
        self.hold = 0;
        self.held = 0;
    }
}

impl<'i> Source<'i> for Window<'_, 'i> {
    const RUNS: bool = true;

    fn number(&mut self, count: u8) -> Result<u16, Kind> {
        let number = self.ahead() & (1_u16 << count).wrapping_sub(1);
        self.take(count)?;
        Ok(number)
    }

    fn symbol(&mut self, table: &Table) -> Result<u16, Kind> {
        table.read(self)
    }

    fn whole(&mut self) -> &mut Bits<'i> {
        self.leave();
        self.bits
    }

    /// Where the bits stand less those taken and not read: where
    /// [`leave`](Self::leave) would leave them, without handing them back.
    fn mark(&self) -> (usize, u32) {
        let (at, bit) = self.bits.mark();
        let read = at
            .saturating_mul(8)
            .saturating_add(usize::try_from(bit).unwrap_or_default())
            .saturating_sub(usize::from(self.held));
        // A remainder of eight is a number a `u32` holds.
        (read / 8, u32::try_from(read % 8).unwrap_or_default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A window read as `read` says leaves the input where the same
    /// numbers read a bit at a time leave it, with the same answers.
    fn same(input: &[u8], counts: &[u8]) {
        let mut slow = Bits::new(input);
        let by_bit: Vec<_> = counts.iter().map(|count| slow.bits(*count)).collect();
        let mut bits = Bits::new(input);
        let mut window = Window::new(&mut bits);
        let at_once: Vec<_> = counts.iter().map(|count| window.number(*count)).collect();
        let mark = window.mark();
        window.leave();
        assert_eq!(mark, slow.mark(), "{counts:?} of {input:?}");
        assert_eq!(at_once, by_bit, "{counts:?} of {input:?}");
        assert_eq!(bits.place(), slow.place(), "{counts:?} of {input:?}");
        // What is read on is the same too, to the last bit.
        let rest: Vec<_> = (0..12).map(|_| bits.bits(7)).collect();
        let slow_rest: Vec<_> = (0..12).map(|_| slow.bits(7)).collect();
        assert_eq!(rest, slow_rest, "{counts:?} of {input:?}");
    }

    #[test]
    fn numbers_come_off_the_low_end_as_they_do_a_bit_at_a_time() {
        let mut bits = Bits::new(&[0b1010_0101, 0b0000_0011, 0xFF]);
        let mut window = Window::new(&mut bits);
        assert_eq!(window.number(0), Ok(0));
        assert_eq!(window.number(1), Ok(1));
        assert_eq!(window.number(4), Ok(0b0010));
        assert_eq!(window.number(5), Ok(0b11101));
        assert_eq!(window.ahead(), 0b0011_1111_1100_0000);
        assert_eq!(window.number(15), Err(Kind::Truncated));
        assert_eq!(window.ahead(), 0, "a number cut short leaves nothing");
        window.leave();
        assert_eq!(bits.place(), 3);
        let input: Vec<u8> = (0..40_u8)
            .map(|byte| byte.wrapping_mul(37) ^ 0x5A)
            .collect();
        for length in [0, 1, 2, 3, 4, 5, 7, 8, 9, 11, 12, 13, 40] {
            let input = input.get(..length).unwrap();
            same(input, &[]);
            same(input, &[1]);
            same(input, &[3, 5]);
            same(input, &[15, 15, 15, 15, 15]);
            same(input, &[7, 13, 0, 1, 15, 2, 9, 9, 9, 9, 9, 9, 9, 9, 9]);
            same(input, &[8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8]);
            same(input, &[1, 15, 15, 15, 1, 15, 15, 15, 1, 15, 15, 15, 15]);
        }
    }

    #[test]
    fn bytes_are_taken_four_at_once_and_one_at_a_time_up_to_the_last() {
        // Seven bytes: four at once, and three one at a time.
        let input = [1, 2, 3, 4, 5, 6, 7];
        let mut bits = Bits::new(&input);
        let mut window = Window::new(&mut bits);
        assert_eq!(window.ahead(), 0x0201);
        assert_eq!((window.held, window.hold), (56, 0x0007_0605_0403_0201));
        // Nothing is taken while fifteen bits are held.
        let input = [0xFF; 16];
        let mut bits = Bits::new(&input);
        let mut window = Window::new(&mut bits);
        assert_eq!(window.number(15), Ok(0x7FFF));
        assert_eq!(window.held, 49, "eight bytes are taken, less fifteen bits");
        assert_eq!(window.number(15), Ok(0x7FFF));
        assert_eq!(window.number(15), Ok(0x7FFF));
        assert_eq!(window.number(4), Ok(0xF));
        assert_eq!(window.held, 15);
        assert_eq!(window.ahead(), 0x7FFF);
        assert_eq!(window.held, 15, "fifteen held are enough to look at");
        assert_eq!(window.number(1), Ok(1));
        // Fourteen are not: four bytes are taken at once, and two more
        // one at a time.
        assert_eq!(window.ahead(), 0xFFFF);
        assert_eq!(window.held, 62);
        // Fifteen held are read as they are: nothing is taken for them.
        let mut bits = Bits::new(&input);
        let mut window = Window::new(&mut bits);
        assert_eq!(window.number(15), Ok(0x7FFF));
        assert_eq!(window.take(15), Ok(()));
        assert_eq!(window.take(15), Ok(()));
        assert_eq!(window.take(4), Ok(()));
        assert_eq!(window.held, 15);
        assert_eq!(window.take(15), Ok(()));
        assert_eq!(window.held, 0, "nothing is taken for bits that are held");
        // Thirty-two held leave room for four more, and thirty-three for
        // three, a byte at a time.
        let mut bits = Bits::new(&input);
        let mut window = Window::new(&mut bits);
        window.fill();
        assert_eq!(window.held, 64);
        assert_eq!(window.take(15), Ok(()));
        assert_eq!(window.take(15), Ok(()));
        assert_eq!(window.take(2), Ok(()));
        window.fill();
        assert_eq!(window.held, 64, "thirty-two and four bytes");
        assert_eq!(window.take(15), Ok(()));
        assert_eq!(window.take(15), Ok(()));
        assert_eq!(window.take(1), Ok(()));
        window.fill();
        assert_eq!(window.held, 57, "thirty-three and three bytes");
        assert_eq!(window.hold, (1 << 57) - 1);
        window.fill();
        assert_eq!(window.held, 57, "no byte fits above fifty-six bits");
        window.leave();
        assert_eq!((window.held, window.hold), (0, 0));
        assert_eq!(bits.place(), 7, "the eighth bit of the eighth byte is next");
        assert_eq!(bits.bits(1), Ok(1));
        assert_eq!(bits.place(), 8);
    }

    #[test]
    fn a_code_found_is_read_and_one_not_found_refused_after_fifteen_bits() {
        let input = [0xFF, 0xFF, 0x0F];
        let mut bits = Bits::new(&input);
        let mut window = Window::new(&mut bits);
        assert_eq!(window.told(Some((7, 3))), Ok(7));
        assert_eq!(window.held, 21);
        assert_eq!(window.told(None), Err(Kind::Symbol));
        assert_eq!(window.held, 6, "fifteen bits are read to say so");
        // A code longer than what is left is cut short, and so is no
        // code where fewer than fifteen bits are left.
        assert_eq!(window.told(Some((7, 7))), Err(Kind::Truncated));
        assert_eq!(window.held, 0);
        let mut bits = Bits::new(&input);
        let mut window = Window::new(&mut bits);
        assert_eq!(window.told(Some((1, 10))), Ok(1));
        assert_eq!(window.told(None), Err(Kind::Truncated));
        assert_eq!(window.whole().place(), 3);
        // A code of every bit that is left is read.
        let mut bits = Bits::new(&input);
        let mut window = Window::new(&mut bits);
        assert_eq!(window.told(Some((1, 9))), Ok(1));
        assert_eq!(window.told(None), Err(Kind::Symbol));
        assert_eq!(window.told(Some((2, 0))), Ok(2));
        assert_eq!(window.whole().place(), 3);
        // A match is copied in runs here: held where it is built.
        const { assert!(<Window<'static, 'static> as Source<'static>>::RUNS) };
    }

    #[test]
    fn whole_bytes_are_read_from_where_the_window_is_read_to() {
        let input = [0b0000_0101, 0xAA, 0xBB, 0xCC, 0xDD, 0xEE];
        let mut bits = Bits::new(&input);
        let mut window = Window::new(&mut bits);
        assert_eq!(window.number(3), Ok(0b101));
        let whole = window.whole();
        assert_eq!(whole.place(), 0, "a byte partly read is the one stood at");
        whole.align();
        assert_eq!(whole.byte(), Ok(0xAA));
        // The window takes bytes again from there.
        assert_eq!(window.number(8), Ok(0xBB));
        assert_eq!(window.whole().byte(), Ok(0xCC));
        assert_eq!(window.number(4), Ok(0xD));
        window.leave();
        assert_eq!(bits.place(), 4);
        assert_eq!(bits.bits(4), Ok(0xD));
    }
}
