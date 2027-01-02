//! An empty directory that is given a name.

use super::*;

#[test]
fn an_empty_directory_stands_at_the_name_it_was_given() {
    let dir = scratch("placed-empty");
    std::fs::create_dir(dir.path().join("old")).unwrap();
    assert_eq!(given(dir.path(), &UNPLACED), Ok(Placed::Moved));
    assert_eq!(names(dir.path()), ["new"]);
}

#[test]
fn a_file_that_holds_something_is_not_the_empty_one_that_stands_there() {
    use super::super::is_moved;

    let dir = scratch("placed-filled");
    dir.write("old", "state").unwrap();
    dir.write("new", "").unwrap();
    let here = held(dir.path());
    let looked = |name: &str| {
        let at = (&here, OsStr::new(name));
        rustix::fs::statat(at.0, at.1, rustix::fs::AtFlags::empty()).unwrap()
    };
    assert!(!is_moved(&looked("new"), &looked("old")));
    assert!(!is_moved(&looked("old"), &looked("new")));
    assert!(is_moved(&looked("new"), &looked("new")));
}
