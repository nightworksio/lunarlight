//! CRC-32 told a bit at a time, for the test of a file that holds one.

/// The polynomial of CRC-32, its bits in the order the sum takes them.
const POLYNOMIAL: u32 = 0xEDB8_8320;

/// The CRC-32 of `bytes`, as gzip, zip and PNG hold it.
///
/// A test that packs a file writes this sum into it, and a reader's own
/// sum is held to it: this one takes a bit at a time and keeps no table,
/// so it shares no step with a reader that looks a byte up in one.
///
/// ```
/// use lunarlight_testkit::crc32;
///
/// assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
/// ```
#[must_use]
pub fn crc32(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(u32::MAX, |sum, byte| {
        (0..8).fold(sum ^ u32::from(*byte), |sum, _| {
            if sum & 1 == 1 {
                (sum >> 1) ^ POLYNOMIAL
            } else {
                sum >> 1
            }
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sum_is_the_one_every_crc_32_gives() {
        assert_eq!(crc32(b""), 0);
        assert_eq!(crc32(b"a"), 0xE8B7_BE43);
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(
            crc32(b"The quick brown fox jumps over the lazy dog"),
            0x414F_A339
        );
    }

    #[test]
    fn each_byte_and_its_place_change_the_sum() {
        assert_ne!(crc32(b"ab"), crc32(b"ba"));
        assert_ne!(crc32(&[0]), crc32(&[0, 0]));
    }
}
