//! A file packed beforehand, once, as small as each coding makes it.

use brotli::enc::BrotliEncoderParams;
use lunarlight_spa::Coding;

/// `bytes` packed in `coding`, or nothing where that is no smaller: a picture
/// is packed already, and a client that is sent it as it is unpacks nothing.
pub(crate) fn packed(coding: Coding, bytes: &[u8]) -> Option<Vec<u8>> {
    let packed = if coding == Coding::Brotli {
        brotli(bytes)
    } else {
        (coding == Coding::Gzip).then(|| lunarlight_gzip::write(bytes))
    };
    packed.filter(|packed| packed.len() < bytes.len())
}

/// `bytes` in brotli, the way it packs unless it is told: as hard as it
/// works, since a file is packed once and read by every visitor, and looking
/// back 4 MiB, the most every browser reads without being told.
fn brotli(bytes: &[u8]) -> Option<Vec<u8>> {
    let how = BrotliEncoderParams::default();
    let (mut read, mut packed) = (bytes, Vec::new());
    // Both ends are memory, which does not fail.
    brotli::BrotliCompress(&mut read, &mut packed, &how).ok()?;
    Some(packed)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What brotli's own reader reads of `packed`.
    fn unpacked(packed: &[u8]) -> Vec<u8> {
        let (mut read, mut bytes) = (packed, Vec::new());
        brotli::BrotliDecompress(&mut read, &mut bytes).unwrap();
        bytes
    }

    #[test]
    fn a_file_is_packed_the_same_each_time_and_read_back() {
        let text = "a page of notes, and another page of notes. ".repeat(40);
        for coding in Coding::ALL {
            let once = packed(coding, text.as_bytes()).unwrap();
            assert!(once.len() < 200, "{}: {}", coding.name(), once.len());
            assert_eq!(packed(coding, text.as_bytes()), Some(once));
        }
        let brotli = packed(Coding::Brotli, text.as_bytes()).unwrap();
        assert_eq!(unpacked(&brotli), text.as_bytes());
        let gzip = packed(Coding::Gzip, text.as_bytes()).unwrap();
        assert!(gzip.starts_with(b"\x1f\x8b"));
    }

    #[test]
    fn brotli_packs_as_hard_as_it_works_within_the_window_of_every_browser() {
        let how = BrotliEncoderParams::default();
        assert_eq!((how.quality, how.lgwin), (11, 22));
    }

    #[test]
    fn a_file_that_packs_no_smaller_is_left_as_it_is() {
        for coding in Coding::ALL {
            assert_eq!(packed(coding, b""), None);
            assert_eq!(packed(coding, b"a()"), None);
        }
        // Nor is one that packs to just as many bytes.
        let gzip = |text: &String| lunarlight_gzip::write(text.as_bytes()).len();
        let same = (1..64)
            .map(|count| "a".repeat(count))
            .find(|text| gzip(text) == text.len());
        assert_eq!(packed(Coding::Gzip, same.unwrap().as_bytes()), None);
    }
}
