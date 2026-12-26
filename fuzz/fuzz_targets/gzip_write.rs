//! Any pieces written as gzip are read again as what went in, by the reader
//! that takes many bits at once and by the one that takes them one at a
//! time.
//!
//! The gzip is the same however the bytes were cut, and is no longer than
//! the writer says. A flush may come anywhere: what is answered up to it
//! ends on a whole byte with every byte that went in, so a member that is
//! ended there reads as them.

#![no_main]

use libfuzzer_sys::arbitrary::{self, Arbitrary};
use libfuzzer_sys::fuzz_target;
use lunarlight_gzip::{Limits, Packer, read, read_bit_by_bit, write};
use lunarlight_testkit::crc32;

#[derive(Debug, Arbitrary)]
struct Piece {
    bytes: Vec<u8>,
    /// How many times over the bytes go in, so that a few of the fuzzer's
    /// make a block whole.
    times: u8,
    flushed: bool,
}

/// The most bytes one input packs: enough for three blocks.
const MOST: usize = 100_000;

/// Reads `packed` as `whole`, both ways.
fn held(packed: &[u8], whole: &[u8]) {
    let any = Limits::new().ratio(u64::MAX).empty_blocks(usize::MAX);
    assert_eq!(read(packed, any).as_deref(), Ok(whole));
    assert_eq!(read_bit_by_bit(packed, any).as_deref(), Ok(whole));
}

/// `packed`, which ends on a whole byte, with a last block of nothing and
/// the end of a member that holds `whole`.
fn ended(packed: &[u8], whole: &[u8]) -> Vec<u8> {
    let mut packed = packed.to_vec();
    packed.extend_from_slice(&[1, 0, 0, 0xff, 0xff]);
    packed.extend_from_slice(&crc32(whole).to_le_bytes());
    packed.extend_from_slice(&u32::try_from(whole.len()).unwrap().to_le_bytes());
    packed
}

fuzz_target!(|pieces: Vec<Piece>| {
    let mut packer = Packer::new();
    let (mut packed, mut whole) = (Vec::new(), Vec::new());
    let mut flushed = false;
    for piece in &pieces {
        let bytes = piece.bytes.repeat(usize::from(piece.times));
        let bytes = &bytes[..bytes.len().min(MOST - whole.len())];
        packed.extend(packer.push(bytes));
        whole.extend_from_slice(bytes);
        if piece.flushed {
            flushed = true;
            packed.extend(packer.flush());
            held(&ended(&packed, &whole), &whole);
        }
    }
    packed.extend(packer.finish());
    held(&packed, &whole);
    let at_once = write(&whole);
    assert!(at_once.len() <= whole.len() + 20 + 6 * whole.len().div_ceil(1 << 15));
    if !flushed {
        assert_eq!(packed, at_once);
    }
});
