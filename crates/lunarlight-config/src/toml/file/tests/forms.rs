//! How a table is written, in braces or as sections.

use super::*;
use crate::toml::value::tests::{inline, table};

fn int(number: i64) -> Value {
    Value::Integer(number)
}

fn secret(name: &str) -> Value {
    inline(&[("secret", text(name))])
}

/// What an edit of `text` is refused for: its kind, its byte and its path,
/// the file left as it was.
#[track_caller]
fn refusal(
    text: &str,
    edit: impl Fn(&mut Toml) -> Result<(), Error>,
) -> (&'static str, Option<usize>, Vec<String>) {
    let mut file = read(text);
    let error = edit(&mut file).unwrap_err();
    assert_eq!(file.text(), text);
    (
        error.kind(),
        error.at(),
        error.path().map(<[String]>::to_vec).unwrap_or_default(),
    )
}

#[test]
fn an_inline_table_is_written_in_braces_on_its_key_s_line() {
    assert_eq!(
        put("", &["token"], &secret("NAME")),
        "token = { secret = \"NAME\" }\n"
    );
    assert_eq!(put("", &["t"], &inline(&[])), "t = {}\n");
    // Where its table is missing, under that table's header.
    assert_eq!(
        put("a = 1\n", &["store", "token"], &secret("NAME")),
        "a = 1\n\n[store]\ntoken = { secret = \"NAME\" }\n"
    );
    // Within a table written as a section, as a line of its own.
    assert_eq!(
        put(
            "",
            &["store"],
            &table(&[("kind", text("s3")), ("token", secret("NAME"))])
        ),
        "[store]\nkind = \"s3\"\ntoken = { secret = \"NAME\" }\n"
    );
    // Within an inline table or a dotted one, as any value is.
    assert_eq!(
        put("t = { a = 1 }\n", &["t", "b"], &secret("N")),
        "t = { a = 1, b = { secret = \"N\" } }\n"
    );
    assert_eq!(
        put("d.a = 1\n", &["d", "b"], &secret("N")),
        "d.a = 1\nd.b = { secret = \"N\" }\n"
    );
    let mut file = read("[q]\n");
    file.insert(&["q"], "write", &inline(&[("token", int(1))]))
        .unwrap();
    assert_eq!(file.text(), "[q]\nwrite = { token = 1 }\n");
}

#[test]
fn an_inline_table_set_over_a_section_takes_its_place() {
    assert_eq!(
        put("[t]\nk = 1\n\n[u]\n", &["t"], &inline(&[("k", int(2))])),
        "t = { k = 2 }\n\n[u]\n"
    );
    assert_eq!(
        put(
            "[a]\nx = 0\n[a.t]\nk = 1\n",
            &["a", "t"],
            &inline(&[("k", int(2))])
        ),
        "[a]\nx = 0\nt = { k = 2 }\n"
    );
    assert_eq!(
        put("t.k = 1\n", &["t"], &inline(&[("k", int(2))])),
        "t = { k = 2 }\n"
    );
    // One that says what the table says leaves it as it is written.
    for text in ["[t]\nk = 1\n", "t.k = 1\n", "t = { k = 1 }\n"] {
        let mut file = read(text);
        file.set(&["t"], &inline(&[("k", int(1))])).unwrap();
        assert_eq!(file.text(), text);
    }
    // An item of an array of tables is a table a header writes.
    assert_eq!(
        refusal("[[p]]\nk = 1\n", |file| file.set(&["p", "0"], &inline(&[]))),
        ("mismatch", Some(2), steps(&["p", "0"]))
    );
}

#[test]
fn a_list_of_inline_tables_is_an_array_in_brackets() {
    assert_eq!(
        put(
            "",
            &["routes"],
            &Value::List(vec![inline(&[("id", text("a"))])])
        ),
        "routes = [{ id = \"a\" }]\n"
    );
    let mut file = read("routes = [{ id = \"a\" }]\n");
    file.push(&["routes"], &inline(&[("id", text("b"))]))
        .unwrap();
    assert_eq!(file.text(), "routes = [{ id = \"a\" }, { id = \"b\" }]\n");
    let mut file = read("");
    file.push(&["routes"], &inline(&[("id", text("b"))]))
        .unwrap();
    assert_eq!(file.text(), "routes = [{ id = \"b\" }]\n");
    // An array of tables holds sections alone.
    assert_eq!(
        refusal("[[routes]]\nid = \"a\"\n", |file| file
            .push(&["routes"], &inline(&[]))),
        ("mismatch", Some(2), steps(&["routes", "1"]))
    );
}
