use super::*;
use crate::testing::{FIRST, GNU, USTAR, archive, end, entry, header, padded, put, record, summed};
use crate::{EntryKind, Others, write};

/// Each entry's path, kind and bytes.
fn shown<'a>(entries: &'a [Entry<'_>]) -> Vec<(&'a str, EntryKind, Vec<u8>)> {
    let shown = |entry: &'a Entry<'_>| {
        let path = entry.path().unwrap();
        (path, entry.kind(), entry.bytes().to_vec())
    };
    entries.iter().map(shown).collect()
}

/// Limits that have an entry told whatever it is.
fn told() -> Limits {
    Limits::new().others(Others::Told)
}

/// The bytes of `text`, owned, as `shown` shows what an entry holds.
fn held(text: &str) -> Vec<u8> {
    text.as_bytes().to_vec()
}

/// The paths of the entries of `archive`, read within `limits`.
fn paths(archive: &[u8], limits: Limits) -> Result<Vec<String>, Error> {
    let entries = read(archive, limits)?;
    Ok(entries
        .iter()
        .map(|entry| entry.path().unwrap().to_owned())
        .collect())
}

/// Why `archive` is refused within `limits`, and at which header.
fn refused(archive: &[u8], limits: Limits) -> (Kind, usize) {
    let error = read(archive, limits).unwrap_err();
    (error.reason(), error.at())
}

/// A pax header of `records`.
fn pax(records: &[Vec<u8>]) -> Vec<u8> {
    entry(b"PaxHeaders/next", b'x', &records.concat())
}

#[test]
fn entries_are_read_in_order_each_with_what_it_is_and_holds() {
    let whole = archive(&[
        entry(b"notes/", b'5', b""),
        entry(b"notes/kept.txt", b'0', b"hello"),
        entry(b"empty", b'0', b""),
    ]);
    let entries = read(&whole, Limits::new()).unwrap();
    assert_eq!(
        shown(&entries),
        [
            ("notes", EntryKind::Directory, held("")),
            ("notes/kept.txt", EntryKind::File, held("hello")),
            ("empty", EntryKind::File, held("")),
        ]
    );
    let sizes: Vec<u64> = entries.iter().map(Entry::size).collect();
    assert_eq!(sizes, [0, 5, 0]);
    assert!(entries.iter().all(|entry| entry.mode() == 0o644));
}

#[test]
fn a_mode_is_its_twelve_bits() {
    let block = header(USTAR, b"tool", b'0', 0);
    let whole = archive(&[summed(put(block, 100, b"0106755\0"))]);
    assert_eq!(read(&whole, Limits::new()).unwrap()[0].mode(), 0o6755);
}

#[test]
fn what_a_file_holds_is_followed_by_the_nuls_that_fill_its_block() {
    for length in [0, 1, 511, 512, 513, 1024, 1025] {
        let data = vec![b'd'; length];
        let whole = archive(&[entry(b"first", b'0', &data), entry(b"after", b'0', b"a")]);
        let entries = read(&whole, Limits::new()).unwrap();
        assert_eq!(
            shown(&entries),
            [
                ("first", EntryKind::File, data.clone()),
                ("after", EntryKind::File, held("a"))
            ],
            "{length}"
        );
    }
    assert_eq!([0, 1, 511, 512, 513].map(padding), [0, 511, 1, 0, 511]);
}

#[test]
fn an_archive_ends_at_two_empty_blocks_and_what_follows_them_is_not_read() {
    assert_eq!(paths(&end(), Limits::new()), Ok(vec![]));
    let whole = archive(&[entry(b"a", b'0', b"hello")]);
    let trailed = [whole.clone(), vec![0xff; 700]].concat();
    assert_eq!(paths(&trailed, Limits::new()), Ok(vec!["a".to_owned()]));
    // As tar pads an archive to a record of twenty blocks.
    let padded = [whole, vec![0; 16 * 512]].concat();
    assert_eq!(paths(&padded, Limits::new()), Ok(vec!["a".to_owned()]));
}

#[test]
fn an_archive_cut_short_anywhere_is_refused_as_that() {
    let whole = archive(&[entry(b"a", b'0', b"hello")]);
    assert_eq!(whole.len(), 4 * 512);
    for cut in 0..whole.len() {
        let headers = usize::from(cut >= 512);
        assert_eq!(
            refused(&whole[..cut], Limits::new()),
            (Kind::Truncated, headers),
            "{cut}"
        );
    }
    // An empty block alone, and one that something follows, end nothing.
    let one = [vec![0; 512], entry(b"a", b'0', b"")].concat();
    assert_eq!(refused(&one, Limits::new()), (Kind::Truncated, 0));
    let between = [
        entry(b"a", b'0', b""),
        vec![0; 512],
        entry(b"b", b'0', b""),
        end(),
    ]
    .concat();
    assert_eq!(refused(&between, Limits::new()), (Kind::Truncated, 1));
    // What a file holds, with none of the NULs that fill its block.
    let unpadded = [header(USTAR, b"a", b'0', 5), b"hello".to_vec()].concat();
    assert_eq!(refused(&unpadded, Limits::new()), (Kind::Truncated, 1));
}

#[test]
fn a_header_whose_checksum_is_not_its_own_is_refused_at_its_number() {
    let mut second = entry(b"b", b'0', b"");
    second[0] = b'c';
    let whole = archive(&[entry(b"a", b'0', b""), second]);
    assert_eq!(refused(&whole, Limits::new()), (Kind::Checksum, 2));
    // What a file holds is not read as a header: the block after it is.
    let noise = archive(&[entry(b"a", b'0', &[b'n'; 512])]);
    assert_eq!(paths(&noise, Limits::new()), Ok(vec!["a".to_owned()]));
    let unread = archive(&[header(USTAR, b"a", b'S', 0)]);
    assert_eq!(refused(&unread, Limits::new()), (Kind::Unsupported, 1));
}

#[test]
fn a_path_that_leaves_the_directory_refuses_the_archive() {
    let cases: &[(&[u8], Kind)] = &[
        (b"../outside", Kind::Parent),
        (b"a/../../outside", Kind::Parent),
        (b"/etc/passwd", Kind::Absolute),
        (b"C:\\Windows\\system.ini", Kind::Absolute),
        (b"a\\..\\outside", Kind::Backslash),
        (b"a/\xff", Kind::NotText),
        (b"", Kind::EmptyPath),
        (b".", Kind::EmptyPath),
    ];
    for &(name, kind) in cases {
        // A link is held to the rule as a file is, though none is made.
        for flag in *b"02" {
            let whole = archive(&[entry(b"fine", b'0', b""), entry(name, flag, b"")]);
            assert_eq!(refused(&whole, Limits::new()), (kind, 2), "{name:?}");
        }
    }
    // The directory itself is no link.
    let itself = archive(&[entry(b"./", b'2', b"")]);
    assert_eq!(refused(&itself, Limits::new()), (Kind::EmptyPath, 1));
    let nul = archive(&[pax(&[record("path", "a\0b")]), entry(b"fine", b'0', b"")]);
    assert_eq!(refused(&nul, Limits::new()), (Kind::Nul, 2));
}

#[test]
fn the_directory_itself_is_passed_over_and_counts_for_nothing() {
    let whole = archive(&[
        entry(b"./", b'5', b""),
        entry(b".", b'5', b""),
        entry(b"./", 0, b""),
        entry(b"./a", b'0', b"a"),
        entry(b"./b/", b'5', b""),
    ]);
    let two = Limits::new().entries(2);
    assert_eq!(paths(&whole, two), Ok(vec!["a".to_owned(), "b".to_owned()]));
}

#[test]
fn a_link_a_device_and_a_pipe_are_told_as_what_they_are_and_hold_nothing() {
    let kinds = [
        (b'1', EntryKind::HardLink),
        (b'2', EntryKind::SymbolicLink),
        (b'3', EntryKind::CharacterDevice),
        (b'4', EntryKind::BlockDevice),
        (b'5', EntryKind::Directory),
        (b'6', EntryKind::Fifo),
    ];
    for (flag, kind) in kinds {
        let whole = archive(&[header(USTAR, b"it", flag, 0), entry(b"after", b'0', b"a")]);
        let none = told().entry_bytes(1).total_bytes(1);
        let entries = read(&whole, none).unwrap();
        assert_eq!(
            shown(&entries),
            [
                ("it", kind, held("")),
                ("after", EntryKind::File, held("a"))
            ]
        );
        assert_eq!(entries[0].size(), 0);
        // Unless the caller asks, it refuses the archive.
        if kind != EntryKind::Directory {
            let refusal = refused(&whole, Limits::new());
            assert_eq!(refusal, (Kind::Unsupported, 1), "{kind:?}");
        }
        // A size such a header says is refused, whether the header or a pax
        // record says it: readers part over what follows it.
        let sized = archive(&[header(USTAR, b"it", flag, 9), entry(b"after", b'0', b"a")]);
        assert_eq!(refused(&sized, none), (Kind::Header, 1), "{kind:?}");
        let recorded = archive(&[
            pax(&[record("size", "1")]),
            header(USTAR, b"it", flag, 0),
            entry(b"after", b'0', b"a"),
        ]);
        assert_eq!(
            refused(&recorded, Limits::new()),
            (Kind::Header, 2),
            "{kind:?}"
        );
    }
}

#[test]
fn a_file_named_with_a_slash_at_its_end_is_a_directory_and_nothing_else_is() {
    // The first tar's directory. One that says a size is refused, as a
    // file of that name is a file holding it to another reader.
    let sized = archive(&[header(FIRST, b"old/", 0, 9), entry(b"old/file", 0, b"f")]);
    assert_eq!(refused(&sized, Limits::new()), (Kind::Header, 1));
    let sized = archive(&[header(USTAR, b"d/", b'0', 1), entry(b"x", b'0', b"x")]);
    assert_eq!(refused(&sized, Limits::new()), (Kind::Header, 1));
    let whole = archive(&[header(FIRST, b"old/", 0, 0), entry(b"old/file", 0, b"f")]);
    let entries = read(&whole, Limits::new()).unwrap();
    assert_eq!(
        shown(&entries),
        [
            ("old", EntryKind::Directory, held("")),
            ("old/file", EntryKind::File, held("f"))
        ]
    );
    let whole = archive(&[entry(b"link/", b'2', b""), entry(b"dir", b'5', b"")]);
    let entries = read(&whole, told()).unwrap();
    assert_eq!(
        shown(&entries),
        [
            ("link", EntryKind::SymbolicLink, held("")),
            ("dir", EntryKind::Directory, held(""))
        ]
    );
}

#[test]
fn a_prefix_goes_before_the_name_in_ustar_alone() {
    let named = |format: &[u8]| {
        let block = put(header(format, b"name", b'0', 0), 345, b"pre/fix");
        paths(&archive(&[summed(block)]), Limits::new())
    };
    assert_eq!(named(USTAR), Ok(vec!["pre/fix/name".to_owned()]));
    assert_eq!(named(GNU), Ok(vec!["name".to_owned()]));
    assert_eq!(named(FIRST), Ok(vec!["name".to_owned()]));
}

#[test]
fn a_pax_header_says_the_path_and_the_size_of_the_one_entry_after_it() {
    let long = "deep/".repeat(40) + "name";
    let whole = archive(&[
        pax(&[record("path", &long), record("mtime", "1700000000.5")]),
        entry(b"short", b'0', b"hello"),
        entry(b"next", b'0', b""),
    ]);
    let limits = Limits::new();
    assert_eq!(paths(&whole, limits), Ok(vec![long, "next".to_owned()]));

    // A size too large for the header's own field is the record's.
    let sized = archive(&[
        pax(&[record("size", "5")]),
        header(USTAR, b"big", b'0', 0),
        b"hello".to_vec(),
        vec![0; 507],
        entry(b"next", b'0', b"n"),
    ]);
    let entries = read(&sized, limits).unwrap();
    assert_eq!(
        shown(&entries),
        [
            ("big", EntryKind::File, held("hello")),
            ("next", EntryKind::File, held("n"))
        ]
    );
}

#[test]
fn headers_before_one_entry_are_read_together_the_later_over_the_earlier() {
    let limits = Limits::new();
    let both = archive(&[
        pax(&[record("path", "first"), record("size", "9")]),
        pax(&[record("size", "1")]),
        entry(b"short", b'0', b"h"),
    ]);
    let entries = read(&both, limits).unwrap();
    assert_eq!(shown(&entries), [("first", EntryKind::File, held("h"))]);
    let over = archive(&[
        pax(&[record("path", "first")]),
        pax(&[record("path", "second")]),
        entry(b"short", b'0', b""),
    ]);
    assert_eq!(paths(&over, limits), Ok(vec!["second".to_owned()]));
}

#[test]
fn a_gnu_long_name_names_the_entry_after_it_and_pax_s_path_is_read_before_it() {
    let limits = Limits::new();
    let long = entry(b"././@LongLink", b'L', b"gnu/long/name\0");
    let whole = archive(&[
        long.clone(),
        entry(b"short", b'0', b"g"),
        entry(b"next", b'0', b""),
    ]);
    assert_eq!(
        paths(&whole, limits),
        Ok(vec!["gnu/long/name".to_owned(), "next".to_owned()])
    );
    // A name with no NUL at its end is its whole data.
    let whole = archive(&[
        entry(b"@LongLink", b'L', b"whole"),
        entry(b"short", b'0', b""),
    ]);
    assert_eq!(paths(&whole, limits), Ok(vec!["whole".to_owned()]));
    // A long name of nothing is the name, and names nothing: the header's
    // own is not read in its place.
    for nothing in [&b""[..], b"\0", b"\0ignored"] {
        let whole = archive(&[
            entry(b"@LongLink", b'L', nothing),
            entry(b"short", b'0', b""),
        ]);
        assert_eq!(refused(&whole, limits), (Kind::EmptyPath, 2));
    }
    for headers in [
        [long.clone(), pax(&[record("path", "pax")])],
        [pax(&[record("path", "pax")]), long],
    ] {
        let whole = archive(&[headers.concat(), entry(b"short", b'0', b"")]);
        assert_eq!(paths(&whole, limits), Ok(vec!["pax".to_owned()]));
    }
    // A link's long target is read past, and names nothing.
    let linked = archive(&[
        entry(b"././@LongLink", b'K', b"/etc/passwd\0"),
        entry(b"link", b'2', b""),
    ]);
    let told = limits.others(Others::Told);
    assert_eq!(paths(&linked, told), Ok(vec!["link".to_owned()]));
}

#[test]
fn what_is_said_of_every_entry_is_read_past() {
    let limits = Limits::new();
    let global = entry(b"pax_global_header", b'g', &record("path", "every"));
    let whole = archive(&[
        global.clone(),
        entry(b"a", b'0', b""),
        entry(b"b", b'0', b""),
    ]);
    assert_eq!(
        paths(&whole, limits),
        Ok(vec!["a".to_owned(), "b".to_owned()])
    );
    // No entry need follow it.
    assert_eq!(paths(&archive(&[global]), limits), Ok(vec![]));
    let unread = entry(b"pax_global_header", b'g', b"no record");
    assert_eq!(refused(&archive(&[unread]), limits), (Kind::Header, 1));
}

#[test]
fn records_that_are_none_and_a_sparse_file_are_refused() {
    let limits = Limits::new();
    let unread = archive(&[entry(b"pax", b'x', b"7 path\n"), entry(b"a", b'0', b"")]);
    assert_eq!(refused(&unread, limits), (Kind::Header, 1));
    let sparse = pax(&[record("GNU.sparse.major", "1")]);
    let plain = pax(&[record("path", "plain")]);
    for headers in [
        vec![sparse.clone()],
        vec![sparse.clone(), sparse.clone()],
        vec![sparse.clone(), plain.clone()],
        vec![plain, sparse],
    ] {
        let after = headers.len() + 1;
        let whole = archive(&[headers.concat(), entry(b"a", b'0', b"")]);
        assert_eq!(refused(&whole, limits), (Kind::Unsupported, after));
    }
}

#[test]
fn a_header_that_no_entry_follows_is_an_archive_cut_short() {
    let limits = Limits::new();
    for owing in [
        pax(&[record("path", "p")]),
        pax(&[]),
        entry(b"@LongLink", b'L', b"long\0"),
        entry(b"@LongLink", b'K', b"target\0"),
    ] {
        let whole = archive(&[entry(b"a", b'0', b""), owing.clone()]);
        assert_eq!(refused(&whole, limits), (Kind::Truncated, 2));
        // The entry it is of is the one it owes, and no other after that.
        let paid = archive(&[owing, entry(b"a", b'0', b"")]);
        assert!(read(&paid, limits).is_ok());
    }
}

#[test]
fn an_archive_holds_as_many_entries_as_its_limit_and_no_more() {
    let whole = archive(&[
        entry(b"a", b'0', b""),
        entry(b"b", b'5', b""),
        entry(b"c", b'0', b""),
    ]);
    for most in [3, 4] {
        let read = read(&whole, Limits::new().entries(most)).unwrap();
        assert_eq!(read.len(), 3);
    }
    for (most, header) in [(2, 3), (1, 2), (0, 1)] {
        assert_eq!(
            refused(&whole, Limits::new().entries(most)),
            (Kind::TooManyEntries { most }, header)
        );
    }
    assert_eq!(paths(&end(), Limits::new().entries(0)), Ok(vec![]));
}

#[test]
fn an_entry_holds_as_many_bytes_as_its_limit_and_no_more() {
    let whole = archive(&[entry(b"a", b'0', b""), entry(b"b", b'0', b"hello")]);
    for most in [5, 6] {
        assert!(read(&whole, Limits::new().entry_bytes(most)).is_ok());
    }
    assert_eq!(
        refused(&whole, Limits::new().entry_bytes(4)),
        (Kind::EntryTooLarge { most: 4 }, 2)
    );
    // What a header says of the next entry is held to it too, and so is
    // the size a record gives.
    let said = pax(&[record("path", "p")]);
    let records = u64::try_from(record("path", "p").len()).unwrap();
    let whole = archive(&[said, entry(b"a", b'0', b"")]);
    assert!(read(&whole, Limits::new().entry_bytes(records)).is_ok());
    assert_eq!(
        refused(&whole, Limits::new().entry_bytes(records - 1)),
        (Kind::EntryTooLarge { most: records - 1 }, 1)
    );
    let sized = archive(&[pax(&[record("size", "99")]), entry(b"a", b'0', b"")]);
    assert_eq!(
        refused(&sized, Limits::new().entry_bytes(98)),
        (Kind::EntryTooLarge { most: 98 }, 2)
    );
}

#[test]
fn the_entries_hold_as_many_bytes_together_as_their_limit_and_no_more() {
    let whole = archive(&[
        entry(b"a", b'0', b"abc"),
        entry(b"l", b'5', b""),
        entry(b"b", b'0', b"def"),
    ]);
    for most in [6, 7] {
        assert!(read(&whole, Limits::new().total_bytes(most)).is_ok());
    }
    assert_eq!(
        refused(&whole, Limits::new().total_bytes(5)),
        (Kind::TooLarge { most: 5 }, 3)
    );
    assert_eq!(
        refused(&whole, Limits::new().total_bytes(2)),
        (Kind::TooLarge { most: 2 }, 1)
    );
    // What a header says of the next entry counts as what it holds does.
    let records = u64::try_from(record("path", "p").len()).unwrap();
    let whole = archive(&[pax(&[record("path", "p")]), entry(b"a", b'0', b"abc")]);
    assert!(read(&whole, Limits::new().total_bytes(records + 3)).is_ok());
    assert_eq!(
        refused(&whole, Limits::new().total_bytes(records + 2)),
        (Kind::TooLarge { most: records + 2 }, 2)
    );
}

#[test]
fn a_size_is_held_to_the_limits_before_the_archive_is_looked_in_for_it() {
    // Eight exbibytes, as GNU writes a size too large for octal, and no
    // byte of them.
    let huge = put(
        header(USTAR, b"huge", b'0', 0),
        124,
        b"\x80\0\0\0\x80\0\0\0\0\0\0\0",
    );
    let whole = archive(&[summed(huge)]);
    assert_eq!(
        refused(&whole, Limits::new()),
        (Kind::EntryTooLarge { most: 1 << 30 }, 1)
    );
    let entry_alone = Limits::new().entry_bytes(u64::MAX);
    assert_eq!(
        refused(&whole, entry_alone),
        (Kind::TooLarge { most: 1 << 30 }, 1)
    );
    let unbounded = entry_alone.total_bytes(u64::MAX);
    assert_eq!(refused(&whole, unbounded), (Kind::Truncated, 1));
    // A size that counts, with what was read before it, past what a `u64`
    // holds is counted as all a `u64` holds.
    let most = put(
        header(USTAR, b"most", b'0', 0),
        124,
        &[
            0x80, 0, 0, 0, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
        ],
    );
    let after = archive(&[entry(b"a", b'0', b"abc"), summed(most)]);
    assert_eq!(refused(&after, unbounded), (Kind::Truncated, 2));
    let under = entry_alone.total_bytes(u64::MAX - 1);
    assert_eq!(
        refused(&after, under),
        (Kind::TooLarge { most: u64::MAX - 1 }, 2)
    );
}

#[test]
fn a_path_is_held_to_its_limits_wherever_it_is_given() {
    let short = Limits::new().path_bytes(4);
    let fits = archive(&[entry(b"a/bc", b'0', b"")]);
    assert_eq!(paths(&fits, short), Ok(vec!["a/bc".to_owned()]));
    for whole in [
        archive(&[entry(b"a/bcd", b'0', b"")]),
        archive(&[pax(&[record("path", "a/bcd")]), entry(b"a", b'0', b"")]),
        archive(&[
            entry(b"@LongLink", b'L', b"a/bcd\0"),
            entry(b"a", b'0', b""),
        ]),
    ] {
        let error = read(&whole, short).unwrap_err();
        assert_eq!(error.reason(), Kind::PathTooLong { most: 4 });
    }
    let flat = Limits::new().depth(2);
    assert_eq!(paths(&fits, flat), Ok(vec!["a/bc".to_owned()]));
    let deep = archive(&[entry(b"a/b/c", b'0', b"")]);
    assert_eq!(refused(&deep, flat), (Kind::TooDeep { most: 2 }, 1));
}

#[test]
fn an_entry_borrows_what_it_holds_from_the_archive() {
    let whole = archive(&[entry(b"a", b'0', b"hello")]);
    let entries = read(&whole, Limits::new()).unwrap();
    // The same bytes at the same place, and no copy of them.
    assert_eq!(
        entries[0].bytes().as_ptr_range(),
        whole[512..517].as_ptr_range()
    );
}

#[test]
fn an_entry_of_any_other_type_is_told_where_it_is_asked_for_and_read_past() {
    let data = [b'x'; 700];
    // A sparse file whose header goes on in two blocks more, and then holds
    // what it says.
    let sparse = summed(put(header(GNU, b"sparse", b'S', 700), 482, b"\x01"));
    let more = put(vec![0; 512], 504, b"\x01");
    let long = [sparse, more, vec![0; 512], padded(&data)].concat();
    let named = pax(&[
        record("GNU.sparse.major", "1"),
        record("GNU.sparse.name", "d/real"),
        record("path", "d/GNUSparseFile.0/real"),
    ]);
    for (other, path, at) in [
        (entry(b"own", b'Z', &data), "own", 1),
        (entry(b"label", b'V', b""), "label", 1),
        (entry(b"short", b'S', &data), "short", 1),
        (long, "sparse", 1),
        ([named, entry(b"x", b'0', &data)].concat(), "d/real", 2),
    ] {
        let whole = archive(&[other, entry(b"after", b'0', b"a")]);
        let entries = read(&whole, told()).unwrap();
        assert_eq!(
            shown(&entries),
            [
                (path, EntryKind::Other, held("")),
                ("after", EntryKind::File, held("a"))
            ]
        );
        assert_eq!(entries[0].size(), 0);
        assert_eq!(refused(&whole, Limits::new()), (Kind::Unsupported, at));
        // It counts with what the others hold.
        let less = told().total_bytes(400);
        let counted = read(&whole, less);
        assert_eq!(counted.is_ok(), path == "label", "{path}");
        // None of it is written.
        assert_eq!(write(&entries), write(&entries[1..]), "{path}");
    }
}

#[test]
fn an_entry_that_is_not_read_and_leaves_the_directory_is_refused_either_way() {
    for flag in *b"1236SZV" {
        let whole = archive(&[entry(b"../it", flag, b"")]);
        for limits in [Limits::new(), told()] {
            assert_eq!(refused(&whole, limits), (Kind::Parent, 1), "{flag}");
        }
    }
    // What says more of the next entry in a way of its own hides its name.
    for flag in *b"NX" {
        let whole = archive(&[entry(b"it", flag, b"")]);
        assert_eq!(refused(&whole, told()), (Kind::Unsupported, 1), "{flag}");
    }
}
