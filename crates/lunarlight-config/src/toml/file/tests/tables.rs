//! A table as a value: set, added, pushed onto an array of tables and
//! cleared, with every other byte as it was.

use super::*;
use crate::toml::value::tests::table;

fn int(number: i64) -> Value {
    Value::Integer(number)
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

/// Pushes `value` onto `path` of `text` and answers the text it becomes,
/// which a TOML reader reads as `text` with that item added and nothing
/// else changed.
#[track_caller]
fn pushed(text: &str, path: &[&str], value: &Value) -> String {
    let mut file = read(text);
    file.push(path, value)
        .unwrap_or_else(|error| panic!("{text:?} {path:?}: {error:?}"));
    let written = file.text().to_owned();
    let mut expected = oracle(text);
    let mut items = match file.get(path) {
        Some(Value::List(items)) => items,
        other => panic!("{written:?} holds {other:?} at {path:?}"),
    };
    assert_eq!(items.pop().as_ref(), Some(value), "{written:?}");
    let before = read(text).get(path);
    assert!(
        before.is_none() && items.is_empty() || before == Some(Value::List(items.clone())),
        "{written:?}"
    );
    let mut whole = items;
    whole.push(value.clone());
    changed(&mut expected, path, Some(held(&Value::List(whole))));
    assert_eq!(oracle(&written), expected, "{written:?}");
    written
}

/// Clears the table at `path` of `text` and answers the text it becomes,
/// which a TOML reader reads as `text` with that table empty.
#[track_caller]
fn cleared(text: &str, path: &[&str]) -> String {
    let mut file = read(text);
    file.clear(path)
        .unwrap_or_else(|error| panic!("{text:?} {path:?}: {error:?}"));
    let written = file.text().to_owned();
    assert_eq!(
        file.get(path),
        Some(Value::Table(Vec::new())),
        "{written:?}"
    );
    let mut expected = oracle(text);
    if path.is_empty() {
        expected = Table::new();
    } else {
        changed(&mut expected, path, Some(Read::Table(Table::new())));
    }
    assert_eq!(oracle(&written), expected, "{written:?}");
    written
}

#[test]
fn a_table_is_read_as_a_value_with_its_keys_in_the_file_s_order() {
    let file = read(
        "z = 1\n[t]\nb = 'x'\na.c = true\ninline = { k = [1] }\n[t.sub]\n[[p]]\nn = 1\n[[p]]\n",
    );
    assert_eq!(
        file.get(&["t"]),
        Some(table(&[
            ("b", text("x")),
            ("a", table(&[("c", Value::Bool(true))])),
            ("inline", table(&[("k", Value::List(vec![int(1)]))])),
            ("sub", table(&[])),
        ]))
    );
    assert_eq!(
        file.get(&["p"]),
        Some(Value::List(vec![table(&[("n", int(1))]), table(&[])]))
    );
    assert_eq!(file.get(&["p", "1"]), Some(table(&[])));
    let whole = file.get::<&str>(&[]);
    assert!(matches!(whole, Some(Value::Table(ref keys)) if keys.len() == 3));
    // A table that holds a float, anywhere within it, is none.
    assert_eq!(read("[t]\nu.f = 1.5\n").get(&["t"]), None);
    assert_eq!(read("[[p]]\nf = 1.5\n").get(&["p"]), None);
}

#[test]
fn tables_nested_past_the_bound_are_read_as_none() {
    let deep = vec!["a"; crate::toml::MOST_DEPTH];
    let text = format!("[{}]\nk = 1\n", deep.join("."));
    let file = read(&text);
    assert_eq!(file.get(&deep), Some(table(&[("k", int(1))])));
    assert!(file.get(&deep[..1]).is_some());
    assert_eq!(file.get::<&str>(&[]), None);
    // An item of an array of tables is a table as deep again as its array.
    let items = |count: usize| {
        (1..=count)
            .map(|keys| format!("[[{}]]", deep[..keys].join(".")))
            .collect::<Vec<_>>()
            .join("\n")
    };
    let half = crate::toml::MOST_DEPTH / 2;
    assert!(read(&items(half - 1)).get::<&str>(&[]).is_some());
    assert_eq!(read(&items(half)).get::<&str>(&[]), None);
}

#[test]
fn a_table_added_where_a_header_can_open_it_is_a_section_of_its_own() {
    assert_eq!(
        put(
            "name = \"x\" # n\n",
            &["server"],
            &table(&[("host", text("a")), ("port", int(80))])
        ),
        "name = \"x\" # n\n\n[server]\nhost = \"a\"\nport = 80\n"
    );
    // Its tables and arrays of tables follow its lines, each a section.
    assert_eq!(
        put(
            "",
            &["a"],
            &table(&[
                ("x", int(1)),
                ("empty", Value::List(Vec::new())),
                ("b", table(&[("y", int(2))])),
                (
                    "list",
                    Value::List(vec![table(&[("z", int(3))]), table(&[("z", int(4))])])
                ),
            ])
        ),
        "[a]\nx = 1\nempty = []\n\n[a.b]\ny = 2\n\n[[a.list]]\nz = 3\n\n[[a.list]]\nz = 4\n"
    );
    // Within a header's table, after the run of its sections.
    assert_eq!(
        put(
            "[s]\nx = 1\n[s.t]\ny = 2\n\n[u]\n",
            &["s", "v"],
            &table(&[("k", text("v"))])
        ),
        "[s]\nx = 1\n[s.t]\ny = 2\n\n[s.v]\nk = \"v\"\n\n[u]\n"
    );
    // Within an item of an array of tables, before the next item.
    assert_eq!(
        put(
            "[[p]]\nn = 1\n[[p]]\nn = 2\n",
            &["p", "0", "t"],
            &table(&[("k", int(1))])
        ),
        "[[p]]\nn = 1\n\n[p.t]\nk = 1\n[[p]]\nn = 2\n"
    );
    // With tables on the way, an empty table, and a file of CRLF.
    assert_eq!(
        put("a = 1\r\n", &["x", "y"], &table(&[])),
        "a = 1\r\n\r\n[x.y]\r\n"
    );
    assert_eq!(
        put("[a.b]\n", &["a", "c"], &table(&[("k", int(1))])),
        "[a.b]\n\n[a.c]\nk = 1\n"
    );
    // A list of tables is an array of tables.
    assert_eq!(
        put(
            "a = 1",
            &["bin"],
            &Value::List(vec![table(&[("name", text("x"))])])
        ),
        "a = 1\n\n[[bin]]\nname = \"x\"\n"
    );
}

#[test]
fn a_table_anywhere_else_is_written_in_braces() {
    assert_eq!(
        put(
            "t = { a = 1 }\n",
            &["t", "u"],
            &table(&[("k", int(1)), ("e", table(&[]))])
        ),
        "t = { a = 1, u = { k = 1, e = {} } }\n"
    );
    assert_eq!(
        put("a.b = 1\n", &["a", "c"], &table(&[("k", int(1))])),
        "a.b = 1\na.c = { k = 1 }\n"
    );
    assert_eq!(
        put("x = 1 # c\n", &["x"], &table(&[("q r", int(1))])),
        "x = { \"q r\" = 1 } # c\n"
    );
    assert_eq!(
        put(
            "a = [1, 2]\n",
            &["a"],
            &Value::List(vec![table(&[("k", int(1))])])
        ),
        "a = [{ k = 1 }]\n"
    );
    assert_eq!(
        put("a = [1, 2]\n", &["a", "1"], &table(&[])),
        "a = [1, {}]\n"
    );
}

#[test]
fn a_table_set_over_one_keeps_its_header_and_its_place() {
    let servers = "# servers\n[server] # main\nhost = \"a\" # old\nport = 1\n\n[other]\nx = 1\n";
    assert_eq!(
        put(
            servers,
            &["server"],
            &table(&[
                ("host", text("b")),
                ("tls", table(&[("on", Value::Bool(true))]))
            ])
        ),
        "# servers\n[server] # main\nhost = \"b\"\n\n[server.tls]\non = true\n\n[other]\nx = 1\n"
    );
    // An item of an array of tables is a table, and is set to one.
    assert_eq!(
        put(
            "[[p]]\nn = 1\n[[p]]\nn = 2\n",
            &["p", "1"],
            &table(&[("m", int(3))])
        ),
        "[[p]]\nn = 1\n[[p]]\nm = 3\n"
    );
    // A table dotted keys write, or one only named on the way, is written
    // again under a header of its own.
    assert_eq!(
        put("a.b = 1\nc = 2\n", &["a"], &table(&[("k", int(1))])),
        "c = 2\n\n[a]\nk = 1\n"
    );
    assert_eq!(
        put("[a.b]\nx = 1\n", &["a"], &table(&[("k", int(1))])),
        "[a]\nk = 1\n"
    );
    // An inline table is written over in braces.
    assert_eq!(
        put("t = { a = 1 } # c\n", &["t"], &table(&[("b", int(2))])),
        "t = { b = 2 } # c\n"
    );
    // A table that says what the new one says is left as written.
    let same = "[t]\nb   =  0x1 # one\na.c = 'x'\n";
    let mut file = read(same);
    file.set(
        &["t"],
        &table(&[("b", int(1)), ("a", table(&[("c", text("x"))]))]),
    )
    .unwrap();
    assert_eq!(file.text(), same);
}

#[test]
fn an_item_is_pushed_onto_an_array_of_tables() {
    assert_eq!(
        pushed(
            "[[bin]]\nname = \"a\"\n\n[other]\n",
            &["bin"],
            &table(&[("name", text("b"))])
        ),
        "[[bin]]\nname = \"a\"\n\n[[bin]]\nname = \"b\"\n\n[other]\n"
    );
    // After the sections of the last item's own tables.
    assert_eq!(
        pushed(
            "[[p]]\nn = 1\n[p.t]\nk = 1\n[x]\n",
            &["p"],
            &table(&[("n", int(2)), ("t", table(&[("k", int(2))]))])
        ),
        "[[p]]\nn = 1\n[p.t]\nk = 1\n\n[[p]]\nn = 2\n\n[p.t]\nk = 2\n[x]\n"
    );
    // Within an item of another array of tables.
    assert_eq!(
        pushed(
            "[[a]]\n[[a.b]]\nk = 1\n[[a]]\n",
            &["a", "0", "b"],
            &table(&[("k", int(2))])
        ),
        "[[a]]\n[[a.b]]\nk = 1\n\n[[a.b]]\nk = 2\n[[a]]\n"
    );
    // One the file does not have is made, an array of tables of one item.
    assert_eq!(
        pushed("a = 1\n", &["bin"], &table(&[("name", text("x"))])),
        "a = 1\n\n[[bin]]\nname = \"x\"\n"
    );
    assert_eq!(
        pushed("[t]\nx = 1\n", &["t", "p"], &table(&[])),
        "[t]\nx = 1\n\n[[t.p]]\n"
    );
    assert_eq!(
        pushed("t = {}\n", &["t", "p"], &table(&[])),
        "t = { p = [{}] }\n"
    );
}

#[test]
fn an_item_is_pushed_onto_an_array_after_its_last() {
    assert_eq!(pushed("a = [1, 2]\n", &["a"], &int(3)), "a = [1, 2, 3]\n");
    assert_eq!(pushed("a = []\n", &["a"], &int(3)), "a = [3]\n");
    assert_eq!(pushed("a = [ ] # c\n", &["a"], &int(3)), "a = [3] # c\n");
    assert_eq!(pushed("a = [  ]\n", &["a"], &int(3)), "a = [3]\n");
    assert_eq!(
        pushed("a = [ # none\n]\n", &["a"], &int(3)),
        "a = [3 # none\n]\n"
    );
    // Over several lines, a line of its own with the last item's
    // indentation, the comment kept with the item it is about.
    assert_eq!(
        pushed("a = [\n  1,\n  2, # two\n]\n", &["a"], &int(3)),
        "a = [\n  1,\n  2, # two\n  3,\n]\n"
    );
    assert_eq!(
        pushed("a = [\n  1,\n  2 # two\n]\n", &["a"], &int(3)),
        "a = [\n  1,\n  2, # two\n  3\n]\n"
    );
    assert_eq!(
        pushed("a = [\r\n    1,\r\n]\r\n", &["a"], &int(3)),
        "a = [\r\n    1,\r\n    3,\r\n]\r\n"
    );
    assert_eq!(
        pushed("a = [\n  1,\n  2]\n", &["a"], &int(3)),
        "a = [\n  1,\n  2,\n  3]\n"
    );
    assert_eq!(
        pushed("a = [\n    1\n]\n", &["a"], &int(3)),
        "a = [\n    1,\n    3\n]\n"
    );
    assert_eq!(
        pushed("a = [\n  1 ]\n", &["a"], &int(3)),
        "a = [\n  1,\n  3 ]\n"
    );
    assert_eq!(
        pushed("a = [\r\n  1 # one\r\n]\r\n", &["a"], &int(3)),
        "a = [\r\n  1, # one\r\n  3\r\n]\r\n"
    );
    assert_eq!(
        pushed("a = [\n\t1,\t# one\n]\n", &["a"], &int(3)),
        "a = [\n\t1,\t# one\n\t3,\n]\n"
    );
    assert_eq!(
        pushed("a = [\n  1,  # one\n]\n", &["a"], &int(3)),
        "a = [\n  1,  # one\n  3,\n]\n"
    );
    assert_eq!(
        pushed("a = [\n  1, \n]\n", &["a"], &int(3)),
        "a = [\n  1, \n  3,\n]\n"
    );
    // A table is an item in braces, and an array the file lacks is made.
    assert_eq!(
        pushed("a = [{ x = 1 }]\n", &["a"], &table(&[("x", int(2))])),
        "a = [{ x = 1 }, { x = 2 }]\n"
    );
    assert_eq!(pushed("", &["a"], &int(1)), "a = [1]\n");
    assert_eq!(
        pushed("a = [[1]]\n", &["a", "0"], &text("x")),
        "a = [[1, \"x\"]]\n"
    );
}

#[test]
fn only_an_array_takes_an_item() {
    let one = int(1);
    assert_eq!(
        refusal("a = 1\n", |file| file.push(&["a"], &one)),
        ("mismatch", Some(0), steps(&["a", "0"]))
    );
    assert_eq!(
        refusal("[t]\n", |file| file.push(&["t"], &one)),
        ("mismatch", Some(1), steps(&["t", "0"]))
    );
    assert_eq!(
        refusal("[[p]]\n", |file| file.push(&["p"], &one)),
        ("mismatch", Some(2), steps(&["p", "1"]))
    );
    assert_eq!(
        refusal("a = 1\n", |file| file.push::<&str>(&[], &one)),
        ("no_path", Some(0), steps(&[]))
    );
    assert_eq!(
        refusal("a = 1\n", |file| file.push(&["a", "b"], &one)),
        ("mismatch", Some(0), steps(&["a", "b"]))
    );
}

#[test]
fn a_table_is_cleared_with_its_header_kept() {
    assert_eq!(
        cleared(
            "[t] # keep\n# about x\nx = 1\ny.z = 2\n[t.u]\nk = 1\n\n[v]\nw = 1\n",
            &["t"]
        ),
        "[t] # keep\n# about x\n\n[v]\nw = 1\n"
    );
    assert_eq!(
        cleared("t = { a = 1, b.c = 2 } # c\n", &["t"]),
        "t = {} # c\n"
    );
    assert_eq!(
        cleared("[[p]]\nn = 1\n[[p]]\nn = 2\n", &["p", "0"]),
        "[[p]]\n[[p]]\nn = 2\n"
    );
    assert_eq!(cleared("a = 1\n# c\n[t]\nx = 1\n", &[]), "# c\n");
    assert_eq!(cleared("[t]\n", &["t"]), "[t]\n");
    // A table only dotted keys or the headers within it write is written
    // again empty, under a header of its own.
    assert_eq!(cleared("a.b = 1\nc = 2\n", &["a"]), "c = 2\n\n[a]\n");
    assert_eq!(cleared("[a.b]\nx = 1\n", &["a"]), "[a]\n");
    assert_eq!(
        cleared("t = { a.b = 1, c = 2 }\n", &["t", "a"]),
        "t = { c = 2, a = {} }\n"
    );
}

#[test]
fn a_table_cleared_is_filled_again_in_its_place() {
    let mut file = read("[package] # ours\nname = \"a\"\nversion = \"1\"\n\n[deps]\nx = 1\n");
    file.clear(&["package"]).unwrap();
    file.insert(&["package"], "name", &text("b")).unwrap();
    file.insert(&["package"], "meta", &table(&[("k", int(1))]))
        .unwrap();
    assert_eq!(
        file.text(),
        "[package] # ours\nname = \"b\"\n\n[package.meta]\nk = 1\n\n[deps]\nx = 1\n"
    );
}

#[test]
fn only_a_table_is_cleared() {
    assert_eq!(
        refusal("a = 1\n", |file| file.clear(&["a"])),
        ("mismatch", Some(0), steps(&["a"]))
    );
    assert_eq!(
        refusal("[[p]]\n", |file| file.clear(&["p"])),
        ("mismatch", Some(2), steps(&["p"]))
    );
    assert_eq!(
        refusal("a = 1\n", |file| file.clear(&["b"])),
        ("no_path", Some(0), steps(&["b"]))
    );
}

#[test]
fn a_table_that_holds_a_key_twice_is_refused() {
    let twice = table(&[("a", int(1)), ("a", int(2))]);
    let deep = table(&[(
        "s",
        Value::List(vec![table(&[]), table(&[("k", int(1)), ("k", int(1))])]),
    )]);
    assert_eq!(
        refusal("x = 1\n", |file| file.put(&["t"], &twice)),
        ("duplicate_key", Some(0), steps(&["t", "a"]))
    );
    assert_eq!(
        refusal("x = 1\n[t]\n", |file| file.set(&["t"], &deep)),
        ("duplicate_key", Some(7), steps(&["t", "s", "1", "k"]))
    );
    assert_eq!(
        refusal("x = 1\n", |file| file.set(&["x"], &twice)),
        ("duplicate_key", Some(0), steps(&["x", "a"]))
    );
    assert_eq!(
        refusal("[t]\n", |file| file.insert(&["t"], "u", &twice)),
        ("duplicate_key", Some(1), steps(&["t", "u", "a"]))
    );
    assert_eq!(
        refusal("[t]\nk = 1\n", |file| file.insert_at(
            &["t"],
            0,
            "u",
            &twice
        )),
        ("duplicate_key", Some(1), steps(&["t", "u", "a"]))
    );
    assert_eq!(
        refusal("[[p]]\n", |file| file.push(&["p"], &twice)),
        ("duplicate_key", Some(2), steps(&["p", "1", "a"]))
    );
    // A key a table has is refused while it is filled, the file as it was.
    assert_eq!(
        refusal("[t]\nk = 1\n", |file| file.insert(&["t"], "k", &twice)),
        ("key_exists", Some(4), steps(&["t", "k"]))
    );
}

#[test]
fn a_consumer_s_edits_keep_every_other_byte() {
    let settings = "# The app's settings.\ntitle = \"app\"  # shown\n\n\
        [server]\n  host = \"0.0.0.0\"\n  limits.body = 10   # KiB\n\n\
        [[route]]\npath = \"/\"\n\n[[route]]\npath = \"/api\"\nauth = { user = \"u\" }\n";
    let mut file = read(settings);
    file.set(&["server", "host"], &text("127.0.0.1")).unwrap();
    file.put(&["server", "limits", "header"], &int(8)).unwrap();
    file.remove(&["title"]).unwrap();
    file.put(&["route", "1", "auth", "pass"], &text("p"))
        .unwrap();
    file.push(&["route"], &table(&[("path", text("/health"))]))
        .unwrap();
    file.set(&["route", "0"], &table(&[("path", text("/home"))]))
        .unwrap();
    assert_eq!(
        file.text(),
        "# The app's settings.\n\n\
        [server]\n  host = \"127.0.0.1\"\n  limits.body = 10   # KiB\n  limits.header = 8\n\n\
        [[route]]\npath = \"/home\"\n\n[[route]]\npath = \"/api\"\n\
        auth = { user = \"u\", pass = \"p\" }\n\n[[route]]\npath = \"/health\"\n"
    );
}

/// Every table `text` has, by its key path: each table the value at the
/// empty path holds, at any depth.
fn tables_of(file: &Toml) -> Vec<Vec<String>> {
    let mut found = vec![Vec::new()];
    let mut at = 0;
    while let Some(path) = found.get(at).cloned() {
        at = at.saturating_add(1);
        match file.get(&path) {
            Some(Value::Table(entries)) => {
                for (key, _) in entries {
                    let mut deeper = path.clone();
                    deeper.push(key);
                    found.push(deeper);
                }
            }
            Some(Value::List(items)) => {
                for index in 0..items.len() {
                    let mut deeper = path.clone();
                    deeper.push(index.to_string());
                    found.push(deeper);
                }
            }
            _ => {}
        }
    }
    found.retain(|path| matches!(file.get(path), Some(Value::Table(_))));
    found
}

#[test]
fn every_table_of_a_file_is_set_and_cleared_as_a_reader_reads_it() {
    let value = table(&[
        ("k", int(1)),
        ("s", table(&[("j", int(2))])),
        ("l", Value::List(vec![table(&[("i", int(3))])])),
    ]);
    for text in [
        "a = 1\n[t]\nx.y = 2\ninline = { k = { j = 1 } }\n[t.u]\nv = 3\n",
        "[[p]]\nn = 1\n[p.q]\nm = 2\n[[p]]\n[[p.r]]\nz = 1\n",
        "[a.b.c]\nd = 1\n[a]\ne = 2\nf = [{ g = 1 }, { h = [] }]\n",
        "t = { a.b = 1, c = { d = 2 } }\n[s]\nu.v.w = 1\n",
    ] {
        let file = read(text);
        for path in tables_of(&file) {
            let path: Vec<&str> = path.iter().map(String::as_str).collect();
            if !path.is_empty() {
                put(text, &path, &value);
            }
            cleared(text, &path);
        }
    }
}
