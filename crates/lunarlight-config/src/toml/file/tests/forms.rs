//! How a table is written, in braces or as sections, which the file says
//! of each, and a comment written above what a path names.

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

/// `text` with `comment` written above what `path` names, which a TOML
/// reader reads as it reads `text`.
#[track_caller]
fn commented(text: &str, path: &[&str], comment: &str) -> String {
    let mut file = read(text);
    file.comment(path, comment)
        .unwrap_or_else(|error| panic!("{text:?} {path:?}: {error:?}"));
    let written = file.text().to_owned();
    assert_eq!(oracle(&written), oracle(text), "{written:?}");
    written
}

#[test]
fn a_comment_is_written_above_the_line_that_names_the_path() {
    assert_eq!(
        commented("[a]\nk = 1\n", &["a"], "why"),
        "# why\n[a]\nk = 1\n"
    );
    assert_eq!(
        commented("[a]\nk = 1\n", &["a", "k"], "why"),
        "[a]\n# why\nk = 1\n"
    );
    // With the indentation of that line, after a comment already above it.
    assert_eq!(
        commented("[a]\n  k = 1\n  # j\n  j = 2\n", &["a", "j"], "two"),
        "[a]\n  k = 1\n  # j\n  # two\n  j = 2\n"
    );
    // Each of its lines a comment, an empty one `#`, in the file's line
    // ends.
    assert_eq!(
        commented("a = 1\r\nk = 1\r\n", &["k"], "x\r\n\ny"),
        "a = 1\r\n# x\r\n#\r\n# y\r\nk = 1\r\n"
    );
    assert_eq!(commented("k = 1\n", &["k"], ""), "#\nk = 1\n");
    assert_eq!(
        commented("\u{feff}k = 1\n", &["k"], "c"),
        "\u{feff}# c\nk = 1\n"
    );
    // An item above its own header, an array of tables above its first.
    let items = "[[p]]\nn = 1\n[[p]]\nn = 2\n";
    assert_eq!(
        commented(items, &["p", "1"], "c"),
        "[[p]]\nn = 1\n# c\n[[p]]\nn = 2\n"
    );
    assert_eq!(commented(items, &["p"], "c"), format!("# c\n{items}"));
    assert_eq!(
        commented(items, &["p", "1", "n"], "c"),
        "[[p]]\nn = 1\n[[p]]\n# c\nn = 2\n"
    );
    // A table only named on the way, a dotted key, a value of several
    // lines and a table in braces: above the line that first names it.
    assert_eq!(commented("[a.b]\n", &["a"], "c"), "# c\n[a.b]\n");
    assert_eq!(
        commented("x = 1\na.b = 1\n", &["a", "b"], "c"),
        "x = 1\n# c\na.b = 1\n"
    );
    assert_eq!(
        commented("a = [\n  1,\n]\n", &["a"], "c"),
        "# c\na = [\n  1,\n]\n"
    );
    assert_eq!(
        commented("t = { k = 1 }\n", &["t"], "c"),
        "# c\nt = { k = 1 }\n"
    );
}

#[test]
fn a_comment_goes_between_a_section_added_and_the_blank_line_before_it() {
    let mut file = read("x = 1\n");
    file.put(&["presets", "r"], &table(&[("use", text("releases"))]))
        .unwrap();
    file.comment(&["presets", "r"], "imported from a, b")
        .unwrap();
    assert_eq!(
        file.text(),
        "x = 1\n\n# imported from a, b\n[presets.r]\nuse = \"releases\"\n"
    );
    let mut file = read("[[routes]]\nid = \"a\"\n");
    file.push(&["routes"], &table(&[("id", text("b"))]))
        .unwrap();
    file.comment(&["routes", "1"], "imported from c").unwrap();
    assert_eq!(
        file.text(),
        "[[routes]]\nid = \"a\"\n\n# imported from c\n[[routes]]\nid = \"b\"\n"
    );
}

#[test]
fn a_comment_where_no_line_of_its_own_is_the_path_s_is_refused() {
    let comment = |path: &'static [&'static str], said: &'static str| {
        move |file: &mut Toml| file.comment(path, said)
    };
    // Within braces or brackets, at what the path names.
    assert_eq!(
        refusal("t = { k = 1 }\n", comment(&["t", "k"], "c")),
        ("mismatch", Some(6), steps(&["t", "k"]))
    );
    assert_eq!(
        refusal("a = [1]\n", comment(&["a", "0"], "c")),
        ("mismatch", Some(5), steps(&["a", "0"]))
    );
    assert_eq!(
        refusal("a = [{ k = 1 }]\n", comment(&["a", "0", "k"], "c")),
        ("mismatch", Some(7), steps(&["a", "0", "k"]))
    );
    assert_eq!(
        refusal("t = { d.k = 1 }\n", comment(&["t", "d", "k"], "c")),
        ("mismatch", Some(8), steps(&["t", "d", "k"]))
    );
    // The file's own table, and what the file has not.
    assert_eq!(
        refusal("k = 1\n", comment(&[], "c")),
        ("no_path", Some(0), steps(&[]))
    );
    assert_eq!(
        refusal("k = 1\n", comment(&["x"], "c")),
        ("no_path", Some(0), steps(&["x"]))
    );
    // A control character no comment holds, at its byte in what it makes.
    assert_eq!(
        refusal("k = 1\n", comment(&["k"], "a\u{7}b")),
        ("toml", Some(3), steps(&[]))
    );
    // A `\r` is a line end's only before a `\n`.
    assert_eq!(
        refusal("k = 1\n", comment(&["k"], "a\rb")),
        ("toml", Some(3), steps(&[]))
    );
    let mut file = Toml::read("k = 1\n", Limits::new().lines(2)).unwrap();
    assert_eq!(
        file.comment(&["k"], "a\nb").unwrap_err().kind(),
        "too_many_lines"
    );
    assert_eq!(file.text(), "k = 1\n");
}

#[test]
fn a_table_or_an_array_of_them_is_sectioned_where_headers_write_it() {
    let file = read(
        "[t]\nk = 1\nd.e = 1\ni = { x = 1 }\na = [1]\nr = [{ id = 1 }]\n\
         [[p]]\nq = 1\n[s.u]\n",
    );
    for (path, sectioned) in [
        (&["t"][..], Some(true)),
        (&["p"], Some(true)),
        (&["p", "0"], Some(true)),
        (&["s"], Some(true)),
        (&["s", "u"], Some(true)),
        (&["t", "k"], Some(false)),
        (&["t", "d"], Some(false)),
        (&["t", "i"], Some(false)),
        (&["t", "a"], Some(false)),
        (&["t", "r"], Some(false)),
        (&["t", "r", "0"], Some(false)),
        (&["p", "0", "q"], Some(false)),
        (&[], None),
        (&["x"], None),
        (&["p", "1"], None),
        (&["t", "k", "z"], None),
    ] {
        assert_eq!(file.sectioned(path), sectioned, "{path:?}");
    }
}
