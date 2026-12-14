use lunarlight_files::{Below, FilesErrorKind, Kept, ObjectFiles};

use super::*;
use crate::conformance::files_conformance;
use crate::testing::finished;

#[test]
fn an_object_is_kept_whole_by_its_key_and_taken_away() {
    let objects = FakeObjects::new();
    assert_eq!(finished(objects.get("a/b", 8)), Ok(None));
    finished(objects.put("a/b", b"kept".to_vec())).unwrap();
    finished(objects.put("a/", Vec::new())).unwrap();
    assert_eq!(finished(objects.get("a/b", 4)), Ok(Some(b"kept".to_vec())));
    assert_eq!(finished(objects.exists("a/")), Ok(true));
    assert_eq!(finished(objects.exists("a")), Ok(false));
    finished(objects.put("a/b", b"new".to_vec())).unwrap();
    assert_eq!(finished(objects.get("a/b", 3)), Ok(Some(b"new".to_vec())));
    finished(objects.delete("a/b")).unwrap();
    finished(objects.delete("never")).unwrap();
    assert_eq!(objects.keys(), ["a/"]);
}

#[test]
fn an_object_larger_than_the_bound_is_refused_whole() {
    let objects = FakeObjects::new();
    objects.hold("large", *b"four");
    let large = finished(objects.get("large", 3)).unwrap_err();
    assert_eq!(large.reason(), FilesErrorKind::TooLarge);
    assert_eq!(large.detail(), "the read takes at most 3 bytes");
}

#[test]
fn every_call_waited_for_is_kept_and_one_held_beside_is_not() {
    let objects = FakeObjects::new();
    objects.hold("theirs", *b"x");
    finished(objects.get("a", 1)).unwrap();
    finished(objects.exists("b")).unwrap();
    finished(objects.put("c", Vec::new())).unwrap();
    finished(objects.delete("d")).unwrap();
    drop(objects.put("unwaited", Vec::new()));
    assert_eq!(objects.asked(), ["a", "b", "c", "d"]);
    assert_eq!(objects.keys(), ["c", "theirs"]);
}

#[test]
fn the_next_call_fails_as_it_is_told_and_changes_nothing() {
    let objects = FakeObjects::new();
    objects.fail_next(ObjectsError::refused("the bucket is not there"));
    let refused = finished(objects.put("a", b"x".to_vec())).unwrap_err();
    assert_eq!(
        (refused.reason(), refused.detail()),
        (FilesErrorKind::Refused, "the bucket is not there")
    );
    assert_eq!(objects.keys(), Vec::<String>::new());
    assert_eq!(objects.asked(), ["a"]);
    finished(objects.put("a", b"x".to_vec())).unwrap();
    assert_eq!(objects.keys(), ["a"]);
}

#[test]
fn it_shows_nothing_of_what_it_holds() {
    let objects = FakeObjects::new();
    objects.hold("token", *b"a-secret-token");
    let shown = format!("{objects:?}");
    assert!(
        !shown.contains("a-secret-token") && !shown.contains("token"),
        "{shown}"
    );
}

#[test]
fn files_kept_in_it_pass_the_files_suite_again_and_again() {
    let files = ObjectFiles::new(FakeObjects::new());
    for _ in 0..2 {
        assert_eq!(finished(files_conformance().run(&files)), Ok(()));
    }
    let kept = Below::new("state/kept.json").unwrap();
    finished(lunarlight_files::Files::write(
        &files,
        &kept,
        b"1".to_vec(),
        Kept::OWNER,
    ))
    .unwrap();
    assert!(
        files
            .objects()
            .keys()
            .contains(&"state/kept.json".to_owned())
    );
}
