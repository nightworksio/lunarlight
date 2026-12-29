use super::walk::{index, merged};
use super::*;
use crate::value::Value;

/// The value at `path` of `text`, which reads.
fn value(text: &str, path: &[&str]) -> Option<Value> {
    let document = read(text).unwrap_or_else(|refusal| panic!("{text:?}: {refusal:?}"));
    match document.walk(path) {
        Walk::Found(node) => document.value_of(text, node),
        _ => None,
    }
}

fn text(said: &str) -> Value {
    Value::Text(said.to_owned())
}

/// Where and why `text` is refused.
fn refusal(text: &str) -> (Kind, usize) {
    let refusal = read(text).err().unwrap_or_else(|| panic!("{text:?} reads"));
    (refusal.kind, refusal.at)
}

#[test]
fn the_tables_a_toml_reader_takes_and_refuses_are_this_readers_too() {
    let texts = [
        // A dotted key defines a table only named on the way to a header's,
        // and no header defines it after; a header may still open a table
        // within it.
        ("[a.b.c]\n[a]\nb.d = 1\n", true),
        ("[a.b.c]\n[a]\nb.d = 1\n[a.b]\n", false),
        ("[a.b.c]\n[a]\nb.d = 1\n[a.b.e]\n", true),
        ("[a.b.c]\n[a]\nb.d = 1\n[[a.b.f]]\n", true),
        ("[a.b.c]\n[a]\nb.d = 1\nb.c.x = 1\n", false),
        ("[a.b.c]\n[x]\n[a]\nb.d = 1\n", true),
        ("[[a.b.c]]\n[a]\nb.d = 1\n", true),
        ("[a.b.c]\n[a]\nb = {}\n", false),
        ("[a.b.c]\nz = 9\n[a]\nb.c.t = 1\n", false),
        // A table a header defines takes no dotted key from elsewhere.
        ("[a.b]\n[a]\nb.c = 1\n", false),
        ("[[a.b]]\n[a]\nb.c = 1\n", false),
        // A dotted key's table takes a header of a table within it, and no
        // header of its own.
        ("a.b.c = 1\n[a.b.d]\n", true),
        ("a.b.c = 1\n[a.b]\n", false),
        ("a.b.c = 1\n[a]\n", false),
        ("[a]\nb.c = 1\n[a.b]\n", false),
        ("[a]\nb.c = 1\n[a.b.d]\n", true),
        ("[a]\nb.c = 1\n[[a.b]]\n", false),
        // A table is defined once, by a header or by a value.
        ("[a]\n[a.b]\n[a]\n", false),
        ("[a.b]\n[a]\n[a]\n", false),
        ("a = {b = 1}\n[a.c]\n", false),
        ("a.b = 1\na.b.c = 2\n", false),
        ("a = { b = 1, b = 2 }\n", false),
        // TOML 1.1's inline tables over several lines, a comma after the
        // last member, and escapes.
        ("t = {\n a = 1 # one\n}\n", true),
        ("t = { a = 1, }\n", true),
        ("a = [1,]\n", true),
        ("s = \"\\e\\x41\"\n", true),
        // Line ends, a byte order mark only at the start, and a `\r` only
        // before a `\n`.
        ("a = 1\r b = 2\n", false),
        ("a = \"\"\"\\  \r\n x\"\"\"\n", true),
        ("a = 1 #\r\n", true),
        ("a = [\r\n 1, # one\r\n 2\r\n]\r\n", true),
        ("t = {\r\n a = 1\r\n}\r\n", true),
        ("a = [\r 1]\n", false),
        ("a = [1,\r 2]\n", false),
        ("a = \"\"\"x\\\n\r y\"\"\"\n", false),
        ("a = \"\"\"x\\\n\r\n y\"\"\"\n", true),
        ("a = \"\"\"x\\ \r y\"\"\"\n", false),
        ("a = 1 #\r", false),
        ("\u{feff}a = 1\n", true),
        ("a = 1\n\u{feff}b = 1\n", false),
    ];
    for (text, reads) in texts {
        assert_eq!(read(text).is_ok(), reads, "{text:?}");
        assert_eq!(text.parse::<::toml::Table>().is_ok(), reads, "{text:?}");
    }
}

#[test]
fn a_string_of_each_kind_reads_as_it_says() {
    assert_eq!(value("a = \"x\\\"y\"", &["a"]), Some(text("x\"y")));
    assert_eq!(value("a = 'x\\y'", &["a"]), Some(text("x\\y")));
    assert_eq!(value("a = ''", &["a"]), Some(text("")));
    // A string of several lines leaves out a line end straight after its
    // opening quotes, and up to two quotes before its closing three are
    // its own.
    assert_eq!(value("a = \"\"\"\nx\ny\"\"\"", &["a"]), Some(text("x\ny")));
    assert_eq!(value("a = \"\"\"\r\nx\"\"\"", &["a"]), Some(text("x")));
    assert_eq!(value("a = \"\"\"\n\nx\"\"\"", &["a"]), Some(text("\nx")));
    assert_eq!(value("a = \"\"\"x\"\"\"\"\"", &["a"]), Some(text("x\"\"")));
    assert_eq!(value("a = \"\"\"x\"\"\"\"", &["a"]), Some(text("x\"")));
    assert_eq!(value("a = '''\nx'''''", &["a"]), Some(text("x''")));
    assert_eq!(value("a = '''x\"y'''", &["a"]), Some(text("x\"y")));
    assert_eq!(
        value("a = \"\"\"x\"y\"\"z\"\"\"", &["a"]),
        Some(text("x\"y\"\"z"))
    );
    assert_eq!(value("a = '''x'y''z'''", &["a"]), Some(text("x'y''z")));
    // A `\` that ends a line takes the white space and line ends after it;
    // one that is escaped ends no line.
    assert_eq!(
        value("a = \"\"\"x \\  \n\n  \t y\"\"\"", &["a"]),
        Some(text("x y"))
    );
    assert_eq!(value("a = \"\"\"x\\\r\n y\"\"\"", &["a"]), Some(text("xy")));
    assert_eq!(
        value("a = \"\"\"x\\\\\ny\"\"\"", &["a"]),
        Some(text("x\\\ny"))
    );
    assert_eq!(
        value("a = \"\"\"\\tx\\\\\"\"\"", &["a"]),
        Some(text("\tx\\"))
    );
    // Escapes of every kind.
    assert_eq!(
        value(
            "a = \"\\b\\t\\n\\f\\r\\e\\\"\\\\\\x41\\u00e9\\U0001F600\"",
            &["a"]
        ),
        Some(text("\u{8}\t\n\u{c}\r\u{1b}\"\\Aé😀"))
    );
}

#[test]
fn a_string_written_wrong_is_refused_where_it_goes_wrong() {
    for (written, at) in [
        ("a = \"x", 6),
        ("a = \"x\ny\"", 6),
        ("a = \"x\ry\"", 6),
        ("a = \"\\q\"", 5),
        // A `\` ends a line only in a string of several lines.
        ("a = \"x\\\ny\"", 6),
        ("a = \"\\", 5),
        ("a = \"\\x4G\"", 5),
        ("a = \"\\u12\"", 5),
        ("a = \"\\u12", 5),
        ("a = \"\\uDFFF\"", 5),
        ("a = \"\\U00110000\"", 5),
        ("a = \"\\uD800\"", 5),
        ("a = \"\\x+1\"", 5),
        ("a = '\u{0}'", 5),
        ("a = 'x\ny'", 6),
        ("a = 'x", 6),
        ("a = \"\"\"x", 8),
        ("a = \"\"\"x\\ y\"\"\"", 8),
        ("a = \"\"\"x\\", 8),
        ("a = \"\"\"x\u{1}\"\"\"", 8),
        ("a = \"\"\"x\ry\"\"\"", 8),
        ("a = \"\"\"x\"\"\"\"\"\"", 13),
        ("a = '''x", 8),
        ("a = '''x\u{7f}'''", 8),
        ("a = '''x\ry'''", 8),
        ("a = '''x''''''", 13),
        ("\"a\u{1}\" = 1", 2),
        ("'a\nb' = 1", 2),
    ] {
        assert_eq!(
            refusal(written),
            (Kind::Refused(Reason::Refused), at),
            "{written:?}"
        );
    }
}

#[test]
fn a_bare_value_is_a_boolean_or_a_word_a_number_or_a_date_starts_as() {
    for (written, expected) in [
        ("a = true", Some(Value::Bool(true))),
        ("a = false # no", Some(Value::Bool(false))),
        ("a = -0x1", None),
        ("a = 1979-05-27 07:32:00", None),
        ("a = 1979-05-27T07:32:00.5+01:00", None),
        ("a = 07:32:00", None),
        ("a = +inf", None),
        ("a = nan", None),
        ("a = 1_000", Some(Value::Integer(1000))),
    ] {
        assert_eq!(value(written, &["a"]), expected, "{written:?}");
    }
    // The time after a date and a space is the date's, and the date
    // ends where a space follows that is before no digit.
    assert!(read("a = 1979-05-27 07:32:00\n").is_ok());
    for (written, at) in [
        ("a = true1", 4),
        ("a = x", 4),
        ("a = 1979-05-27 x", 15),
        ("a = 1979-05-27  07:32:00", 16),
        ("a = 1 2", 6),
        ("a = 12:00 07:00", 10),
        ("a = ", 4),
        ("a = #", 4),
        ("a = ,", 4),
    ] {
        assert_eq!(
            refusal(written),
            (Kind::Refused(Reason::Refused), at),
            "{written:?}"
        );
    }
}

#[test]
fn a_comment_holds_no_control_character_but_the_tab() {
    assert!(read("# a\tb\r\n#\n#").is_ok());
    for (written, at) in [
        ("# a\rb\n", 3),
        ("# a\r", 3),
        ("# \u{0}", 2),
        ("a = [ # \u{1}\n 1 ]", 8),
        ("a = 1 # \u{7f}", 8),
    ] {
        assert_eq!(
            refusal(written),
            (Kind::Refused(Reason::Refused), at),
            "{written:?}"
        );
    }
}

#[test]
fn a_header_and_a_key_are_written_as_toml_writes_them() {
    let document = read("[ a . \"b.c\" . 'd' ]\n[[ e ]] # x\n\"\" = 1\n").unwrap();
    assert_eq!(
        document
            .sections
            .iter()
            .map(|&section| document.path_of(section).join("/"))
            .collect::<Vec<_>>(),
        ["a/b.c/d", "e/0"]
    );
    assert_eq!(document.walk(&["e", "0", ""]), Walk::Found(6));
    for (written, at) in [
        ("[a", 2),
        ("[a]]", 3),
        ("[[a] ]", 4),
        ("[[a]", 4),
        ("[a.]", 3),
        ("[.a]", 1),
        ("[a b]", 3),
        ("[\"\"\"a\"\"\"]", 3),
        ("[]", 1),
        ("a b = 1", 2),
        ("a.b c = 1", 4),
        ("a", 1),
        ("é = 1", 0),
        ("a = 1 b", 6),
        ("a = {b = 1 c = 2}", 11),
        ("a = {b}", 6),
        ("a = {,}", 5),
        ("a = [,]", 5),
        ("a = [1 2]", 7),
        ("a = [1", 6),
        ("a = {b = 1", 10),
        ("a = [1}", 6),
        ("a = {b = 1]", 10),
    ] {
        assert_eq!(
            refusal(written),
            (Kind::Refused(Reason::Refused), at),
            "{written:?}"
        );
    }
}

#[test]
fn a_document_knows_where_each_part_is() {
    let text = "a = 1\n[t]\n  x.y = [1, 2] # c\nz = { p = 1, q.r = 2 }\n\n[[s]]\n[s.u]\n";
    let document = read(text).unwrap();
    let found = |path: &[&str]| match document.walk(path) {
        Walk::Found(node) => node,
        other => panic!("{path:?}: {other:?}"),
    };
    let t = document.table(found(&["t"])).unwrap();
    assert_eq!((t.how, t.header, t.last), (How::Header, Some(6), 52));
    let x = document.table(found(&["t", "x"])).unwrap();
    assert_eq!((x.how, x.last, x.owner), (How::Dotted, 29, found(&["t"])));
    let y = &document.nodes[found(&["t", "x", "y"])];
    assert_eq!(
        (y.at, y.value.clone(), y.line.clone()),
        (14, 18..24, Some(10..29))
    );
    let array = &document.nodes[found(&["t", "x", "y"])];
    assert_eq!(array.members, [19..20, 22..23]);
    let z = &document.nodes[found(&["t", "z"])];
    assert_eq!(z.members, [35..40, 42..49]);
    assert_eq!(
        document.nodes[found(&["t", "z", "q", "r"])].member,
        Some((found(&["t", "z"]), 1))
    );
    let root = document.table(0).unwrap();
    assert_eq!(
        (root.how, root.last, root.last_entry),
        (How::Root, 6, Some(found(&["a"])))
    );
    let item = document.table(found(&["s", "0"])).unwrap();
    assert_eq!((item.how, item.header), (How::Item, Some(53)));
    assert_eq!(document.header_path(found(&["s", "0", "u"])), ["s", "u"]);
    assert_eq!(document.keys_from(found(&["t"]), found(&["t", "x"])), ["x"]);
    assert_eq!(document.region_end(found(&["t"])), 52);
    assert_eq!(document.region_end(found(&["s", "0"])), text.len());
    assert_eq!(
        document.walk(&["t", "x", "y", "2"]),
        Walk::Blocked {
            node: found(&["t", "x", "y"]),
            mismatch: false
        }
    );
    assert_eq!(
        document.walk(&["t", "w", "v"]),
        Walk::Missing {
            table: found(&["t"]),
            depth: 1
        }
    );
    assert_eq!(
        document.walk(&["a", "b"]),
        Walk::Blocked {
            node: found(&["a"]),
            mismatch: true
        }
    );
    assert_eq!(document.walk(&[]), Walk::Found(0));
}

#[test]
fn an_index_is_decimal_digits_without_a_leading_zero() {
    for (step, expected) in [
        ("0", Some(0)),
        ("7", Some(7)),
        ("10", Some(10)),
        ("01", None),
        ("", None),
        ("-1", None),
        ("+1", None),
        ("1a", None),
        ("99999999999999999999999", Some(usize::MAX)),
    ] {
        assert_eq!(index(step), expected, "{step:?}");
    }
}

#[test]
fn ranges_that_overlap_or_touch_are_one() {
    assert_eq!(
        merged(vec![5..7, 0..2, 2..3, 6..9, 10..11]),
        [0..3, 5..9, 10..11]
    );
    assert_eq!(merged(vec![3..4, 0..10]), vec![0..10]);
    assert_eq!(merged(Vec::new()), Vec::<Range<usize>>::new());
}

#[test]
fn members_taken_out_together_leave_the_rest_parted_as_it_was() {
    let text = "a = [1, 2, 3, 4]";
    let document = read(text).unwrap();
    let Walk::Found(array) = document.walk(&["a"]) else {
        panic!("an array");
    };
    let node = document.nodes.get(array).unwrap();
    let cut = |taken: &[usize]| {
        let ranges = merged(node.taken_members(&taken.iter().copied().collect()));
        let mut out = String::new();
        let mut kept = 0;
        for range in ranges {
            out.push_str(&text[kept..range.start]);
            kept = range.end;
        }
        out.push_str(&text[kept..]);
        out
    };
    assert_eq!(cut(&[1, 2]), "a = [1, 4]");
    assert_eq!(cut(&[2, 3]), "a = [1, 2]");
    assert_eq!(cut(&[0, 3]), "a = [2, 3]");
    assert_eq!(cut(&[0, 1, 2, 3]), "a = []");
    assert_eq!(cut(&[9]), text);
}
