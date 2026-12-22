use std::error::Error as _;
use std::path::Path;

use lunarlight_files::{Below, FilesErrorKind, Kept, Names, Place, Reading, Separators};
use lunarlight_tar::{Entry, EntryKind, Kind, Limits};
use lunarlight_testkit::crc32;

use super::*;
use crate::tests::{below, names, scratch};

fn file_as<'a>(name: &str, mode: u32, holds: &'a [u8]) -> Entry<'a> {
    Entry::file(name, mode, holds).unwrap()
}

fn file<'a>(name: &str, holds: &'a [u8]) -> Entry<'a> {
    file_as(name, 0o644, holds)
}

fn directory(name: &str) -> Entry<'static> {
    Entry::of(name, EntryKind::Directory, 0o777).unwrap()
}

/// An entry that is neither a file nor a directory.
fn other(name: &str, kind: EntryKind) -> Entry<'static> {
    Entry::of(name, kind, 0o777).unwrap()
}

/// The archive of `entries`, as `lunarlight-tar` writes it.
fn archive(entries: &[Entry<'_>]) -> Vec<u8> {
    lunarlight_tar::write(entries)
}

/// `archive` with the header that starts at `header` naming `name` in
/// place of the first bytes of its own name, and holding its own
/// checksum: for a name no entry that is written has.
fn named(mut archive: Vec<u8>, header: usize, name: &[u8]) -> Vec<u8> {
    let block = &mut archive[header..header.saturating_add(512)];
    block[..name.len()].copy_from_slice(name);
    block[148..156].copy_from_slice(b"        ");
    let sum: u32 = block.iter().map(|byte| u32::from(*byte)).sum();
    block[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
    archive
}

/// `bytes` as gzip: one member of stored blocks.
fn gzipped(bytes: &[u8]) -> Vec<u8> {
    let mut member = vec![0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 0];
    for block in bytes.chunks(65_535) {
        let length = u16::try_from(block.len()).unwrap();
        member.push(0);
        member.extend_from_slice(&length.to_le_bytes());
        member.extend_from_slice(&(!length).to_le_bytes());
        member.extend_from_slice(block);
    }
    member.extend_from_slice(&[1, 0, 0, 0xff, 0xff]);
    member.extend_from_slice(&crc32(bytes).to_le_bytes());
    member.extend_from_slice(&u32::try_from(bytes.len()).unwrap().to_le_bytes());
    member
}

fn text(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap()
}

fn each_below(paths: &[&str]) -> Vec<Below> {
    paths.iter().map(|path| below(path)).collect()
}

#[test]
fn an_archive_is_unpacked_into_its_files_and_directories() {
    let dir = scratch("unpack-whole");
    let files = Directory::new(dir.path());
    let packed = archive(&[
        directory("app/"),
        file("app/a.txt", b"first"),
        file("app/sub/b.txt", b"second"),
        directory("app/empty/"),
        file("top", b""),
    ]);

    let unpacked = files.unpack(&packed, Place::Root, Unpack::new()).unwrap();

    assert_eq!(
        unpacked.files(),
        each_below(&["app/a.txt", "app/sub/b.txt", "top"])
    );
    assert_eq!(unpacked.directories(), each_below(&["app", "app/empty"]));
    assert_eq!(unpacked.passed_over(), Vec::<PassedOver>::new());
    assert_eq!(text(&dir.path().join("app/a.txt")), "first");
    assert_eq!(text(&dir.path().join("app/sub/b.txt")), "second");
    assert_eq!(text(&dir.path().join("top")), "");
    assert!(dir.path().join("app/empty").is_dir());
    assert_eq!(names(dir.path()), ["app", "top"]);
    assert_eq!(names(&dir.path().join("app")), ["a.txt", "empty", "sub"]);
}

#[test]
fn an_archive_of_nothing_makes_nothing() {
    let dir = scratch("unpack-nothing");
    let files = Directory::new(dir.path());

    let unpacked = files.unpack(&archive(&[]), Place::Root, Unpack::new());

    assert_eq!(unpacked, Ok(Unpacked::default()));
    assert_eq!(names(dir.path()), Vec::<String>::new());
}

#[test]
fn an_archive_is_unpacked_below_the_place_it_is_handed() {
    let dir = scratch("unpack-place");
    let files = Directory::new(dir.path());
    let into = below("releases/one");
    let packed = archive(&[directory("bin/"), file("bin/tool", b"#!")]);

    let unpacked = files
        .unpack(&packed, Place::Below(&into), Unpack::new())
        .unwrap();

    assert_eq!(unpacked.files(), each_below(&["releases/one/bin/tool"]));
    assert_eq!(unpacked.directories(), each_below(&["releases/one/bin"]));
    assert_eq!(text(&dir.path().join("releases/one/bin/tool")), "#!");
    assert_eq!(names(dir.path()), ["releases"]);
}

#[test]
fn a_name_that_is_taken_ends_the_unpacking_and_is_left_as_it_is() {
    let dir = scratch("unpack-taken");
    let files = Directory::new(dir.path());
    std::fs::write(dir.path().join("b"), "kept").unwrap();
    let packed = archive(&[file("a", b"new"), file("b", b"new"), file("c", b"new")]);

    let refused = files
        .unpack(&packed, Place::Root, Unpack::new())
        .unwrap_err();

    assert_eq!(refused, UnpackError::Taken(below("b")));
    assert_eq!(text(&dir.path().join("b")), "kept");
    assert_eq!(
        text(&dir.path().join("a")),
        "new",
        "made before it, and stays"
    );
    assert_eq!(names(dir.path()), ["a", "b"], "nothing after it is made");
}

#[test]
fn a_name_that_is_taken_is_written_over_where_the_caller_says_so() {
    let dir = scratch("unpack-replace");
    let files = Directory::new(dir.path());
    std::fs::write(dir.path().join("b"), "kept").unwrap();
    let packed = archive(&[file("a", b"new"), file("b", b"newer"), file("c", b"new")]);

    let unpacked = files
        .unpack(&packed, Place::Root, Unpack::new().replacing(true))
        .unwrap();

    assert_eq!(unpacked.files(), each_below(&["a", "b", "c"]));
    assert_eq!(text(&dir.path().join("b")), "newer");
    assert_eq!(names(dir.path()), ["a", "b", "c"]);
}

#[test]
fn a_path_named_twice_is_refused_at_the_second_unless_files_are_replaced() {
    let packed = archive(&[file("a", b"first"), file("a", b"second")]);

    let dir = scratch("unpack-twice");
    let files = Directory::new(dir.path());
    let refused = files.unpack(&packed, Place::Root, Unpack::new());
    assert_eq!(refused, Err(UnpackError::Taken(below("a"))));
    assert_eq!(text(&dir.path().join("a")), "first");

    let dir = scratch("unpack-twice-replaced");
    let files = Directory::new(dir.path());
    let unpacked = files
        .unpack(&packed, Place::Root, Unpack::new().replacing(true))
        .unwrap();
    assert_eq!(unpacked.files(), each_below(&["a", "a"]));
    assert_eq!(text(&dir.path().join("a")), "second");
}

#[test]
fn an_archive_with_a_link_a_device_or_a_pipe_is_refused_before_anything_is_made() {
    let kinds = [
        EntryKind::HardLink,
        EntryKind::SymbolicLink,
        EntryKind::CharacterDevice,
        EntryKind::BlockDevice,
        EntryKind::Fifo,
    ];
    for kind in kinds {
        let dir = scratch(&format!("unpack-other-{}", kind.name()));
        let files = Directory::new(dir.path());
        let packed = archive(&[file("a", b"a"), other("b/other", kind), file("c", b"c")]);

        let refused = files.unpack(&packed, Place::Root, Unpack::new());

        let expected = UnpackError::Other {
            path: "b/other".to_owned(),
            kind,
        };
        assert_eq!(refused, Err(expected), "{kind:?}");
        assert!(names(dir.path()).is_empty(), "{kind:?}");
    }
}

#[test]
fn a_link_a_device_and_a_pipe_are_passed_over_and_told_where_the_caller_says_so() {
    let dir = scratch("unpack-passed");
    let files = Directory::new(dir.path());
    let packed = archive(&[
        file("a", b"a"),
        other("soft", EntryKind::SymbolicLink),
        other("d/hard", EntryKind::HardLink),
        other("pipe", EntryKind::Fifo),
        file("c", b"c"),
    ]);

    let unpacked = files
        .unpack(
            &packed,
            Place::Root,
            Unpack::new().passing_over_others(true),
        )
        .unwrap();

    assert_eq!(unpacked.files(), each_below(&["a", "c"]));
    let told: Vec<(&str, EntryKind)> = unpacked
        .passed_over()
        .iter()
        .map(|passed| (passed.path(), passed.kind()))
        .collect();
    assert_eq!(
        told,
        [
            ("soft", EntryKind::SymbolicLink),
            ("d/hard", EntryKind::HardLink),
            ("pipe", EntryKind::Fifo),
        ]
    );
    assert_eq!(names(dir.path()), ["a", "c"], "none of them is made");
}

#[test]
fn an_archive_that_is_not_read_makes_nothing() {
    let dir = scratch("unpack-hostile");
    let root = dir.path().join("root");
    std::fs::create_dir(&root).unwrap();
    let files = Directory::new(&root);
    // The second header is the third block: one that names `xx/outside`
    // is made to name a path no entry that is written has.
    let two = archive(&[file("a", b"a"), file("xx/outside", b"x")]);
    let whole = archive(&[file("a", b"a")]);
    let cases = [
        (named(two.clone(), 1024, b"../"), Kind::Parent, 2),
        (named(two.clone(), 1024, b"/"), Kind::Absolute, 2),
        (named(two, 1024, b"x\\"), Kind::Backslash, 2),
        (whole[..whole.len() - 1024].to_vec(), Kind::Truncated, 1),
    ];
    for (packed, kind, header) in cases {
        for how in [Unpack::new(), Unpack::new().names(Names::Any)] {
            let refused = files.unpack(&packed, Place::Root, how).unwrap_err();

            assert_eq!(refused.kind(), "archive");
            let UnpackError::Archive(error) = refused else {
                panic!("{refused:?}");
            };
            assert_eq!((error.reason(), error.header()), (kind, header));
            assert!(names(&root).is_empty(), "{kind:?}");
            assert_eq!(names(dir.path()), ["root"], "{kind:?}");
        }
    }
}

#[test]
fn an_archive_is_read_within_the_limits_the_caller_names() {
    let dir = scratch("unpack-limits");
    let files = Directory::new(dir.path());
    let packed = archive(&[file("a", b"a"), file("b", b"b")]);
    let one = Unpack::new().limits(Limits::new().entries(1));
    let two = Unpack::new().limits(Limits::new().entries(2));

    let refused = files.unpack(&packed, Place::Root, one).unwrap_err();

    assert_eq!(refused.kind(), "archive");
    let UnpackError::Archive(error) = refused else {
        panic!("{refused:?}");
    };
    assert_eq!(error.reason(), Kind::TooManyEntries { most: 1 });
    assert_eq!(names(dir.path()), Vec::<String>::new());
    assert!(files.unpack(&packed, Place::Root, two).is_ok());
    assert_eq!(names(dir.path()), ["a", "b"]);
}

#[test]
fn the_first_segments_of_every_path_are_left_out_where_the_caller_says_so() {
    let packed = archive(&[
        directory("pkg/"),
        file("pkg/a", b"a"),
        directory("pkg/d/"),
        file("pkg/d/b", b"b"),
        file("top", b"t"),
    ]);

    let dir = scratch("unpack-strip-one");
    let files = Directory::new(dir.path());
    let unpacked = files
        .unpack(&packed, Place::Root, Unpack::new().stripping(1))
        .unwrap();
    assert_eq!(unpacked.files(), each_below(&["a", "d/b"]));
    assert_eq!(unpacked.directories(), each_below(&["d"]));
    let told: Vec<(&str, EntryKind)> = unpacked
        .passed_over()
        .iter()
        .map(|passed| (passed.path(), passed.kind()))
        .collect();
    assert_eq!(told, [("top", EntryKind::File)]);
    assert_eq!(names(dir.path()), ["a", "d"]);
    assert_eq!(text(&dir.path().join("d/b")), "b");

    let dir = scratch("unpack-strip-two");
    let files = Directory::new(dir.path());
    let into = below("into");
    let unpacked = files
        .unpack(&packed, Place::Below(&into), Unpack::new().stripping(2))
        .unwrap();
    assert_eq!(unpacked.files(), each_below(&["into/b"]));
    assert_eq!(unpacked.directories(), Vec::<Below>::new());
    assert_eq!(unpacked.passed_over().len(), 2, "`pkg/a` and `top`");
    assert_eq!(names(dir.path()), ["into"]);
    assert_eq!(names(&dir.path().join("into")), ["b"]);
}

#[test]
fn a_name_not_every_file_system_takes_is_refused_unless_the_caller_takes_any() {
    // A drive, a place on a drive, a stream of a file, a device and a
    // name Windows cuts the end of: each with the segment that is refused.
    let cases = [
        ("a/C:/x", 1),
        ("a/C:x", 1),
        ("a/f:stream", 1),
        ("CON", 0),
        ("d/com1.txt", 1),
        ("a./b", 0),
        ("a/b ", 1),
    ];
    for (at, (path, segment)) in cases.into_iter().enumerate() {
        let dir = scratch(&format!("unpack-portable-{at}"));
        let files = Directory::new(dir.path());
        let packed = archive(&[file("fine", b"f"), file(path, b"x")]);

        let refused = files.unpack(&packed, Place::Root, Unpack::new());

        let expected = UnpackError::Name {
            path: path.to_owned(),
            error: lunarlight_files::Error::Unportable { at: segment },
        };
        assert_eq!(refused, Err(expected), "{path}");
        assert!(names(dir.path()).is_empty(), "nothing is made: {path}");

        // Any name is taken where the caller says so, and the platform
        // takes it: on Unix each of these is a file's name. Anywhere else
        // the names Windows does not take as a file's are refused still.
        let any = files.unpack(&packed, Place::Root, Unpack::new().names(Names::Any));
        if cfg!(unix) {
            assert_eq!(any.map(|made| made.files().len()), Ok(2), "{path}");
            assert_eq!(text(&dir.path().join(path)), "x");
        } else {
            let expected = UnpackError::Name {
                path: path.to_owned(),
                error: lunarlight_files::Error::Unportable { at: segment },
            };
            assert_eq!(any, Err(expected), "{path}");
            assert!(names(dir.path()).is_empty(), "nothing is made: {path}");
        }
    }
    // The place unpacked into is held to the same names with the path.
    let dir = scratch("unpack-portable-place");
    let files = Directory::new(dir.path());
    let into = below("a\u{202e}b");
    let packed = archive(&[file("fine", b"f")]);
    let refused = files.unpack(&packed, Place::Below(&into), Unpack::new());
    assert_eq!(refused.unwrap_err().kind(), "name");
    assert_eq!(names(dir.path()), Vec::<String>::new());
}

#[test]
fn a_name_that_is_not_seen_as_it_is_written_is_refused_on_every_platform() {
    // A name shown as `photoexe.jpg`, a control above ASCII's, the one
    // ASCII ends with, and one that ends a line.
    let cases = [
        ("photo\u{202e}gpj.exe", 0),
        ("a\u{85}b", 0),
        ("d/a\u{7f}", 1),
        ("d/a\u{2028}b", 1),
        ("\u{2066}a\u{2069}", 0),
    ];
    for (at, (path, segment)) in cases.into_iter().enumerate() {
        let dir = scratch(&format!("unpack-unseen-{at}"));
        let files = Directory::new(dir.path());
        let packed = archive(&[file("fine", b"f"), file(path, b"x")]);

        let refused = files.unpack(&packed, Place::Root, Unpack::new());

        let expected = UnpackError::Name {
            path: path.to_owned(),
            error: lunarlight_files::Error::Unportable { at: segment },
        };
        assert_eq!(refused, Err(expected), "{path:?}");
        assert!(names(dir.path()).is_empty(), "nothing is made: {path:?}");

        // Each is a name every platform takes as a file's, so it is made
        // where the caller takes any.
        let any = files.unpack(&packed, Place::Root, Unpack::new().names(Names::Any));
        assert_eq!(any.map(|made| made.files().len()), Ok(2), "{path:?}");
        assert_eq!(text(&dir.path().join(path)), "x");
    }
}

#[test]
fn a_name_of_any_script_is_unpacked_unless_the_caller_asks_for_ascii() {
    let paths = [
        "caf\u{e9}/na\u{ef}ve.md",
        "\u{65e5}\u{672c}\u{8a9e}.txt",
        "\u{5e9}\u{5dc}\u{5d5}\u{5dd}",
        "\u{1f469}\u{200d}\u{1f467}.png",
        // What looks like a colon and like a device is neither.
        "a\u{ff1a}b",
        "\u{ff23}\u{ff2f}\u{ff2e}",
    ];
    let dir = scratch("unpack-scripts");
    let files = Directory::new(dir.path());
    let entries: Vec<Entry<'_>> = paths.iter().map(|path| file(path, b"x")).collect();
    let packed = archive(&entries);

    let unpacked = files.unpack(&packed, Place::Root, Unpack::new()).unwrap();

    assert_eq!(unpacked.files(), each_below(&paths));
    for path in paths {
        assert_eq!(text(&dir.path().join(path)), "x", "{path}");
    }

    // Printable ASCII alone where the caller asks for it, and nothing is
    // made of an archive with any other name.
    for (at, path) in paths.into_iter().enumerate() {
        let dir = scratch(&format!("unpack-ascii-{at}"));
        let files = Directory::new(dir.path());
        let packed = archive(&[file("fine", b"f"), file(path, b"x")]);
        let strict = Unpack::new().names(Names::Portable);
        let refused = files.unpack(&packed, Place::Root, strict);
        let expected = UnpackError::Name {
            path: path.to_owned(),
            error: lunarlight_files::Error::Unportable { at: 0 },
        };
        assert_eq!(refused, Err(expected), "{path}");
        assert!(names(dir.path()).is_empty(), "nothing is made: {path}");
    }
}

#[test]
fn two_names_the_disk_holds_to_be_one_file_never_leave_the_second_over_the_first() {
    // Two that differ by case, and two by how an accent is written: in
    // one letter, and as a letter and the accent after it.
    let pairs = [("Readme", "README"), ("caf\u{e9}", "cafe\u{301}")];
    for (at, (first, second)) in pairs.into_iter().enumerate() {
        let dir = scratch(&format!("unpack-one-file-{at}"));
        let files = Directory::new(dir.path());
        let packed = archive(&[file(first, b"first"), file(second, b"second")]);

        let unpacked = files.unpack(&packed, Place::Root, Unpack::new());

        // A disk that tells them apart holds both. One that does not
        // refuses the second itself, where the file is made.
        match unpacked {
            Ok(made) => {
                assert_eq!(made.files(), each_below(&[first, second]));
                assert_eq!(names(dir.path()).len(), 2, "{first}");
                assert_eq!(text(&dir.path().join(second)), "second");
            }
            Err(error) => {
                assert_eq!(error, UnpackError::Taken(below(second)));
                assert_eq!(names(dir.path()), [first]);
            }
        }
        assert_eq!(text(&dir.path().join(first)), "first", "{first}");

        // Where the caller has files replaced, the last one named is
        // what its own name reads, on either disk.
        let dir = scratch(&format!("unpack-one-file-replaced-{at}"));
        let files = Directory::new(dir.path());
        let replacing = Unpack::new().replacing(true);
        let made = files.unpack(&packed, Place::Root, replacing).unwrap();
        assert_eq!(made.files(), each_below(&[first, second]));
        assert_eq!(text(&dir.path().join(second)), "second", "{second}");
    }
}

#[test]
fn a_path_is_read_by_the_platform_s_own_rules_whatever_names_are_asked_for() {
    let own = Unpack::new();
    let any = own.names(Names::Any);
    assert_eq!(own.names, Names::Everywhere);
    assert!(Below::with("a/C:x", own.reading()).is_err());
    assert!(Below::with("fine/caf\u{e9}.txt", own.reading()).is_ok());
    let strict = own.names(Names::Portable);
    assert!(Below::with("fine/caf\u{e9}.txt", strict.reading()).is_err());
    assert_ne!(strict.reading(), own.reading());
    assert!(Below::with("fine/name.txt", own.reading()).is_ok());
    assert!(Below::with("fine/name.txt", any.reading()).is_ok());
    assert_eq!(Below::with("a/C:x", any.reading()).is_ok(), cfg!(unix));
    assert_eq!(Below::with("CON", any.reading()).is_ok(), cfg!(unix));
    assert_eq!(
        any.reading(),
        if cfg!(unix) {
            Reading::new().names(Names::Any)
        } else {
            Reading::new()
                .names(Names::Any)
                .separators(Separators::Both)
        }
    );
    assert_ne!(any.reading(), own.reading());
}

#[test]
fn a_gzipped_archive_is_read_out_within_bounds_and_unpacked_in_one_call() {
    let dir = scratch("unpack-gzip");
    let files = Directory::new(dir.path());
    let tar = archive(&[directory("d/"), file("d/a", b"first"), file("b", b"second")]);
    let packed = gzipped(&tar);
    let own = lunarlight_gzip::Limits::new().ratio(2);

    // Plain tar is what is read unless the caller says it is gzip.
    let plain = files
        .unpack(&packed, Place::Root, Unpack::new())
        .unwrap_err();
    assert_eq!(plain.kind(), "archive");
    let unread = files.unpack(&tar, Place::Root, Unpack::new().gzipped(own));
    let UnpackError::Gzip(error) = unread.unwrap_err() else {
        panic!("gzip was asked for");
    };
    assert_eq!(error.kind(), "magic");
    assert_eq!(names(dir.path()), Vec::<String>::new());

    // What gzip's own limits refuse makes nothing.
    let small = Unpack::new().gzipped(own.output_bytes(100));
    let refused = files.unpack(&packed, Place::Root, small).unwrap_err();
    assert_eq!(refused.kind(), "gzip");
    assert_eq!(
        refused,
        UnpackError::Gzip(lunarlight_gzip::read(&packed, own.output_bytes(100)).unwrap_err())
    );
    assert_eq!(names(dir.path()), Vec::<String>::new());

    let unpacked = files
        .unpack(&packed, Place::Root, Unpack::new().gzipped(own))
        .unwrap();
    assert_eq!(unpacked.files(), each_below(&["d/a", "b"]));
    assert_eq!(text(&dir.path().join("d/a")), "first");
    assert_eq!(text(&dir.path().join("b")), "second");
}

#[test]
fn the_tar_limits_bound_what_is_read_out_of_gzip_and_hold_again_after() {
    let own = lunarlight_gzip::Limits::new();
    let room = |total: u64, entries: usize, gzip: lunarlight_gzip::Limits| {
        Unpack::new()
            .limits(Limits::new().total_bytes(total).entries(entries))
            .inflating(gzip)
            .most_output_bytes()
    };
    // The bytes the entries may hold, 2048 for each entry, and 10240.
    assert_eq!(room(0, 0, own), 10_240);
    assert_eq!(room(1, 0, own), 10_241);
    assert_eq!(room(0, 1, own), 12_288);
    assert_eq!(room(100, 3, own), 100 + 3 * 2048 + 10_240);
    // Whichever is less of that and gzip's own, and gzip's other limits
    // as they are.
    assert_eq!(room(0, 0, own.output_bytes(10_239)), 10_239);
    assert_eq!(room(0, 0, own.output_bytes(10_240)), 10_240);
    assert_eq!(room(0, 0, own.output_bytes(10_241)), 10_240);
    assert_eq!(room(u64::MAX, usize::MAX, own), 1 << 30);
    assert_eq!(
        room(u64::MAX, usize::MAX, own.output_bytes(u64::MAX)),
        u64::MAX
    );
    let kept = Unpack::new().inflating(own.ratio(7).members(2));
    assert_eq!(kept, own.ratio(7).members(2));

    // An archive larger than the tar limits take is refused as it is read
    // out, and one within them is held to them again by tar.
    let dir = scratch("unpack-gzip-limits");
    let files = Directory::new(dir.path());
    let big = vec![b'x'; 20_000];
    let packed = gzipped(&archive(&[file("big", &big)]));
    let gzip = own.ratio(2);
    let tight = Unpack::new()
        .gzipped(gzip)
        .limits(Limits::new().total_bytes(5000).entries(1));
    let refused = files.unpack(&packed, Place::Root, tight).unwrap_err();
    let UnpackError::Gzip(error) = refused else {
        panic!("{refused:?}");
    };
    assert_eq!(
        error.reason(),
        lunarlight_gzip::Kind::TooLarge {
            most: 5000 + 2048 + 10_240
        }
    );
    let within = Unpack::new()
        .gzipped(gzip)
        .limits(Limits::new().total_bytes(19_999));
    let refused = files.unpack(&packed, Place::Root, within).unwrap_err();
    let UnpackError::Archive(error) = refused else {
        panic!("{refused:?}");
    };
    assert_eq!(error.reason(), Kind::TooLarge { most: 19_999 });
    assert_eq!(names(dir.path()), Vec::<String>::new());
    let enough = Unpack::new()
        .gzipped(gzip)
        .limits(Limits::new().total_bytes(20_000));
    assert!(files.unpack(&packed, Place::Root, enough).is_ok());
    assert_eq!(names(dir.path()), ["big"]);
}

#[test]
fn a_directory_named_where_a_file_stands_is_refused_and_what_was_made_stays() {
    let dir = scratch("unpack-file-in-the-way");
    let files = Directory::new(dir.path());
    let packed = archive(&[file("a", b"a"), directory("a/"), file("b", b"b")]);

    let refused = files
        .unpack(&packed, Place::Root, Unpack::new())
        .unwrap_err();

    assert_eq!(refused.kind(), "files");
    let UnpackError::Files(error) = refused else {
        panic!("{refused:?}");
    };
    assert_eq!(error.reason(), FilesErrorKind::Escaped);
    assert_eq!(error.path(), "a");
    assert_eq!(names(dir.path()), ["a"]);
    assert_eq!(text(&dir.path().join("a")), "a");
}

#[test]
fn a_directory_that_is_already_there_is_told_and_left() {
    let dir = scratch("unpack-directory-there");
    let files = Directory::new(dir.path());
    std::fs::create_dir(dir.path().join("d")).unwrap();
    std::fs::write(dir.path().join("d/kept"), "kept").unwrap();
    let packed = archive(&[directory("d/"), file("d/new", b"new")]);

    let unpacked = files.unpack(&packed, Place::Root, Unpack::new()).unwrap();

    assert_eq!(unpacked.directories(), each_below(&["d"]));
    assert_eq!(names(&dir.path().join("d")), ["kept", "new"]);
    assert_eq!(text(&dir.path().join("d/kept")), "kept");
}

#[test]
fn an_error_says_its_kind_what_it_is_about_and_what_it_comes_from() {
    let archive_error = lunarlight_tar::read(&[], Limits::new()).unwrap_err();
    let files_error = FilesError::new(FilesErrorKind::Escaped, &below("a/b"), "a link");
    let name_error = lunarlight_files::Error::Unportable { at: 0 };
    let gzip_error = lunarlight_gzip::read(&[], lunarlight_gzip::Limits::new()).unwrap_err();
    assert_eq!(UnpackError::from(gzip_error), UnpackError::Gzip(gzip_error));
    let cases = [
        (
            UnpackError::from(gzip_error),
            "gzip",
            format!("the archive is not read out of gzip: {gzip_error}"),
            Some(gzip_error.to_string()),
        ),
        (
            UnpackError::from(archive_error),
            "archive",
            format!("the archive is not read: {archive_error}"),
            Some(archive_error.to_string()),
        ),
        (
            UnpackError::Other {
                path: "d/l".to_owned(),
                kind: EntryKind::SymbolicLink,
            },
            "other",
            "`d/l` is a symbolic_link, which is neither a file nor a directory".to_owned(),
            None,
        ),
        (
            UnpackError::Name {
                path: "CON".to_owned(),
                error: name_error,
            },
            "name",
            format!("`CON` is not unpacked: {name_error}"),
            Some(name_error.to_string()),
        ),
        (
            UnpackError::Taken(below("a/b")),
            "taken",
            "something stands at `a/b`".to_owned(),
            None,
        ),
        (
            UnpackError::from(files_error.clone()),
            "files",
            files_error.to_string(),
            Some(files_error.to_string()),
        ),
    ];
    for (error, kind, shown, source) in cases {
        assert_eq!(error.kind(), kind);
        assert_eq!(error.to_string(), shown);
        assert_eq!(error.source().map(ToString::to_string), source, "{kind}");
    }
    assert_eq!(
        UnpackError::from(archive_error),
        UnpackError::Archive(archive_error)
    );
}

#[test]
fn unpacking_is_as_careful_as_it_gets_unless_the_caller_says_otherwise() {
    let own = Unpack::new();
    assert_eq!(Unpack::default(), own);
    assert_eq!(own.limits, Limits::new());
    assert_eq!(own.kept, Kept::SHARED);
    assert_eq!(own.names, Names::Everywhere);
    assert_eq!(own.gzip, None);
    let gzip = lunarlight_gzip::Limits::new().members(1);
    assert_eq!(own.gzipped(gzip).gzip, Some(gzip));
    assert_eq!(
        (own.replaces, own.passes, own.strips, own.runs),
        (false, false, 0, true)
    );
    assert_eq!(own.kept(Kept::OWNER).kept, Kept::OWNER);
    assert!(!own.executables(false).runs);
    assert!(own.replacing(true).replaces && own.passing_over_others(true).passes);
    assert_eq!(own.stripping(2).strips, 2);
    assert_eq!(own.names(Names::Any).names, Names::Any);
}

#[test]
fn only_whether_a_file_is_run_is_taken_from_an_archives_mode() {
    let shared = Unpack::new();
    let owner = shared.kept(Kept::OWNER);
    let group = shared.kept(Kept::SHARED.with_file_mode(0o750));
    let cases = [
        (shared, 0o755, 0o755),
        (shared, 0o644, 0o644),
        (shared, 0o100, 0o755),
        (shared, 0o010, 0o755),
        (shared, 0o001, 0o755),
        (shared, 0o666, 0o644),
        (shared, 0o4755, 0o755),
        (owner, 0o755, 0o700),
        (owner, 0o644, 0o600),
        (group, 0o755, 0o750),
        (group, 0o640, 0o750),
        (shared.executables(false), 0o755, 0o644),
        (owner.executables(false), 0o644, 0o600),
    ];
    for (how, archived, made) in cases {
        assert_eq!(how.file(archived).file_mode(), made, "{archived:o}");
        assert_eq!(
            how.file(archived).directory_mode(),
            how.kept.directory_mode()
        );
    }
}

#[cfg(unix)]
mod unix {
    use std::os::unix::fs::{MetadataExt as _, symlink};

    use super::*;

    fn mode(path: &Path) -> u32 {
        std::fs::symlink_metadata(path).unwrap().mode() & 0o7777
    }

    #[test]
    fn a_file_and_a_directory_are_made_with_the_modes_the_caller_keeps() {
        let dir = scratch("unpack-modes");
        let files = Directory::new(dir.path());
        let packed = archive(&[
            directory("d/"),
            file_as("d/tool", 0o4777, b"#!"),
            file_as("d/text", 0o666, b"text"),
        ]);

        files.unpack(&packed, Place::Root, Unpack::new()).unwrap();

        assert_eq!(mode(&dir.path().join("d")), 0o755);
        assert_eq!(mode(&dir.path().join("d/tool")), 0o755);
        assert_eq!(mode(&dir.path().join("d/text")), 0o644);

        let dir = scratch("unpack-modes-owner");
        let files = Directory::new(dir.path());
        let how = Unpack::new().kept(Kept::OWNER).replacing(true);
        files.unpack(&packed, Place::Root, how).unwrap();

        assert_eq!(mode(&dir.path().join("d")), 0o700);
        assert_eq!(mode(&dir.path().join("d/tool")), 0o700);
        assert_eq!(mode(&dir.path().join("d/text")), 0o600);
    }

    #[test]
    fn nothing_is_unpacked_through_a_link_that_stands_on_the_way() {
        let dir = scratch("unpack-link-on-the-way");
        let root = dir.path().join("root");
        let elsewhere = dir.path().join("elsewhere");
        std::fs::create_dir(&root).unwrap();
        std::fs::create_dir(&elsewhere).unwrap();
        symlink(&elsewhere, root.join("logs")).unwrap();
        let files = Directory::new(&root);
        let packed = archive(&[file("logs/passwd", b"root::0:0::/:/bin/sh\n")]);

        for how in [Unpack::new(), Unpack::new().replacing(true)] {
            let refused = files.unpack(&packed, Place::Root, how).unwrap_err();

            let UnpackError::Files(error) = refused else {
                panic!("{refused:?}");
            };
            assert_eq!(error.reason(), FilesErrorKind::Escaped);
            assert_eq!(names(&elsewhere), Vec::<String>::new());
        }
    }

    #[test]
    fn a_link_an_archive_names_is_never_made_so_what_follows_it_stays_below() {
        let dir = scratch("unpack-link-in-archive");
        let root = dir.path().join("root");
        let elsewhere = dir.path().join("elsewhere");
        std::fs::create_dir(&root).unwrap();
        std::fs::create_dir(&elsewhere).unwrap();
        let files = Directory::new(&root);
        let packed = archive(&[
            other("logs", EntryKind::SymbolicLink),
            file("logs/passwd", b"inside"),
        ]);

        let unpacked = files
            .unpack(
                &packed,
                Place::Root,
                Unpack::new().passing_over_others(true),
            )
            .unwrap();

        assert_eq!(unpacked.files(), each_below(&["logs/passwd"]));
        assert!(root.join("logs").symlink_metadata().unwrap().is_dir());
        assert_eq!(text(&root.join("logs/passwd")), "inside");
        assert_eq!(names(&elsewhere), Vec::<String>::new());
    }

    #[test]
    fn a_file_is_never_written_through_a_link_that_stands_at_its_name() {
        let dir = scratch("unpack-link-at-name");
        let root = dir.path().join("root");
        let elsewhere = dir.path().join("elsewhere");
        std::fs::create_dir(&root).unwrap();
        std::fs::create_dir(&elsewhere).unwrap();
        std::fs::write(elsewhere.join("kept"), "kept").unwrap();
        symlink(elsewhere.join("kept"), root.join("a")).unwrap();
        let files = Directory::new(&root);
        let packed = archive(&[file("a", b"new")]);

        let refused = files.unpack(&packed, Place::Root, Unpack::new());
        assert_eq!(refused, Err(UnpackError::Taken(below("a"))));
        assert_eq!(text(&elsewhere.join("kept")), "kept");

        let replaced = files.unpack(&packed, Place::Root, Unpack::new().replacing(true));
        assert_eq!(replaced.map(|made| made.files().len()), Ok(1));
        assert_eq!(text(&elsewhere.join("kept")), "kept");
        assert!(root.join("a").symlink_metadata().unwrap().is_file());
        assert_eq!(text(&root.join("a")), "new");
    }
}
