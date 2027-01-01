use std::path::{Path, PathBuf};

use lunarlight_files::{Below, Entry, EntryKind, Files, FilesError, FilesErrorKind, Kept, Place};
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

/// A root that holds a service's state, and a directory of the operator's
/// beside it that nothing may reach, holding a secret.
pub(crate) fn project(name: &str) -> (Scratch, PathBuf, PathBuf) {
    let dir = scratch(name);
    let root = dir.path().join("root");
    std::fs::create_dir_all(root.join("config")).unwrap();
    std::fs::write(root.join("config/kept.json"), "state").unwrap();
    let elsewhere = dir.path().join("elsewhere");
    std::fs::create_dir_all(&elsewhere).unwrap();
    std::fs::write(elsewhere.join("kept.json"), "SECRET=kept").unwrap();
    (dir, root, elsewhere)
}

/// Whether the operator's directory holds its secret and nothing else, as
/// no refused or confined call may have changed it.
pub(crate) fn untouched(elsewhere: &Path) -> bool {
    std::fs::read_to_string(elsewhere.join("kept.json")).is_ok_and(|text| text == "SECRET=kept")
        && names(elsewhere) == ["kept.json"]
}

/// A link at `at` to the file `to`, which need not be there.
///
/// Windows lets an administrator make one, as the user of a hosted runner
/// is, and any user where Developer Mode is on. A test that needs a link
/// fails where none is made: it passes nowhere without one.
pub(crate) fn link_file(to: &Path, at: &Path) {
    #[cfg(unix)]
    std::os::unix::fs::symlink(to, at).unwrap();
    #[cfg(windows)]
    std::os::windows::fs::symlink_file(to, at)
        .expect("a link is made by an administrator, or by any user in Developer Mode");
}

/// A link at `at` to the directory `to`, made as [`link_file`] makes one:
/// Windows tells a link to a directory from a link to a file as it is made.
pub(crate) fn link_directory(to: &Path, at: &Path) {
    #[cfg(unix)]
    std::os::unix::fs::symlink(to, at).unwrap();
    #[cfg(windows)]
    std::os::windows::fs::symlink_dir(to, at)
        .expect("a link is made by an administrator, or by any user in Developer Mode");
}

/// A junction at `at` to the directory `to`: the link to a directory that
/// Windows lets any user make, so the one a stranger puts on the way. The
/// standard library makes none, and `mklink` of the system's shell does.
#[cfg(windows)]
pub(crate) fn junction(to: &Path, at: &Path) {
    let made = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(spoken(at))
        .arg(spoken(to))
        .output()
        .unwrap();
    assert!(made.status.success(), "{made:?}");
}

/// `path` as a program's user writes one: without the `\\?\` a path
/// starts with as the file system resolves it, which says that Windows is
/// to take every name in it as it is written. A path without it is read
/// as Windows reads any: a device's name opens the device, and a `.` or a
/// space that ends a name is dropped.
#[cfg(windows)]
pub(crate) fn spoken(path: &Path) -> PathBuf {
    let text = path.to_str().unwrap();
    PathBuf::from(text.strip_prefix(r"\\?\").unwrap_or(text))
}

/// The entries `listed` holds, each as its name and its kind.
pub(crate) fn shown(listed: &[Entry]) -> Vec<(&str, EntryKind)> {
    listed
        .iter()
        .map(|entry| (entry.name(), entry.kind()))
        .collect()
}

/// Holds `list` to what a listing of `directory`, which holds one file whose
/// name is no text, answers as it is told what to do with such a name.
#[cfg(unix)]
pub(crate) fn other_names_are_listed(
    directory: &Path,
    list: impl Fn(&Directory, usize) -> Result<Option<Vec<Entry>>, FilesError>,
) {
    std::fs::write(directory.join("a"), "x").unwrap();
    let files = Directory::new(directory);
    let passing = files.clone().with_no_text(NoText::PassedOver);
    let named = [Entry::new("a", EntryKind::File)];
    assert_eq!(list(&passing, 2).unwrap().unwrap(), named);
    // What is passed over was read, and is held to the bound.
    assert_eq!(list(&passing, 1), Err(FilesError::too_many(Place::Root, 1)));
    let telling = files.with_no_text(NoText::Told);
    let shown = Entry::no_text("caf\u{fffd}", EntryKind::File);
    let [first] = named;
    assert_eq!(list(&telling, 2).unwrap().unwrap(), [first, shown]);
    // No path reaches one, so a walk leaves it out.
    let walk = telling.walk_blocking(Place::Root, Walk::deep(), &Cursor::start());
    let walked = walk.unwrap().unwrap();
    let paths: Vec<&str> = walked.found().iter().map(|at| at.path().as_str()).collect();
    assert_eq!(paths, ["a"]);
}

/// A file made new at `config/claim` below `root` by `create`, a
/// platform's own way of making one, through the `calls` it makes it by.
pub(crate) fn claimed<C>(
    root: &Path,
    calls: &C,
    create: impl Fn(&Directory, &Below, &[u8], Kept, &dyn Fn(), &C) -> Result<bool, FilesError>,
) -> Result<bool, FilesError> {
    create(
        &Directory::new(root),
        &below("config/claim"),
        b"ours",
        Kept::OWNER,
        &|| (),
        calls,
    )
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
fn the_port_makes_lists_and_looks_as_the_blocking_calls_do() {
    let dir = scratch("port-rest");
    let files = Directory::new(dir.path());
    let at = below("made/kept");
    let create = |contents: &[u8]| {
        answered(Files::create(&files, &at, contents.to_vec(), Kept::OWNER)).unwrap()
    };
    assert_eq!(create(b"kept"), Ok(true));
    assert_eq!(create(b"again"), Ok(false));
    assert_eq!(files.read_blocking(&at, 8), Ok(Some(b"kept".to_vec())));
    assert_eq!(answered(Files::exists(&files, &at)).unwrap(), Ok(true));
    let absent = below("made/absent");
    assert_eq!(answered(Files::exists(&files, &absent)).unwrap(), Ok(false));
    let deeper = below("made/deeper");
    let make = || answered(Files::make_directory(&files, &deeper, Kept::OWNER)).unwrap();
    assert_eq!(make(), Ok(true));
    assert_eq!(make(), Ok(false));
    let parent = below("made");
    let listed = answered(Files::list(&files, Place::Below(&parent), 2)).unwrap();
    assert_eq!(
        listed,
        Ok(Some(vec![
            Entry::new("deeper", EntryKind::Directory),
            Entry::new("kept", EntryKind::File),
        ]))
    );
    let told = answered(Files::modified(&files, &at)).unwrap();
    assert!(told.unwrap().is_some());
    assert_eq!(
        answered(Files::modified(&files, &absent)).unwrap(),
        Ok(None)
    );
}

#[test]
fn a_directory_is_taken_away_only_where_it_holds_nothing() {
    let dir = scratch("port-remove-directory");
    let files = Directory::new(dir.path());
    let remove = |path: &str| answered(Files::remove_directory(&files, &below(path))).unwrap();
    let reason = |path: &str| remove(path).map_err(|refused| refused.reason());
    let kept = below("full/kept");
    files.write_blocking(&kept, b"kept", Kept::OWNER).unwrap();
    let empty = below("full/empty");
    files.make_directory_blocking(&empty, Kept::OWNER).unwrap();
    assert_eq!(reason("full"), Err(FilesErrorKind::Refused));
    assert_eq!(reason("full/kept"), Err(FilesErrorKind::Escaped));
    assert_eq!(reason("full/kept/below"), Err(FilesErrorKind::Escaped));
    assert_eq!(remove("full/empty"), Ok(true));
    assert_eq!(remove("full/empty"), Ok(false));
    assert_eq!(remove("never/there"), Ok(false));
    assert_eq!(names(&dir.path().join("full")), ["kept"]);
    assert_eq!(files.remove_blocking(&kept), Ok(true));
    assert_eq!(files.remove_directory_blocking(&below("full")), Ok(true));
    assert_eq!(names(dir.path()), Vec::<String>::new());
}

#[cfg(unix)]
#[test]
fn the_port_moves_as_the_blocking_call_does() {
    let dir = scratch("port-move");
    let files = Directory::new(dir.path());
    let (from, to) = (below("kept"), below("moved/kept"));
    files.write_blocking(&from, b"kept", Kept::OWNER).unwrap();
    let rename = || answered(Files::rename(&files, &from, &to, Kept::OWNER)).unwrap();
    assert_eq!(rename(), Ok(true));
    assert_eq!(files.read_blocking(&to, 4), Ok(Some(b"kept".to_vec())));
    files.write_blocking(&from, b"new", Kept::OWNER).unwrap();
    assert_eq!(rename(), Ok(false));
    assert_eq!(files.read_blocking(&from, 4), Ok(Some(b"new".to_vec())));
}

#[test]
fn a_path_that_climbs_or_starts_at_a_root_is_no_path_a_call_takes() {
    for path in [
        "../escape",
        "config/../../escape",
        "config/..",
        "/etc/passwd",
        "config\\..\\escape",
        "config/\0/kept",
        ".",
        "",
    ] {
        assert!(Below::new(path).is_err(), "{path:?}");
    }
}

#[test]
fn a_directory_names_its_root_and_whether_it_refuses_hard_links() {
    let files = Directory::new("/srv/state");
    assert_eq!(files.root(), Path::new("/srv/state"));
    assert_eq!(
        files.clone().refusing_hard_links(false),
        Directory {
            single: false,
            ..files.clone()
        }
    );
    assert_eq!(files.clone().refusing_hard_links(true), files);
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

#[test]
fn a_call_the_system_said_would_wait_cut_short_or_took_too_long_is_unavailable() {
    use std::io::{Error, ErrorKind};

    let path = below("state/kept");
    for (kind, reason) in [
        (ErrorKind::WouldBlock, FilesErrorKind::Unavailable),
        (ErrorKind::Interrupted, FilesErrorKind::Unavailable),
        (ErrorKind::TimedOut, FilesErrorKind::Unavailable),
        (ErrorKind::PermissionDenied, FilesErrorKind::Refused),
        (ErrorKind::StorageFull, FilesErrorKind::Refused),
    ] {
        let refused = crate::unready(&path, Error::from(kind));
        assert_eq!(refused.reason(), reason, "{kind:?}");
        assert_eq!(refused.path(), "state/kept");
    }
}

#[test]
fn a_file_the_system_stops_writing_over_is_said_to_be_written_in_part() {
    let (_dir, root, _elsewhere) = project("overwrite-partial");
    // Opened to be read alone, so the system refuses to write to it.
    let file = File::open(root.join("config/kept.json")).unwrap();
    let refused = overwritten(file, &below("config/kept.json"), b"x").unwrap_err();
    assert_eq!(refused.reason(), FilesErrorKind::Partial);
    assert_eq!(refused.path(), "config/kept.json");
}
