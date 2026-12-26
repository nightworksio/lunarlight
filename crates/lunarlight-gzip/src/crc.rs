//! CRC-32, as gzip checks a header and what a member holds.

/// The polynomial of CRC-32, its bits in the order the sum takes them.
const POLYNOMIAL: u32 = 0xEDB8_8320;

/// What each byte does to a sum: the table a CRC-32 is told a byte at a
/// time with.
pub(crate) struct Crc {
    table: [u32; 256],
}

impl Crc {
    pub(crate) fn new() -> Self {
        let table = std::array::from_fn(|byte| {
            // An array of 256 is counted by numbers a `u32` holds.
            let start = u32::try_from(byte).unwrap_or_default();
            (0..8).fold(start, |sum, _| {
                if sum & 1 == 1 {
                    (sum >> 1) ^ POLYNOMIAL
                } else {
                    sum >> 1
                }
            })
        });
        Self { table }
    }

    /// The CRC-32 of `bytes`.
    pub(crate) fn of(&self, bytes: &[u8]) -> u32 {
        self.after(0, bytes)
    }

    /// The CRC-32 of the bytes `sum` is of and `bytes` after them: a file
    /// that comes in pieces is summed a piece at a time, from 0.
    pub(crate) fn after(&self, sum: u32, bytes: &[u8]) -> u32 {
        !bytes.iter().fold(!sum, |sum, byte| {
            let [low, ..] = sum.to_le_bytes();
            // A byte is a place in a table of 256.
            let turned = self.table.get(usize::from(low ^ byte)).copied();
            turned.unwrap_or_default() ^ (sum >> 8)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sum_is_the_one_every_crc_32_gives() {
        let crc = Crc::new();
        assert_eq!(crc.of(b""), 0);
        assert_eq!(crc.of(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc.of(b"a"), 0xE8B7_BE43);
        assert_eq!(crc.of(&[0]), 0xD202_EF8D);
        assert_eq!(crc.of(&[0xFF; 4]), 0xFFFF_FFFF);
        assert_eq!(
            crc.of(b"The quick brown fox jumps over the lazy dog"),
            0x414F_A339
        );
        let half = crc.after(0, b"12345");
        assert_eq!(crc.after(half, b"6789"), 0xCBF4_3926);
        assert_eq!(crc.after(half, b""), half);
        assert_eq!(crc.table[0], 0);
        assert_eq!(crc.table[1], 0x7707_3096);
        assert_eq!(crc.table[255], 0x2D02_EF8D);
    }
}
