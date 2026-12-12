use std::path::{Path, PathBuf};

use lunarlight_files::{Below, Files, FilesErrorKind, Kept};
use lunarlight_testkit::{Scratch, answered};

use super::*;

/// A directory of its own for one test, taken away when it is done. Its
/// path is the one it resolves to: the temporary directory may be reached
/// through a link, as macOS's is; the root is trusted as it is named, and
/// the tests compare paths below it.
pub(crate) fn scratch(name: &str) -> Scratch {
    Scratch::new(&format!("lunarlight-files-std-{name}")).unwrap()
}

pub(crate) fn below(path: &str) -> Below {
    Below::new(path).unwrap()
}

/// The names `directory` holds, sorted.
pub(crate) fn names(directory: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(directory)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

#[test]
fn a_file_written_reads_back_whole_and_goes_when_taken_away() {
    let dir = scratch("round");
    let files = Directory::new(dir.path());
    let at = below("config/settings.json");

    assert_eq!(files.read_blocking(&at, 64), Ok(None));
    files.write_blocking(&at, b"first", Kept::SHARED).unwrap();
    files.write_blocking(&at, b"second", Kept::SHARED).unwrap();

    assert_eq!(files.read_blocking(&at, 64), Ok(Some(b"second".to_vec())));
    assert_eq!(files.read_blocking(&at, 6), Ok(Some(b"second".to_vec())));
    let larger = files.read_blocking(&at, 3).unwrap_err();
    assert_eq!(larger.reason(), FilesErrorKind::TooLarge);
    assert_eq!(larger.path(), "config/settings.json");
    assert_eq!(files.remove_blocking(&at), Ok(true));
    assert_eq!(files.read_blocking(&at, 64), Ok(None));
    assert_eq!(
        files.remove_blocking(&at),
        Ok(false),
        "nothing there is nothing to take"
    );
}

#[test]
fn a_write_leaves_only_the_file_and_makes_its_directories() {
    let dir = scratch("only");
    let files = Directory::new(dir.path());
    files
        .write_blocking(&below("a/b/c.json"), b"one\n", Kept::OWNER)
        .unwrap();
    assert_eq!(names(&dir.path().join("a/b")), ["c.json"]);
    assert_eq!(
        std::fs::read(dir.path().join("a/b/c.json")).unwrap(),
        b"one\n"
    );
}

#[test]
fn a_write_that_is_not_to_make_its_directory_is_refused_where_it_is_missing() {
    let dir = scratch("unmade");
    let files = Directory::new(dir.path());
    let refused = files
        .write_blocking(&below("missing/kept"), b"x", Kept::OWNER.making(false))
        .unwrap_err();
    assert_eq!(refused.reason(), FilesErrorKind::Absent);
    assert!(!dir.path().join("missing").exists());
    files
        .write_blocking(&below("kept"), b"x", Kept::OWNER.making(false))
        .unwrap();
}

#[test]
fn a_root_that_is_not_there_holds_nothing_and_takes_no_write() {
    let dir = scratch("rootless");
    let files = Directory::new(dir.path().join("absent"));
    assert_eq!(files.read_blocking(&below("a/b"), 8), Ok(None));
    assert_eq!(files.remove_blocking(&below("a/b")), Ok(false));
    let refused = files
        .write_blocking(&below("a/b"), b"x", Kept::OWNER)
        .unwrap_err();
    assert_eq!(refused.reason(), FilesErrorKind::Absent);
    assert!(!dir.path().join("absent").exists(), "the root is not made");
}

#[test]
fn a_file_is_not_written_over_a_directory_standing_at_its_name() {
    let dir = scratch("over");
    let files = Directory::new(dir.path());
    std::fs::create_dir_all(dir.path().join("settings.json/inside")).unwrap();

    let refused = files
        .write_blocking(&below("settings.json"), b"x", Kept::SHARED)
        .unwrap_err();

    assert_eq!(refused.reason(), FilesErrorKind::Refused);
    assert!(dir.path().join("settings.json/inside").is_dir());
    assert_eq!(
        names(dir.path()),
        ["settings.json"],
        "no hidden file is left"
    );
}

#[test]
fn a_directory_is_neither_read_nor_taken_away_as_a_file() {
    let dir = scratch("directory");
    let files = Directory::new(dir.path());
    std::fs::create_dir_all(dir.path().join("kept")).unwrap();
    assert_eq!(
        files.read_blocking(&below("kept"), 8).unwrap_err().reason(),
        FilesErrorKind::Escaped
    );
    assert_eq!(
        files.remove_blocking(&below("kept")).unwrap_err().reason(),
        FilesErrorKind::Refused
    );
    assert!(dir.path().join("kept").is_dir());
}

#[test]
fn a_file_where_a_directory_is_expected_is_refused() {
    let dir = scratch("file-on-the-way");
    let files = Directory::new(dir.path());
    std::fs::write(dir.path().join("plain"), "x").unwrap();
    for refused in [
        files.read_blocking(&below("plain/kept"), 8).unwrap_err(),
        files
            .write_blocking(&below("plain/kept"), b"x", Kept::SHARED)
            .unwrap_err(),
        files.remove_blocking(&below("plain/kept")).unwrap_err(),
    ] {
        assert_eq!(refused.reason(), FilesErrorKind::Escaped, "{refused}");
    }
}

#[test]
fn the_port_does_the_same_as_the_blocking_calls() {
    let dir = scratch("port");
    let files = Directory::new(dir.path());
    let at = below("kept");
    answered(Files::write(&files, &at, b"kept".to_vec(), Kept::OWNER))
        .unwrap()
        .unwrap();
    assert_eq!(
        answered(Files::read(&files, &at, 4)).unwrap(),
        Ok(Some(b"kept".to_vec()))
    );
    assert_eq!(answered(Files::remove(&files, &at)).unwrap(), Ok(true));
}

#[test]
fn a_directory_names_its_root_and_whether_it_refuses_hard_links() {
    let files = Directory::new("/srv/state");
    assert_eq!(files.root(), Path::new("/srv/state"));
    assert_eq!(
        files.clone().refusing_hard_links(false),
        Directory {
            root: PathBuf::from("/srv/state"),
            single: false
        }
    );
    assert_eq!(files.clone().refusing_hard_links(true), files);
}

#[test]
fn each_write_has_a_hidden_name_of_its_own_beside_the_file() {
    let one = staging("kept.json");
    let other = staging("kept.json");
    assert!(one.starts_with(".kept.json."), "{one}");
    assert!(one.ends_with(".writing"), "{one}");
    assert_ne!(one, other);
}

#[test]
fn a_length_beyond_the_bound_is_larger() {
    assert!(larger(4, 3));
    assert!(!larger(3, 3));
    assert!(!larger(0, 0));
}

#[test]
fn a_reader_never_sees_part_of_a_file() {
    let dir = scratch("whole");
    let files = Directory::new(dir.path());
    let at = below("big.json");
    let one = vec![b'1'; 1 << 20];
    let two = vec![b'2'; 1 << 20];
    files.write_blocking(&at, &one, Kept::OWNER).unwrap();
    std::thread::scope(|scope| {
        let writer = scope.spawn(|| {
            for round in 0..20 {
                let bytes = if round % 2 == 0 { &two } else { &one };
                files.write_blocking(&at, bytes, Kept::OWNER).unwrap();
            }
        });
        while !writer.is_finished() {
            let seen = files.read_blocking(&at, 1 << 21).unwrap().unwrap();
            assert!(
                seen == one || seen == two,
                "a part of a file: {} bytes",
                seen.len()
            );
        }
    });
    assert_eq!(names(dir.path()), ["big.json"]);
}
