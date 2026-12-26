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

/// What `objects` names of the keys below `prefix` after `after`: its
/// keys, its prefixes, and where to ask on.
fn named(
    objects: &FakeObjects,
    prefix: &str,
    after: &str,
    deep: bool,
) -> (Vec<String>, Vec<String>, Option<String>) {
    let keys = finished(objects.list(prefix, after, deep)).unwrap();
    (
        keys.keys().to_vec(),
        keys.prefixes().to_vec(),
        keys.more().map(str::to_owned),
    )
}

/// A bucket whose keys sort apart from the names of its directories.
fn bucket() -> FakeObjects {
    let objects = FakeObjects::new();
    for key in [
        "a/", "a/b", "a/c/", "a/c/d", "a/c/e", "a/f", "a.txt", "a0", "b/g",
    ] {
        objects.hold(key, *b"x");
    }
    objects
}

#[test]
fn the_keys_below_a_prefix_are_named_in_the_order_of_their_bytes() {
    let objects = bucket();
    assert_eq!(
        named(&objects, "", "", true),
        (
            [
                "a.txt", "a/", "a/b", "a/c/", "a/c/d", "a/c/e", "a/f", "a0", "b/g"
            ]
            .map(str::to_owned)
            .to_vec(),
            Vec::new(),
            None
        )
    );
    assert_eq!(
        named(&objects, "a/", "", true),
        (
            ["a/", "a/b", "a/c/", "a/c/d", "a/c/e", "a/f"]
                .map(str::to_owned)
                .to_vec(),
            Vec::new(),
            None
        )
    );
    // After a key is after it, whether or not the bucket holds it.
    assert_eq!(named(&objects, "a/", "a/c/d", true).0, ["a/c/e", "a/f"]);
    assert_eq!(named(&objects, "a/", "a/c0", true).0, ["a/f"]);
    assert_eq!(
        named(&objects, "a/", "a/f", true),
        (Vec::new(), Vec::new(), None)
    );
    assert_eq!(objects.asked(), ["", "a/", "a/", "a/", "a/"]);
}

#[test]
fn keys_deeper_than_the_prefix_are_named_once_by_what_they_begin_with() {
    let objects = bucket();
    assert_eq!(
        named(&objects, "", "", false),
        (
            ["a.txt", "a0"].map(str::to_owned).to_vec(),
            ["a/", "b/"].map(str::to_owned).to_vec(),
            None
        )
    );
    assert_eq!(
        named(&objects, "a/", "", false),
        (
            ["a/", "a/b", "a/f"].map(str::to_owned).to_vec(),
            ["a/c/"].map(str::to_owned).to_vec(),
            None
        )
    );
    // A prefix it is asked to go on after is named again, for the keys
    // below it that sort after it.
    assert_eq!(
        named(&objects, "a/", "a/c/", false),
        (
            ["a/f"].map(str::to_owned).to_vec(),
            ["a/c/"].map(str::to_owned).to_vec(),
            None
        )
    );
    assert_eq!(
        named(&objects, "a/", "a/c/e", false),
        (["a/f"].map(str::to_owned).to_vec(), Vec::new(), None)
    );
}

#[test]
fn an_answer_names_as_many_as_it_is_told_and_where_to_ask_on() {
    let objects = bucket().naming(2);
    assert_eq!(
        named(&objects, "a/", "", true),
        (
            ["a/", "a/b"].map(str::to_owned).to_vec(),
            Vec::new(),
            Some("a/b".to_owned())
        )
    );
    assert_eq!(
        named(&objects, "a/", "a/b", false),
        (
            ["a/f"].map(str::to_owned).to_vec(),
            ["a/c/"].map(str::to_owned).to_vec(),
            None
        )
    );
    // The last it named is a prefix, which a key after it does not change.
    assert_eq!(
        named(&objects, "", "", false),
        (
            ["a.txt"].map(str::to_owned).to_vec(),
            ["a/"].map(str::to_owned).to_vec(),
            Some("a/".to_owned())
        )
    );
    // As many as it names is the whole answer, and one more is not.
    assert_eq!(named(&bucket().naming(6), "a/", "", true).2, None);
    assert_eq!(
        named(&bucket().naming(5), "a/", "", true).2,
        Some("a/c/e".to_owned())
    );
    // It names at least one, and a thousand where it is told nothing.
    let one = bucket().naming(0);
    assert_eq!(
        named(&one, "", "", true),
        (
            ["a.txt"].map(str::to_owned).to_vec(),
            Vec::new(),
            Some("a.txt".to_owned())
        )
    );
    let many = FakeObjects::new();
    for key in 0..1_001 {
        many.hold(&format!("{key:04}"), *b"x");
    }
    let (keys, _, more) = named(&many, "", "", true);
    assert_eq!((keys.len(), more), (1_000, Some("0999".to_owned())));
}

#[test]
fn a_listing_that_is_told_to_fail_names_nothing() {
    let objects = bucket();
    objects.fail_next(ObjectsError::refused("the bucket is not there"));
    assert!(finished(objects.list("a/", "", true)).is_err());
    drop(objects.list("unwaited/", "", true));
    assert_eq!(objects.asked(), ["a/"]);
}

#[test]
fn a_bucket_is_called_what_a_test_says_and_nothing_until_then() {
    assert_eq!(Objects::identity(&FakeObjects::new()), "");
    let notes = FakeObjects::new().called("notes");
    assert_eq!(Objects::identity(&notes), "notes");
    assert_eq!(Objects::identity(&notes.called("drafts")), "drafts");
}

#[test]
fn an_object_in_parts_is_there_once_they_are_joined() {
    let objects = FakeObjects::new().parting(2);
    assert_eq!(FakeObjects::new().part_bytes(), 5_242_880);
    assert_eq!(objects.part_bytes(), 2);
    assert_eq!(FakeObjects::new().parting(0).part_bytes(), 1);
    objects.hold("a", *b"old");
    let upload = finished(objects.begin("a")).unwrap();
    let put = |number, contents: &[u8]| {
        finished(objects.put_part("a", &upload, number, contents.to_vec()))
    };
    // A part is told from another by its number, whenever it is put.
    let tags = [put(2, b"c").unwrap(), put(1, b"ab").unwrap()];
    let join = |tags: &[String]| finished(objects.join("a", &upload, tags));
    let reason = |answer: Result<(), ObjectsError>| answer.unwrap_err().detail().to_owned();
    let others = "the parts named are not those put";
    assert_eq!(reason(join(&tags)), others);
    assert_eq!(reason(join(&[])), others);
    assert_eq!(finished(objects.get("a", 9)), Ok(Some(b"old".to_vec())));
    assert_eq!(objects.uploads(), ["a"]);
    let [last, first] = tags;
    assert_eq!(join(&[first, last]), Ok(()));
    assert_eq!(finished(objects.get("a", 9)), Ok(Some(b"abc".to_vec())));
    assert_eq!(objects.uploads(), Vec::<String>::new());
    assert_eq!(
        put(3, b"d").unwrap_err().detail(),
        "no such upload is under way"
    );
}

#[test]
fn every_part_but_the_last_is_whole() {
    let objects = FakeObjects::new().parting(2);
    let upload = finished(objects.begin("a")).unwrap();
    let mut tags = Vec::new();
    for (number, contents) in [(1, "a"), (2, "bc")] {
        let put = objects.put_part("a", &upload, number, contents.into());
        tags.push(finished(put).unwrap());
    }
    let short = finished(objects.join("a", &upload, &tags)).unwrap_err();
    assert_eq!(short.detail(), "a part but the last is not whole");
}

#[test]
fn an_upload_is_unfinished_until_it_is_let_go_of() {
    let objects = FakeObjects::new().naming(2);
    let begun: Vec<String> = ["b", "a", "b"]
        .map(|key| finished(objects.begin(key)).unwrap())
        .to_vec();
    let named = finished(objects.unfinished("", None)).unwrap();
    let keys: Vec<&str> = named.iter().map(|one| one.key.as_str()).collect();
    assert_eq!(keys, ["b", "a"]);
    assert_eq!(named[0].begun, at(1));
    let rest = finished(objects.unfinished("", named.last().cloned())).unwrap();
    assert_eq!(rest.len(), 1);
    assert_eq!(rest[0].upload, begun[2]);
    let below = finished(objects.unfinished("a", None)).unwrap();
    assert_eq!(below.len(), 1);
    assert_eq!(below[0].upload, begun[1]);
    assert!(finished(objects.let_go("a", &begun[0])).is_err());
    finished(objects.let_go("b", &begun[0])).unwrap();
    assert_eq!(objects.uploads(), ["a", "b"]);
}

#[test]
fn a_piece_of_an_object_is_of_the_one_it_is_asked_by() {
    let objects = FakeObjects::new().parting(3);
    assert_eq!(objects.piece_bytes(), 3);
    assert_eq!(finished(objects.stored("a")), Ok(None));
    objects.hold("a", *b"abcdef");
    let old = finished(objects.stored("a")).unwrap().unwrap();
    assert_eq!((old.length, old.modified), (6, Some(at(1))));
    let piece = || finished(objects.get_piece("a", &old.tag, 2, 3));
    assert_eq!(piece(), Ok(b"cde".to_vec()));
    objects.hold("a", *b"ABCDEF");
    assert_eq!(piece().unwrap_err().reason(), FilesErrorKind::Changed);
    finished(objects.delete("a")).unwrap();
    assert_eq!(piece().unwrap_err().reason(), FilesErrorKind::Changed);
}
