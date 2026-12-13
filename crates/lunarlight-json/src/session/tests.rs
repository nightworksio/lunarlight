use super::*;
use crate::{Indent, Kind, Limits};

fn keys<'p>(path: &[&'p str]) -> Vec<Step<'p>> {
    path.iter().map(|key| Step::Key(key)).collect()
}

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
    let options = Options::new().indent(Indent::Spaces(4));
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
        .set(&[Step::Key("a"), Step::Index(0)], &New::Number("10"))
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
        .put(&keys(&["b"]), &New::Number("2"))
        .expect("it is added");
    assert_eq!(edited.text(), "{\"a\": 1,\"b\": 2}");
    edited
        .set(&keys(&["b"]), &New::Number("20"))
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
        .insert(&[], "b", &New::Number("2"))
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

/// A refused edit leaves the text as it was, and says where in the text as
/// the edits before it left it.
#[test]
fn a_refused_edit_changes_nothing_and_the_session_goes_on() {
    let mut edited = session("{}");
    edited
        .put(&keys(&["a"]), &New::Number("1"))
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
        .put(&keys(&["b"]), &New::Number("2"))
        .expect("it goes on");
    assert_eq!(edited.text(), "{\n  \"a\": 1,\n  \"b\": 2\n}");
}

#[test]
fn an_edit_past_the_limits_is_refused_and_the_text_kept() {
    let options = Options::new().limits(Limits::default().bytes(16));
    let mut edited = Session::new("{\"a\": 1}", &options).expect("it is JSON");
    edited
        .put(&keys(&["b"]), &New::Number("2"))
        .expect("it fits");
    let error = edited
        .put(&keys(&["c"]), &New::Number("3"))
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
}

#[test]
fn pieces_are_joined_where_they_meet() {
    let mut pieces = vec![Piece::Kept(0..2)];
    push(&mut pieces, Piece::Kept(2..4));
    push(&mut pieces, Piece::Kept(5..6));
    push(&mut pieces, Piece::Added(Zeroizing::new("a".to_owned())));
    push(&mut pieces, Piece::Added(Zeroizing::new("b".to_owned())));
    push(&mut pieces, Piece::Kept(6..7));
    let shown: Vec<String> = pieces
        .iter()
        .map(|piece| match piece {
            Piece::Kept(range) => format!("{range:?}"),
            Piece::Added(text) => format!("{:?}", text.as_str()),
        })
        .collect();
    assert_eq!(shown, ["0..4", "5..6", "\"ab\"", "6..7"]);
}
