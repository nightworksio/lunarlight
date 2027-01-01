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

#[test]
fn what_is_made_aside_is_flushed_once_by_its_directory_and_given_to_the_heir() {
    // No pipe can be flushed, so what answers that it was flushed nothing.
    let (pipe, _) = std::io::pipe().unwrap();
    let pipe = OwnedFd::from(pipe);
    assert!((SYSTEM.fsync)(&pipe).is_err());
    assert_eq!((super::super::ASIDE.fsync)(&pipe), Ok(()));

    let dir = scratch("aside-heir");
    std::fs::create_dir(dir.path().join("to")).unwrap();
    let (mut hidden, _) = filled(dir.path(), Kept::SHARED);
    assert_eq!(hidden.making(Kept::SHARED).heir, None);
    hidden.heir = Some((Uid::from_raw(7), Gid::from_raw(8)));
    assert_eq!(hidden.making(Kept::SHARED).heir, hidden.heir);
}

#[test]
fn what_came_back_in_place_of_what_was_moved_and_cannot_go_out_again_is_left() {
    let dir = scratch("aside-undone-stuck");
    let root = dir.path();
    std::fs::create_dir(root.join("to")).unwrap();
    std::fs::create_dir(root.join("theirs")).unwrap();
    std::fs::write(root.join("theirs/kept"), "kept").unwrap();
    let step = Cell::new(0_u32);
    // `d` is moved, `z` is refused, another directory stands at the name of `d`
    // as it is moved back, and that one is not taken out again.
    let place = |from: &OwnedFd, name: &OsStr, to: &OwnedFd, new: &OsStr| {
        if name == "z" || (name == "d" && step.get() == 2) {
            step.set(step.get().max(1));
            return Err(Errno::IO);
        }
        if name == "d" && step.get() == 1 {
            step.set(2);
            std::fs::rename(root.join("to/d"), root.join("away")).unwrap();
            std::fs::rename(root.join("theirs"), root.join("to/d")).unwrap();
        }
        (SYSTEM.place)(from, name, to, new)
    };
    let calls = Calls {
        place: &place,
        ..SYSTEM
    };
    let refused = through(root, &plan(), &calls).unwrap_err();
    assert_eq!(refused.at, ["z"]);
    let held = names(&root.join("to"));
    assert_eq!(held.len(), 1, "{held:?}");
    assert_eq!(read(root, &format!("to/{}/d/kept", held[0])), "kept");
}

#[test]
fn a_file_put_at_a_name_since_it_was_looked_at_is_left() {
    let dir = scratch("aside-put-since");
    let root = dir.path();
    std::fs::create_dir(root.join("to")).unwrap();
    let put = Cell::new(false);
    let place = |from: &OwnedFd, name: &OsStr, to: &OwnedFd, new: &OsStr| {
        if name == "z" && !put.replace(true) {
            std::fs::write(root.join("to/z"), "theirs").unwrap();
        }
        (SYSTEM.place)(from, name, to, new)
    };
    let calls = Calls {
        place: &place,
        ..SYSTEM
    };
    let refused = through(root, &plan(), &calls).unwrap_err();
    assert_eq!((refused.at, refused.why), (vec!["z".to_owned()], None));
    assert_eq!(read(root, "to/z"), "theirs");
    assert_eq!(names(&root.join("to")), ["z"]);
}
