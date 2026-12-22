use super::*;
use crate::{Kind, Limits, header, read};

fn file<'a>(path: &str, bytes: &'a [u8]) -> Entry<'a> {
    Entry::file(path, 0o644, bytes).unwrap()
}

fn of(path: &str, kind: EntryKind) -> Entry<'static> {
    Entry::of(path, kind, 0o755).unwrap()
}

#[test]
fn what_is_written_is_read_as_it_was() {
    let block = [7_u8; 513];
    let entries = vec![
        of("d", EntryKind::Directory),
        file("d/none", b""),
        file("d/one", b"1"),
        file("d/under", &block[..511]),
        file("d/block", &block[..512]),
        file("d/over", &block),
        Entry::file("d/tool", 0o4755, b"#!").unwrap(),
        of("d/hard", EntryKind::HardLink),
        of("d/soft", EntryKind::SymbolicLink),
        of("d/char", EntryKind::CharacterDevice),
        of("d/block-device", EntryKind::BlockDevice),
        of("d/pipe", EntryKind::Fifo),
        of("empty", EntryKind::File),
        file("caf\u{e9}/\u{65e5}", b"x"),
    ];

    let archive = write(&entries);

    assert_eq!(archive.len() % BLOCK, 0);
    assert_eq!(read(&archive, Limits::new()), Ok(entries));
}

#[test]
fn no_entries_are_the_two_blocks_that_end_an_archive() {
    assert_eq!(write(&[]), vec![0_u8; 1024]);
    let one = write(&[file("a", b"")]);
    assert_eq!(one.len(), 3 * 512);
    assert!(one[512..].iter().all(|byte| *byte == 0));
}

#[test]
fn a_name_a_header_holds_is_in_it_and_a_longer_one_in_a_pax_record_before_it() {
    let fits = "f".repeat(100);
    let long = "f".repeat(101);
    let deep = format!("{}/{}", "d".repeat(60), "f".repeat(60));
    for (path, kind, blocks) in [
        (fits.as_str(), EntryKind::File, 3),
        (long.as_str(), EntryKind::File, 5),
        (deep.as_str(), EntryKind::File, 5),
        // A directory's name is one byte longer: the `/` at its end.
        (&fits[..99], EntryKind::Directory, 3),
        (fits.as_str(), EntryKind::Directory, 5),
    ] {
        let entry = Entry::of(path, kind, 0o644).unwrap();
        let archive = write(std::slice::from_ref(&entry));
        assert_eq!(archive.len(), blocks * 512, "{} {kind:?}", path.len());
        assert_eq!(read(&archive, Limits::new()), Ok(vec![entry]));
    }
    let archive = write(&[file(&long, b"")]);
    assert_eq!(&archive[..15], b"././@PaxHeader\0");
    assert_eq!(archive[156], b'x');
    assert_eq!(&archive[512..526], b"111 path=fffff");
    assert_eq!(archive[512 + 110], b'\n');
    assert_eq!(archive[512 + 111], 0);
    assert_eq!(&archive[1024..1124], &long.as_bytes()[..100]);
    assert_eq!(
        archive[1124], b'0',
        "the name's field is full, and the mode follows it"
    );
}

#[test]
fn a_header_holds_each_field_at_its_place_and_its_own_checksum() {
    let block = header(b"name", b'5', 0o4755, 0o1234);

    assert_eq!(block.len(), 512);
    assert_eq!(&block[..5], b"name\0");
    assert_eq!(&block[100..108], b"0004755\0");
    assert_eq!(&block[108..116], b"0000000\0");
    assert_eq!(&block[116..124], b"0000000\0");
    assert_eq!(&block[124..136], b"00000001234\0");
    assert_eq!(&block[136..148], b"00000000000\0");
    assert_eq!(block[156], b'5');
    assert!(block[157..257].iter().all(|byte| *byte == 0));
    assert_eq!(&block[257..265], b"ustar\x0000");
    assert!(block[265..].iter().all(|byte| *byte == 0));
    let sum: u32 = block[..148]
        .iter()
        .chain(&block[156..])
        .map(|byte| u32::from(*byte))
        .sum();
    assert_eq!(&block[148..156], format!("{:06o}\0 ", sum + 256).as_bytes());

    let read = header::read(&block).unwrap();
    assert_eq!(
        (read.name, read.mode, read.size),
        (&b"name"[..], 0o4755, 0o1234)
    );
    assert_eq!(read.prefix, b"");
}

#[test]
fn each_kind_is_written_with_its_own_type() {
    let flags: Vec<u8> = EntryKind::ALL.iter().map(|kind| flag(*kind)).collect();
    assert_eq!(flags, b"0512346");
}

#[test]
fn a_size_is_octal_where_eleven_digits_hold_it_and_base_256_past_them() {
    assert_eq!(size_field(0), b"00000000000\0");
    assert_eq!(size_field(0o644), b"00000000644\0");
    assert_eq!(size_field(MOST_OCTAL), b"77777777777\0");
    assert_eq!(MOST_OCTAL, (1 << 33) - 1);
    assert_eq!(
        size_field(MOST_OCTAL + 1),
        [0x80, 0, 0, 0, 0, 0, 0, 2, 0, 0, 0, 0]
    );
    assert_eq!(
        size_field(u64::MAX),
        [0x80, 0, 0, 0, 255, 255, 255, 255, 255, 255, 255, 255]
    );
    for size in [0, 1, MOST_OCTAL, MOST_OCTAL + 1, u64::MAX] {
        let block = header(b"sized", b'0', 0o644, size);
        assert_eq!(block.len(), 512);
        assert_eq!(header::read(&block).unwrap().size, size);
    }
}

#[test]
fn a_record_counts_its_own_length_its_digits_among_it() {
    assert_eq!(record(b"path", b"a"), b"9 path=a\n");
    assert_eq!(record(b"path", b"ab"), b"11 path=ab\n");
    for (value, length) in [(90, 99), (91, 101), (92, 102), (989, 999), (990, 1001)] {
        let written = record(b"path", "v".repeat(value).as_bytes());
        assert_eq!(written.len(), length, "{value}");
        assert!(written.starts_with(format!("{length} path=v").as_bytes()));
        assert!(written.ends_with(b"v\n"));
    }
    assert_eq!(record(b"", b""), b"4 =\n");
}

#[test]
fn an_entry_to_write_is_held_to_the_path_rule_and_keeps_twelve_bits_of_its_mode() {
    let made = Entry::file("./a//b/", 0o107_777, b"held").unwrap();
    assert_eq!((made.path(), made.kind()), ("a/b", EntryKind::File));
    assert_eq!(
        (made.mode(), made.size(), made.bytes()),
        (0o7777, 4, &b"held"[..])
    );
    let made = Entry::of("d", EntryKind::Directory, 0o10_000).unwrap();
    assert_eq!((made.mode(), made.size(), made.bytes()), (0, 0, &b""[..]));

    let refused = [
        ("", Kind::EmptyPath),
        (".", Kind::EmptyPath),
        ("./", Kind::EmptyPath),
        ("../a", Kind::Parent),
        ("/a", Kind::Absolute),
        ("a\\b", Kind::Backslash),
        ("a\0b", Kind::Nul),
        ("./C:x", Kind::Absolute),
        (".//./n:.", Kind::Absolute),
    ];
    for (path, kind) in refused {
        assert_eq!(Entry::file(path, 0o644, b"").unwrap_err(), kind, "{path:?}");
        let other = Entry::of(path, EntryKind::Directory, 0o755).unwrap_err();
        assert_eq!(other, kind, "{path:?}");
    }
    // No limit of a reader's holds a path that is written.
    let long = vec!["s"; 3000].join("/");
    assert_eq!(Entry::of(&long, EntryKind::File, 0).unwrap().path(), long);
}

#[test]
fn every_entry_that_is_made_is_written_as_an_archive_that_is_read_as_it() {
    // A device of a mode with bits above the twelve, at a path that is a
    // place on a drive once its `.` is passed over, is no entry: written,
    // it would be an archive its own reader refuses.
    let hidden = Entry::of(".//./n:.", EntryKind::BlockDevice, 0o11_700);
    assert_eq!(hidden.unwrap_err(), Kind::Absolute);

    // Whatever path, kind and mode an entry is made from, what is written
    // of it is read as it, with no limit of a reader's on its path.
    let paths = [
        "./a//b/./c",
        "./ab:c",
        "./a/C:x",
        "./:c",
        ".hidden/...",
        "a b/c ",
        "con/NUL.txt",
        "./C:x",
        ".//./n:.",
        "C:/x",
        "\\a",
        "a/../b",
        "",
    ];
    let any = Limits::new().path_bytes(usize::MAX).depth(usize::MAX);
    let mut made = 0_usize;
    for path in paths {
        for kind in EntryKind::ALL {
            let Ok(entry) = Entry::of(path, kind, 0o11_700) else {
                continue;
            };
            assert_eq!(entry.mode(), 0o1700, "{path:?}");
            let archive = write(std::slice::from_ref(&entry));
            assert_eq!(read(&archive, any), Ok(vec![entry]), "{path:?} {kind}");
            made += 1;
        }
    }
    assert_eq!(
        made,
        7 * EntryKind::ALL.len(),
        "seven of the paths are entries"
    );
}
