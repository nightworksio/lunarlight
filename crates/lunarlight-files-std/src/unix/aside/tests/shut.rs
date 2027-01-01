//! A hidden directory that is changed a moment ago, and one that is shut to
//! everybody.

use super::*;

/// The time the directory at `at` was last changed.
fn changed(at: &Path) -> SystemTime {
    std::fs::metadata(at).unwrap().modified().unwrap()
}

#[test]
fn a_directory_that_is_touched_was_changed_a_moment_ago() {
    let dir = scratch("aside-touched");
    std::fs::create_dir(dir.path().join("to")).unwrap();
    let (hidden, at) = filled(dir.path(), Kept::SHARED);
    let old = SystemTime::UNIX_EPOCH + Duration::from_hours(1);
    std::fs::File::open(&at).unwrap().set_modified(old).unwrap();
    assert_eq!(changed(&at), old);
    let held = names(&at);
    hidden.touch("touched").unwrap();
    assert!(changed(&at) > old);
    assert_eq!(names(&at), held, "what it was touched by is gone");
}

#[test]
fn a_directory_nobody_may_look_into_is_moved_and_is_so_at_its_place() {
    let dir = scratch("aside-shut");
    let root = dir.path();
    std::fs::create_dir(root.join("to")).unwrap();
    let restored = Restored {
        mode: Some(0),
        owner: None,
        modified: None,
    };
    let shut = Plan {
        directories: BTreeMap::from([(b"d/in".to_vec(), restored)]),
        ..plan()
    };
    assert_eq!(through(root, &shut, &SYSTEM), Ok(None));
    let at = root.join("to/d/in");
    assert_eq!(mode(&at), 0);
    let open = std::os::unix::fs::PermissionsExt::from_mode(0o700);
    std::fs::set_permissions(&at, open).unwrap();
    assert_eq!(read(root, "to/d/in/x"), "x");
}
