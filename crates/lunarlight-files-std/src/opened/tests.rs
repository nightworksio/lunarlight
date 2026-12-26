use std::fs;
use std::time::{Duration, SystemTime};

use lunarlight_files::Kept;

use super::*;
use crate::tests::{below, scratch};

/// The file `a` of `made`, holding `contents`, opened.
fn opened(files: &Directory, contents: &[u8]) -> OpenedFile {
    let at = below("a");
    files.write_blocking(&at, contents, Kept::PRIVATE).unwrap();
    files.open_blocking(&at).unwrap().unwrap()
}

/// Says that the file at `path` was last written `by` after `file` was.
fn written_after(file: &OpenedFile, path: &std::path::Path, by: Duration) {
    let at = file.version().modified.unwrap().checked_add(by).unwrap();
    let written = fs::OpenOptions::new().write(true).open(path).unwrap();
    written.set_modified(at).unwrap();
}

#[test]
fn a_file_is_read_at_most_256_kib_at_once() {
    let made = scratch("opened");
    let whole = vec![7; 262_147];
    let mut file = opened(&Directory::new(made.path()), &whole);
    assert_eq!(file.version().length, 262_147);
    assert_eq!(file.read_blocking(0, u64::MAX).unwrap().len(), 262_144);
    assert_eq!(file.read_blocking(262_144, u64::MAX), Ok(vec![7; 3]));
    assert_eq!(file.read_blocking(262_147, 9), Ok(Vec::new()));
    let shown = format!("{file:?}");
    assert!(shown.starts_with("OpenedFile { path: "), "{shown}");
    assert_eq!(file.path(), &below("a"));
}

#[test]
fn a_file_replaced_is_read_on_as_the_one_it_was() {
    let made = scratch("opened-replaced");
    let files = Directory::new(made.path());
    let mut old = opened(&files, b"the old one");
    let new = opened(&files, b"another");
    assert_eq!(old.read_blocking(4, 99), Ok(b"old one".to_vec()));
    assert_ne!(old.version().tag, new.version().tag);
}

#[test]
fn a_file_written_over_where_it_stands_is_changed_by_its_time_or_its_length() {
    let made = scratch("opened-changed");
    let files = Directory::new(made.path());
    let path = made.path().join("a");
    let changed = |file: &mut OpenedFile| {
        let refused = file.read_blocking(0, 2).unwrap_err();
        assert_eq!(refused.reason(), FilesErrorKind::Changed);
        assert_eq!(refused.path(), "a");
    };
    let mut file = opened(&files, b"kept");
    written_after(&file, &path, Duration::ZERO);
    assert_eq!(file.read_blocking(0, 2), Ok(b"ke".to_vec()));
    written_after(&file, &path, Duration::from_millis(1));
    changed(&mut file);
    // As long ago as before, and longer or shorter.
    for contents in [&b"kept on"[..], b"k"] {
        let mut file = opened(&files, b"kept");
        fs::write(&path, contents).unwrap();
        written_after(&file, &path, Duration::ZERO);
        changed(&mut file);
    }
}

#[test]
fn a_tag_tells_a_time_before_1970_and_one_after_it_apart() {
    let made = scratch("opened-tags");
    let files = Directory::new(made.path());
    let path = made.path().join("a");
    let told = |at: SystemTime| {
        drop(opened(&files, b"kept"));
        let file = fs::OpenOptions::new().write(true).open(&path).unwrap();
        file.set_modified(at).unwrap();
        drop(file);
        let file = files.open_blocking(&below("a")).unwrap().unwrap();
        let number = NUMBER(&file.file.metadata().unwrap());
        (file.version().tag.clone(), number)
    };
    let hour = Duration::from_hours(1);
    let (after, number) = told(UNIX_EPOCH.checked_add(hour).unwrap());
    assert_eq!(after, tag(&format!("3600000000000.4.{number}")));
    let (before, number) = told(UNIX_EPOCH.checked_sub(hour).unwrap());
    assert_eq!(before, tag(&format!("-3600000000000.4.{number}")));
    assert_eq!(tag("a"), "\"ca978112ca1bbdcafac231b39a23dc4d\"");
}

#[cfg(unix)]
#[test]
fn two_files_written_at_one_time_have_two_tags() {
    let made = scratch("opened-numbers");
    let files = Directory::new(made.path());
    let path = made.path().join("a");
    // Held open, so its number is no other's.
    let old = opened(&files, b"kept");
    drop(opened(&files, b"lost"));
    written_after(&old, &path, Duration::ZERO);
    let new = files.open_blocking(&below("a")).unwrap().unwrap();
    let (old, new) = (old.version(), new.version());
    assert_eq!((old.length, old.modified), (new.length, new.modified));
    assert_ne!(old.tag, new.tag);
}
