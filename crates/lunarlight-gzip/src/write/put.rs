//! Bits written into bytes, each byte filled from its lowest bit up, as
//! deflate packs them (RFC 1951, section 3.1.1).

/// Bytes written a run of bits at a time.
pub(super) struct Put {
    bytes: Vec<u8>,
    /// The bits no whole byte is made of yet, the first the lowest.
    held: u32,
    /// How many there are: fewer than eight between two writes.
    count: u8,
}

impl Put {
    /// What is written after `bytes`.
    pub(super) fn after(bytes: &[u8]) -> Self {
        Self {
            bytes: bytes.to_vec(),
            held: 0,
            count: 0,
        }
    }

    /// Writes the `count` low bits of `value`, the lowest first. `value`
    /// has no bit set above them, and there are at most sixteen.
    pub(super) fn bits(&mut self, value: u16, count: u8) {
        // Seven bits held and sixteen more are 23, which 32 hold.
        self.held |= u32::from(value) << self.count;
        let count = self.count.saturating_add(count);
        let whole = count >> 3;
        let ready = self.held.to_le_bytes();
        self.bytes
            .extend(ready.iter().take(usize::from(whole)).copied());
        self.held >>= whole << 3;
        self.count = count & 7;
    }

    /// Whether every bit written is in a whole byte.
    pub(super) const fn is_whole(&self) -> bool {
        self.count == 0
    }

    /// Fills the byte that is begun, where one is, with zeros.
    pub(super) fn align(&mut self) {
        self.bits(0, 8_u8.saturating_sub(self.count) & 7);
    }

    /// Writes `bytes` as they are, after the whole bytes there are.
    pub(super) fn bytes(&mut self, bytes: &[u8]) {
        self.bytes.extend_from_slice(bytes);
    }

    /// The whole bytes written since this was last asked.
    pub(super) fn ready(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bits_fill_each_byte_from_its_lowest_up() {
        let mut put = Put::after(&[7]);
        put.bits(1, 1);
        assert_eq!(put.ready(), [7]);
        assert!(!put.is_whole());
        put.bits(0b10, 2);
        put.bits(0b1_0110, 5);
        assert_eq!(put.ready(), [0b1011_0101]);
        assert!(put.is_whole());
        // Seven bits held and sixteen more are two bytes, and seven bits.
        put.bits(0x7F, 7);
        put.bits(0x8001, 16);
        assert_eq!(put.ready(), [0xFF, 0x00]);
        put.align();
        assert_eq!(put.ready(), [0x40]);
        // Where no byte is begun there is none to fill.
        put.align();
        put.bytes(&[1, 2]);
        assert_eq!(put.ready(), [1, 2]);
        assert_eq!(put.ready(), Vec::<u8>::new());
    }
}
