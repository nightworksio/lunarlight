//! The input read a bit at a time, as deflate packs it: each byte from its
//! lowest bit up.

use crate::Kind;
use crate::table::Table;

/// What a deflate stream is read from: numbers of a few bits, symbols of
/// a code, and whole bytes.
///
/// There are two, and they answer the same: [`Bits`] itself, which reads
/// one bit at a time and is what the other is held against, and a
/// [`Window`](crate::window::Window) on it, which reads many at once.
pub(crate) trait Source<'i> {
    /// Whether a match is read out a run at a time, and not a byte at a
    /// time.
    const RUNS: bool;

    /// The number the next `count` bits are, the first of them its lowest.
    /// No more than 15 are asked for at once.
    fn number(&mut self, count: u8) -> Result<u16, Kind>;

    /// The next symbol of the code `table` is of.
    fn symbol(&mut self, table: &Table) -> Result<u16, Kind>;

    /// The input itself, standing where this is read to, for what is read
    /// in whole bytes.
    fn whole(&mut self) -> &mut Bits<'i>;

    /// Where this is read to: the byte the next bit is in, and how many
    /// bits of it are read. A reader of pieces starts there again when
    /// what follows has not come yet.
    fn mark(&self) -> (usize, u32);
}

impl<'i> Source<'i> for Bits<'i> {
    const RUNS: bool = false;

    fn number(&mut self, count: u8) -> Result<u16, Kind> {
        self.bits(count)
    }

    fn symbol(&mut self, table: &Table) -> Result<u16, Kind> {
        table.code().read(self)
    }

    fn whole(&mut self) -> &mut Self {
        self
    }

    fn mark(&self) -> (usize, u32) {
        (self.at, self.bit)
    }
}

/// The input, and how far it is read.
pub(crate) struct Bits<'a> {
    input: &'a [u8],
    /// The byte the next bit is in.
    at: usize,
    /// How many bits of that byte are read.
    bit: u32,
}

impl<'a> Bits<'a> {
    pub(crate) const fn new(input: &'a [u8]) -> Self {
        Self {
            input,
            at: 0,
            bit: 0,
        }
    }

    /// The first byte not every bit of is read.
    pub(crate) const fn place(&self) -> usize {
        self.at
    }

    /// Whether every byte is read.
    pub(crate) const fn ended(&self) -> bool {
        self.at >= self.input.len()
    }

    /// The next bit.
    pub(crate) fn bit(&mut self) -> Result<bool, Kind> {
        let byte = self.input.get(self.at).ok_or(Kind::Truncated)?;
        let bit = (u32::from(*byte) >> self.bit) & 1 == 1;
        if self.bit == 7 {
            self.bit = 0;
            self.at = self.at.saturating_add(1);
        } else {
            self.bit = self.bit.saturating_add(1);
        }
        Ok(bit)
    }

    /// The number the next `count` bits are, the first of them its lowest.
    /// No more than 16 are asked for at once.
    pub(crate) fn bits(&mut self, count: u8) -> Result<u16, Kind> {
        // Each bit has a place of its own, so the number is their sum.
        (0..count).try_fold(0_u16, |number, place| {
            Ok(number.saturating_add(u16::from(self.bit()?) << place))
        })
    }

    /// Passes over what is left of a byte that is partly read: a stored
    /// block and a member's last eight bytes start at a whole one.
    pub(crate) const fn align(&mut self) {
        if self.bit != 0 {
            self.bit = 0;
            self.at = self.at.saturating_add(1);
        }
    }

    /// Steps back over the last `bits` bits of the whole bytes that were
    /// read: for a reader that takes bytes ahead of the bits it reads, and
    /// hands back the bits it did not read. A byte some of whose bits are
    /// handed back is the one stood at, with the others read.
    pub(crate) fn back(&mut self, bits: u8) {
        self.at = self.at.saturating_sub(usize::from(bits.div_ceil(8)));
        self.bit = u32::from(bits.wrapping_neg() % 8);
    }

    /// The next four whole bytes, where there are as many.
    pub(crate) fn chunk(&mut self) -> Option<[u8; 4]> {
        let chunk = self.input.get(self.at..)?.first_chunk::<4>()?;
        self.at = self.at.saturating_add(4);
        Some(*chunk)
    }

    /// The next `count` whole bytes.
    pub(crate) fn bytes(&mut self, count: usize) -> Result<&'a [u8], Kind> {
        let end = self.at.saturating_add(count);
        let bytes = self.input.get(self.at..end).ok_or(Kind::Truncated)?;
        self.at = end;
        Ok(bytes)
    }

    /// The next byte.
    pub(crate) fn byte(&mut self) -> Result<u8, Kind> {
        let byte = self.input.get(self.at).copied().ok_or(Kind::Truncated)?;
        self.at = self.at.saturating_add(1);
        Ok(byte)
    }

    /// The number the next two bytes are, the lower one first.
    pub(crate) fn short(&mut self) -> Result<u16, Kind> {
        let low = self.byte()?;
        Ok(u16::from_le_bytes([low, self.byte()?]))
    }

    /// The number the next four bytes are, the lowest one first.
    pub(crate) fn long(&mut self) -> Result<u32, Kind> {
        let [first, second] = self.short()?.to_le_bytes();
        let [third, fourth] = self.short()?.to_le_bytes();
        Ok(u32::from_le_bytes([first, second, third, fourth]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::huffman::Code;

    #[test]
    fn bits_come_from_each_bytes_lowest_up_and_a_number_lowest_bit_first() {
        let mut bits = Bits::new(&[0b1010_0101, 0b0000_0011, 0xFF]);
        let read: Vec<u8> = (0..8).map(|_| u8::from(bits.bit().unwrap())).collect();
        assert_eq!(read, [1, 0, 1, 0, 0, 1, 0, 1]);
        assert_eq!(bits.place(), 1);
        assert_eq!(bits.bits(0), Ok(0));
        assert_eq!(bits.place(), 1);
        assert_eq!(bits.bits(3), Ok(0b011));
        assert_eq!(bits.place(), 1, "a byte partly read is the one stood at");
        // Five bits of zero, and eleven across two bytes.
        let mut bits = Bits::new(&[0b1110_0000, 0b1111_1111]);
        assert_eq!(bits.bits(5), Ok(0));
        assert_eq!(bits.bits(11), Ok(0b111_1111_1111));
        assert!(bits.ended());
        assert_eq!(bits.bit(), Err(Kind::Truncated));
        let mut bits = Bits::new(&[0x34, 0x12]);
        assert_eq!(bits.bits(16), Ok(0x1234));
        let mut bits = Bits::new(&[0xFF]);
        assert_eq!(bits.bits(9), Err(Kind::Truncated));
    }

    #[test]
    fn a_number_that_starts_in_one_byte_and_ends_in_another_has_the_bits_of_both() {
        // One bit, then eight and nine that each end in the next byte, and
        // the six that are left.
        let mut bits = Bits::new(&[0xA5, 0xC3, 0x5A]);
        assert_eq!(bits.bits(1), Ok(1));
        assert_eq!(bits.bits(8), Ok(0xD2));
        assert_eq!(bits.place(), 1);
        assert_eq!(bits.bits(9), Ok(0x161));
        assert_eq!(bits.place(), 2);
        assert_eq!(bits.bits(6), Ok(0x16));
        assert!(bits.ended());
        // Sixteen that start in the middle of a byte are of three bytes.
        let mut bits = Bits::new(&[0x5F, 0xA7, 0xC3]);
        assert_eq!(bits.bits(4), Ok(0xF));
        assert_eq!(bits.bits(16), Ok(0x3A75));
        assert_eq!(bits.bits(4), Ok(0xC));
        // The highest of sixteen bits alone, and every one of them.
        assert_eq!(Bits::new(&[0x00, 0x80]).bits(16), Ok(0x8000));
        assert_eq!(Bits::new(&[0xFF, 0xFF]).bits(16), Ok(0xFFFF));
        assert_eq!(Bits::new(&[0x80, 0x01]).bits(9), Ok(0x180));
        // Four bytes are a number of thirty-two bits, the lowest first.
        assert_eq!(Bits::new(&[0x80, 0, 0, 0x80]).long(), Ok(0x8000_0080));
        assert_eq!(Bits::new(&[0xFF; 4]).long(), Ok(u32::MAX));
        let mut bits = Bits::new(&[1, 2, 3]);
        assert_eq!(bits.long(), Err(Kind::Truncated));
        assert_eq!(bits.place(), 3, "what there was is read");
    }

    #[test]
    fn whole_bytes_start_after_a_byte_that_is_partly_read() {
        let mut bits = Bits::new(&[0xFF, 1, 2, 3, 4, 5, 6, 7]);
        bits.align();
        assert_eq!(bits.place(), 0, "nothing is passed over at a whole byte");
        assert_eq!(bits.bit(), Ok(true));
        bits.align();
        assert_eq!(bits.place(), 1);
        bits.align();
        assert_eq!(bits.place(), 1);
        assert_eq!(bits.byte(), Ok(1));
        assert_eq!(bits.short(), Ok(0x0302));
        assert_eq!(bits.long(), Ok(0x0706_0504));
        assert!(bits.ended());
        assert_eq!(bits.bytes(0), Ok(&[][..]));
        assert_eq!(bits.byte(), Err(Kind::Truncated));

        let mut bits = Bits::new(&[1, 2, 3]);
        assert!(!bits.ended());
        assert_eq!(bits.bytes(2), Ok(&[1, 2][..]));
        assert_eq!(bits.place(), 2);
        assert_eq!(bits.bytes(2), Err(Kind::Truncated));
        assert_eq!(bits.place(), 2, "a refusal reads nothing");
        assert_eq!(bits.short(), Err(Kind::Truncated));
        assert_eq!(Bits::new(&[1, 2, 3]).long(), Err(Kind::Truncated));
        assert_eq!(bits.bytes(usize::MAX), Err(Kind::Truncated));
        // Seven bits read leave the byte the one stood at; the eighth
        // moves on.
        let mut bits = Bits::new(&[0, 0]);
        assert_eq!(bits.bits(7), Ok(0));
        assert_eq!(bits.place(), 0);
        assert_eq!(bits.bit(), Ok(false));
        assert_eq!(bits.place(), 1);
    }

    #[test]
    fn four_bytes_are_taken_at_once_only_where_there_are_four() {
        let mut bits = Bits::new(&[1, 2, 3, 4, 5, 6, 7]);
        assert_eq!(bits.chunk(), Some([1, 2, 3, 4]));
        assert_eq!(bits.place(), 4);
        assert_eq!(bits.chunk(), None, "three are not four");
        assert_eq!(bits.place(), 4, "and none of them is taken");
        assert_eq!(bits.byte(), Ok(5));
        let mut bits = Bits::new(&[1, 2, 3, 4]);
        assert_eq!(bits.chunk(), Some([1, 2, 3, 4]));
        assert!(bits.ended());
        assert_eq!(bits.chunk(), None);
        assert_eq!(Bits::new(&[]).chunk(), None);
    }

    #[test]
    fn bits_handed_back_are_read_again_from_where_they_were() {
        // Nothing handed back leaves the reader where it is.
        let mut bits = Bits::new(&[0xA5, 0x0F, 0xC3]);
        assert_eq!(bits.bytes(2).map(<[u8]>::len), Ok(2));
        bits.back(0);
        assert_eq!((bits.place(), bits.byte()), (2, Ok(0xC3)));
        // Whole bytes handed back are whole bytes to read.
        bits.back(8);
        assert_eq!((bits.place(), bits.byte()), (2, Ok(0xC3)));
        bits.back(16);
        assert_eq!((bits.place(), bits.byte()), (1, Ok(0x0F)));
        // Three bits handed back leave five of their byte read: the reader
        // stands at that byte, and its next bit is the sixth.
        let mut bits = Bits::new(&[0xA5, 0b0010_0000, 0xC3]);
        assert_eq!(bits.bytes(2).map(<[u8]>::len), Ok(2));
        bits.back(3);
        assert_eq!(bits.place(), 1);
        assert_eq!(bits.bits(3), Ok(0b001));
        assert_eq!(bits.place(), 2);
        // Eleven are a byte and three bits of the one before it.
        let mut bits = Bits::new(&[0b1110_0000, 0x0F, 0xC3]);
        assert_eq!(bits.bytes(2).map(<[u8]>::len), Ok(2));
        bits.back(11);
        assert_eq!(bits.place(), 0);
        assert_eq!(bits.bits(11), Ok(0b0111_1111));
        assert_eq!(bits.place(), 2);
        // Seven leave one bit read, and one leaves seven.
        let mut bits = Bits::new(&[0b0000_0010, 0b1000_0000]);
        assert_eq!(bits.bytes(1).map(<[u8]>::len), Ok(1));
        bits.back(7);
        assert_eq!((bits.place(), bits.bit()), (0, Ok(true)));
        let mut bits = Bits::new(&[0b0000_0010, 0b1000_0000]);
        assert_eq!(bits.bytes(2).map(<[u8]>::len), Ok(2));
        bits.back(1);
        assert_eq!((bits.place(), bits.bit()), (1, Ok(true)));
        assert!(bits.ended());
        // A byte partly read is passed over as any other is.
        let mut bits = Bits::new(&[1, 2, 3]);
        assert_eq!(bits.bytes(2).map(<[u8]>::len), Ok(2));
        bits.back(5);
        bits.align();
        assert_eq!((bits.place(), bits.byte()), (2, Ok(3)));
    }

    #[test]
    fn the_input_is_a_source_read_a_bit_at_a_time() {
        let table = Table::new(Code::new(&[2, 1, 3, 3], true).unwrap(), 2);
        // B is 0, A is 10 and D is 111; then five bits, the first lowest.
        let mut bits = Bits::new(&[0b0111_1010, 0b0000_1011]);
        assert_eq!(bits.symbol(&table), Ok(1));
        assert_eq!(bits.mark(), (0, 1));
        assert_eq!(bits.symbol(&table), Ok(0));
        assert_eq!(bits.symbol(&table), Ok(3));
        assert_eq!(bits.mark(), (0, 6));
        assert_eq!(bits.number(5), Ok(0b01101));
        assert_eq!(bits.mark(), (1, 3));
        assert_eq!(bits.whole().place(), 1);
        // What is left of the second byte is A, and B three times.
        assert_eq!(bits.symbol(&table), Ok(0));
        for _ in 0..3 {
            assert_eq!(bits.symbol(&table), Ok(1));
        }
        assert_eq!(bits.symbol(&table), Err(Kind::Truncated));
        assert_eq!(bits.number(0), Ok(0));
        assert_eq!(bits.number(1), Err(Kind::Truncated));
        // A match is copied a byte at a time here: held where it is built.
        const { assert!(!<Bits<'static> as Source<'static>>::RUNS) };
    }
}
