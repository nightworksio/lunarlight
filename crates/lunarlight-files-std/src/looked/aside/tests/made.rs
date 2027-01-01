//! What is made in a hidden directory, and where it stands.

use super::*;

#[test]
fn a_hidden_directory_is_made_in_one_that_is_there_though_none_is_to_be_made() {
    let dir = scratch("looked-aside-there");
    std::fs::create_dir(dir.path().join("to")).unwrap();
    let files = Directory::new(dir.path());
    let hidden = Hidden::make(
        &files,
        Place::Below(&below("to")),
        Kept::SHARED.making(false),
    );
    assert_eq!(hidden.unwrap().unwrap().stood, 1);
}

#[test]
fn a_directory_that_holds_nothing_is_made_and_a_touch_leaves_none() {
    let dir = scratch("looked-aside-empty");
    std::fs::create_dir(dir.path().join("to")).unwrap();
    let hidden = filled(&Directory::new(dir.path()));
    let at = dir.path().join(hidden.at.to_string());
    hidden
        .make_directory(&below("empty"), Kept::SHARED)
        .unwrap();
    assert_eq!(names(&at), ["a", "d", "empty", "z"]);
    let old = UNIX_EPOCH + Duration::from_hours(1);
    // Windows opens no directory to change its time.
    #[cfg(unix)]
    std::fs::File::open(&at).unwrap().set_modified(old).unwrap();
    hidden.touch("touched").unwrap();
    assert!(std::fs::metadata(&at).unwrap().modified().unwrap() > old);
    assert_eq!(names(&at), ["a", "d", "empty", "z"]);
}

#[test]
fn a_file_that_stands_in_the_way_is_seen_before_anything_is_moved() {
    let dir = scratch("looked-aside-taken");
    let root = dir.path();
    std::fs::create_dir(root.join("to")).unwrap();
    std::fs::write(root.join("to/z"), "theirs").unwrap();
    let linked = Cell::new(0_u32);
    let link = |from: &Path, to: &Path| {
        linked.set(linked.get() + 1);
        (SYSTEM.link)(from, to)
    };
    let calls = Calls {
        link: &link,
        ..SYSTEM
    };
    let refused = through(&Directory::new(root), &plan(false), &calls);
    assert_eq!(refused, Err(Misplaced::taken().under("z")));
    assert_eq!(linked.get(), 0);
    assert_eq!(names(&root.join("to")), ["z"]);
}

#[cfg(unix)]
#[test]
fn a_tree_that_cannot_be_looked_into_is_refused_and_not_taken_for_gone() {
    use std::os::unix::fs::PermissionsExt as _;

    let dir = scratch("looked-aside-shut");
    let shut = dir.path().join("old/shut");
    std::fs::create_dir_all(&shut).unwrap();
    let mode = |bits| std::fs::set_permissions(&shut, std::fs::Permissions::from_mode(bits));
    mode(0).unwrap();
    let later = SystemTime::now() + Duration::from_hours(1);
    let files = Directory::new(dir.path());
    let taken = take_old(&files, &below("old"), later);
    mode(0o700).unwrap();
    assert_eq!(taken.unwrap_err().reason(), FilesErrorKind::Refused);
    assert!(shut.is_dir());
}
