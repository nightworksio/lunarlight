use super::*;
use crate::testing::keys;
use crate::{Indent, Kind, Limits};

fn session(text: &str) -> Session {
    Session::new(text, &Options::new()).expect("it is JSON")
}

/// The session's changes, each as its range and its text, checked to give
/// its text when made to the text it was given.
fn changes(session: &Session) -> Vec<(Range<usize>, String)> {
    let edits = session.edits();
    assert_eq!(
        edits.apply(session.original()).expect("they fit"),
        session.text()
    );
    edits
        .replacements()
        .iter()
        .map(|edit| (edit.range(), edit.text().to_owned()))
        .collect()
}

#[test]
fn a_key_is_set_after_it_was_added() {
    let mut edited = session("{\n  \"a\": 1\n}\n");
    edited
        .put(&keys(&["b"]), &New::String("first"))
        .expect("it is added");
    edited
        .set(&keys(&["b"]), &New::String("second"))
        .expect("the key it added is there");
    assert_eq!(edited.text(), "{\n  \"a\": 1,\n  \"b\": \"second\"\n}\n");
    assert_eq!(
        changes(&edited),
        [(10..10, ",\n  \"b\": \"second\"".to_owned())]
    );
}

#[test]
fn a_nested_path_is_made_and_then_filled() {
    let mut edited = session("{}");
    edited
        .put(&keys(&["menu", "open"]), &New::from("Open"))
        .expect("it is made");
    edited
        .insert(&keys(&["menu"]), "close", &New::from("Close"))
        .expect("it is filled");
    edited
        .insert_at(&keys(&["menu"]), 0, "new", &New::from("New"))
        .expect("it is filled at its start");
    assert_eq!(
        edited.text(),
        "{\n  \"menu\": {\n    \"new\": \"New\",\n    \"open\": \"Open\",\n    \"close\": \"Close\"\n  }\n}"
    );
    assert_eq!(changes(&edited).len(), 1);
}

/// The second edit is planned in the layout the first made: an object on
/// lines of its own, which the empty one it was in did not show.
#[test]
fn each_edit_is_written_in_the_layout_the_ones_before_it_left() {
    let options = Options::new().indent(Indent::spaces(4).unwrap());
    let mut edited = Session::new("{}", &options).expect("it is JSON");
    edited.put(&keys(&["a"]), &New::Null).expect("it is added");
    edited.put(&keys(&["b"]), &New::Null).expect("it is added");
    assert_eq!(edited.text(), "{\n    \"a\": null,\n    \"b\": null\n}");
}

#[test]
fn changes_far_apart_are_two_and_every_other_byte_is_kept() {
    let text = "{ \"a\": [1, 2, 3], \"b\": \"x\", \"c\": true }";
    let mut edited = session(text);
    edited
        .set(
            &[Step::Key("a"), Step::Index(0)],
            &New::number("10").unwrap(),
        )
        .expect("it is set");
    edited
        .set(&keys(&["c"]), &New::Bool(false))
        .expect("it is set");
    assert_eq!(
        edited.text(),
        "{ \"a\": [10, 2, 3], \"b\": \"x\", \"c\": false }"
    );
    assert_eq!(
        changes(&edited),
        [(8..9, "10".to_owned()), (33..37, "false".to_owned())]
    );
    assert_eq!(edited.original(), text);
}

/// A change within text an earlier edit added is a change of that text,
/// and a change that runs from the text as given into the added text keeps
/// what it leaves of each.
#[test]
fn a_change_within_or_across_added_text_is_one_change() {
    let mut edited = session("{\"a\": 1}");
    edited
        .put(&keys(&["b"]), &New::number("2").unwrap())
        .expect("it is added");
    assert_eq!(edited.text(), "{\"a\": 1,\"b\": 2}");
    edited
        .set(&keys(&["b"]), &New::number("20").unwrap())
        .expect("it is set");
    assert_eq!(changes(&edited), [(7..7, ",\"b\": 20".to_owned())]);
    edited.remove(&keys(&["a"])).expect("it is taken out");
    assert_eq!(edited.text(), "{\"b\": 20}");
    assert_eq!(changes(&edited), [(1..7, "\"b\": 20".to_owned())]);
}

#[test]
fn an_edit_that_undoes_one_before_it_leaves_no_change() {
    let text = "{\n  \"a\": 1\n}";
    let mut edited = session(text);
    edited
        .insert(&[], "b", &New::number("2").unwrap())
        .expect("it is added");
    edited.remove(&keys(&["b"])).expect("it is taken out");
    assert_eq!(edited.text(), text);
    assert!(edited.edits().is_empty());
    edited.rename(&keys(&["a"]), "z").expect("it is renamed");
    assert_eq!(changes(&edited), [(5..6, "z".to_owned())]);
    edited.rename(&keys(&["z"]), "a").expect("it is named back");
    assert_eq!(edited.text(), text);
    assert!(edited.edits().is_empty());
}

#[test]
fn a_value_set_to_what_it_says_changes_nothing() {
    let mut edited = session("[\"b\"]");
    edited
        .set(&[Step::Index(0)], &New::String("b"))
        .expect("it is set");
    assert!(edited.edits().is_empty());
}

/// A value set to what it says is no part of the change beside it.
#[test]
fn a_value_set_to_what_it_says_is_kept_beside_a_change() {
    for (text, value) in [
        ("null", New::Null),
        ("true", New::Bool(true)),
        ("false", New::Bool(false)),
        ("1.50", New::number("1.50").unwrap()),
        ("\"\\u0061\"", New::from("a")),
    ] {
        let mut edited = session(&format!("[{text},2]"));
        edited.set(&[Step::Index(0)], &value).expect("it is set");
        edited.remove(&[Step::Index(1)]).expect("it is taken out");
        assert_eq!(edited.text(), format!("[{text}]"));
        let end = text.len().saturating_add(1);
        let taken = end..end.saturating_add(2);
        assert_eq!(changes(&edited), [(taken, String::new())], "{text}");
    }
    // Another value of its kind is a change.
    let mut edited = session("[null,true,1]");
    for (index, value) in [New::Bool(false), New::Null, New::number("2").unwrap()]
        .iter()
        .enumerate()
    {
        edited.set(&[Step::Index(index)], value).expect("it is set");
    }
    assert_eq!(edited.text(), "[false,null,2]");
}

/// A refused edit leaves the text as it was, and says where in the text as
/// the edits before it left it.
#[test]
fn a_refused_edit_changes_nothing_and_the_session_goes_on() {
    let mut edited = session("{}");
    edited
        .put(&keys(&["a"]), &New::number("1").unwrap())
        .expect("it is added");
    let before = edited.text().to_owned();
    let error = edited
        .insert(&[], "a", &New::Null)
        .expect_err("the key is there");
    assert_eq!(
        (error.reason(), error.at(), error.line()),
        (Kind::KeyExists, 4, 2)
    );
    assert_eq!(edited.text(), before);
    let error = edited
        .remove(&keys(&["missing"]))
        .expect_err("there is no such key");
    assert_eq!(error.reason(), Kind::NoPath);
    let error = edited
        .rename(&[], "x")
        .expect_err("the document's value has no key");
    assert_eq!(error.reason(), Kind::NoPath);
    let error = edited
        .insert_at(&[], 5, "x", &New::Null)
        .expect_err("past the last member");
    assert_eq!(error.reason(), Kind::NoPath);
    let error = edited
        .set(&keys(&["a", "b"]), &New::Null)
        .expect_err("a number has no member");
    assert_eq!(error.reason(), Kind::Mismatch);
    edited
        .put(&keys(&["b"]), &New::number("2").unwrap())
        .expect("it goes on");
    assert_eq!(edited.text(), "{\n  \"a\": 1,\n  \"b\": 2\n}");
}

#[test]
fn an_edit_past_the_limits_is_refused_and_the_text_kept() {
    let options = Options::new().limits(Limits::default().bytes(16));
    let mut edited = Session::new("{\"a\": 1}", &options).expect("it is JSON");
    edited
        .put(&keys(&["b"]), &New::number("2").unwrap())
        .expect("it fits");
    let error = edited
        .put(&keys(&["c"]), &New::number("3").unwrap())
        .expect_err("it would not fit");
    assert_eq!(error.reason(), Kind::TooLarge { limit: 16 });
    assert_eq!(edited.text(), "{\"a\": 1,\"b\": 2}");
}

#[test]
fn a_text_that_is_not_json_is_no_session() {
    let error = Session::new("{", &Options::new()).expect_err("it is not JSON");
    assert_eq!(error.reason(), Kind::End);
    let error = Session::new("", &Options::new()).expect_err("it is empty");
    assert_eq!(error.reason(), Kind::End);
}

#[test]
fn a_session_shows_its_length_and_not_its_text() {
    let mut edited = session("{\"token\": \"hunter2\"}");
    assert_eq!(
        format!("{edited:?}"),
        "Session { bytes: 20, changed: false, .. }"
    );
    edited
        .set(&keys(&["token"]), &New::String("swordfish"))
        .expect("it is set");
    let shown = format!("{edited:?}");
    assert_eq!(shown, "Session { bytes: 22, changed: true, .. }");
    // The text is not put together to be told apart from the one given.
    assert!(edited.text.get().is_none());
}

#[test]
fn a_session_shows_a_change_wherever_it_is() {
    // Of the same length, shorter to a start of what was given, and back.
    for (given, value, changed) in [("12", "13", true), ("12", "1", true), ("12", "12", false)] {
        let mut edited = session(given);
        edited.set(&[], &New::Raw(value)).expect("it is set");
        let shown = format!("{edited:?}");
        let bytes = value.len();
        assert_eq!(
            shown,
            format!("Session {{ bytes: {bytes}, changed: {changed}, .. }}")
        );
    }
}

mod runs;

/// A session after an edit, and one begun on the text that edit made: the
/// next edit of each writes the same text.
fn alike(text: &str, first: impl Fn(&mut Session), then: impl Fn(&mut Session)) -> String {
    let mut edited = session(text);
    first(&mut edited);
    let mut fresh = session(edited.text());
    then(&mut edited);
    then(&mut fresh);
    assert_eq!(edited.text(), fresh.text());
    edited.text().to_owned()
}

#[test]
fn how_strings_are_written_goes_with_a_key_renamed_or_a_value_taken_out() {
    let slash = |edited: &mut Session| {
        edited
            .insert(&[], "x/y", &New::number("2").unwrap())
            .expect("it is added");
    };
    let renamed = alike(
        "{\"a\\/b\": 1}",
        |edited| edited.rename(&keys(&["a/b"]), "c").expect("it is renamed"),
        slash,
    );
    assert_eq!(renamed, "{\"c\": 1,\"x/y\": 2}");
    let taken = alike(
        "{\"a\": \"\\/\", \"b\": 1}",
        |edited| edited.remove(&keys(&["a"])).expect("it is taken out"),
        slash,
    );
    assert_eq!(taken, "{\"b\": 1,\"x/y\": 2}");
}

#[test]
fn a_key_renamed_to_fill_the_limits_fits() {
    let options = Options::new().limits(Limits::default().bytes(9));
    let mut edited = Session::new("{\"a\": 1}", &options).expect("it is JSON");
    edited.rename(&keys(&["a"]), "ab").expect("it fits");
    assert_eq!(edited.text(), "{\"ab\": 1}");
    let error = edited
        .rename(&keys(&["ab"]), "abc")
        .expect_err("it would not fit");
    assert_eq!(
        (error.reason(), error.at()),
        (Kind::TooLarge { limit: 9 }, 2)
    );
}

#[test]
fn a_member_put_first_takes_the_space_before_the_one_it_goes_before() {
    let mut edited = session("{\n  \"a\": 1\n}");
    edited
        .insert_at(&[], 0, "b", &New::number("2").unwrap())
        .expect("it is added");
    assert_eq!(edited.text(), "{\n  \"b\": 2,\n  \"a\": 1\n}");
}

#[test]
fn a_member_put_first_or_between_takes_the_space_of_its_place() {
    let mut edited = session("{\"a\": 1, \"b\": 2}");
    edited
        .insert_at(&[], 0, "x", &New::number("0").unwrap())
        .expect("it is added");
    assert_eq!(edited.text(), "{\"x\": 0, \"a\": 1, \"b\": 2}");
    edited
        .insert_at(&[], 2, "y", &New::number("3").unwrap())
        .expect("it is added");
    assert_eq!(edited.text(), "{\"x\": 0, \"a\": 1, \"y\": 3, \"b\": 2}");
}

/// Each run the compacted session keeps is the fewest: no two in a row
/// were written by an edit, and none goes on in the text as it was given
/// where the one before it ends.
fn fewest_runs(session: &Session) {
    let runs = &session.given.as_ref().expect("it compacted").runs;
    assert_eq!(runs.first().map(|(start, _)| *start), Some(0));
    for pair in runs.windows(2) {
        let [(start, was), (next, then)] = pair else {
            panic!("a window is two");
        };
        assert!(next > start, "{runs:?}");
        match (was, then) {
            (None, None) => panic!("two written runs in a row: {runs:?}"),
            (Some(was), Some(then)) => {
                let on = next.saturating_sub(*start);
                assert_ne!(was.saturating_add(on), *then, "{runs:?}");
            }
            _ => {}
        }
    }
}

/// A key's value written over many times: what the session holds stays
/// near what the text is, and the changes are still those of the text as
/// it was given, a value an edit wrote kept as a change through each
/// compaction.
#[test]
fn a_long_run_of_edits_holds_about_the_text_and_answers_its_changes() {
    let given = "{\n  \"a\": 1,\n  \"secret\": \"s\",\n  \"b\": 2\n}\n";
    let mut edited = session(given);
    edited
        .set(&keys(&["b"]), &New::String("kept"))
        .expect("it is set");
    let long = "x".repeat(1024);
    for _ in 0..500 {
        edited
            .set(&keys(&["secret"]), &New::String(&long))
            .expect("it is set");
        assert!(edited.live.held() <= edited.live.size() * COMPACTS_PAST);
        edited
            .set(&keys(&["secret"]), &New::String("s"))
            .expect("it is set");
        assert!(edited.live.held() <= edited.live.size() * COMPACTS_PAST);
    }
    assert!(edited.live.held() < 1024, "{}", edited.live.held());
    fewest_runs(&edited);
    assert_eq!(edited.original(), given);
    assert_eq!(
        edited.text(),
        "{\n  \"a\": 1,\n  \"secret\": \"s\",\n  \"b\": \"kept\"\n}\n"
    );
    assert_eq!(changes(&edited), [(36..37, "\"kept\"".to_owned())]);
    edited
        .set(&keys(&["a"]), &New::from(3_u8))
        .expect("it is set");
    assert_eq!(
        changes(&edited),
        [(9..10, "3".to_owned()), (36..37, "\"kept\"".to_owned())]
    );
    edited
        .set(&keys(&["b"]), &New::from(2_u8))
        .expect("it is set");
    assert_eq!(changes(&edited), [(9..10, "3".to_owned())]);
}

/// A member added, and a value written long and short again: the text the
/// session reads again is runs of the text as it was given and of what the
/// edits wrote, the fewest there can be.
#[test]
fn a_compacted_session_keeps_where_each_byte_was_given() {
    let mut edited = session("{\"a\":\"s\"}");
    edited
        .insert(&[], "b", &New::String("t"))
        .expect("it is added");
    edited
        .set(&keys(&["a"]), &New::String(&"x".repeat(60)))
        .expect("it is set");
    assert!(edited.given.is_none());
    edited
        .set(&keys(&["a"]), &New::String("s"))
        .expect("it is set");
    fewest_runs(&edited);
    let runs = &edited.given.as_ref().expect("it compacted").runs;
    assert_eq!(
        *runs,
        [
            (0, Some(0)),
            (6, None),
            (7, Some(7)),
            (8, None),
            (16, Some(8))
        ]
    );
    assert_eq!(edited.original(), "{\"a\":\"s\"}");
    assert_eq!(edited.text(), "{\"a\":\"s\",\"b\":\"t\"}");
    assert_eq!(changes(&edited), [(8..8, ",\"b\":\"t\"".to_owned())]);
    edited.remove(&keys(&["b"])).expect("it is taken out");
    assert!(edited.edits().is_empty());
    assert_eq!(
        format!("{edited:?}"),
        "Session { bytes: 9, changed: false, .. }"
    );
}

/// Elements taken out one by one, which write nothing: the session
/// compacts once it holds more than four times what the text is, and not
/// at four times.
#[test]
fn a_session_compacts_past_four_times_its_text() {
    let given = format!("[{}1 ]", "1,".repeat(18));
    assert_eq!(given.len(), 40);
    let mut edited = session(&given);
    for size in [38, 36, 34, 32, 30, 28, 26, 24, 22, 20, 18, 16, 14, 12, 10] {
        edited.remove(&[Step::Index(0)]).expect("it is there");
        assert_eq!((edited.text().len(), edited.live.held()), (size, 40));
        assert!(edited.given.is_none(), "compacted at {size}");
    }
    edited.remove(&[Step::Index(0)]).expect("it is there");
    assert_eq!((edited.text().len(), edited.live.held()), (8, 8));
    fewest_runs(&edited);
    assert_eq!(edited.text(), "[1,1,1 ]");
    assert_eq!(changes(&edited), [(1..33, String::new())]);
}

/// A session told not to compact holds every byte each edit wrote, and
/// answers as one that compacts does.
#[test]
fn a_session_that_does_not_compact_holds_what_each_edit_wrote() {
    let given = "{\"secret\": \"s\"}";
    let options = Options::new().compaction(false);
    let mut kept = Session::new(given, &options).expect("it is JSON");
    let mut compacted = session(given);
    let long = "x".repeat(1024);
    for edited in [&mut kept, &mut compacted] {
        for _ in 0..100 {
            for value in [long.as_str(), "t"] {
                edited
                    .set(&keys(&["secret"]), &New::String(value))
                    .expect("it is set");
            }
        }
    }
    assert!(kept.given.is_none());
    assert!(kept.live.held() > 100 * 1024);
    assert!(compacted.live.held() < 1024);
    assert_eq!(kept.text(), compacted.text());
    assert_eq!(kept.edits(), compacted.edits());
    assert_eq!(changes(&kept), [(12..13, "t".to_owned())]);
}
