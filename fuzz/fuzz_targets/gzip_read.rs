//! Any bytes read as gzip never stop the process, within the default
//! limits and small ones. Bytes the fuzzer names are packed here into a
//! member of stored blocks, which is read as them again; that member is
//! then changed a byte at a time and read as any bytes are.
//!
//! What is read keeps its promises. No more bytes come out than the limit
//! on them, nor than the ratio gives for the bytes that went in. A refusal
//! names a kind and a place within the input.
//!
//! Every input is read three times, many bits at once, one bit at a time,
//! and given in pieces cut where the fuzzer says, and the three answer the
//! same bytes or refuse for the same kind at the same place. So that the fuzzer's bytes are read as blocks and not refused as
//! no member, they are read after a header as well, as a block of each
//! packed type.

#![no_main]

use libfuzzer_sys::arbitrary::{self, Arbitrary};
use libfuzzer_sys::fuzz_target;
use lunarlight_gzip::{Error, Limits, Unpacker, read, read_bit_by_bit};
use lunarlight_testkit::crc32;

#[derive(Debug, Arbitrary)]
struct Input {
    raw: Vec<u8>,
    /// What is packed, a block for each part.
    parts: Vec<Vec<u8>>,
    /// Where the packed member is changed, and by which bits.
    changes: Vec<(u16, u8)>,
    /// Where each input is cut into the pieces a stream gives.
    cuts: Vec<u16>,
    output_bytes: u16,
    ratio: u8,
    members: u8,
    empty_blocks: u8,
    name_bytes: u8,
    comment_bytes: u8,
    extra_bytes: u8,
}

/// A member that holds `parts`, each in a stored block of its own, with a
/// name in its header.
fn packed(parts: &[Vec<u8>]) -> (Vec<u8>, Vec<u8>) {
    let mut member = vec![0x1f, 0x8b, 8, 8, 0, 0, 0, 0, 0, 0, b'n', 0];
    let mut whole = Vec::new();
    for part in parts {
        let part = &part[..part.len().min(usize::from(u16::MAX))];
        let length = u16::try_from(part.len()).unwrap();
        member.push(0);
        member.extend_from_slice(&length.to_le_bytes());
        member.extend_from_slice(&(!length).to_le_bytes());
        member.extend_from_slice(part);
        whole.extend_from_slice(part);
    }
    member.extend_from_slice(&[1, 0, 0, 0xff, 0xff]);
    member.extend_from_slice(&crc32(&whole).to_le_bytes());
    member.extend_from_slice(&u32::try_from(whole.len()).unwrap().to_le_bytes());
    (member, whole)
}

/// `raw` after a member's header, its first bits those of a block of
/// `kind`: 1, one packed by the code every reader knows, or 2, one packed
/// by a code of its own.
fn block(raw: &[u8], kind: u8) -> Vec<u8> {
    let mut member = vec![0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 0];
    member.extend_from_slice(raw);
    if let Some(first) = member.get_mut(10) {
        // The bit that says whether a block is the last is the fuzzer's.
        *first = (*first & 0b1111_1001) | (kind << 1);
    }
    member
}

/// What `input` is read as given in the pieces `cuts` make of it.
fn in_pieces(input: &[u8], limits: Limits, cuts: &[u16]) -> Result<Vec<u8>, Error> {
    let mut unpacker = Unpacker::new(limits);
    let mut made = Vec::new();
    let mut from = 0;
    for cut in cuts {
        let cut = usize::from(*cut).clamp(from, input.len());
        made.extend(unpacker.push(&input[from..cut])?);
        from = cut;
    }
    made.extend(unpacker.push(&input[from..])?);
    unpacker.finish()?;
    Ok(made)
}

/// Reads `input` within `limits`, and holds what is read to its promises,
/// to what a bit at a time reads and to what is read in pieces.
fn held(input: &[u8], limits: Limits, cuts: &[u16]) {
    let answer = read(input, limits);
    assert_eq!(answer, read_bit_by_bit(input, limits), "a bit at a time");
    assert_eq!(answer, in_pieces(input, limits, cuts), "in pieces");
    match answer {
        Ok(bytes) => {
            let made = u64::try_from(bytes.len()).unwrap();
            let went = u64::try_from(input.len()).unwrap();
            assert!(made <= limits.most_output_bytes());
            assert!(made <= limits.most_ratio().saturating_mul(went));
            assert!(input.len() >= 18);
        }
        Err(error) => {
            assert_ne!(error.kind(), "");
            assert_ne!(error.to_string(), "");
            assert!(error.place() <= input.len(), "{error}");
        }
    }
}

fuzz_target!(|input: Input| {
    let small = Limits::new()
        .output_bytes(u64::from(input.output_bytes))
        .ratio(u64::from(input.ratio))
        .members(usize::from(input.members))
        .empty_blocks(usize::from(input.empty_blocks))
        .name_bytes(usize::from(input.name_bytes))
        .comment_bytes(usize::from(input.comment_bytes))
        .extra_bytes(usize::from(input.extra_bytes));
    let (mut member, whole) = packed(&input.parts);
    // A stored block holds no more than went in, so a ratio of 1 takes it,
    // and any part may be empty.
    let any = Limits::new().ratio(1).empty_blocks(usize::MAX);
    assert_eq!(read(&member, any), Ok(whole));
    for (at, bits) in &input.changes {
        let at = usize::from(*at) % member.len();
        member[at] ^= bits;
    }
    let fixed = block(&input.raw, 1);
    let own = block(&input.raw, 2);
    for bytes in [&input.raw, &member, &fixed, &own] {
        held(bytes, Limits::new(), &input.cuts);
        held(bytes, small, &input.cuts);
    }
});
