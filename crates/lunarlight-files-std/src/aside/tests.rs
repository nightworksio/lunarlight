use std::cell::Cell;

use lunarlight_files::{FilesError, FilesErrorKind, Place};

use super::{Aside, Misplaced, joined, path_of, person, stand_in, untaken};
use crate::tests::{below, scratch};
use crate::{Directory, MOST_ATTEMPTS, Unpack, UnpackError};

#[test]
fn a_name_that_is_no_text_is_read_as_one_that_is_as_long() {
    for (segment, text) in [
        (&b"caf\xe9"[..], "caf_"),
        (b"\xff\xfe.txt", "__.txt"),
        (b"a\xe2\x82", "a__"),
        ("caf\u{e9}".as_bytes(), "caf\u{e9}"),
        (b"", ""),
    ] {
        assert_eq!(stand_in(segment), text);
        assert_eq!(stand_in(segment).len(), segment.len());
    }
}

#[test]
fn an_owner_is_a_number_the_platform_has_and_not_the_one_that_is_nobody() {
    assert_eq!(person(0), Some(0));
    assert_eq!(person(4_294_967_294), Some(4_294_967_294));
    assert_eq!(person(4_294_967_295), None);
    assert_eq!(person(1 << 32), None);
}

#[test]
fn a_path_goes_on_after_a_slash_and_a_refusal_is_told_from_the_inside_out() {
    assert_eq!(joined(b"", b"a"), b"a");
    assert_eq!(joined(b"a/b", b"c"), b"a/b/c");
    let misplaced = Misplaced::taken().under("c").under("b");
    assert_eq!(misplaced.at, ["c", "b"]);
    assert_eq!(misplaced.why, None);
}

#[test]
fn a_path_of_a_segment_that_no_rule_lets_by_is_refused() {
    let of = |segments: [&str; 2]| path_of(&segments.map(str::to_owned));
    assert_eq!(of(["a", "b"]), Ok(below("a/b")));
    let refused = of(["a", ".."]).unwrap_err();
    assert!(
        matches!(&refused, UnpackError::Files(error) if error.reason() == FilesErrorKind::Refused),
        "{refused:?}"
    );
}

#[test]
fn another_hidden_name_is_tried_where_one_is_taken_and_so_many_at_most() {
    let tried = Cell::new(0);
    let free_at = |free: u32| {
        tried.set(0);
        untaken(Place::Root, || {
            tried.set(tried.get() + 1);
            Ok((tried.get() == free).then_some(free))
        })
    };
    assert_eq!(free_at(1), Ok(1));
    assert_eq!(free_at(MOST_ATTEMPTS + 1), Ok(MOST_ATTEMPTS + 1));
    let refused = free_at(MOST_ATTEMPTS + 2).unwrap_err();
    assert_eq!(tried.get(), MOST_ATTEMPTS + 1);
    assert_eq!(refused.reason(), FilesErrorKind::Refused);
    assert!(refused.to_string().contains("every hidden name is taken"));
    // What is refused for another reason is not tried again.
    let full = FilesError::at(FilesErrorKind::Refused, Place::Root, "the disk is full");
    let error = untaken(Place::Root, || Err::<Option<u32>, _>(full.clone()));
    assert_eq!(error, Err(full));
}

#[test]
fn what_is_at_its_place_and_not_flushed_is_told_as_that() {
    let dir = scratch("aside-unflushed");
    let (files, into) = (Directory::new(dir.path()), below("notes"));
    let mut aside = Aside::new(&files, Place::Below(&into), Unpack::new());
    let told = aside.answered(Ok(Some("an I/O error".to_owned())), 0);
    let told = told.unwrap_err();
    assert!(
        matches!(&told, UnpackError::Files(error) if error.reason() == FilesErrorKind::Unflushed),
        "{told:?}"
    );
    let said = told.to_string();
    assert!(
        said.contains("notes") && said.contains("all of it is there"),
        "{said}"
    );
    assert!(said.contains("an I/O error"), "{said}");
}
