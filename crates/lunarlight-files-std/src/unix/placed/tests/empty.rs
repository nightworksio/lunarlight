//! An empty directory that is given a name.

use super::*;

#[test]
fn an_empty_directory_stands_at_the_name_it_was_given() {
    let dir = scratch("placed-empty");
    std::fs::create_dir(dir.path().join("old")).unwrap();
    assert_eq!(given(dir.path(), &UNPLACED), Ok(Placed::Moved));
    assert_eq!(names(dir.path()), ["new"]);
}
