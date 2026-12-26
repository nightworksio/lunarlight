//! A value taken out of a file, with the lines, the separators and the
//! headers that were there for it alone.

use super::*;

/// Takes out `path` of `text` and answers the text it becomes, which a
/// TOML reader reads as `text` without that value and nothing else
/// changed.
#[track_caller]
fn removed(text: &str, path: &[&str]) -> String {
    let mut file = read(text);
    assert_eq!(file.remove(path), Ok(()), "{text:?} {path:?}");
    let written = file.text().to_owned();
    let mut expected = oracle(text);
    changed(&mut expected, path, None);
    assert_eq!(oracle(&written), expected, "{written:?}");
    written
}

#[test]
fn a_setting_is_taken_out_with_its_lines() {
    assert_eq!(
        removed("a = 1 # one\n# two\nb = 2\n", &["a"]),
        "# two\nb = 2\n"
    );
    assert_eq!(removed("a = [\n  1,\n]\nb = 2\n", &["a"]), "b = 2\n");
    // The last line takes the line end before it, where it has none.
    assert_eq!(removed("a = 1\r\nb = 2", &["b"]), "a = 1");
    assert_eq!(removed("b = 2", &["b"]), "");
    assert_eq!(
        removed("[t]\nx = 1\n  y = 2\n", &["t", "y"]),
        "[t]\nx = 1\n"
    );
}

#[test]
fn a_member_is_taken_out_with_what_parts_it_from_the_next() {
    assert_eq!(
        removed("t = { a = 1, b = 2 }\n", &["t", "a"]),
        "t = { b = 2 }\n"
    );
    assert_eq!(
        removed("t = { a = 1, b = 2 }\n", &["t", "b"]),
        "t = { a = 1 }\n"
    );
    assert_eq!(removed("t = { a = 1 }\n", &["t", "a"]), "t = {}\n");
    assert_eq!(
        removed("t = { a.b = 1, c = 2, a.d = 3 }\n", &["t", "a"]),
        "t = { c = 2 }\n"
    );
    assert_eq!(removed("a = [1, 2, 3]\n", &["a", "1"]), "a = [1, 3]\n");
    assert_eq!(removed("a = [1, 2, 3]\n", &["a", "2"]), "a = [1, 2]\n");
    assert_eq!(removed("a = [1]\n", &["a", "0"]), "a = []\n");
    assert_eq!(
        removed("a = [\n  1, # one\n  2,\n]\n", &["a", "0"]),
        "a = [\n  2,\n]\n"
    );
    assert_eq!(
        removed("a = [\n  1, # one\n  2,\n]\n", &["a", "1"]),
        "a = [\n  1,\n]\n"
    );
    assert_eq!(
        removed("p = [{ x = 1, y = 2 }]\n", &["p", "0", "x"]),
        "p = [{ y = 2 }]\n"
    );
}

#[test]
fn a_table_is_taken_out_with_its_header_its_section_and_what_it_holds() {
    assert_eq!(
        removed("a = 1\n\n[t]\nx = 1\n# in t\ny = 2\n\n# u\n[u]\n", &["t"]),
        "a = 1\n\n\n# u\n[u]\n"
    );
    assert_eq!(removed("[t]\nx = 1\n[u]\n[t.v]\ny = 2\n", &["t"]), "[u]\n");
    assert_eq!(
        removed("[t]\nx = 1\n[t.v]\ny = 2\n", &["t", "v"]),
        "[t]\nx = 1\n"
    );
    // A table dotted keys make, and one only named on the way.
    assert_eq!(
        removed(
            "[f]\na.b = 1\nc = 2\na.d = 3\n[f.a.t]\nx = 1\n",
            &["f", "a"]
        ),
        "[f]\nc = 2\n"
    );
    assert_eq!(removed("[a.b]\nx = 1\n[c]\n[a.d]\n", &["a"]), "[c]\n");
    // An array of tables, and an item of one with the tables within it.
    assert_eq!(
        removed("[[p]]\nn = 1\n[p.s]\nq = 1\n[[p]]\nn = 2\n", &["p", "0"]),
        "[[p]]\nn = 2\n"
    );
    assert_eq!(removed("x = 1\n[[p]]\n[[p]]\n", &["p"]), "x = 1\n");
    assert_eq!(removed("[t]\nx = 1", &["t"]), "");
}

#[test]
fn what_is_not_there_is_refused_and_not_taken_out() {
    let text = "a = [1]\n[t]\nx = 1\n";
    for (path, kind) in [
        (&["b"][..], "no_path"),
        (&["t", "y"], "no_path"),
        (&["a", "1"], "no_path"),
        (&["a", "x"], "mismatch"),
        (&["t", "x", "y"], "mismatch"),
        (&["t", ""], "no_path"),
    ] {
        let mut file = read(text);
        let error = file.remove(path).unwrap_err();
        assert_eq!((error.kind(), file.text()), (kind, text), "{path:?}");
    }
}
