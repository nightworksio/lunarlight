use super::*;
use crate::testing::{FIRST, GNU as GNU_FORMAT, USTAR as USTAR_FORMAT, header, put, summed};

#[test]
fn a_header_is_read_from_the_places_posix_gives_its_fields() {
    let block = header(USTAR_FORMAT, b"notes/kept.txt", b'0', 5);
    let block = summed(put(block, 100, b"0104755\0"));
    assert_eq!(
        read(&block),
        Ok(Header {
            kind: Type::Entry(EntryKind::File),
            name: b"notes/kept.txt",
            prefix: b"",
            mode: 0o4755,
            size: 5,
            user: Some(0),
            group: Some(0),
            modified: Some(0),
        })
    );
}

#[test]
fn a_name_fills_its_field_or_ends_at_its_first_nul() {
    let full = [b'n'; 100];
    let block = header(USTAR_FORMAT, &full, b'0', 0);
    assert_eq!(read(&block).unwrap().name, &full[..]);
    let block = summed(put(header(USTAR_FORMAT, b"a\0b", b'0', 0), 345, b"p\0q"));
    let read = read(&block).unwrap();
    assert_eq!((read.name, read.prefix), (&b"a"[..], &b"p"[..]));
    assert_eq!(text(b""), b"");
    assert_eq!(text(b"\0a"), b"");
}

#[test]
fn a_prefix_is_ustar_s_alone_and_goes_before_the_name_and_a_slash() {
    let prefix = [b'p'; 155];
    for (format, kept) in [(USTAR_FORMAT, true), (GNU_FORMAT, false), (FIRST, false)] {
        let block = summed(put(header(format, b"name", b'0', 0), 345, &prefix));
        let read = read(&block).unwrap();
        assert_eq!(read.prefix.len(), if kept { 155 } else { 0 }, "{format:?}");
        let path = read.path();
        if kept {
            assert_eq!(path.len(), 160);
            assert!(path.starts_with(&prefix) && path.ends_with(b"p/name"));
        } else {
            assert_eq!(&*path, b"name");
        }
    }
}

#[test]
fn a_format_that_is_none_of_the_three_is_no_header() {
    let formats: [&[u8; 8]; 5] = [
        b"ustar\x0001",
        b"ustar\x00\x00\x00",
        b"USTAR\x0000",
        b"ustar   ",
        b"\x00\x00\x00\x00\x00\x00\x00\x01",
    ];
    for format in formats {
        let block = header(format, b"name", b'0', 0);
        assert_eq!(read(&block), Err(Kind::Header), "{format:?}");
    }
}

#[test]
fn each_type_flag_is_the_kind_posix_gives_it_and_any_other_is_not_read() {
    let kinds = [
        (b'0', Type::Entry(EntryKind::File)),
        (0, Type::Entry(EntryKind::File)),
        (b'7', Type::Entry(EntryKind::File)),
        (b'1', Type::Entry(EntryKind::HardLink)),
        (b'2', Type::Entry(EntryKind::SymbolicLink)),
        (b'3', Type::Entry(EntryKind::CharacterDevice)),
        (b'4', Type::Entry(EntryKind::BlockDevice)),
        (b'5', Type::Entry(EntryKind::Directory)),
        (b'6', Type::Entry(EntryKind::Fifo)),
        (b'x', Type::Pax),
        (b'g', Type::Global),
        (b'L', Type::LongName),
        (b'K', Type::LongLink),
        (b'S', Type::Sparse),
    ];
    for (flag, kind) in kinds {
        let block = header(USTAR_FORMAT, b"name", flag, 0);
        assert_eq!(read(&block).map(|header| header.kind), Ok(kind), "{flag}");
    }
    let others = [
        b'8', b'9', b'M', b'V', b'D', b'l', b'k', b'G', b' ', 1, 0xff,
    ];
    for flag in others {
        let block = header(USTAR_FORMAT, b"name", flag, 0);
        let other = Type::Entry(EntryKind::Other);
        assert_eq!(read(&block).map(|header| header.kind), Ok(other), "{flag}");
    }
    // Each says more of the entry after it.
    for flag in [b'N', b'X'] {
        let block = header(USTAR_FORMAT, b"name", flag, 0);
        assert_eq!(read(&block), Err(Kind::Unsupported), "{flag}");
    }
}

#[test]
fn a_checksum_is_the_sum_of_the_bytes_with_its_own_field_as_spaces() {
    let block = header(USTAR_FORMAT, b"name", b'0', 0);
    assert_eq!(sum(&block), sum(&put(block.clone(), 148, &[0; 8])));
    assert_eq!(sum(&[0; BLOCK]), 8 * 32);
    assert_eq!(sum(&[0xff; BLOCK]), 504 * 255 + 8 * 32);
    // The fields beside it are counted: the byte before and the byte after.
    assert_eq!(sum(&put(vec![0; BLOCK], 147, &[1])), 8 * 32 + 1);
    assert_eq!(sum(&put(vec![0; BLOCK], 156, &[2])), 8 * 32 + 2);
    assert_eq!(sum(&put(vec![0; BLOCK], 148, &[9; 8])), 8 * 32);

    // Any byte changed is a header refused, wherever it is.
    for at in [0, 99, 100, 124, 147, 156, 157, 257, 345, 500, 511] {
        let mut changed = block.clone();
        changed[at] ^= 1;
        assert_eq!(read(&changed), Err(Kind::Checksum), "{at}");
    }
    let said: [&[u8; 8]; 4] = [b"0000000\0", b"zzzzzz\0 ", b"        ", &[0; 8]];
    for said in said {
        let unsummed = put(block.clone(), 148, said);
        assert_eq!(read(&unsummed), Err(Kind::Checksum), "{said:?}");
    }
    // It is held before the rest: a block of noise is told as that.
    let noise = put(header(b"notustar", b"name", b'?', 0), 148, b"0000001\0");
    assert_eq!(read(&noise), Err(Kind::Checksum));
}

#[test]
fn a_mode_or_a_size_that_is_no_number_is_no_header() {
    let block = header(USTAR_FORMAT, b"name", b'0', 0);
    let fields: &[(usize, &[u8])] = &[
        (100, b"000644x\0"),
        (100, b"0000648\0"),
        (124, b"0000000000x\0"),
        (124, b"\x81\0\0\0\0\0\0\0\0\0\0\x01"),
        (124, &[0xff; 12]),
    ];
    for &(at, field) in fields {
        let unread = summed(put(block.clone(), at, field));
        assert_eq!(read(&unread), Err(Kind::Header), "{at}: {field:?}");
    }
}

#[test]
fn a_number_is_octal_after_spaces_and_ended_by_a_space_or_a_nul() {
    let numbers: &[(&[u8], Option<u64>)] = &[
        (b"", Some(0)),
        (b"\0\0\0\0", Some(0)),
        (b"    ", Some(0)),
        (b"0", Some(0)),
        (b"7", Some(7)),
        (b"10", Some(8)),
        (b"0000644\0", Some(0o644)),
        (b"   644 \0", Some(0o644)),
        (b"644\0\0 \0 ", Some(0o644)),
        (b"77777777777", Some(0o77_777_777_777)),
        (b"1777777777777777777777", Some(u64::MAX)),
        (b"17777777777777777777770", None),
        (b"2000000000000000000000", None),
        (b"8", None),
        (b"9", None),
        (b"/", None),
        (b"1 2", None),
        (b"1\x002", None),
        (b"0x1f", None),
        (b"-1", None),
        (b"12\n", None),
    ];
    for &(field, number) in numbers {
        assert_eq!(octal(field), number, "{field:?}");
    }
}

#[test]
fn a_size_is_octal_or_base_256_after_a_byte_that_says_so() {
    assert_eq!(size(b"00000000012\0"), Some(10));
    assert_eq!(size(b""), Some(0));
    assert_eq!(size(b"\x80"), Some(0));
    assert_eq!(size(b"\x80\0\0\0\0\0\0\0\0\0\x01\x02"), Some(258));
    assert_eq!(
        size(b"\x80\0\0\0\xff\xff\xff\xff\xff\xff\xff\xff"),
        Some(u64::MAX)
    );
    // One more than a `u64` counts, and a number below zero as GNU writes
    // one.
    assert_eq!(size(b"\x80\0\0\x01\0\0\0\0\0\0\0\0"), None);
    assert_eq!(size(&[0xff; 12]), None);
    assert_eq!(size(b"\x81\0\0\0\0\0\0\0\0\0\0\x01"), None);
}

#[test]
fn an_owner_and_a_time_are_read_from_their_fields_and_untold_where_they_are_none() {
    let block = header(USTAR_FORMAT, b"name", b'0', 0);
    let block = put(block, 108, b"0001750\0");
    let block = put(block, 116, b"\x80\0\0\0\x80\0\0\0");
    let block = summed(put(block, 136, b"14524770400\0"));
    let told = read(&block).unwrap();
    assert_eq!(
        (told.user, told.group, told.modified),
        (Some(1000), Some(1 << 31), Some(1_700_000_000))
    );
    let block = put(block, 108, b"nobody\0\0");
    let block = put(block, 116, b"-1     \0");
    let block = summed(put(block, 136, b"yesterday\0\0\0"));
    let untold = read(&block).unwrap();
    assert_eq!(
        (untold.user, untold.group, untold.modified),
        (None, None, None)
    );
}

#[test]
fn a_time_before_1970_counts_back_from_a_byte_that_says_so() {
    let back = |last: [u8; 2]| time(&[&[0xff; 10][..], &last].concat());
    assert_eq!(back([0xff, 0xff]), Some(-1));
    assert_eq!(back([0xff, 0xfe]), Some(-2));
    assert_eq!(back([0xfe, 0xff]), Some(-257));
    let most = [&[0xff; 4][..], &[0x80, 0, 0, 0, 0, 0, 0, 0]].concat();
    assert_eq!(time(&most), Some(i64::MIN));
    let past = [
        &[0xff; 4][..],
        &[0x7f, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff],
    ]
    .concat();
    assert_eq!(time(&past), None);
    assert_eq!(time(b"\x80\0\0\0\x80\0\0\0\0\0\0\0"), None);
    assert_eq!(time(b"00000000017\0"), Some(15));
}
