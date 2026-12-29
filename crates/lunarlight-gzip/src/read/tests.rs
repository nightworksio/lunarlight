use lunarlight_testkit::vectors::unhex;

use super::*;
use crate::Kind;

/// "hello" in one stored block, as zlib packs it at level 0.
const STORED: &str = "1f8b0800000000000000010500faff68656c6c6f86a6103605000000";

/// "hello hello hello" packed by the code every reader knows.
const FIXED: &str = "1f8b0800000000000000cb48cdc9c957c84090008088f9e511000000";

/// The first 400 bytes of a sentence said over and over, packed by a code
/// of its own.
const OWN: &str = concat!(
    "1f8b08000000000000002bc94855282ccd4cce56482aca2fcf5348cbaf50c82acd2d",
    "2856c82f4b2d5228014ae72456552aa4e4a75b8379a38a69aa1800f0d6cd7690010000"
);

/// Thirteen letters and five matches, packed by a code of its own in
/// which the letters have codes of one bit to thirteen, the end of the
/// block one of fourteen, and the two lengths of a match ones of fifteen;
/// the distances have codes of one bit to fifteen. Some are in the tables
/// the reader looks ahead in, to their last place, and some are past them.
const LONG: &str = concat!(
    "1f8b0800000000000000edef01902449922449020000000000000000000000000000",
    "00000000000000000000000000000000000000000000000000000000000000000000",
    "128b9a4756cf02000000000000000000000000000000000000000000000000000000",
    "00000000000000000000000000000000000000000000000000000000000000000000",
    "0000000000000000000000dc03000000000000000000000000c023b1a87964f5ecfd",
    "6bf7bedfdfbffffef77fffefffe7fffffdfffdfefffdfffffffeffff3fe0dfff076c",
    "67ed871c020000",
);

fn packed(hex: &str) -> Vec<u8> {
    unhex(hex).unwrap()
}

/// What the reader answers, which is what the one that reads a bit at a
/// time answers: every input a test reads is read by both.
fn read(input: &[u8], limits: Limits) -> Result<Vec<u8>, Error> {
    let answer = super::read(input, limits);
    assert_eq!(answer, read_bit_by_bit(input, limits), "a bit at a time");
    answer
}

/// Why `input` is refused within `limits`, and where.
fn refused(input: &[u8], limits: Limits) -> (Kind, usize) {
    let error = read(input, limits).unwrap_err();
    (error.reason(), error.place())
}

/// A member that holds "hello" stored, after a header with `flags` and
/// `fields` after its ten bytes.
fn member(flags: u8, fields: &[u8]) -> Vec<u8> {
    let mut member = vec![0x1f, 0x8b, 8, flags, 0, 0, 0, 0, 0, 0];
    member.extend_from_slice(fields);
    member.extend_from_slice(&packed(STORED)[10..]);
    member
}

#[test]
fn a_block_of_each_type_is_read_as_what_was_packed() {
    let own = Limits::new();
    assert_eq!(read(&packed(STORED), own).unwrap(), b"hello");
    assert_eq!(read(&packed(FIXED), own).unwrap(), b"hello hello hello");
    let said = "the quick brown fox jumps over the lazy dog; ".repeat(9);
    assert_eq!(read(&packed(OWN), own).unwrap(), &said.as_bytes()[..400]);
}

#[test]
fn members_one_after_the_other_are_one_file_within_the_limit_on_them() {
    let two = [packed(STORED), packed(FIXED)].concat();
    let limits = Limits::new();
    assert_eq!(read(&two, limits).unwrap(), b"hellohello hello hello");
    assert_eq!(read(&two, limits.members(2)).unwrap().len(), 22);
    assert_eq!(
        refused(&two, limits.members(1)),
        (Kind::TooManyMembers { most: 1 }, 28)
    );
    assert_eq!(
        refused(&two, limits.members(0)),
        (Kind::TooManyMembers { most: 0 }, 0)
    );
    // What follows a member is a member.
    let mut followed = packed(STORED);
    followed.extend_from_slice(b"\0\0");
    assert_eq!(refused(&followed, limits), (Kind::Magic, 30));
    followed.pop();
    assert_eq!(refused(&followed, limits), (Kind::Truncated, 28));
    // A match reaches no further back than its own member's first byte:
    // one byte and a match of three from one back, after a member.
    let again = packed("1f8b08000000000000004b04020045e598ad04000000");
    assert_eq!(read(&again, limits).unwrap(), b"aaaa");
    let reaching = packed("1f8b08000000000000000302000000000000000000");
    assert_eq!(
        refused(&[packed(STORED), reaching].concat(), limits).0,
        Kind::Distance
    );
}

#[test]
fn no_more_bytes_come_out_than_the_limit_or_than_the_ratio_gives() {
    let stored = packed(STORED);
    let fixed = packed(FIXED);
    let limits = Limits::new();
    assert_eq!(read(&stored, limits.output_bytes(5)).unwrap(), b"hello");
    assert_eq!(
        refused(&stored, limits.output_bytes(4)),
        (Kind::TooLarge { most: 4 }, 15)
    );
    assert_eq!(read(&fixed, limits.output_bytes(17)).unwrap().len(), 17);
    assert_eq!(
        refused(&fixed, limits.output_bytes(16)).0,
        Kind::TooLarge { most: 16 }
    );
    assert_eq!(
        refused(&fixed, limits.output_bytes(5)).0,
        Kind::TooLarge { most: 5 }
    );
    assert_eq!(
        refused(&stored, limits.output_bytes(0)),
        (Kind::TooLarge { most: 0 }, 15)
    );
    // The ratio is of all that went in: 28 bytes, so a ratio of 1 lets 28
    // out, and one of none lets none.
    assert_eq!(read(&fixed, limits.ratio(1)).unwrap().len(), 17);
    assert_eq!(
        refused(&stored, limits.ratio(0)),
        (Kind::Ratio { most: 0 }, 15)
    );
    // Whichever bound is less is the one said, and the size where both
    // are the same.
    let same = limits.ratio(1).output_bytes(28);
    assert_eq!(read(&fixed, same).unwrap().len(), 17);
    let big = [0_u8; 40];
    let mut zeros = vec![0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 0, 1, 40, 0, 0xd7, 0xff];
    zeros.extend_from_slice(&big);
    zeros.extend_from_slice(&[0, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(zeros.len(), 63);
    assert_eq!(
        refused(&zeros, limits.output_bytes(63).ratio(0)).0,
        Kind::Ratio { most: 0 }
    );
    assert_eq!(
        refused(&zeros, limits.output_bytes(39).ratio(1)).0,
        Kind::TooLarge { most: 39 }
    );
    assert_eq!(
        refused(&zeros, limits.output_bytes(0).ratio(0)).0,
        Kind::TooLarge { most: 0 }
    );
}

#[test]
fn a_header_is_gzip_s_packed_by_deflate_with_no_flag_that_means_nothing() {
    let limits = Limits::new();
    let mut other = packed(STORED);
    other[1] = 0x8c;
    assert_eq!(refused(&other, limits), (Kind::Magic, 2));
    let mut other = packed(STORED);
    other[0] = 0x1e;
    assert_eq!(refused(&other, limits), (Kind::Magic, 2));
    let mut other = packed(STORED);
    other[2] = 9;
    assert_eq!(refused(&other, limits), (Kind::Method, 3));
    for flag in [0x20, 0x40, 0x80] {
        assert_eq!(refused(&member(flag, b""), limits), (Kind::Flags, 4));
    }
    // That it is text is said and means nothing here; when, how hard and
    // where it was packed are read past.
    assert_eq!(read(&member(0x01, b""), limits).unwrap(), b"hello");
    let mut dated = packed(STORED);
    dated[4..10].copy_from_slice(&[0xFF; 6]);
    assert_eq!(read(&dated, limits).unwrap(), b"hello");
}

#[test]
fn an_extra_field_a_name_and_a_comment_are_read_past_within_their_limits() {
    let limits = Limits::new();
    let all = member(0x1c, b"\x03\0abcname\0a comment\0");
    assert_eq!(read(&all, limits).unwrap(), b"hello");
    let tight = limits.extra_bytes(3).name_bytes(4).comment_bytes(9);
    assert_eq!(read(&all, tight).unwrap(), b"hello");
    assert_eq!(
        refused(&all, tight.extra_bytes(2)),
        (Kind::ExtraTooLong { most: 2 }, 12)
    );
    assert_eq!(
        refused(&all, tight.name_bytes(3)),
        (Kind::NameTooLong { most: 3 }, 19)
    );
    assert_eq!(
        refused(&all, tight.comment_bytes(8)),
        (Kind::CommentTooLong { most: 8 }, 29)
    );
    // Each alone, and in the order gzip has them.
    assert_eq!(
        read(&member(0x04, b"\0\0"), limits.extra_bytes(0)).unwrap(),
        b"hello"
    );
    assert_eq!(
        read(&member(0x08, b"\0"), limits.name_bytes(0)).unwrap(),
        b"hello"
    );
    assert_eq!(
        read(&member(0x10, b"\0"), limits.comment_bytes(0)).unwrap(),
        b"hello"
    );
    assert_eq!(
        refused(&member(0x08, b"n\0"), limits.name_bytes(0)),
        (Kind::NameTooLong { most: 0 }, 11)
    );
    assert_eq!(
        read(&member(0x10, b"c\0"), limits.name_bytes(0)).unwrap(),
        b"hello",
        "a comment is not held to the name's limit"
    );
    assert_eq!(
        refused(&member(0x10, b"c\0"), limits.comment_bytes(0)),
        (Kind::CommentTooLong { most: 0 }, 11)
    );
    // One that does not end is cut short.
    assert_eq!(
        refused(&[0x1f, 0x8b, 8, 8, 0, 0, 0, 0, 0, 0, b'n'], limits).0,
        Kind::Truncated
    );
    assert_eq!(
        refused(&[0x1f, 0x8b, 8, 4, 0, 0, 0, 0, 0, 0, 9, 0, 1], limits).0,
        Kind::Truncated
    );
}

#[test]
fn a_header_s_own_checksum_is_held_where_it_has_one() {
    let limits = Limits::new();
    // The lower half of the CRC-32 of the ten bytes before it, and of
    // those and a name.
    let plain = member(0x02, &[0x1d, 0x26]);
    assert_eq!(read(&plain, limits).unwrap(), b"hello");
    assert_eq!(
        refused(&member(0x02, &[0x1c, 0x26]), limits),
        (Kind::HeaderChecksum, 12)
    );
    assert_eq!(
        refused(&member(0x02, &[0x1d, 0x27]), limits),
        (Kind::HeaderChecksum, 12)
    );
    let named = member(0x0a, b"n\0\x7a\x8a");
    assert_eq!(read(&named, limits).unwrap(), b"hello");
    // It is of its own member's header, not of all that was read.
    assert_eq!(
        read(&[packed(STORED), plain].concat(), limits).unwrap(),
        b"hellohello"
    );
}

#[test]
fn what_comes_out_is_held_to_the_member_s_crc_and_size() {
    let limits = Limits::new();
    let whole = packed(STORED);
    for at in 20..24 {
        let mut other = whole.clone();
        other[at] ^= 1;
        assert_eq!(refused(&other, limits), (Kind::Checksum, 24), "{at}");
    }
    for at in 24..28 {
        let mut other = whole.clone();
        other[at] ^= 0x80;
        assert_eq!(refused(&other, limits), (Kind::Size, 28), "{at}");
    }
    let mut other = whole.clone();
    other[15] = b'j';
    assert_eq!(refused(&other, limits), (Kind::Checksum, 24));
    // A stored block's length is said twice, the second time turned.
    let mut other = whole.clone();
    other[13] = 0xfb;
    assert_eq!(refused(&other, limits), (Kind::StoredLength, 15));
    let mut other = whole;
    other[10] = 0x07;
    assert_eq!(refused(&other, limits), (Kind::BlockType, 10));
}

/// A member of `stored` blocks that hold nothing and are stored, and then
/// `fixed` that are packed by the code every reader knows.
fn nothing(stored: usize, fixed: usize) -> Vec<u8> {
    let mut member = vec![0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 0];
    for block in 1..=stored {
        let last = u8::from(block == stored && fixed == 0);
        member.extend_from_slice(&[last, 0, 0, 0xff, 0xff]);
    }
    // Whether it is the last, the two bits of its type, lowest first, and
    // the seven bits of the symbol that ends a block: ten bits a block,
    // one after the other with no byte's end between them.
    let mut bits: Vec<bool> = Vec::new();
    for block in 1..=fixed {
        bits.extend([block == fixed, true, false]);
        bits.extend([false; 7]);
    }
    for byte in bits.chunks(8) {
        let places = byte.iter().enumerate();
        member.push(places.fold(0, |byte, (place, bit)| byte | (u8::from(*bit) << place)));
    }
    member.extend_from_slice(&[0; 8]);
    member
}

#[test]
fn blocks_that_hold_nothing_are_counted_and_no_more_read_than_the_limit() {
    let limits = Limits::new();
    for member in [nothing(3, 0), nothing(0, 3), nothing(2, 1)] {
        assert_eq!(read(&member, limits.empty_blocks(3)).unwrap(), b"");
        assert_eq!(read(&member, limits.empty_blocks(4)).unwrap(), b"");
        assert_eq!(
            refused(&member, limits.empty_blocks(2)).0,
            Kind::TooManyEmptyBlocks { most: 2 }
        );
    }
    // It is refused at the block that is one too many.
    assert_eq!(
        refused(&nothing(3, 0), limits.empty_blocks(2)),
        (Kind::TooManyEmptyBlocks { most: 2 }, 25)
    );
    assert_eq!(
        refused(&nothing(0, 1), limits.empty_blocks(0)),
        (Kind::TooManyEmptyBlocks { most: 0 }, 11)
    );
    // They are counted in all members together.
    let two = [nothing(2, 0), nothing(0, 2)].concat();
    assert_eq!(read(&two, limits.empty_blocks(4)).unwrap(), b"");
    assert_eq!(
        refused(&two, limits.empty_blocks(3)).0,
        Kind::TooManyEmptyBlocks { most: 3 }
    );
    // A block that holds a byte is not one of them.
    assert_eq!(
        read(&packed(STORED), limits.empty_blocks(0)).unwrap(),
        b"hello"
    );
    assert_eq!(
        read(&packed(FIXED), limits.empty_blocks(0)).unwrap().len(),
        17
    );
    assert_eq!(
        read(&packed(OWN), limits.empty_blocks(0)).unwrap().len(),
        400
    );
    let after = [packed(STORED), nothing(1, 0)].concat();
    assert_eq!(
        refused(&after, limits.empty_blocks(0)).0,
        Kind::TooManyEmptyBlocks { most: 0 }
    );
}

#[test]
fn bytes_that_end_anywhere_before_the_member_does_are_cut_short() {
    for hex in [STORED, FIXED, OWN, LONG] {
        let whole = packed(hex);
        for cut in 0..whole.len() {
            let (kind, place) = refused(&whole[..cut], Limits::new());
            assert_eq!(kind, Kind::Truncated, "{cut}");
            assert!(place <= cut, "{cut}");
        }
    }
}

#[test]
fn codes_longer_than_a_table_looks_ahead_are_read_as_the_short_ones_are() {
    let long = packed(LONG);
    let said = read(&long, Limits::new()).unwrap();
    assert_eq!(said.len(), 540);
    assert!(said.starts_with(b"abcdefghijklmmmmijklmmmmijklmmmm"));
    assert!(said.ends_with(b"mmji"));
    // Read after another member, the bits ahead are its own.
    let two = [packed(FIXED), long.clone(), packed(STORED)].concat();
    assert_eq!(read(&two, Limits::new()).unwrap().len(), 17 + 540 + 5);
}

#[test]
fn a_match_that_would_pass_the_bound_is_refused_before_its_first_byte() {
    let bound = |most: usize| Limits::new().output_bytes(u64::try_from(most).unwrap());
    for hex in [STORED, FIXED, OWN, LONG] {
        let whole = packed(hex);
        let all = read(&whole, Limits::new()).unwrap().len();
        for most in 0..all {
            let limits = bound(most);
            let most = limits.most_output_bytes();
            assert_eq!(refused(&whole, limits).0, Kind::TooLarge { most });
        }
        assert_eq!(read(&whole, bound(all)).unwrap().len(), all);
    }
    // Thirteen letters, a match of 3 and one of 258: each is refused
    // where its length and distance are read, however far into it the
    // bound is, and a letter where its code is.
    let long = packed(LONG);
    let place = |most: usize| refused(&long, bound(most)).1;
    assert_eq!((place(0), place(12)), (170, 181));
    assert_eq!((place(13), place(15)), (183, 183));
    assert_eq!((place(16), place(273)), (186, 186));
    assert_eq!((place(274), place(276)), (189, 189));
    assert_eq!(place(277), 193);
}

#[test]
fn a_changed_bit_anywhere_is_answered_the_same_by_both_readers() {
    let small = Limits::new().output_bytes(9).ratio(1);
    for hex in [STORED, FIXED, OWN, LONG] {
        let whole = packed(hex);
        for bit in 0..whole.len() * 8 {
            let mut changed = whole.clone();
            changed[bit / 8] ^= 1 << (bit % 8);
            let answer = read(&changed, Limits::new());
            // A bit that says nothing, such as one of the time a member
            // was packed at, changes nothing of what is read.
            assert!(answer.is_err() || answer == read(&whole, Limits::new()));
            let within = read(&changed, small);
            assert!(within.is_err() || within == answer, "{bit}");
        }
    }
}
