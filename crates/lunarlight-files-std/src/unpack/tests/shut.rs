//! A directory its owner may not write in, which an archive names before what
//! it holds.

use std::os::unix::fs::PermissionsExt as _;

use super::*;

#[test]
fn what_is_in_a_directory_that_is_shut_is_made_before_it_is_shut() {
    let dir = scratch("unpack-shut-first");
    let files = Directory::new(dir.path());
    let shut = Entry::of("shut/", EntryKind::Directory, 0o500).unwrap();
    let packed = archive(&[shut, file("shut/in", b"in")]);
    let how = Unpack::new().permissions(true);
    files.unpack(&packed, Place::Root, how).unwrap();
    let at = dir.path().join("shut");
    assert_eq!(at.metadata().unwrap().permissions().mode() & 0o777, 0o500);
    assert_eq!(text(&at.join("in")), "in");
    std::fs::set_permissions(&at, std::fs::Permissions::from_mode(0o700)).unwrap();
}
