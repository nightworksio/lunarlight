use lunarlight_testkit::Seeded;
use lunarlight_testkit::vectors::unhex;

use super::*;
use crate::{Packer, read, read_bit_by_bit, write};

/// "hello" in one stored block, as zlib packs it at level 0.
const STORED: &str = "1f8b0800000000000000010500faff68656c6c6f86a6103605000000";

/// "hello hello hello" packed by the code every reader knows.
const FIXED: &str = "1f8b0800000000000000cb48cdc9c957c84090008088f9e511000000";

/// What `input` is read as given in the pieces `cuts` make of it, its bits
/// read as `by` says.
fn in_pieces(input: &[u8], limits: Limits, by: By, cuts: &[usize]) -> Result<Vec<u8>, Error> {
    let mut unpacker = Unpacker::by(limits, by);
    let mut made = Vec::new();
    let mut from = 0;
    for cut in cuts.iter().copied().chain([input.len()]) {
        made.extend(unpacker.push(&input[from..cut])?);
        from = cut;
    }
    unpacker.finish()?;
    Ok(made)
}

/// What `read` answers of `input`, which is what each reader answers of
/// it in two pieces cut wherever, one piece of `step` bytes after another,
/// and a byte at a time where `bytes` says.
fn same(input: &[u8], limits: Limits, step: usize, bytes: bool) -> Result<Vec<u8>, Error> {
    let whole = read(input, limits);
    assert_eq!(read_bit_by_bit(input, limits), whole);
    for by in [By::Window, By::Bit] {
        assert_eq!(in_pieces(input, limits, by, &[]), whole, "whole");
        for cut in (0..=input.len()).step_by(step) {
            assert_eq!(in_pieces(input, limits, by, &[cut]), whole, "{cut}");
        }
        let steps: Vec<usize> = (step..input.len()).step_by(step).collect();
        assert_eq!(in_pieces(input, limits, by, &steps), whole, "by {step}");
        if bytes {
            let every: Vec<usize> = (1..input.len()).collect();
            assert_eq!(in_pieces(input, limits, by, &every), whole, "by byte");
        }
    }
    whole
}

/// Bytes in no order a match is found in.
fn mixed(length: usize, seed: u64) -> Vec<u8> {
    let mut chance = Seeded::new(seed);
    (0..length)
        .map(|_| u8::try_from(chance.below(256)).unwrap())
        .collect()
}

/// A member that holds "hello" stored, after a header with every field:
/// an extra field, a name, a comment and its own checksum.
fn every_field() -> Vec<u8> {
    let mut member = vec![0x1f, 0x8b, 8, 0x1E, 0, 0, 0, 0, 0, 0];
    member.extend_from_slice(&[3, 0, b'x', 0, b'y']);
    member.extend_from_slice(b"name\0a comment\0");
    let [low, high, ..] = Crc::new().after(0, &member).to_le_bytes();
    member.extend_from_slice(&[low, high]);
    member.extend_from_slice(&unhex(STORED).unwrap()[10..]);
    member
}

#[test]
fn pieces_cut_anywhere_are_read_as_the_whole_is() {
    let own = Limits::new();
    assert_eq!(
        same(&unhex(STORED).unwrap(), own, 1, true).unwrap(),
        b"hello"
    );
    let fixed = unhex(FIXED).unwrap();
    assert_eq!(same(&fixed, own, 1, true).unwrap(), b"hello hello hello");
    assert_eq!(same(&every_field(), own, 1, true).unwrap(), b"hello");
    let text = b"one line\none line\none line, and another\n".repeat(40);
    let three = [write(&text), every_field(), fixed].concat();
    let read_out = same(&three, own, 1, true).unwrap();
    assert_eq!(read_out.len(), text.len() + 5 + 17);
    // Nothing at all is a member cut short, and so is a header alone.
    let nothing = same(b"", own, 1, true).unwrap_err();
    assert_eq!((nothing.reason(), nothing.place()), (Kind::Truncated, 0));
    let header = same(&three[..10], own, 1, true).unwrap_err();
    assert_eq!((header.reason(), header.place()), (Kind::Truncated, 10));
}

#[test]
fn a_match_reaches_back_into_bytes_handed_on_in_another_piece() {
    // Matches that reach back 20 KiB, past bytes stored as they are, and
    // more bytes than the reader keeps.
    let chunk = mixed(20_000, 7);
    let bytes = [mixed(30_000, 8), chunk.clone(), chunk.clone(), chunk].concat();
    let packed = write(&bytes);
    assert!(packed.len() < 70_000, "{}", packed.len());
    let limits = Limits::new();
    assert_eq!(same(&packed, limits, 997, false).unwrap(), bytes);
    // What is kept is no more than a match reaches back to.
    let mut unpacker = Unpacker::new(limits);
    let mut made = Vec::new();
    for piece in packed.chunks(1000) {
        made.extend(unpacker.push(piece).unwrap());
        assert!(unpacker.out.bytes.len() <= WINDOW);
        assert_eq!(unpacker.out.made(), made.len());
    }
    unpacker.finish().unwrap();
    assert_eq!(made, bytes);
}

#[test]
fn what_a_flush_wrote_is_read_out_from_the_piece_that_holds_it() {
    let mut packer = Packer::new();
    let mut unpacker = Unpacker::default();
    let first = [packer.push(b"hello, "), packer.flush()].concat();
    assert_eq!(unpacker.push(&first).unwrap(), b"hello, ");
    let second = [packer.push(b"world"), packer.flush()].concat();
    // However the piece is cut, what it holds is out once all of it is in.
    let (head, tail) = second.split_at(second.len() / 2);
    let mut read_out = unpacker.push(head).unwrap();
    read_out.extend(unpacker.push(tail).unwrap());
    assert_eq!(read_out, b"world");
    assert_eq!(unpacker.push(&packer.finish()).unwrap(), b"");
    assert_eq!(unpacker.finish(), Ok(()));
}

#[test]
fn every_refusal_is_the_one_the_whole_is_refused_with_at_the_same_place() {
    let small = Limits::new().output_bytes(9).ratio(1);
    let few = Limits::new().members(1).empty_blocks(0).name_bytes(3);
    for input in [unhex(STORED).unwrap(), unhex(FIXED).unwrap(), every_field()] {
        let two = [input.clone(), input].concat();
        for bit in 0..two.len() * 8 {
            let mut changed = two.clone();
            changed[bit / 8] ^= 1 << (bit % 8);
            for limits in [Limits::new(), small, few] {
                let _ = same(&changed, limits, 7, false);
            }
        }
        for limits in [Limits::new(), small, few] {
            let _ = same(&two, limits, 1, true);
        }
    }
}

#[test]
fn a_checksum_or_size_that_is_not_the_member_s_is_refused_where_it_is_read() {
    let packed = write(b"hello");
    for (byte, kind, place) in [(17, Kind::Checksum, 21), (21, Kind::Size, 25)] {
        let mut changed = packed.clone();
        changed[byte] ^= 1;
        let error = read(&changed, Limits::new()).unwrap_err();
        assert_eq!((error.reason(), error.place()), (kind, place));
        // Given a byte at a time from its end, it is refused by the piece
        // that ends the field, and again at the finish.
        let mut unpacker = Unpacker::new(Limits::new());
        assert_eq!(unpacker.push(&changed[..17]).unwrap(), b"hello");
        for at in 17..place - 1 {
            assert_eq!(unpacker.push(&changed[at..=at]).unwrap(), b"", "{at}");
        }
        assert_eq!(unpacker.push(&changed[place - 1..place]), Err(error));
        assert_eq!(unpacker.finish(), Err(error));
    }
    // An end cut short is refused at the finish, where the whole is.
    let mut unpacker = Unpacker::new(Limits::new());
    assert_eq!(unpacker.push(&packed[..20]).unwrap(), b"hello");
    let error = read(&packed[..20], Limits::new()).unwrap_err();
    assert_eq!(unpacker.finish(), Err(error));
    assert_eq!((error.reason(), error.place()), (Kind::Truncated, 20));
}

#[test]
fn what_is_refused_is_refused_again_and_nothing_more_is_read() {
    let mut changed = unhex(FIXED).unwrap();
    changed[2] = 9;
    let mut unpacker = Unpacker::new(Limits::new());
    let error = unpacker.push(&changed).unwrap_err();
    assert_eq!((error.reason(), error.place()), (Kind::Method, 3));
    assert_eq!(unpacker.push(&unhex(STORED).unwrap()), Err(error));
    assert_eq!(unpacker.finish(), Err(error));
}

#[test]
fn more_than_the_ratio_lets_out_waits_for_more_bytes_and_is_refused_at_the_finish() {
    // Zeros pack a thousand times, and bytes in no order not at all: the
    // whole is within a ratio of 3, and its first member is not.
    let zeros = write(&[0; 5000]);
    let none = write(&mixed(3000, 9));
    let both = [zeros.clone(), none].concat();
    let limits = Limits::new().ratio(3);
    assert_eq!(same(&both, limits, 1, false).unwrap().len(), 8000);
    let mut unpacker = Unpacker::new(limits);
    let first = unpacker.push(&zeros).unwrap();
    assert!(first.len() <= 3 * zeros.len(), "{}", first.len());
    assert!(first.iter().all(|byte| *byte == 0));
    // Alone, the first member is refused, at the finish and not before.
    let error = read(&zeros, limits).unwrap_err();
    assert_eq!(error.reason(), Kind::Ratio { most: 3 });
    assert_eq!(unpacker.finish(), Err(error));
    // A ratio of nothing lets nothing out however much more comes, so it
    // is refused at once.
    let nothing = Limits::new().ratio(0);
    let error = read(&zeros, nothing).unwrap_err();
    assert_eq!(Unpacker::new(nothing).push(&zeros), Err(error));
    // A bound on the bytes is refused where it is passed.
    let bound = Limits::new().output_bytes(4000).ratio(u64::MAX);
    let error = read(&zeros, bound).unwrap_err();
    assert_eq!(error.reason(), Kind::TooLarge { most: 4000 });
    assert_eq!(Unpacker::new(bound).push(&zeros), Err(error));
}

#[test]
fn an_unpacker_shows_how_many_bytes_wait_and_none_of_them() {
    let mut unpacker = Unpacker::default();
    assert_eq!(unpacker.push(&every_field()[..7]).unwrap(), b"");
    assert_eq!(format!("{unpacker:?}"), "Unpacker { waiting: 7, .. }");
    assert_eq!(unpacker.push(&every_field()[7..14]).unwrap(), b"");
    // The ten bytes every header has are read; the extra field is read
    // whole or not at all, so its length and two of its three bytes wait.
    assert_eq!(format!("{unpacker:?}"), "Unpacker { waiting: 4, .. }");
}
