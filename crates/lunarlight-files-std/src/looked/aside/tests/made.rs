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
