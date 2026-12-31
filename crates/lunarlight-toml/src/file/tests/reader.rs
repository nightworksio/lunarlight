//! The file held to a TOML reader: what it refuses is refused here too,
//! what it reads is read the same, and every edit of every path of a corpus
//! reads as that edit alone.

use super::renamed::renamed;
use super::*;
use crate::{MOST_DEPTH, Reason};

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
        assert_eq!(error.reason(), Kind::Refused(reason), "{text:?}");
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
    let deepest = nested(MOST_DEPTH);
    let file = read(&deepest);
    let mut value = file.get(&["a"]);
    for _ in 0..MOST_DEPTH {
        let Some(Value::List(mut items)) = value else {
            panic!("a list");
        };
        value = items.pop();
    }
    assert_eq!(value, Some(Value::Integer(1)));
    let deep = Kind::TooDeep { limit: MOST_DEPTH };
    let error = Toml::read(&nested(MOST_DEPTH + 1), Limits::new()).unwrap_err();
    assert_eq!(
        (error.reason(), error.at(), error.fix()),
        (deep, Some(4 + MOST_DEPTH), None)
    );
    assert_eq!(
        error.to_string(),
        "line 1, column 85: lists and tables are nested deeper than 80"
    );
    let tables = format!(
        "a = {}{}\n",
        "{ b = ".repeat(MOST_DEPTH + 1),
        "}".repeat(MOST_DEPTH + 1)
    );
    let error = Toml::read(&tables, Limits::new()).unwrap_err();
    assert_eq!(
        (error.reason(), error.at()),
        (deep, Some(4 + 6 * MOST_DEPTH))
    );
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
