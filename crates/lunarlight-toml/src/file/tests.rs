use ::toml::Table;
use ::toml::Value as Read;

use super::*;

mod forms;
mod look;
mod reader;
mod removal;
mod splice;
mod tables;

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
        Value::Table(entries) | Value::Inline(entries) => Read::Table(
            entries
                .iter()
                .map(|(key, value)| (key.clone(), held(value)))
                .collect(),
        ),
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
    // A table is its keys, and an array of tables a list of its tables.
    let inline = Value::Table(vec![
        ("a".to_owned(), Value::Integer(-1)),
        (
            "b".to_owned(),
            Value::Table(vec![("c".to_owned(), text_of("x"))]),
        ),
    ]);
    assert_eq!(
        get(&["t"]),
        Some(Value::Table(vec![("inline".to_owned(), inline.clone())]))
    );
    assert_eq!(get(&["t", "inline"]), Some(inline));
    let item = |k| Value::Table(vec![("k".to_owned(), Value::Integer(k))]);
    assert_eq!(get(&["aot"]), Some(Value::List(vec![item(1000), item(2)])));
    assert_eq!(get(&["aot", "0"]), Some(item(1000)));
    // The file's own table holds a float, and what names nothing holds no
    // value.
    for nothing in [
        &["aot", "2", "k"][..],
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

/// `inner` within `levels` lists, each its one item.
fn listed(levels: usize, inner: Value) -> Value {
    (0..levels).fold(inner, |inner, _| Value::List(vec![inner]))
}

/// `inner` within `levels` tables, each its one key `k`.
fn tabled(levels: usize, inner: Value) -> Value {
    (0..levels).fold(inner, |inner, _| {
        Value::Table(vec![("k".to_owned(), inner)])
    })
}

/// Takes `value` apart a level at a time, so that a test's value deeper
/// than its stack goes without recursion.
fn dismantle(mut value: Value) {
    while let Value::List(mut items) = value {
        value = items.pop().unwrap_or(Value::Bool(false));
    }
}

#[test]
fn a_value_far_past_the_depth_is_refused_before_anything_is_written() {
    let start = "x = 1\nl = [1]\n";
    let mut file = read(start);
    let value = listed(100_000, text("v"));
    let refusals = [
        file.set(&["x"], &value).unwrap_err(),
        file.put(&["a"], &value).unwrap_err(),
        file.insert(none(), "a", &value).unwrap_err(),
        file.insert_at(none(), 0, "a", &value).unwrap_err(),
        file.push(&["a"], &value).unwrap_err(),
        file.push(&["l"], &value).unwrap_err(),
    ];
    dismantle(value);
    let seen: Vec<_> = refusals
        .iter()
        .map(|error| {
            (
                error.reason(),
                error.at(),
                error.path().map(|path| path.join(".")),
            )
        })
        .collect();
    let refused = |path: &str| {
        (
            Kind::TooDeep {
                limit: crate::MOST_DEPTH,
            },
            None::<usize>,
            Some(path.to_owned()),
        )
    };
    let expected = ["x", "a", "a", "a", "a", "l.1"].map(refused);
    assert_eq!(seen, expected);
    assert_eq!(file.text(), start);
}

#[test]
fn a_value_as_deep_as_the_bound_is_written_and_one_deeper_is_refused() {
    let start = "x = 1\n";
    let refused = |value: &Value| {
        let error = read(start).put(&["a"], value).unwrap_err();
        (error.reason(), error.at(), error.fix())
    };
    let deep = (
        Kind::TooDeep {
            limit: crate::MOST_DEPTH,
        },
        None,
        None,
    );
    // Lists are written in brackets, which a TOML reader reads as deep as
    // the bound and no deeper.
    let lists = listed(crate::MOST_DEPTH, text("v"));
    let mut file = read(start);
    file.put(&["a"], &lists).unwrap();
    assert_eq!(file.get(&["a"]), Some(lists.clone()));
    assert_eq!(refused(&listed(1, lists.clone())), deep);
    // Tables are written as sections, which a reader reads however deep,
    // but are refused past the bound all the same: no table nested past it
    // is read back.
    let tables = tabled(crate::MOST_DEPTH, text("v"));
    let mut file = read(start);
    file.put(&["a"], &tables).unwrap();
    assert_eq!(file.get(&["a"]), Some(tables.clone()));
    assert_eq!(refused(&tabled(1, tables)), deep);
    // A table written in braces is as deep as any other.
    let inline = Value::Inline(vec![("k".to_owned(), lists.clone())]);
    assert_eq!(refused(&inline), deep);
    // A list pushed where the file has none is one deeper than its item.
    let error = read(start).push(&["a"], &lists).unwrap_err();
    assert_eq!(
        (error.reason(), error.path()),
        (deep.0, Some(&["a".to_owned()][..]))
    );
    // The file's own table names no setting.
    let error = read(start).put(none(), &listed(1, lists)).unwrap_err();
    assert_eq!((error.reason(), error.path()), (deep.0, None));
}

#[test]
fn tables_written_under_a_long_header_stop_at_the_bytes() {
    // The file's header is half its bytes long, and each table written
    // within it names that header again: what is written stops once it
    // passes the bytes, and is refused for them.
    let long = "a".repeat(500_000);
    let start = format!("[{long}]\nx = 1\n");
    let table = |name: usize| {
        let inner = Value::Table(vec![("v".to_owned(), Value::Bool(true))]);
        (format!("c{name}"), inner)
    };
    let value = Value::Table((0..60).map(table).collect());
    let error = read(&start).put(&[long.as_str(), "b"], &value).unwrap_err();
    let limit = Limits::new().most_bytes();
    assert_eq!(
        (error.reason(), error.at()),
        (Kind::TooLarge { limit }, Some(limit))
    );
}

fn none() -> &'static [&'static str] {
    &[]
}
