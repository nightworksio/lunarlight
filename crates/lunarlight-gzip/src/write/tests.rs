use super::*;
use crate::{Limits, read, read_bit_by_bit};

/// A small text with matches in it.
const TEXT: &[u8] = b"one line\none line\none line, and another\n";

/// Reads `packed`, however many times larger than it what it holds is.
fn unpacked(packed: &[u8]) -> Vec<u8> {
    let limits = Limits::new().ratio(u64::MAX);
    let bytes = read(packed, limits);
    assert_eq!(bytes, read_bit_by_bit(packed, limits));
    bytes.unwrap()
}

/// Bytes in no order a match is found in.
fn mixed(length: usize) -> Vec<u8> {
    let mut chance = lunarlight_testkit::Seeded::new(7);
    (0..length)
        .map(|_| u8::try_from(chance.below(256)).unwrap())
        .collect()
}

#[test]
fn a_member_says_neither_when_nor_where_it_was_made() {
    // Worked out by a second implementation, and read by zlib.
    let nothing = [
        0x1F, 0x8B, 8, 0, 0, 0, 0, 0, 0, 0xFF, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    ];
    assert_eq!(write(b""), nothing);
    let hello = [
        0x1F, 0x8B, 8, 0, 0, 0, 0, 0, 0, 0xFF, 0xCB, 0x48, 0xCD, 0xC9, 0xC9, 0x07, 0x00, 0x86,
        0xA6, 0x10, 0x36, 5, 0, 0, 0,
    ];
    assert_eq!(write(b"hello"), hello);
}

#[test]
fn what_is_written_is_read_again_however_long_it_is() {
    for length in [
        0,
        1,
        2,
        3,
        4,
        257,
        258,
        259,
        600,
        BLOCK - 1,
        BLOCK,
        BLOCK + 1,
        3 * BLOCK,
    ] {
        for bytes in [
            vec![b'a'; length],
            mixed(length),
            TEXT.iter().copied().cycle().take(length).collect(),
        ] {
            let packed = write(&bytes);
            assert_eq!(unpacked(&packed), bytes, "{length}");
            let most = length + 20 + 6 * length.div_ceil(BLOCK);
            assert!(packed.len() <= most, "{length} bytes are {}", packed.len());
        }
    }
}

#[test]
fn pieces_are_the_gzip_of_the_whole() {
    let whole: Vec<u8> = TEXT.iter().copied().cycle().take(2 * BLOCK + 9).collect();
    let packed = write(&whole);
    for size in [1, 7, BLOCK - 1, BLOCK, BLOCK + 1, whole.len()] {
        let mut gzip = Packer::new();
        let mut pieces = Vec::new();
        for piece in whole.chunks(size) {
            pieces.extend(gzip.push(piece));
            pieces.extend(gzip.push(b""));
        }
        pieces.extend(gzip.finish());
        assert_eq!(pieces, packed, "in pieces of {size}");
    }
}

#[test]
fn a_whole_block_is_packed_as_it_is_made_whole_and_no_sooner() {
    let mut gzip = Packer::default();
    assert_eq!(gzip.push(&mixed(BLOCK - 1)), HEADER);
    assert_eq!(gzip.waiting().len(), BLOCK - 1);
    assert_ne!(gzip.push(b"a"), b"");
    assert_eq!(gzip.waiting(), b"");
    // What a match may reach back to is kept, and what is before it is
    // forgotten once twice as much is there.
    let _ = gzip.push(&mixed(BLOCK));
    assert_eq!(gzip.window.len(), MOST_KEPT);
    let _ = gzip.push(&mixed(BLOCK));
    assert_eq!(gzip.window.len(), WINDOW);
}

#[test]
fn a_stream_that_flushes_each_byte_is_read_again_and_kept_within_its_bound() {
    // After two blocks, so that the window is full and the first flush cuts
    // it.
    let whole = TEXT.iter().copied().cycle().take(2 * BLOCK + 2_000);
    let bytes: Vec<u8> = whole.collect();
    let (blocks, rest) = bytes.split_at(2 * BLOCK);
    let mut gzip = Packer::new();
    let mut packed = gzip.push(blocks);
    assert_eq!(gzip.window.len(), MOST_KEPT);
    for byte in rest {
        packed.extend(gzip.push(std::slice::from_ref(byte)));
        packed.extend(gzip.flush());
    }
    assert_eq!(gzip.window.len(), WINDOW + 1_999);
    packed.extend(gzip.finish());
    assert_eq!(unpacked(&packed), bytes);
}

#[test]
fn a_flush_answers_all_that_went_in_and_nothing_where_nothing_did() {
    let mut gzip = Packer::new();
    let mut packed = gzip.push(b"hi");
    assert_eq!(packed, HEADER);
    let flushed = gzip.flush();
    assert_eq!(flushed, [0xCA, 0xC8, 0x04, 0, 0, 0, 0xFF, 0xFF]);
    assert_eq!(gzip.flush(), b"");
    packed.extend(flushed);
    packed.extend(gzip.push(b"!"));
    packed.extend(gzip.finish());
    assert_eq!(unpacked(&packed), b"hi!");
    assert_eq!(Packer::new().flush(), HEADER);
}

#[test]
fn a_flush_answers_the_last_bits_of_a_block_made_whole_before_it() {
    let zeros = vec![0; BLOCK];
    let mut gzip = Packer::new();
    let mut packed = gzip.push(&zeros);
    let flushed = gzip.flush();
    assert!(flushed.ends_with(&[0, 0, 0xFF, 0xFF]), "{flushed:?}");
    packed.extend(flushed);
    assert_eq!(gzip.flush(), b"");
    packed.extend(gzip.finish());
    assert_eq!(unpacked(&packed), zeros);
}

#[test]
fn a_packer_shows_none_of_what_it_holds() {
    let mut gzip = Packer::new();
    let _ = gzip.push(b"hunter2");
    assert_eq!(format!("{gzip:?}"), "Packer { waiting: 7, .. }");
}
