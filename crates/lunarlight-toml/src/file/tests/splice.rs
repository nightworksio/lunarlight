//! A section of another file, or an item of its array of tables, spliced
//! in with its own bytes.

use super::*;

/// What a TOML reader reads at `path` of `table`.
fn reached(table: &Table, path: &[&str]) -> Read {
    let mut held = Read::Table(table.clone());
    for step in path {
        held = match held {
            Read::Table(mut table) => table.remove(*step).expect("a key"),
            Read::Array(mut items) => items.remove(step.parse().expect("an index")),
            other => panic!("{other:?} holds no {step}"),
        };
    }
    held
}

/// `text` with the table at `from_path` of `from` spliced in at `path`,
/// which a TOML reader reads as `text` with that table there, or pushed
/// onto the array of tables there, and nothing else changed.
#[track_caller]
fn spliced(text: &str, path: &[&str], from: &str, from_path: &[&str]) -> String {
    let mut file = read(text);
    file.splice(path, &read(from), from_path)
        .unwrap_or_else(|error| panic!("{text:?} {path:?}: {error:?}"));
    let written = file.text().to_owned();
    let taken = reached(&oracle(from), from_path);
    let (target, source) = (read(text), read(from));
    let found = target.document.walk(path).found();
    let onto =
        found.is_some_and(|node| matches!(target.document.nodes[node].shape, Shape::Tables(_)));
    let item = source
        .document
        .walk(from_path)
        .found()
        .and_then(|node| source.document.table(node))
        .is_some_and(|table| table.how == How::Item);
    let mut expected = oracle(text);
    let value = if onto {
        let Read::Array(mut items) = reached(&expected, path) else {
            panic!("{text:?} has an array of tables at {path:?}");
        };
        items.push(taken);
        Read::Array(items)
    } else if found.is_none() && item {
        Read::Array(vec![taken])
    } else {
        taken
    };
    changed(&mut expected, path, Some(value));
    assert_eq!(oracle(&written), expected, "{written:?}");
    written
}

const PRESETS: &str = "# presets\n[preset.dark] # the dark one\n# colours\n\
    bg = \"#000\"   # black\nfg = 1\n\n[preset.dark.extra]\nk = true\n\n[other]\nz = 0\n";

const ITEMS: &str = "[[presets]]\nname = \"a\"\n[[presets]] # second\n\
    name = \"b\" # bee\n[presets.opts]\nx = 1\n";

#[test]
fn a_table_is_spliced_in_with_its_own_bytes() {
    assert_eq!(
        spliced("title = \"x\"\n", &["theme"], PRESETS, &["preset", "dark"]),
        "title = \"x\"\n\n[theme] # the dark one\n# colours\nbg = \"#000\"   # black\n\
         fg = 1\n\n[theme.extra]\nk = true\n"
    );
    // Within a header's table, after its sections.
    assert_eq!(
        spliced(
            "[tool]\nx = 1\n[other]\n",
            &["tool", "app"],
            PRESETS,
            &["preset", "dark"]
        ),
        "[tool]\nx = 1\n\n[tool.app] # the dark one\n# colours\nbg = \"#000\"   # black\n\
         fg = 1\n\n[tool.app.extra]\nk = true\n[other]\n"
    );
    // Quoted keys and spaced headers are written again with the path.
    assert_eq!(
        spliced(
            "",
            &["a b"],
            "[ \"pre set\" . dark ] # c\nk = 1\n[\"pre set\".dark.sub]\nj = 2\n",
            &["pre set", "dark"]
        ),
        "[\"a b\"] # c\nk = 1\n[\"a b\".sub]\nj = 2\n"
    );
    // An indented header, and one spaced within its brackets, keep their
    // spaces where the path is written.
    assert_eq!(
        spliced("", &["t"], " [ s ]\nk = 1\n [  s.x ]\nj = 2\n", &["s"]),
        " [t]\nk = 1\n [  t.x ]\nj = 2\n"
    );
    assert_eq!(
        spliced("", &["t"], "\t[\ts ]\nk = 1\n\t[\ts.x ]\nj = 2\n", &["s"]),
        "\t[t]\nk = 1\n\t[\tt.x ]\nj = 2\n"
    );
    // Where the file lacks the table, within an item or a table only
    // named on the way, as within any table a header opens.
    assert_eq!(
        spliced("[[p]]\nn = 1\n", &["p", "0", "new"], "[t]\nk = 1\n", &["t"]),
        "[[p]]\nn = 1\n\n[p.new]\nk = 1\n"
    );
    assert_eq!(
        spliced("[a.b]\nk = 1\n", &["a", "c"], "[t]\nk = 1\n", &["t"]),
        "[a.b]\nk = 1\n\n[a.c]\nk = 1\n"
    );
    // A last line with no line end is given the file's.
    assert_eq!(
        spliced("a = 1\n", &["t"], "[t]\r\nk = 1", &["t"]),
        "a = 1\n\n[t]\r\nk = 1\n"
    );
    // Its tables' sections where the file writes them: before its own
    // header, and in a run of their own.
    assert_eq!(
        spliced("", &["t"], "[s.x]\nk = 1\n[s]\nj = 2\n", &["s"]),
        "[t.x]\nk = 1\n[t]\nj = 2\n"
    );
    assert_eq!(
        spliced("", &["t"], "[s]\na = 1\n[o]\nb = 2\n[s.x]\nc = 3\n", &["s"]),
        "[t]\na = 1\n[t.x]\nc = 3\n"
    );
}

#[test]
fn a_table_spliced_over_one_replaces_it_in_place() {
    assert_eq!(
        spliced(
            "a = 1\n\n[theme] # mine\nbg = \"#fff\"\n[theme.extra]\nz = 1\n\n[after]\nq = 1\n",
            &["theme"],
            PRESETS,
            &["preset", "dark"]
        ),
        "a = 1\n\n[theme] # the dark one\n# colours\nbg = \"#000\"   # black\nfg = 1\n\n\
         [theme.extra]\nk = true\n\n[after]\nq = 1\n"
    );
    // A table only named on the way to another's header.
    assert_eq!(
        spliced("[x.y]\nk = 1\n[z]\n", &["x"], "[t]\nj = 2\n", &["t"]),
        "[x]\nj = 2\n[z]\n"
    );
    // A table in two runs of sections, with another's between them, which
    // stays.
    assert_eq!(
        spliced(
            "[t]\na = 1\n[o]\nb = 2\n[t.x]\nc = 3\n",
            &["t"],
            "[s]\nj = 2\n",
            &["s"]
        ),
        "[t]\nj = 2\n[o]\nb = 2\n"
    );
    // An item of an array of tables, which stays one.
    assert_eq!(
        spliced(
            "[[p]]\nn = 1\n[[p]]\nn = 2\n",
            &["p", "0"],
            ITEMS,
            &["presets", "1"]
        ),
        "[[p]] # second\nname = \"b\" # bee\n[p.opts]\nx = 1\n[[p]]\nn = 2\n"
    );
    assert_eq!(
        spliced("[[p]]\nn = 1\n", &["p", "0"], "[t] # c\nk = 1\n", &["t"]),
        "[[p]] # c\nk = 1\n"
    );
    // An item over a table is a table.
    assert_eq!(
        spliced("[theme]\nk = 0\n", &["theme"], ITEMS, &["presets", "0"]),
        "[theme]\nname = \"a\"\n"
    );
}

#[test]
fn an_item_is_spliced_onto_an_array_of_tables() {
    assert_eq!(
        spliced(
            "[[presets]]\nname = \"mine\"\n",
            &["presets"],
            ITEMS,
            &["presets", "1"]
        ),
        "[[presets]]\nname = \"mine\"\n\n[[presets]] # second\nname = \"b\" # bee\n\
         [presets.opts]\nx = 1\n"
    );
    assert_eq!(
        spliced("[[p]]\n", &["p"], PRESETS, &["preset", "dark"]),
        "[[p]]\n\n[[p]] # the dark one\n# colours\nbg = \"#000\"   # black\nfg = 1\n\n\
         [p.extra]\nk = true\n"
    );
    // An item's own section comes first, before those of its tables.
    assert_eq!(
        spliced("[[p]]\n", &["p"], "[s.x]\nk = 1\n# s\n[s]\nj = 2\n", &["s"]),
        "[[p]]\n\n[[p]]\nj = 2\n[p.x]\nk = 1\n# s\n"
    );
    assert_eq!(
        spliced("[[p]]\n", &["p"], "[s.x]\nk = 1\n[o]\n[s]\nj = 2\n", &["s"]),
        "[[p]]\n\n[[p]]\nj = 2\n[p.x]\nk = 1\n"
    );
    // Where the file has none, an item makes an array of tables.
    assert_eq!(
        spliced("a = 1\n", &["tools"], ITEMS, &["presets", "0"]),
        "a = 1\n\n[[tools]]\nname = \"a\"\n"
    );
}

#[test]
fn what_is_no_section_is_not_spliced() {
    let refused = |text: &str, path: &[&str], from: &str, from_path: &[&str]| {
        let mut file = read(text);
        let error = file.splice(path, &read(from), from_path).unwrap_err();
        assert_eq!(file.text(), text);
        (
            error.kind(),
            error.at(),
            error.path().map(<[String]>::to_vec).unwrap_or_default(),
        )
    };
    // About the file spliced from, by kinds of its own.
    assert_eq!(
        refused("", &["t"], "x = 1\n", &["x"]),
        ("source_mismatch", Some(0), steps(&["x"]))
    );
    assert_eq!(
        refused("", &["t"], "x = 1\n", &["x", "y"]),
        ("source_mismatch", Some(0), steps(&["x", "y"]))
    );
    assert_eq!(
        refused("", &["t"], "[a.b]\n", &["a"]),
        ("source_mismatch", Some(1), steps(&["a"]))
    );
    assert_eq!(
        refused("", &["t"], "t = { k = 1 }\n", &["t"]),
        ("source_mismatch", Some(0), steps(&["t"]))
    );
    assert_eq!(
        refused("", &["t"], "[[p]]\n", &["p"]),
        ("source_mismatch", Some(2), steps(&["p"]))
    );
    assert_eq!(
        refused("", &["t"], "[t]\n", &["u"]),
        ("no_source", Some(0), steps(&["u"]))
    );
    // About this file.
    assert_eq!(
        refused("a = 1\n", &[], "[t]\n", &["t"]),
        ("no_path", Some(0), steps(&[]))
    );
    assert_eq!(
        refused("t = { k = 1 }\n", &["t", "u"], "[t]\n", &["t"]),
        ("mismatch", Some(0), steps(&["t", "u"]))
    );
    assert_eq!(
        refused("t = { k = 1 }\n", &["t", "k"], "[t]\n", &["t"]),
        ("mismatch", Some(6), steps(&["t", "k"]))
    );
    assert_eq!(
        refused("[s]\nt.k = 1\n", &["s", "t", "u"], "[t]\n", &["t"]),
        ("mismatch", Some(4), steps(&["s", "t", "u"]))
    );
    assert_eq!(
        refused("a = [1]\n", &["a", "0"], "[t]\n", &["t"]),
        ("mismatch", Some(5), steps(&["a", "0"]))
    );
    assert_eq!(
        refused("x = 1\n", &["x", "y"], "[t]\n", &["t"]),
        ("mismatch", Some(0), steps(&["x", "y"]))
    );
    // Over a value that is neither a table a header opens nor an array of
    // tables, which stays: an array of inline tables among them.
    assert_eq!(
        refused(
            "routes = [{ id = \"a\" }]\n",
            &["routes"],
            "[[r]]\nid = \"b\"\n",
            &["r", "0"]
        ),
        ("mismatch", Some(0), steps(&["routes"]))
    );
    assert_eq!(
        refused("a = 0\ntheme = 1\n", &["theme"], "[t]\nk = 1\n", &["t"]),
        ("mismatch", Some(6), steps(&["theme"]))
    );
    assert_eq!(
        refused("t = { k = 1 }\n", &["t"], "[t]\n", &["t"]),
        ("mismatch", Some(0), steps(&["t"]))
    );
    assert_eq!(
        refused("[s]\nt.k = 1\n", &["s", "t"], "[t]\n", &["t"]),
        ("mismatch", Some(4), steps(&["s", "t"]))
    );
    assert_eq!(
        refused("a = []\n", &["a"], "[[p]]\n", &["p", "0"]),
        ("mismatch", Some(0), steps(&["a"]))
    );
}

#[test]
fn a_splice_past_the_limits_is_refused() {
    let mut file = Toml::read("a = 1\n", Limits::new().lines(3)).unwrap();
    let error = file
        .splice(&["t"], &read(PRESETS), &["preset", "dark"])
        .unwrap_err();
    assert_eq!(error.kind(), "too_many_lines");
    assert_eq!(file.text(), "a = 1\n");
}

/// The key path of every table of `file` a header opens and every item of
/// an array of tables.
fn sections_of(file: &Toml) -> Vec<Vec<String>> {
    (0..file.document.nodes.len())
        .filter(|&node| {
            file.document
                .table(node)
                .is_some_and(|table| matches!(table.how, How::Header | How::Item))
        })
        .map(|node| file.document.path_of(node))
        .collect()
}

#[test]
fn every_section_of_a_file_is_spliced_as_a_reader_reads_it() {
    let files = [
        PRESETS,
        ITEMS,
        "a = 1\n[t] # t\nx.y = 2\n\n[t.u]\nv = 3\n[[t.w]]\nq = 1\n[[t.w]]\n",
        "[[p]]\nn = 1\n[p.q]\nm = 2\n[[p]]\n[[p.r]]\nz = 1\n[s]\n",
        "[a.b.c]\nd = 1\n[a]\ne = 2\n[x]\n[a.f]\n",
    ];
    for from in files {
        for from_path in sections_of(&read(from)) {
            let from_path: Vec<&str> = from_path.iter().map(String::as_str).collect();
            for text in files {
                let mut paths = sections_of(&read(text));
                paths.push(vec!["new".to_owned(), "one".to_owned()]);
                for path in paths {
                    let path: Vec<&str> = path.iter().map(String::as_str).collect();
                    spliced(text, &path, from, &from_path);
                }
            }
        }
    }
}
