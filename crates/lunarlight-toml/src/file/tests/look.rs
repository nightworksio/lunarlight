//! What a file writes at a path: a table's keys, an array's length, and
//! the bytes a value is written in.

use super::*;

/// A file with a value of every way TOML writes one.
const FILE: &str = "title = \"a\"\nports = [80, 443]\nowner = { name = \"b\", since = 1979-05-27 }\n\
    site.url = \"c\"\n[hero]\nname = 'Kelp'\n[[items]]\nid = 1\n[[items]]\nid = 2\n";

/// The keys `file` names at `path`, with a space between them: what a test
/// writes on one line.
fn keys(file: &Toml, path: &[&str]) -> Option<String> {
    file.keys(path).map(|keys| keys.join(" "))
}

#[test]
fn a_table_names_its_keys_in_the_order_the_file_names_them() {
    let file = read(FILE);
    assert_eq!(
        keys(&file, &[]).as_deref(),
        Some("title ports owner site hero items")
    );
    assert_eq!(keys(&file, &["owner"]).as_deref(), Some("name since"));
    assert_eq!(keys(&file, &["site"]).as_deref(), Some("url"));
    assert_eq!(keys(&file, &["hero"]).as_deref(), Some("name"));
    assert_eq!(keys(&file, &["items", "1"]).as_deref(), Some("id"));
    assert_eq!(keys(&read(""), &[]).as_deref(), Some(""));
    // A table a header only names on the way holds the table it leads to.
    assert_eq!(keys(&read("[a.b]\nc = 1\n"), &["a"]).as_deref(), Some("b"));
}

#[test]
fn what_is_no_table_names_no_keys() {
    let file = read(FILE);
    for path in [
        &["title"][..],
        &["ports"],
        &["ports", "0"],
        &["items"],
        &["owner", "since"],
        &["missing"],
        &["hero", "missing"],
        &["items", "2"],
    ] {
        assert_eq!(keys(&file, path), None, "{path:?}");
    }
}

#[test]
fn an_array_and_an_array_of_tables_say_how_many_items_they_hold() {
    let file = read(FILE);
    assert_eq!(file.len(&["ports"]), Some(2));
    assert_eq!(file.len(&["items"]), Some(2));
    assert_eq!(read("a = []\n").len(&["a"]), Some(0));
    assert_eq!(read("a = [[1, 2, 3]]\n").len(&["a", "0"]), Some(3));
    for path in [
        &["title"][..],
        &[],
        &["owner"],
        &["hero"],
        &["items", "0"],
        &["ports", "0"],
        &["missing"],
    ] {
        assert_eq!(file.len(path), None, "{path:?}");
    }
}

#[test]
fn a_value_is_where_it_is_written_with_its_quotes_and_brackets() {
    let file = read(FILE);
    let written = |path: &[&str]| file.span(path).map(|span| &FILE[span]);
    assert_eq!(written(&["title"]), Some("\"a\""));
    assert_eq!(written(&["ports"]), Some("[80, 443]"));
    assert_eq!(written(&["ports", "0"]), Some("80"));
    assert_eq!(written(&["ports", "1"]), Some("443"));
    assert_eq!(
        written(&["owner"]),
        Some("{ name = \"b\", since = 1979-05-27 }")
    );
    assert_eq!(written(&["owner", "name"]), Some("\"b\""));
    assert_eq!(written(&["owner", "since"]), Some("1979-05-27"));
    assert_eq!(written(&["site", "url"]), Some("\"c\""));
    assert_eq!(written(&["hero", "name"]), Some("'Kelp'"));
    assert_eq!(written(&["items", "1", "id"]), Some("2"));
    assert_eq!(file.span(&["title"]), Some(8..11));
    assert_eq!(file.span(&["missing"]), None);
    assert_eq!(file.span(&["ports", "2"]), None);
    // A date with its time, and a string of several lines, are one value.
    let file = read("at = 1979-05-27 07:32:00Z # then\ntext = \"\"\"\na\nb\"\"\"\n");
    assert_eq!(file.span(&["at"]), Some(5..25));
    assert_eq!(file.span(&["text"]), Some(40..50));
}

#[test]
fn a_table_no_value_writes_is_the_empty_range_where_it_is_first_named() {
    let file = read(FILE);
    let at = |path: &[&str]| file.span(path).map(|span| (span.start, span.len()));
    let first = |key: &str| FILE.find(key);
    assert_eq!(at(&[]), Some((0, 0)));
    assert_eq!(at(&["site"]).map(|(start, _)| start), first("site.url"));
    assert_eq!(at(&["site"]).map(|(_, length)| length), Some(0));
    assert_eq!(at(&["hero"]), first("hero]").map(|start| (start, 0)));
    assert_eq!(at(&["items"]), first("items]]").map(|start| (start, 0)));
    assert_eq!(
        at(&["items", "0"]),
        first("items]]").map(|start| (start, 0))
    );
    assert_eq!(
        at(&["items", "1"]),
        FILE.rfind("items]]").map(|start| (start, 0))
    );
    // After a byte order mark, the file's own table is where the file starts.
    assert_eq!(read("\u{feff}a = 1\n").span(&[] as &[&str]), Some(3..3));
}

#[test]
fn a_span_follows_the_file_as_it_is_edited() {
    let mut file = read(FILE);
    file.set(&["title"], &Value::Text("abc".to_owned()))
        .unwrap();
    assert_eq!(file.span(&["title"]), Some(8..13));
    assert_eq!(file.span(&["ports"]), Some(22..31));
    assert_eq!(&file.text()[22..31], "[80, 443]");
}

#[test]
fn a_file_whose_bare_values_are_each_spelt_as_toml_spells_one_is_well_spelt() {
    for text in [
        "",
        FILE,
        "a = 1_000\nb = -0.5e3\nc = true\nd = 1979-05-27 07:32:00Z\ne = 07:32\nf = +inf\n",
        "a = [1, 2.5, { b = 0x1F }]\n[[t]]\nu.v = 1979-05-27T07:32:00\n",
        // What is between quotes is text, whatever it says.
        "a = \"012\"\nb = '1979-13-01'\nc = \"\"\"\n1__0\"\"\"\n",
    ] {
        assert!(read(text).spelling().is_ok(), "{text:?}");
    }
}

#[test]
fn a_value_spelt_as_none_is_refused_where_it_is_written_about_its_setting() {
    for (text, at, path) in [
        ("a = 012\n", 4, &["a"][..]),
        ("a = 1\nb = 1979-13-01 # x\n", 10, &["b"]),
        ("[t]\nu = 1__0\n", 8, &["t", "u"]),
        ("a = [1, 2., 3]\n", 8, &["a", "1"]),
        ("a = { b = +-inf }\n", 10, &["a", "b"]),
        ("[[t]]\nu = 1\n[[t]]\nu = 07:60\n", 22, &["t", "1", "u"]),
        ("a = 1e\n", 4, &["a"]),
        ("\"é\" = \"ü\"\nb = 7:32:00\n", 16, &["b"]),
    ] {
        let error = read(text).spelling().unwrap_err();
        assert_eq!(error.reason(), Kind::Refused(Reason::Refused), "{text:?}");
        assert_eq!(error.at(), Some(at), "{text:?}");
        let steps: Vec<String> = path.iter().map(|&step| step.to_owned()).collect();
        assert_eq!(error.path(), Some(steps.as_slice()), "{text:?}");
    }
}

#[test]
fn the_first_value_spelt_as_none_is_the_one_refused() {
    let file = read("a = 1\nb = 02\nc = 03\n[t]\nd = 1.\n");
    let error = file.spelling().unwrap_err();
    assert_eq!(
        (error.at(), error.line(), error.column()),
        (Some(10), Some(2), Some(5))
    );
    assert_eq!(error.fix(), Reason::Refused.fix().into());
    // A value in a table a header opens above the others is first by where it is written.
    let file = read("[t]\na = 1.\n[u]\nb = 02\n");
    assert_eq!(file.spelling().unwrap_err().at(), Some(8));
    // An edit that mends it leaves the file well spelt.
    let mut file = read("a = 012\n");
    file.set(&["a"], &Value::Integer(12)).unwrap();
    assert!(file.spelling().is_ok());
}
