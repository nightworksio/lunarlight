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

#[test]
fn an_object_is_put_only_where_the_key_holds_nothing() {
    let objects = FakeObjects::new();
    let put = |contents: &[u8]| finished(objects.put_absent("a", contents.to_vec()));
    assert_eq!(put(b"first"), Ok(true));
    assert_eq!(put(b"second"), Ok(false));
    assert_eq!(finished(objects.get("a", 9)), Ok(Some(b"first".to_vec())));
    finished(objects.delete("a")).unwrap();
    assert_eq!(put(b"third"), Ok(true));
    assert_eq!(finished(objects.get("a", 9)), Ok(Some(b"third".to_vec())));

    objects.fail_next(ObjectsError::refused("the bucket is not there"));
    assert!(finished(objects.put_absent("b", Vec::new())).is_err());
    drop(objects.put_absent("unwaited", Vec::new()));
    assert_eq!(objects.keys(), ["a"]);
    assert_eq!(objects.asked(), ["a", "a", "a", "a", "a", "a", "b"]);
}

#[test]
fn an_object_was_put_when_it_was_last_put_counted_in_puts() {
    let objects = FakeObjects::new();
    let at = |seconds| Some(UNIX_EPOCH + Duration::from_secs(seconds));
    let modified = |key: &str| finished(objects.modified(key));
    assert_eq!(modified("a"), Ok(None));
    finished(objects.put_absent("a", Vec::new())).unwrap();
    // A put that was not made is no put.
    finished(objects.put_absent("a", Vec::new())).unwrap();
    finished(objects.put("b", Vec::new())).unwrap();
    assert_eq!((modified("a"), modified("b")), (Ok(at(1)), Ok(at(2))));
    finished(objects.put("a", Vec::new())).unwrap();
    objects.hold("c", *b"x");
    assert_eq!((modified("a"), modified("c")), (Ok(at(3)), Ok(at(4))));
    finished(objects.delete("a")).unwrap();
    assert_eq!(modified("a"), Ok(None));
    assert_eq!(modified("b"), Ok(at(2)));
}
