use ::toml::Table;
use ::toml::Value as Read;

use super::*;
use crate::toml::{DEPTH, Reason};

fn read(text: &str) -> Toml {
    Toml::read(text, Limits::new()).unwrap_or_else(|error| panic!("{text:?}: {error:?}"))
}

/// What a TOML reader reads of `text`.
fn oracle(text: &str) -> Table {
    text.parse::<Table>()
        .unwrap_or_else(|error| panic!("{text:?} does not read: {error}"))
}

/// `value` as a TOML reader holds it.
fn held(value: &Value) -> Read {
    match value {
        Value::Text(text) => Read::String(text.clone()),
        Value::Integer(number) => Read::Integer(*number),
        Value::Bool(flag) => Read::Boolean(*flag),
        Value::List(items) => Read::Array(items.iter().map(held).collect()),
    }
}

/// `table` with the value at `path` made `value`, tables added on the way,
/// or taken out where `value` is none.
fn changed(table: &mut Table, path: &[&str], value: Option<Read>) {
    let mut whole = Read::Table(std::mem::take(table));
    changed_in(&mut whole, path, value);
    if let Read::Table(changed) = whole {
        *table = changed;
    }
}

/// `held` with the value at `path` within it made `value`, or taken out.
fn changed_in(held: &mut Read, path: &[&str], value: Option<Read>) {
    let Some((step, rest)) = path.split_first() else {
        return;
    };
    match held {
        Read::Table(table) if rest.is_empty() => {
            match value {
                Some(value) => table.insert((*step).to_owned(), value),
                None => table.remove(*step),
            };
        }
        Read::Table(table) => {
            let next = table
                .entry((*step).to_owned())
                .or_insert_with(|| Read::Table(Table::new()));
            changed_in(next, rest, value);
        }
        Read::Array(items) => {
            let index: usize = step.parse().expect("an index");
            match (rest.is_empty(), value) {
                (true, Some(value)) => items[index] = value,
                (true, None) => {
                    items.remove(index);
                }
                (false, value) => changed_in(&mut items[index], rest, value),
            }
        }
        other => panic!("{other:?} holds no {step}"),
    }
}

/// Puts `value` at `path` of `text` and answers the text it becomes,
/// which a TOML reader reads as `text` with that value set and nothing
/// else changed. Where `text` has a value at `path`, setting it there
/// makes the same text, and otherwise is refused.
#[track_caller]
fn put(text: &str, path: &[&str], value: &Value) -> String {
    let mut file = read(text);
    file.put(path, value)
        .unwrap_or_else(|error| panic!("{text:?} {path:?}: {error:?}"));
    let written = file.text().to_owned();
    assert_eq!(file.original(), text);
    let mut set = read(text);
    match set.set(path, value) {
        Ok(()) => assert_eq!(set.text(), written, "{text:?} {path:?}"),
        Err(error) => {
            assert_eq!(error.kind(), "no_path", "{text:?} {path:?}");
            assert_eq!(set.text(), text);
        }
    }
    assert_eq!(file.get(path).as_ref(), Some(value), "{written:?}");
    let mut expected = oracle(text);
    changed(&mut expected, path, Some(held(value)));
    assert_eq!(oracle(&written), expected, "{written:?}");
    written
}

fn text(said: &str) -> Value {
    Value::Text(said.to_owned())
}

#[test]
fn a_file_reads_as_the_text_it_is_and_each_value_as_it_says() {
    let text = "\u{feff}# settings\nname = \"a\\tb\" # note\nlit = 'C:\\p'\n\
        ml = \"\"\"\nab\\\n   cd\\\\\n\"\"\"\nmll = '''\r\nraw\\n'''\nn = 0x1F\nb = false\n\
        f = 1.5\nd = 1979-05-27 07:32:00Z\nlist = [1, [true], \"x\",]\nmixed = [1, 2.5]\n\
        [t]\ninline = { a = -1, b.c = 'x' }\n[[aot]]\nk = 1_000\n[[aot]]\nk = 2\n";
    let file = read(text);
    assert_eq!(file.text(), text);
    let get = |path: &[&str]| file.get(path);
    assert_eq!(get(&["name"]), Some(text_of("a\tb")));
    assert_eq!(get(&["lit"]), Some(text_of("C:\\p")));
    assert_eq!(get(&["ml"]), Some(text_of("abcd\\\n")));
    assert_eq!(get(&["mll"]), Some(text_of("raw\\n")));
    assert_eq!(get(&["n"]), Some(Value::Integer(31)));
    assert_eq!(get(&["b"]), Some(Value::Bool(false)));
    assert_eq!(get(&["f"]), None);
    assert_eq!(get(&["d"]), None);
    assert_eq!(
        get(&["list"]),
        Some(Value::List(vec![
            Value::Integer(1),
            Value::List(vec![Value::Bool(true)]),
            text_of("x"),
        ]))
    );
    assert_eq!(get(&["list", "1", "0"]), Some(Value::Bool(true)));
    assert_eq!(get(&["mixed"]), None);
    assert_eq!(get(&["mixed", "0"]), Some(Value::Integer(1)));
    assert_eq!(get(&["t", "inline", "a"]), Some(Value::Integer(-1)));
    assert_eq!(get(&["t", "inline", "b", "c"]), Some(text_of("x")));
    assert_eq!(get(&["aot", "1", "k"]), Some(Value::Integer(2)));
    assert_eq!(get(&["aot", "0", "k"]), Some(Value::Integer(1000)));
    // A table, and what names nothing, hold no value.
    for nothing in [
        &["t"][..],
        &["t", "inline"],
        &["aot"],
        &["aot", "0"],
        &["aot", "2", "k"],
        &["aot", "01", "k"],
        &["aot", "x"],
        &["name", "a"],
        &["list", "3"],
        &["missing"],
        &[],
        &[""],
    ] {
        assert_eq!(get(nothing), None, "{nothing:?}");
    }
    let settings: Vec<String> = file
        .settings()
        .map(|(path, value)| format!("{}={}", path.join("."), value.is_some()))
        .collect();
    assert_eq!(
        settings,
        [
            "name=true",
            "lit=true",
            "ml=true",
            "mll=true",
            "n=true",
            "b=true",
            "f=false",
            "d=false",
            "list=true",
            "mixed=false",
            "t.inline.a=true",
            "t.inline.b.c=true",
            "aot.0.k=true",
            "aot.1.k=true",
        ]
    );
}

fn text_of(said: &str) -> Value {
    text(said)
}

#[test]
fn a_value_is_written_over_in_place() {
    assert_eq!(
        put("a = 1 # one\nb = 2\n", &["a"], &Value::Integer(5)),
        "a = 1 # one\nb = 2\n".replace("a = 1", "a = 5")
    );
    assert_eq!(
        put(
            "[t]\n  key   =   \"old\"  # why\n",
            &["t", "key"],
            &text("new")
        ),
        "[t]\n  key   =   \"new\"  # why\n"
    );
    // Any value is written over, a table in braces and an array among
    // them, in one line.
    assert_eq!(
        put(
            "a = [\n  1,\n  2,\n] # list\nb = { c = 1 }\n",
            &["a"],
            &text("x")
        ),
        "a = \"x\" # list\nb = { c = 1 }\n"
    );
    assert_eq!(
        put(
            "b = { c = 1 }\n",
            &["b"],
            &Value::List(vec![Value::Bool(true)])
        ),
        "b = [true]\n"
    );
    // An item of an array, and a value of an array of tables.
    assert_eq!(
        put("a = [1, 2, 3]\n", &["a", "1"], &text("two")),
        "a = [1, \"two\", 3]\n"
    );
    assert_eq!(
        put(
            "[[p]]\nn = 1\n[[p]]\nn = 2\n",
            &["p", "1", "n"],
            &Value::Integer(9)
        ),
        "[[p]]\nn = 1\n[[p]]\nn = 9\n"
    );
    // A text over one of several lines is written in one.
    assert_eq!(
        put("a = \"\"\"\nx\ny\"\"\"\n", &["a"], &text("z")),
        "a = \"z\"\n"
    );
}

#[test]
fn a_text_over_single_quotes_keeps_them_where_they_hold_it() {
    assert_eq!(
        put("path = 'C:\\old'\n", &["path"], &text("D:\\new")),
        "path = 'D:\\new'\n"
    );
    assert_eq!(
        put("path = 'C:\\old'\n", &["path"], &text("it's")),
        "path = \"it's\"\n"
    );
    // One of several lines is no literal of one line.
    assert_eq!(
        put("path = '''old'''\n", &["path"], &text("new")),
        "path = \"new\"\n"
    );
}

#[test]
fn a_value_that_says_what_the_new_one_says_is_left_as_it_is() {
    for (text, path, value) in [
        ("n = 0x10\n", &["n"][..], Value::Integer(16)),
        ("n = +1_000 # sic\n", &["n"], Value::Integer(1000)),
        ("s = 'x'\n", &["s"], text("x")),
        ("s = \"\"\"\nx\"\"\"\n", &["s"], text("x")),
        (
            "l = [ 1 ,2 ]\n",
            &["l"],
            Value::List(vec![Value::Integer(1), Value::Integer(2)]),
        ),
        ("b = true\n", &["b"], Value::Bool(true)),
    ] {
        let mut file = read(text);
        file.set(path, &value).unwrap();
        assert_eq!(file.text(), text);
    }
}

#[test]
fn a_key_is_added_after_the_last_line_of_its_table() {
    // The file's own table: after its last key, before the first header.
    assert_eq!(
        put("a = 1\n# about t\n[t]\nx = 1\n", &["b"], &Value::Integer(2)),
        "a = 1\nb = 2\n# about t\n[t]\nx = 1\n"
    );
    // A file's own table with no key: at the start of the file.
    assert_eq!(
        put("# head\n[t]\n", &["b"], &Value::Integer(2)),
        "b = 2\n# head\n[t]\n"
    );
    assert_eq!(put("", &["b"], &Value::Integer(2)), "b = 2\n");
    assert_eq!(
        put("\u{feff}[t]\n", &["b"], &Value::Integer(2)),
        "\u{feff}b = 2\n[t]\n"
    );
    // A header's table: after its last key, with that key's indentation,
    // before the comments and the blank lines that lead the next header.
    assert_eq!(
        put(
            "[t]\n  x = [\n    1,\n  ]\n\n# u\n[u]\n",
            &["t", "y"],
            &Value::Integer(2)
        ),
        "[t]\n  x = [\n    1,\n  ]\n  y = 2\n\n# u\n[u]\n"
    );
    // A header with no key: straight after it.
    assert_eq!(
        put("[t]\n\n[u]\n", &["t", "y"], &Value::Integer(2)),
        "[t]\ny = 2\n\n[u]\n"
    );
    // A last line with no line end is given one, the file's first line's.
    assert_eq!(
        put("[t]\r\nx = 1", &["t", "y"], &Value::Integer(2)),
        "[t]\r\nx = 1\r\ny = 2\r\n"
    );
    assert_eq!(put("[t]", &["t", "y"], &Value::Integer(2)), "[t]\ny = 2\n");
    // An item of an array of tables, which is a table of its own.
    assert_eq!(
        put(
            "[[p]]\nn = 1\n[[p]]\nn = 2\n",
            &["p", "0", "m"],
            &Value::Integer(3)
        ),
        "[[p]]\nn = 1\nm = 3\n[[p]]\nn = 2\n"
    );
    // A key that needs quotes is quoted.
    assert_eq!(
        put("[t]\n", &["t", "a.b c"], &Value::Integer(1)),
        "[t]\n\"a.b c\" = 1\n"
    );
}

#[test]
fn a_key_within_a_dotted_table_is_a_dotted_line_after_its_last() {
    assert_eq!(
        put(
            "[t]\na.b = 1\n  a.c.d = 2\ne = 3\n",
            &["t", "a", "x"],
            &Value::Integer(4)
        ),
        "[t]\na.b = 1\n  a.c.d = 2\n  a.x = 4\ne = 3\n"
    );
    assert_eq!(
        put("a.b = 1\n", &["a", "c", "d"], &Value::Integer(4)),
        "a.b = 1\na.c.d = 4\n"
    );
    // A table a header opens within a dotted one is a header's.
    assert_eq!(
        put(
            "[f]\na.b = 1\n[f.a.t]\nx = 1\n",
            &["f", "a", "c"],
            &Value::Integer(2)
        ),
        "[f]\na.b = 1\na.c = 2\n[f.a.t]\nx = 1\n"
    );
}

#[test]
fn a_key_within_an_inline_table_is_an_entry_after_its_last() {
    assert_eq!(
        put("t = { a = 1 } # c\n", &["t", "b"], &Value::Integer(2)),
        "t = { a = 1, b = 2 } # c\n"
    );
    assert_eq!(
        put("t = {}\n", &["t", "b", "c"], &Value::Integer(2)),
        "t = { b.c = 2 }\n"
    );
    assert_eq!(
        put("t = {   }\n", &["t", "b"], &Value::Integer(2)),
        "t = { b = 2 }\n"
    );
    // Within a dotted table of it, and within an item of an array.
    assert_eq!(
        put(
            "t = { a.b = 1, c = 2 }\n",
            &["t", "a", "d"],
            &Value::Integer(3)
        ),
        "t = { a.b = 1, c = 2, a.d = 3 }\n"
    );
    assert_eq!(
        put("p = [{ x = 1 }, { x = 2 }]\n", &["p", "1", "y"], &text("z")),
        "p = [{ x = 1 }, { x = 2, y = \"z\" }]\n"
    );
}

#[test]
fn a_table_that_is_missing_is_a_header_of_its_own() {
    // Within the file's own table: at the end of the file, after a blank
    // line.
    assert_eq!(
        put(
            "a = 1\n[t]\nx = 1\n# end\n",
            &["x", "y", "z"],
            &Value::Integer(1)
        ),
        "a = 1\n[t]\nx = 1\n# end\n\n[x.y]\nz = 1\n"
    );
    assert_eq!(
        put("a = 1", &["x", "y"], &Value::Integer(1)),
        "a = 1\n\n[x]\ny = 1\n"
    );
    assert_eq!(
        put("a = 1\n\n", &["x", "y"], &Value::Integer(1)),
        "a = 1\n\n[x]\ny = 1\n"
    );
    assert_eq!(put("", &["x", "y"], &Value::Integer(1)), "[x]\ny = 1\n");
    // Within a header's table: after the run of its sections and those
    // of the tables within it.
    assert_eq!(
        put(
            "[a]\nx = 1\n[a.b]\ny = 2\n\n[c]\nz = 3\n",
            &["a", "d", "e"],
            &Value::Integer(4)
        ),
        "[a]\nx = 1\n[a.b]\ny = 2\n\n[a.d]\ne = 4\n\n[c]\nz = 3\n"
    );
    // Within an item of an array of tables: within the same item.
    assert_eq!(
        put(
            "[[p]]\nn = 1\n[p.s]\nq = 1\n\n[[p]]\nn = 2\n",
            &["p", "0", "t", "u"],
            &Value::Integer(5)
        ),
        "[[p]]\nn = 1\n[p.s]\nq = 1\n\n[p.t]\nu = 5\n\n[[p]]\nn = 2\n"
    );
    // A table only named on the way to a header's is given its own.
    assert_eq!(
        put("[a.b]\nx = 1\n\n[c]\n", &["a", "y"], &Value::Integer(2)),
        "[a.b]\nx = 1\n\n[a]\ny = 2\n\n[c]\n"
    );
    assert_eq!(
        put("[a.b.c]\n", &["a", "d", "e"], &text("f")),
        "[a.b.c]\n\n[a.d]\ne = \"f\"\n"
    );
    // A header that needs quotes is quoted.
    assert_eq!(
        put("", &["a b", "c.d", "e"], &Value::Bool(true)),
        "[\"a b\".\"c.d\"]\ne = true\n"
    );
}

/// An edit of a file, made or refused.
type Edit<'a> = &'a dyn Fn(&mut Toml) -> Result<(), Error>;

/// What each edit of `text` at `path` is refused for: its kind, its byte
/// and its path, the same for every edit, the file left as it was.
#[track_caller]
fn refused(text: &str, path: &[&str]) -> (&'static str, Option<usize>, Vec<String>) {
    let one = Value::Integer(1);
    let mut said = Vec::new();
    let edits: [Edit<'_>; 4] = [
        &|file| file.set(path, &one),
        &|file| file.put(path, &one),
        &|file| file.remove(path),
        &|file| file.rename(path, "renamed"),
    ];
    for edit in edits {
        let mut file = read(text);
        let error = edit(&mut file).unwrap_err();
        assert_eq!(file.text(), text);
        said.push((
            error.kind(),
            error.at(),
            error.path().map(<[String]>::to_vec).unwrap_or_default(),
        ));
    }
    said.dedup();
    assert_eq!(said.len(), 1, "{text:?} {path:?}: {said:?}");
    said.remove(0)
}

/// The steps of `path`, as an error holds them.
fn steps(path: &[&str]) -> Vec<String> {
    path.iter().copied().map(String::from).collect()
}

#[test]
fn a_path_that_names_no_value_is_refused_where_it_stops() {
    // The file's own table is no value of a key.
    assert_eq!(refused("", &[]), ("no_path", Some(0), steps(&[])));
    assert_eq!(
        refused("\u{feff}a = 1\n", &[]),
        ("no_path", Some(3), steps(&[]))
    );
    // Past the items of an array, or of an array of tables.
    assert_eq!(
        refused("a = [1]\n", &["a", "1"]),
        ("no_path", Some(0), steps(&["a", "1"]))
    );
    assert_eq!(
        refused("[[p]]\n", &["p", "1", "x"]),
        ("no_path", Some(2), steps(&["p", "1", "x"]))
    );
    // Into a value that is no table, or a key into an array.
    assert_eq!(
        refused("x = 1\na = 1\n", &["a", "b"]),
        ("mismatch", Some(6), steps(&["a", "b"]))
    );
    assert_eq!(
        refused("a = [1]\n", &["a", "b"]),
        ("mismatch", Some(0), steps(&["a", "b"]))
    );
    assert_eq!(
        refused("a = [1]\n", &["a", "01"]),
        ("mismatch", Some(0), steps(&["a", "01"]))
    );
}

#[test]
fn a_value_is_set_only_where_the_file_has_one() {
    let missing = |text: &str, path: &[&str]| {
        let mut file = read(text);
        let error = file.set(path, &Value::Integer(1)).unwrap_err();
        assert_eq!(file.text(), text);
        (
            error.kind(),
            error.at(),
            error.path().map(<[String]>::to_vec).unwrap_or_default(),
        )
    };
    assert_eq!(
        missing("a = 1\n", &["b"]),
        ("no_path", Some(0), steps(&["b"]))
    );
    assert_eq!(
        missing("\n[t]\n", &["t", "x", "y"]),
        ("no_path", Some(2), steps(&["t", "x", "y"]))
    );
    assert_eq!(
        missing("t = {}\n", &["t", "x"]),
        ("no_path", Some(0), steps(&["t", "x"]))
    );
}

#[test]
fn an_item_of_an_array_of_tables_is_set_to_no_value() {
    let mut file = read("[[p]]\n");
    for error in [
        file.set(&["p", "0"], &Value::Integer(1)).unwrap_err(),
        file.put(&["p", "0"], &Value::Integer(1)).unwrap_err(),
    ] {
        assert_eq!(
            (
                error.kind(),
                error.at(),
                error.path().map(<[String]>::to_vec).unwrap_or_default()
            ),
            ("mismatch", Some(2), steps(&["p", "0"]))
        );
    }
    assert_eq!(file.text(), "[[p]]\n");
}

#[test]
fn a_table_set_to_a_value_is_taken_out_and_its_key_added() {
    assert_eq!(put("[t]\nx = 1\n", &["t"], &Value::Integer(1)), "t = 1\n");
    assert_eq!(
        put(
            "a = 0\n\n[t]\nx = 1\n[t.u]\n[v]\n",
            &["t"],
            &Value::Integer(1)
        ),
        "a = 0\nt = 1\n\n[v]\n"
    );
    assert_eq!(
        put("a.b = 1\nc = 2\n", &["a"], &text("x")),
        "c = 2\na = \"x\"\n"
    );
    assert_eq!(put("[a.b]\n", &["a"], &Value::Bool(true)), "a = true\n");
    assert_eq!(
        put("[[p]]\nn = 1\n[[p]]\n", &["p"], &Value::List(vec![])),
        "p = []\n"
    );
    assert_eq!(
        put("[s]\n[s.t]\nx = 1\n", &["s", "t"], &Value::Integer(2)),
        "[s]\nt = 2\n"
    );
    // An inline table is a value, and is written over in place.
    assert_eq!(
        put("t = { a = 1 } # c\n", &["t"], &Value::Integer(2)),
        "t = 2 # c\n"
    );
}

#[test]
fn a_key_is_inserted_into_a_table_that_lacks_it() {
    let inserted = |text: &str, path: &[&str], key: &str| {
        let mut file = read(text);
        file.insert(path, key, &Value::Integer(1))
            .unwrap_or_else(|error| panic!("{text:?} {path:?}: {error:?}"));
        let mut asked = path.to_vec();
        asked.push(key);
        assert_eq!(file.text(), put(text, &asked, &Value::Integer(1)));
        file.text().to_owned()
    };
    assert_eq!(inserted("a = 0\n", &[], "b"), "a = 0\nb = 1\n");
    assert_eq!(inserted("[t]\n", &["t"], "x y"), "[t]\n\"x y\" = 1\n");
    assert_eq!(inserted("t = {}\n", &["t"], "a"), "t = { a = 1 }\n");
    assert_eq!(
        inserted("[[p]]\n[[p]]\n", &["p", "1"], "a"),
        "[[p]]\n[[p]]\na = 1\n"
    );
    assert_eq!(inserted("[a.b]\n", &["a"], "c"), "[a.b]\n\n[a]\nc = 1\n");
    let refused = |text: &str, path: &[&str], key: &str| {
        let mut file = read(text);
        let error = file.insert(path, key, &Value::Integer(1)).unwrap_err();
        assert_eq!(file.text(), text);
        (
            error.kind(),
            error.at(),
            error.path().map(<[String]>::to_vec).unwrap_or_default(),
        )
    };
    assert_eq!(
        refused("a = 0\n[t]\nx = 1\n", &["t"], "x"),
        ("key_exists", Some(10), steps(&["t", "x"]))
    );
    assert_eq!(
        refused("a = 0\n[t.x]\n", &[], "t"),
        ("key_exists", Some(7), steps(&["t"]))
    );
    assert_eq!(
        refused("a = 0\n", &["a"], "x"),
        ("mismatch", Some(0), steps(&["a", "x"]))
    );
    assert_eq!(
        refused("[[p]]\n", &["p"], "x"),
        ("mismatch", Some(2), steps(&["p", "x"]))
    );
    assert_eq!(
        refused("a = 0\n", &["b"], "x"),
        ("no_path", Some(0), steps(&["b"]))
    );
}

/// Inserts `key = 1` at `index` of the table at `path` of `text`, and
/// answers the text it becomes, which a TOML reader reads as `text` with
/// that key added and nothing else changed.
#[track_caller]
fn inserted_at(text: &str, path: &[&str], index: usize, key: &str) -> String {
    let mut file = read(text);
    file.insert_at(path, index, key, &Value::Integer(1))
        .unwrap_or_else(|error| panic!("{text:?} {path:?} {index}: {error:?}"));
    let written = file.text().to_owned();
    let mut asked = path.to_vec();
    asked.push(key);
    let mut expected = oracle(text);
    changed(&mut expected, &asked, Some(Read::Integer(1)));
    assert_eq!(oracle(&written), expected, "{written:?}");
    written
}

#[test]
fn a_key_is_inserted_at_its_place_among_the_members() {
    assert_eq!(
        inserted_at("a = 1\nb = 2\n", &[], 0, "k"),
        "k = 1\na = 1\nb = 2\n"
    );
    assert_eq!(
        inserted_at("a = 1\n  b = 2\n", &[], 1, "k"),
        "a = 1\n  k = 1\n  b = 2\n"
    );
    assert_eq!(
        inserted_at("a = 1\nb = 2\n", &[], 2, "k"),
        "a = 1\nb = 2\nk = 1\n"
    );
    assert_eq!(
        inserted_at("\u{feff}a = 1\n", &[], 0, "k"),
        "\u{feff}k = 1\na = 1\n"
    );
    // Before a member a dotted key or a header names.
    assert_eq!(
        inserted_at("[t]\nx = 1\ny.z = 2\n", &["t"], 1, "k"),
        "[t]\nx = 1\nk = 1\ny.z = 2\n"
    );
    assert_eq!(
        inserted_at("a = 1\n[t]\nx = 1\n", &[], 1, "k"),
        "a = 1\nk = 1\n[t]\nx = 1\n"
    );
    assert_eq!(
        inserted_at("[t]\nx = 1\n[t.u]\n", &["t"], 1, "k"),
        "[t]\nx = 1\nk = 1\n[t.u]\n"
    );
    // Within a dotted table, an inline table, and a dotted table in one.
    assert_eq!(
        inserted_at("a.b = 1\na.c = 2\n", &["a"], 1, "k"),
        "a.b = 1\na.k = 1\na.c = 2\n"
    );
    assert_eq!(
        inserted_at("t = { a = 1, b.c = 2 }\n", &["t"], 1, "k"),
        "t = { a = 1, k = 1, b.c = 2 }\n"
    );
    assert_eq!(
        inserted_at("t = { a.b = 1, a.c = 2 }\n", &["t", "a"], 0, "k"),
        "t = { a.k = 1, a.b = 1, a.c = 2 }\n"
    );
    // A table only named on the way is given a header before the member.
    assert_eq!(
        inserted_at("[t.u]\nx = 1\n[t.v]\n", &["t"], 1, "k"),
        "[t.u]\nx = 1\n[t]\nk = 1\n\n[t.v]\n"
    );
    assert_eq!(
        inserted_at("[t.u]\nx = 1\n", &["t"], 1, "k"),
        "[t.u]\nx = 1\n\n[t]\nk = 1\n"
    );
    // An item of an array of tables.
    assert_eq!(
        inserted_at("[[p]]\nn = 1\n[p.s]\n", &["p", "0"], 1, "k"),
        "[[p]]\nn = 1\nk = 1\n[p.s]\n"
    );
}

#[test]
fn a_key_toml_has_no_place_for_at_its_index_is_refused() {
    let refused = |text: &str, path: &[&str], index: usize, key: &str| {
        let mut file = read(text);
        let error = file
            .insert_at(path, index, key, &Value::Integer(1))
            .unwrap_err();
        assert_eq!(file.text(), text);
        (
            error.kind(),
            error.at(),
            error.path().map(<[String]>::to_vec).unwrap_or_default(),
        )
    };
    // A header that names a member comes before the table's own lines.
    assert_eq!(
        refused("[t.u]\n[t]\nx = 1\n", &["t"], 0, "k"),
        ("mismatch", Some(3), steps(&["t", "k"]))
    );
    // After the last member, which a header names after the table's lines.
    assert_eq!(
        refused("[t]\nx = 1\n[t.u]\n", &["t"], 2, "k"),
        ("mismatch", Some(13), steps(&["t", "k"]))
    );
    assert_eq!(
        refused("a = 1\n", &[], 2, "k"),
        ("no_path", Some(0), steps(&["k"]))
    );
    assert_eq!(
        refused("a = 1\n", &[], 0, "a"),
        ("key_exists", Some(0), steps(&["a"]))
    );
    assert_eq!(
        refused("a = 1\n", &["a"], 0, "k"),
        ("mismatch", Some(0), steps(&["a", "k"]))
    );
}

/// Inserts a key at every index of the table at `steps` of `text`, up to
/// one past its last member: each is read by a TOML reader as that key
/// added and nothing else, or refused with the file as it was. Answers how
/// many were made.
fn inserted_at_every_index(text: &str, steps: &[&str]) -> usize {
    let mut made: usize = 0;
    for index in 0..=4 {
        let mut file = read(text);
        match file.insert_at(steps, index, "inserted", &Value::Integer(1)) {
            Ok(()) => {
                let mut asked = steps.to_vec();
                asked.push("inserted");
                let mut expected = oracle(text);
                changed(&mut expected, &asked, Some(Read::Integer(1)));
                assert_eq!(oracle(file.text()), expected, "{text:?} {steps:?} {index}");
                made = made.saturating_add(1);
            }
            Err(error) => {
                assert!(
                    matches!(error.kind(), "mismatch" | "no_path"),
                    "{text:?} {steps:?} {index}: {error:?}"
                );
                assert_eq!(file.text(), text);
            }
        }
    }
    made
}

/// Renames what `path` of `text` names to `key` and answers the text it
/// becomes, which a TOML reader reads as `text` with the value under its
/// new key and nothing else changed.
#[track_caller]
fn renamed(text: &str, path: &[&str], key: &str) -> String {
    let mut file = read(text);
    let mut expected = oracle(text);
    let mut whole = Read::Table(expected.clone());
    let mut moved = &whole;
    for step in path {
        moved = match moved {
            Read::Table(table) => &table[*step],
            Read::Array(items) => &items[step.parse::<usize>().unwrap()],
            other => panic!("{other:?}"),
        };
    }
    let moved = moved.clone();
    let (last, parent) = path.split_last().unwrap();
    changed(&mut expected, path, None);
    let mut to = parent.to_vec();
    to.push(key);
    changed(&mut expected, &to, Some(moved));
    whole = Read::Table(expected);
    file.rename(path, key)
        .unwrap_or_else(|error| panic!("{text:?} {path:?}: {error:?}"));
    let written = file.text().to_owned();
    assert_eq!(Read::Table(oracle(&written)), whole, "{written:?} {last}");
    written
}

#[test]
fn a_key_is_renamed_wherever_the_file_writes_it() {
    assert_eq!(renamed("a = 1 # one\n", &["a"], "b"), "b = 1 # one\n");
    assert_eq!(renamed("a = 1\n", &["a"], "b c"), "\"b c\" = 1\n");
    assert_eq!(
        renamed("[t]\nx = 1\n[t.u]\n[v.t]\n", &["t"], "s"),
        "[s]\nx = 1\n[s.u]\n[v.t]\n"
    );
    assert_eq!(
        renamed("a.b = 1\nc = 2\na.\"d\" = 3\n[x]\n", &["a"], "e"),
        "e.b = 1\nc = 2\ne.\"d\" = 3\n[x]\n"
    );
    assert_eq!(
        renamed("[[p]]\nn = 1\n[p.s]\n[[p]]\n", &["p"], "q"),
        "[[q]]\nn = 1\n[q.s]\n[[q]]\n"
    );
    assert_eq!(
        renamed("[[p]]\n[p.s]\nx = 1\n", &["p", "0", "s"], "t"),
        "[[p]]\n[p.t]\nx = 1\n"
    );
    assert_eq!(
        renamed("t = { a.b = 1, c = 2 }\n", &["t", "a"], "'x'"),
        "t = { \"'x'\".b = 1, c = 2 }\n"
    );
    // The same key is left as it is written.
    let mut file = read("'a' = 1\n");
    file.rename(&["a"], "a").unwrap();
    assert_eq!(file.text(), "'a' = 1\n");
    let refused = |text: &str, path: &[&str], key: &str| {
        let mut file = read(text);
        let error = file.rename(path, key).unwrap_err();
        assert_eq!(file.text(), text);
        (
            error.kind(),
            error.at(),
            error.path().map(<[String]>::to_vec).unwrap_or_default(),
        )
    };
    assert_eq!(
        refused("a = 1\n[b]\n", &["a"], "b"),
        ("key_exists", Some(7), steps(&["b"]))
    );
    assert_eq!(
        refused("[t]\na = 1\nb = 2\n", &["t", "b"], "a"),
        ("key_exists", Some(4), steps(&["t", "a"]))
    );
    assert_eq!(
        refused("a = [1]\n", &["a", "0"], "b"),
        ("mismatch", Some(5), steps(&["a", "0"]))
    );
    assert_eq!(
        refused("[[p]]\n", &["p", "0"], "b"),
        ("mismatch", Some(2), steps(&["p", "0"]))
    );
}

#[test]
fn the_file_as_it_was_read_is_kept_through_every_edit() {
    let mut file = read("a = 1\n");
    file.put(&["b"], &Value::Integer(2)).unwrap();
    file.rename(&["a"], "c").unwrap();
    assert!(file.remove(&["x"]).is_err());
    assert_eq!(
        (file.original(), file.text()),
        ("a = 1\n", "c = 1\nb = 2\n")
    );
    assert_eq!(file.clone(), file);
}

#[test]
fn a_change_past_the_limits_is_refused_in_the_text_it_would_make() {
    let mut file = Toml::read("a = 1\n", Limits::new().bytes(8)).unwrap();
    let error = file.set(&["a"], &Value::Integer(1234)).unwrap_err();
    assert_eq!((error.kind(), error.at()), ("too_large", Some(8)));
    let error = file.put(&["b"], &Value::Integer(1)).unwrap_err();
    assert_eq!(error.kind(), "too_large");
    assert_eq!(file.text(), "a = 1\n");
    let mut file = Toml::read("a = 1\n", Limits::new().lines(1)).unwrap();
    let error = file.put(&["b"], &Value::Integer(1)).unwrap_err();
    assert_eq!((error.kind(), error.line()), ("too_many_lines", Some(2)));
    let error = Toml::read("a = 1\nb = 2\n", Limits::new().lines(1)).unwrap_err();
    assert_eq!(error.kind(), "too_many_lines");
}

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

#[test]
fn the_empty_key_is_a_key_like_any_other() {
    let mut file = read("\"\" = 1\n[t]\n");
    assert_eq!(file.get(&[""]), Some(Value::Integer(1)));
    file.insert(&["t"], "", &Value::Bool(true)).unwrap();
    let error = file.put(&["", ""], &Value::Integer(2)).unwrap_err();
    assert_eq!((error.kind(), error.at()), ("mismatch", Some(0)));
    file.put(&["u", "", "v"], &Value::Integer(3)).unwrap();
    assert_eq!(
        file.text(),
        "\"\" = 1\n[t]\n\"\" = true\n\n[u.\"\"]\nv = 3\n"
    );
    assert_eq!(file.remove(&[""]), Ok(()));
    assert_eq!(file.text(), "[t]\n\"\" = true\n\n[u.\"\"]\nv = 3\n");
}

#[test]
fn a_file_a_toml_reader_refuses_is_refused_where_it_stops() {
    let refused = [
        // How a line is written.
        ("a\n", Reason::Refused, 1, Some("a")),
        ("a = \n", Reason::Refused, 4, Some("a")),
        ("= 1\n", Reason::Refused, 0, None),
        ("a = 1 b = 2\n", Reason::Refused, 6, Some("a")),
        ("a = 1\rb = 2\n", Reason::Refused, 5, Some("a")),
        ("a = hello\n", Reason::Refused, 4, Some("a")),
        ("a = \"open\n", Reason::Refused, 9, Some("a")),
        ("a = 'open\n", Reason::Refused, 9, Some("a")),
        ("a = \"\"\"open\n", Reason::Refused, 12, Some("a")),
        ("a = '''open", Reason::Refused, 11, Some("a")),
        ("a = \"\\q\"\n", Reason::Refused, 5, Some("a")),
        ("a = \"\\uD800\"\n", Reason::Refused, 5, Some("a")),
        ("a = \"\\x4\"\n", Reason::Refused, 5, Some("a")),
        ("a = \"\"\"\\ x\"\"\"\n", Reason::Refused, 7, Some("a")),
        ("a = \"\u{1}\"\n", Reason::Refused, 5, Some("a")),
        ("a = 1 # \u{7f}\n", Reason::Refused, 8, Some("a")),
        ("a = [1 2]\n", Reason::Refused, 7, Some("a.0")),
        ("a = [1,,2]\n", Reason::Refused, 7, Some("a")),
        ("a = { b = 1 c = 2 }\n", Reason::Refused, 12, Some("a.b")),
        ("a = { b }\n", Reason::Refused, 8, Some("a")),
        ("a = [\n", Reason::Refused, 6, Some("a")),
        ("[a\n", Reason::Refused, 2, Some("a")),
        ("[[a]\n", Reason::Refused, 4, Some("a.0")),
        ("[]\n", Reason::Refused, 1, None),
        ("[a] b\n", Reason::Refused, 4, Some("a")),
        ("a. = 1\n", Reason::Refused, 3, Some("a")),
        ("\"a\nb\" = 1\n", Reason::Refused, 2, Some("a")),
        // A key or a table defined twice.
        ("a = 1\na = 2\n", Reason::DuplicateKey, 6, Some("a")),
        ("[a]\n[a]\n", Reason::DuplicateKey, 5, Some("a")),
        ("a = 1\n[a]\n", Reason::DuplicateKey, 7, Some("a")),
        ("a = 1\n[a.b]\n", Reason::DuplicateKey, 7, Some("a")),
        ("a = {}\n[a.b]\n", Reason::DuplicateKey, 8, Some("a")),
        ("a = {}\na.b = 1\n", Reason::DuplicateKey, 7, Some("a")),
        ("a = []\n[[a]]\n", Reason::DuplicateKey, 9, Some("a.0")),
        ("[a]\n[[a]]\n", Reason::DuplicateKey, 6, Some("a.0")),
        ("[[a]]\n[a]\n", Reason::DuplicateKey, 7, Some("a.0")),
        ("[a.b]\n[[a]]\n", Reason::DuplicateKey, 8, Some("a.0")),
        ("a.b = 1\n[a]\n", Reason::DuplicateKey, 9, Some("a")),
        (
            "[f]\na.b = 1\n[f.a]\n",
            Reason::DuplicateKey,
            15,
            Some("f.a"),
        ),
        (
            "[a.b]\n[a]\nb.c = 1\n",
            Reason::DuplicateKey,
            10,
            Some("a.b"),
        ),
        (
            "[a.b.c]\nz = 9\n[a]\nb.c.t = 1\n",
            Reason::DuplicateKey,
            20,
            Some("a.b.c"),
        ),
        (
            "[a.b.c]\n[a]\nb.d = 1\n[a.b]\n",
            Reason::DuplicateKey,
            23,
            Some("a.b"),
        ),
        (
            "a = { b = 1, b = 2 }\n",
            Reason::DuplicateKey,
            13,
            Some("a.b"),
        ),
        (
            "a.b = 1\na.b.c = 2\n",
            Reason::DuplicateKey,
            10,
            Some("a.b"),
        ),
    ];
    for (text, reason, at, path) in refused {
        let error = Toml::read(text, Limits::new()).unwrap_err();
        assert_eq!(error.reason(), Kind::Toml(reason), "{text:?}");
        assert_eq!(error.at(), Some(at), "{text:?}");
        assert_eq!(
            error.path().map(|steps| steps.join(".")).as_deref(),
            path,
            "{text:?}"
        );
        assert_eq!(error.fix(), Some(reason.fix()), "{text:?}");
        // A TOML reader refuses it too.
        assert!(text.parse::<Table>().is_err(), "{text:?}");
    }
}

#[test]
fn arrays_and_inline_tables_are_read_as_deep_as_the_bound_and_no_deeper() {
    let nested = |depth: usize| format!("a = {}1{}\n", "[".repeat(depth), "]".repeat(depth));
    let deepest = nested(DEPTH);
    let file = read(&deepest);
    let mut value = file.get(&["a"]);
    for _ in 0..DEPTH {
        let Some(Value::List(mut items)) = value else {
            panic!("a list");
        };
        value = items.pop();
    }
    assert_eq!(value, Some(Value::Integer(1)));
    let error = Toml::read(&nested(DEPTH + 1), Limits::new()).unwrap_err();
    assert_eq!(
        (error.reason(), error.at()),
        (Kind::Toml(Reason::Refused), Some(4 + DEPTH))
    );
    let tables = format!(
        "a = {}{}\n",
        "{ b = ".repeat(DEPTH + 1),
        "}".repeat(DEPTH + 1)
    );
    let error = Toml::read(&tables, Limits::new()).unwrap_err();
    assert_eq!(error.reason(), Kind::Toml(Reason::Refused));
}

#[test]
fn what_a_toml_reader_reads_this_reads_too() {
    let texts = [
        "a = 1\r\n[b]\r\nc = 'd'\r\n",
        "\"quoted key\" = 1\n'literal' = 2\n\"\" = 3\na.\"b.c\" . d = 4\n",
        "s = \"\\b\\t\\n\\f\\r\\\"\\\\\\e\\x41\\u00E9\\U0001F600\"\n",
        "m = \"\"\"\n  a \\\n  b\"\"\"\"\"\nl = '''x''''' \n",
        "a = [ # comment\n  1,\n  [2, 3], # more\n  { b = 4 },\n]\n",
        "t = { a = 1, b = { c = [1] }, }\n",
        "t = {\n  a = 1, # one\n  b = 2\n}\n",
        "d1 = 1979-05-27T07:32:00Z\nd2 = 1979-05-27 07:32:00\nd3 = 07:32:00\nd4 = 1979-05-27\n",
        "f = [inf, -inf, +nan, 1e3, -0.5, 1_000.0]\n",
        "[a.b.c]\n[a]\nx = 1\n[a.b]\ny = 2\n",
        "[[a]]\n[[a.b]]\n[a.b.c]\nd = 1\n[[a]]\n",
        "[f]\na.b = 1\n[f.a.c]\nd = 2\n",
        "# only\n\n\t# comments\n",
        "",
        "a = 'tab\there'\n# tab\there\n",
    ];
    for text in texts {
        let file = read(text);
        let held = oracle(text);
        for (path, value) in file.settings() {
            let mut at = Some(&Read::Table(held.clone()));
            for step in &path {
                at = at.and_then(|value| match value {
                    Read::Table(table) => table.get(step),
                    Read::Array(items) => step
                        .parse::<usize>()
                        .ok()
                        .and_then(|index| items.get(index)),
                    _ => None,
                });
            }
            let at = at.unwrap_or_else(|| panic!("{text:?}: {path:?}"));
            if let Some(value) = value {
                assert_eq!(at, &self::held(&value), "{text:?}: {path:?}");
            }
        }
    }
}

#[test]
fn debug_counts_the_settings_and_says_none_of_them() {
    let file = read("token = \"hunter2\"\n[t]\nx = 1\n");
    let debug = format!("{file:?}");
    assert_eq!(debug, "Toml { settings: 2, .. }");
    assert_eq!(file.clone(), file);
    assert_ne!(file, read("token = \"hunter3\"\n[t]\nx = 1\n"));
    assert_ne!(
        file,
        Toml::read("token = \"hunter2\"\n[t]\nx = 1\n", Limits::new().lines(9)).unwrap()
    );
}

/// `expected` with each table or array of tables on the way to `path`
/// that the taking out left empty, and that `written` no longer holds,
/// taken out too: a table that only a dotted key, or a header of a table
/// within it, makes is gone with the last line that makes it, and an array
/// of tables with its last item.
fn emptied(expected: &mut Table, written: &Table, path: &[&str]) {
    for depth in (1..path.len()).rev() {
        let within = path.get(..depth).unwrap_or_default();
        let empty = |table: &Table| {
            let mut at = Some(Read::Table(table.clone()));
            for step in within {
                at = at.and_then(|held| match held {
                    Read::Table(table) => table.get(*step).cloned(),
                    Read::Array(items) => step
                        .parse::<usize>()
                        .ok()
                        .and_then(|index| items.get(index).cloned()),
                    _ => None,
                });
            }
            at.map(|held| match held {
                Read::Table(table) => table.is_empty(),
                Read::Array(items) => items.is_empty(),
                _ => false,
            })
        };
        if empty(expected) == Some(true) && empty(written).is_none() {
            changed(expected, within, None);
        }
    }
}

/// Every key path `held` holds, tables and arrays among them, each item of
/// an array by its index.
fn every_path(held: &Read, path: &mut Vec<String>, out: &mut Vec<Vec<String>>) {
    match held {
        Read::Table(table) => {
            for (key, value) in table {
                path.push(key.clone());
                out.push(path.clone());
                every_path(value, path, out);
                path.pop();
            }
        }
        Read::Array(items) => {
            for (index, item) in items.iter().enumerate() {
                path.push(index.to_string());
                out.push(path.clone());
                every_path(item, path, out);
                path.pop();
            }
        }
        _ => {}
    }
}

#[test]
fn every_edit_of_every_path_is_read_by_a_toml_reader_as_that_edit_alone() {
    let texts = [
        "",
        "a = 1",
        "\u{feff}# head\r\na = 'x' # a\r\n\r\n[t]\r\n  b.c = [1, 2]\r\n",
        "[a.b.c]\nx = 1\n[a]\nb.d = 1\n[a.e]\n",
        "[[p]]\nn = 1\n[p.s]\nq = { r = [ { s = 1 } ] }\n\n[[p]]\nn = 2\n[[p.i]]\nm = 0x10\n",
        "t = { a.b = 1, c = [ 'x', \"\"\"y\"\"\" ], }\nu = [\n  1, # one\n  [2, 3],\n]\n",
        "[f]\napple.color = \"red\"\napple.taste.sweet = true\n[f.apple.texture]\nsmooth = true\n\n[g]\n",
        "[x.y.z]\n[x]\n[x.y]\nk = 1\n",
    ];
    let mut edits = (0, 0, 0, 0);
    let values = [
        Value::Text("it's \"new\"\n".to_owned()),
        Value::Integer(-7),
        Value::List(vec![Value::Bool(false), Value::List(Vec::new())]),
    ];
    for text in texts {
        let mut paths = Vec::new();
        every_path(&Read::Table(oracle(text)), &mut Vec::new(), &mut paths);
        let mut asked: Vec<Vec<String>> = paths.clone();
        for path in &paths {
            for more in ["added", "0"] {
                let mut deeper = path.clone();
                deeper.push(more.to_owned());
                asked.push(deeper.clone());
                deeper.push("deeper".to_owned());
                asked.push(deeper);
            }
        }
        asked.push(vec!["new".to_owned()]);
        asked.push(vec!["new".to_owned(), "table".to_owned(), "key".to_owned()]);
        for path in &asked {
            let steps: Vec<&str> = path.iter().map(String::as_str).collect();
            for value in &values {
                let mut file = read(text);
                if file.put(&steps, value).is_err() {
                    assert_eq!(file.text(), text);
                    continue;
                }
                let written = file.text().to_owned();
                let mut expected = oracle(text);
                changed(&mut expected, &steps, Some(held(value)));
                assert_eq!(oracle(&written), expected, "{text:?} {steps:?}\n{written}");
                assert_eq!(file.get(&steps).as_ref(), Some(value), "{written:?}");
                edits.0 += 1;
            }
        }
        edits.3 += inserted_at_every_index(text, &[]);
        for path in &paths {
            let steps: Vec<&str> = path.iter().map(String::as_str).collect();
            let mut file = read(text);
            assert_eq!(file.remove(&steps), Ok(()), "{text:?} {steps:?}");
            let written = file.text().to_owned();
            let mut expected = oracle(text);
            changed(&mut expected, &steps, None);
            emptied(&mut expected, &oracle(&written), &steps);
            assert_eq!(oracle(&written), expected, "{text:?} {steps:?}\n{written}");
            edits.1 += 1;
            edits.3 += inserted_at_every_index(text, &steps);
            if steps
                .last()
                .is_some_and(|step| step.parse::<usize>().is_err())
            {
                for key in ["renamed", "a b"] {
                    renamed(text, &steps, key);
                    edits.2 += 1;
                }
            }
        }
    }
    assert_eq!(
        edits,
        (474, 49, 74, 53),
        "every put, every taking out, every renaming and every insertion at an index the \
         corpus holds"
    );
}
