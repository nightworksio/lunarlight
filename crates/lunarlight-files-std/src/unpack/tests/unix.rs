//! What of an archive only a Unix holds: modes, owners and links.

use std::os::unix::fs::{MetadataExt as _, symlink};

use lunarlight_tar::Owner;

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

#[test]
fn the_archive_s_permissions_are_taken_where_that_is_asked_for_and_no_other_bit_ever() {
    let sticky = Entry::of("open/", EntryKind::Directory, 0o7777).unwrap();
    let shut = Entry::of("shut/", EntryKind::Directory, 0o500).unwrap();
    let packed = archive(&[
        sticky,
        file_as("open/suid", 0o7755, b"#!"),
        file_as("open/own", 0o600, b"own"),
        file_as("shut/in", 0o440, b"in"),
        shut,
    ]);
    let dir = scratch("unpack-permissions");
    let files = Directory::new(dir.path());
    for (into, asked, modes) in [
        ("taken", true, [0o777, 0o755, 0o600, 0o440, 0o500]),
        ("kept", false, [0o755, 0o755, 0o644, 0o644, 0o755]),
    ] {
        let place = below(into);
        let how = Unpack::new().permissions(asked);
        files.unpack(&packed, Place::Below(&place), how).unwrap();
        let paths = ["open", "open/suid", "open/own", "shut/in", "shut"];
        let found = paths.map(|path| mode(&dir.path().join(into).join(path)));
        assert_eq!(found, modes, "{into}");
    }
    // Another may take it away again.
    let shut = dir.path().join("taken/shut");
    let open = std::os::unix::fs::PermissionsExt::from_mode(0o700);
    std::fs::set_permissions(shut, open).unwrap();
}

#[test]
fn a_name_that_is_no_text_is_made_as_it_is_where_the_caller_asks_and_the_disk_takes_it() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt as _;

    let raw = |path: &[u8], holds: &'static [u8]| Entry::file(path, 0o644, holds).unwrap();
    let packed = archive(&[
        raw(b"d\xe9/in\xff", b"one"),
        raw(b"d\xe9/two", b"two"),
        file("text", b"text"),
    ]);
    let dir = scratch("unpack-no-text");
    let files = Directory::new(dir.path());
    let refused = files.unpack(&packed, Place::Root, Unpack::new());
    assert_eq!(refused.unwrap_err().kind(), "archive");

    let into = below("passed");
    let passing = Unpack::new().no_text(NoTextNames::PassedOver);
    let unpacked = files.unpack(&packed, Place::Below(&into), passing);
    let unpacked = unpacked.unwrap();
    let told: Vec<_> = unpacked
        .passed_over()
        .iter()
        .map(PassedOver::path_bytes)
        .collect();
    assert_eq!(told, [&b"d\xe9/in\xff"[..], b"d\xe9/two"]);
    assert_eq!(unpacked.passed_over()[0].path(), None);
    assert_eq!(names(&dir.path().join("passed")), ["text"]);

    // Apple's disk takes no name that is no text, and nothing is left then.
    let takes = std::fs::write(dir.path().join(OsStr::from_bytes(b"\xe9")), "").is_ok();
    if takes {
        std::fs::remove_file(dir.path().join(OsStr::from_bytes(b"\xe9"))).unwrap();
    }
    let into = below("made");
    let making = Unpack::new().no_text(NoTextNames::Made);
    // The second time it goes into what the first made.
    for again in [false, true] {
        let how = making.replacing(again);
        let unpacked = files.unpack(&packed, Place::Below(&into), how);
        if !takes {
            assert_eq!(unpacked.unwrap_err().kind(), "files");
            assert_eq!(names(dir.path()), ["passed"]);
            continue;
        }
        let unpacked = unpacked.unwrap();
        assert_eq!(unpacked.files(), [below("made/text")]);
        assert_eq!(
            unpacked.no_text(),
            [&b"made/d\xe9/in\xff"[..], b"made/d\xe9/two"]
        );
        let root = dir.path().join("made").join(OsStr::from_bytes(b"d\xe9"));
        assert_eq!(
            std::fs::read(root.join(OsStr::from_bytes(b"in\xff"))).unwrap(),
            b"one"
        );
        assert_eq!(text(&root.join("two")), "two");
        assert_eq!(std::fs::read_dir(&root).unwrap().count(), 2);
    }
    if takes {
        let again = files.unpack(&packed, Place::Below(&into), making);
        let shown = below("made/d\u{fffd}/in\u{fffd}");
        assert_eq!(again, Err(UnpackError::Taken(shown)));
    }
}

#[test]
fn a_name_that_is_no_text_is_held_to_every_rule_of_a_name() {
    let dir = scratch("unpack-no-text-rules");
    let files = Directory::new(dir.path());
    let how = Unpack::new().no_text(NoTextNames::Made);
    for path in [&b"\xe9."[..], b"\xe9:x", b"a/\xe9 ", b"a\x01\xe9"] {
        let packed = archive(&[Entry::file(path, 0o644, b"x").unwrap()]);
        let refused = files.unpack(&packed, Place::Root, how).unwrap_err();
        assert_eq!(refused.kind(), "name", "{refused}");
    }
    assert_eq!(names(dir.path()), Vec::<String>::new());
}

/// Whoever is no root gives nothing away, and an owner no platform has is
/// refused whoever unpacks it.
#[test]
fn an_owner_an_archive_names_is_held_to_be_one_there_can_be() {
    let dir = scratch("unpack-owned");
    let files = Directory::new(dir.path());
    let of = |user, group| archive(&[file("x", b"x").owned_by(Owner { user, group })]);
    let (nobody, past) = (u64::from(u32::MAX), 1 << 32);
    let how = Unpack::new().owners(true);
    for (user, group) in [(nobody, 0), (0, nobody), (past, 0), (0, past)] {
        let refused = files
            .unpack(&of(user, group), Place::Root, how)
            .unwrap_err();
        let said = refused.to_string();
        assert!(
            said.contains("its owner is none this platform has"),
            "{said}"
        );
        assert_eq!(names(dir.path()), Vec::<String>::new());
    }
    // One who asks for no owners is told of none.
    let unpacked = files.unpack(&of(past, past), Place::Root, Unpack::new());
    assert_eq!(unpacked.unwrap().files(), [below("x")]);
    // One's own is given to oneself, by root, and by nobody else to anybody.
    let (user, group) = (rustix::process::geteuid(), rustix::process::getegid());
    let own = of(user.as_raw().into(), group.as_raw().into());
    let into = below("own");
    files.unpack(&own, Place::Below(&into), how).unwrap();
    let given = std::fs::metadata(dir.path().join("own/x")).unwrap();
    assert_eq!(
        (given.uid(), text(&dir.path().join("own/x"))),
        (user.as_raw(), "x".to_owned())
    );
}

/// Run by root alone, by `.github/scripts/files-root.sh`: nobody else
/// gives a file away, and a test that passes for them proves nothing.
#[test]
#[ignore = "only root gives a file away: .github/scripts/files-root.sh runs it"]
fn root_gives_each_entry_to_whom_the_archive_says() {
    assert_eq!(rustix::process::geteuid(), rustix::fs::Uid::ROOT);
    let of = |user, group| Owner { user, group };
    let packed = archive(&[
        directory("d/").owned_by(of(1001, 1002)),
        file_as("d/a", 0o4755, b"#!").owned_by(of(1003, 1004)),
        file("loose/b", b"b").owned_by(of(1005, 1006)),
    ]);
    let dir = scratch("unpack-owners");
    let files = Directory::new(dir.path());
    for asked in [true, false] {
        let into = below(if asked { "given" } else { "root" });
        let how = Unpack::new().owners(asked).permissions(true);
        files.unpack(&packed, Place::Below(&into), how).unwrap();
        let owner = |path: &str| {
            let looked = std::fs::metadata(dir.path().join(into.as_str()).join(path));
            let looked = looked.unwrap();
            (looked.uid(), looked.gid())
        };
        let expected = if asked {
            [(1001, 1002), (1003, 1004), (1005, 1006)]
        } else {
            [(0, 0); 3]
        };
        assert_eq!(["d", "d/a", "loose/b"].map(owner), expected);
        // A directory the archive does not name is its maker's, and no
        // file runs as whom it was given to.
        assert_eq!(owner("loose"), (0, 0));
        assert_eq!(mode(&dir.path().join(into.as_str()).join("d/a")), 0o755);
    }
    // A number that means nobody is no owner.
    let nobody = archive(&[file("x", b"x").owned_by(of(u64::from(u32::MAX), 0))]);
    let how = Unpack::new().owners(true);
    let refused = files.unpack(&nobody, Place::Root, how).unwrap_err();
    assert_eq!(refused.kind(), "files");
    assert_eq!(names(dir.path()), ["given", "root"]);
}

/// Run by root alone, as the test above is.
#[test]
#[ignore = "only root gives a file away: .github/scripts/files-root.sh runs it"]
fn root_gives_what_it_makes_to_the_owner_of_the_directory_it_is_in() {
    assert_eq!(rustix::process::geteuid(), rustix::fs::Uid::ROOT);
    let dir = scratch("root-inherits");
    let root = dir.path().join("theirs");
    std::fs::create_dir(&root).unwrap();
    std::os::unix::fs::chown(&root, Some(1001), Some(1002)).unwrap();
    let files = Directory::new(&root);
    let kept = Kept::OWNER.inheriting_owner(true);
    files.write_blocking(&below("made/a"), b"a", kept).unwrap();
    files.create_blocking(&below("made/b"), b"b", kept).unwrap();
    let packed = archive(&[file("c", b"c")]);
    let how = Unpack::new().kept(kept);
    files
        .unpack(&packed, Place::Below(&below("made")), how)
        .unwrap();
    for path in ["made", "made/a", "made/b", "made/c"] {
        let looked = std::fs::metadata(root.join(path)).unwrap();
        assert_eq!((looked.uid(), looked.gid()), (1001, 1002), "{path}");
    }
    // A link somebody puts at a name is not given away, nor what it
    // points at.
    std::fs::write(dir.path().join("roots"), "root").unwrap();
    symlink(dir.path().join("roots"), root.join("link")).unwrap();
    files.write_blocking(&below("link"), b"x", kept).unwrap();
    let roots = std::fs::metadata(dir.path().join("roots")).unwrap();
    assert_eq!((roots.uid(), roots.gid()), (0, 0));
    assert_eq!(text(&dir.path().join("roots")), "root");
}
