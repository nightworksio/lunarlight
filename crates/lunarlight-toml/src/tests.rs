use std::collections::BTreeMap;
use std::ops::Range;

use ::toml::de::{DeTable, DeValue};
use serde::Deserialize;

use super::*;

/// A program's settings, as a program reads them with serde.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Settings {
    server: Option<Server>,
    #[serde(default)]
    vendor: Vec<Vendor>,
    mode: Option<Mode>,
    pair: Option<[u8; 2]>,
    limits: Option<BTreeMap<String, u8>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Server {
    port: u16,
    host: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vendor {
    id: String,
    #[serde(default)]
    surface: Vec<Surface>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Surface {
    id: String,
    base: String,
}

#[derive(Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Mode {
    Fast,
    Slow,
}

#[test]
fn the_settings_the_refusals_are_of_are_read_from_a_file_with_no_mistake() {
    let text = "mode = \"slow\"\npair = [1, 2]\nlimits = { a = 1 }\n[server]\nport = 80\nhost = \"h\"\n[[vendor]]\nid = \"v\"\n[[vendor.surface]]\nid = \"s\"\nbase = \"b\"\n";
    let Ok(read) = ::toml::from_str::<Settings>(text) else {
        panic!("the file is read");
    };
    assert!(read.mode == Some(Mode::Slow) && Mode::Fast != Mode::Slow);
    assert_eq!(
        (read.pair, read.limits.map(|limits| limits.len())),
        (Some([1, 2]), Some(1))
    );
    let server = read.server.expect("a server");
    assert_eq!((server.port, server.host.as_str()), (80, "h"));
    let [vendor] = read.vendor.as_slice() else {
        panic!("one vendor");
    };
    let [surface] = vendor.surface.as_slice() else {
        panic!("one surface");
    };
    assert_eq!(
        (
            vendor.id.as_str(),
            surface.id.as_str(),
            surface.base.as_str()
        ),
        ("v", "s", "b")
    );
}

/// The refusal `toml` gives of `text` read as [`Settings`], as an error of
/// this crate: its kind, line, column and key path, dotted.
fn refused(text: &str) -> (&'static str, Option<usize>, Option<usize>, Option<String>) {
    let Err(error) = ::toml::from_str::<Settings>(text) else {
        panic!("the settings are refused: {text:?}");
    };
    let read = Error::refused(text, error.span(), error.message());
    (
        read.kind(),
        read.line(),
        read.column(),
        read.path().map(|steps| steps.join(".")),
    )
}

/// A file, and the kind, the line, the column and the dotted key path of
/// its refusal.
type Refused = (
    &'static str,
    (&'static str, usize, usize, Option<&'static str>),
);

#[test]
fn each_refusal_of_serde_and_the_reader_is_read_at_its_setting() {
    let cases: [Refused; 14] = [
        (
            "[server]\nport = \"x\"\nhost = \"h\"\n",
            ("invalid_type", 2, 8, Some("server.port")),
        ),
        (
            "[server]\nport = 1\n",
            ("missing_field", 1, 1, Some("server.host")),
        ),
        (
            "[server]\nport = 1\nhost = \"h\"\nextra = 2\n",
            ("unknown_field", 4, 1, Some("server.extra")),
        ),
        (
            "[server]\nport = 70000\nhost = \"h\"\n",
            ("invalid_value", 2, 8, Some("server.port")),
        ),
        (
            "mode = \"medium\"\n",
            ("unknown_variant", 1, 8, Some("mode")),
        ),
        ("pair = [1]\n", ("invalid_length", 1, 8, Some("pair"))),
        (
            "[[vendor]]\nid = \"a\"\n[[vendor]]\nid = \"b\"\n[[vendor.surface]]\nid = \"s\"\n",
            ("missing_field", 5, 1, Some("vendor.1.surface.0.base")),
        ),
        (
            "[[vendor]]\nid = \"a\"\n[[vendor]]\nid = \"b\"\n[[vendor.surface]]\nid = \"s\"\nbase = 1\n",
            ("invalid_type", 7, 8, Some("vendor.1.surface.0.base")),
        ),
        (
            "server = { port = 1, host = \"h\", x = 1 }\n",
            ("unknown_field", 1, 34, Some("server.x")),
        ),
        (
            "server = { port = 1 }\n",
            ("missing_field", 1, 10, Some("server.host")),
        ),
        (
            "server.port = 1\nserver.host = 2\n",
            ("invalid_type", 2, 15, Some("server.host")),
        ),
        (
            "limits = { a = 1, \"b.c\" = \"x\" }\n",
            ("invalid_type", 1, 27, Some("limits.b.c")),
        ),
        (
            "vendor = [ { id = \"a\" }, { id = \"b\", surface = [ { id = \"s\", base = 3 } ] } ]\n",
            ("invalid_type", 1, 69, Some("vendor.1.surface.0.base")),
        ),
        ("[server]\nport = \n", ("toml", 2, 8, Some("server.port"))),
    ];
    for (text, (kind, line, column, path)) in cases {
        assert_eq!(
            refused(text),
            (kind, Some(line), Some(column), path.map(str::to_owned)),
            "{text:?}"
        );
    }
}

#[test]
fn the_reader_s_own_refusals_are_read_where_it_stops() {
    assert_eq!(
        refused("[server]\nport = 1\nport = 2\n"),
        (
            "duplicate_key",
            Some(3),
            Some(1),
            Some("server.port".to_owned())
        )
    );
    assert_eq!(
        refused("[server]\nport = 1\nhost = \"h\"\n[server]\n"),
        ("duplicate_key", Some(4), Some(2), Some("server".to_owned()))
    );
    assert_eq!(
        refused("mode = \"open\n"),
        ("toml", Some(1), Some(13), Some("mode".to_owned()))
    );
    // A mistake in the file's own table names no setting.
    assert_eq!(refused("= 1\n").3, None);
}

#[test]
fn a_reason_is_told_by_the_words_its_message_starts_with() {
    let said = [
        ("duplicate key", Reason::DuplicateKey),
        (
            "unknown field `a`, expected `b` or `c`",
            Reason::UnknownField,
        ),
        ("missing field `a`", Reason::MissingField),
        ("duplicate field `a`", Reason::DuplicateField),
        (
            "invalid type: string \"a\", expected u16",
            Reason::InvalidType,
        ),
        (
            "invalid value: integer `7`, expected u8",
            Reason::InvalidValue,
        ),
        ("invalid length 1, expected 2", Reason::InvalidLength),
        ("unknown variant `a`, expected `b`", Reason::UnknownVariant),
        // The reader's syntax, and a program's own words.
        ("invalid value, expected `=`", Reason::Refused),
        ("string values must be quoted", Reason::Refused),
        ("the port is taken", Reason::Refused),
        // A program's refusal of a setting is asked by its path, never read
        // from words.
        ("refused_setting", Reason::Refused),
        ("the program refuses the setting", Reason::Refused),
        ("", Reason::Refused),
    ];
    for (message, reason) in said {
        assert_eq!(Reason::of(message), reason, "{message:?}");
    }
}

#[test]
fn every_reason_has_its_name_and_says_what_it_means() {
    let reasons = [
        (Reason::Refused, "toml", "the TOML reader refuses the file"),
        (
            Reason::RefusedSetting,
            "refused_setting",
            "the program refuses the setting",
        ),
        (
            Reason::DuplicateKey,
            "duplicate_key",
            "a key is written twice",
        ),
        (
            Reason::UnknownField,
            "unknown_field",
            "a setting is not one that is read",
        ),
        (
            Reason::MissingField,
            "missing_field",
            "a setting that is needed is missing",
        ),
        (
            Reason::DuplicateField,
            "duplicate_field",
            "a setting is given twice",
        ),
        (
            Reason::InvalidType,
            "invalid_type",
            "a value is not of the type its setting takes",
        ),
        (
            Reason::InvalidValue,
            "invalid_value",
            "a value is not one its setting takes",
        ),
        (
            Reason::InvalidLength,
            "invalid_length",
            "a value holds more or fewer items than its setting takes",
        ),
        (
            Reason::UnknownVariant,
            "unknown_variant",
            "a value is not one of the names its setting takes",
        ),
    ];
    for (reason, name, says) in reasons {
        assert_eq!(reason.name(), name);
        assert_eq!(reason.to_string(), says);
        assert_eq!(Kind::Refused(reason).name(), name);
        assert_eq!(Kind::Refused(reason).to_string(), says);
        let id = format!("toml.reason.{name}");
        assert_eq!(lunarlight_said::Says::said(&reason).id(), id);
        assert_eq!(lunarlight_said::Says::said(&Kind::Refused(reason)).id(), id);
    }
}

#[test]
fn every_reason_says_how_to_put_it_right_and_its_error_carries_it() {
    let fixes = [
        (
            Reason::Refused,
            "Correct the file at that place, as TOML writes it.",
        ),
        (
            Reason::RefusedSetting,
            "Change the setting at that place to one this application takes.",
        ),
        (
            Reason::DuplicateKey,
            "Keep one of the two, or move one into the table it belongs in.",
        ),
        (
            Reason::UnknownField,
            "Take the setting out, or correct its name.",
        ),
        (
            Reason::MissingField,
            "Add the setting to the table it belongs in.",
        ),
        (Reason::DuplicateField, "Keep one of the two."),
        (
            Reason::InvalidType,
            "Write the value as the type the setting takes, such as text in quotes.",
        ),
        (Reason::InvalidValue, "Write a value the setting takes."),
        (
            Reason::InvalidLength,
            "Give the setting as many items as it takes.",
        ),
        (
            Reason::UnknownVariant,
            "Write one of the names the setting takes.",
        ),
    ];
    for (reason, fix) in fixes {
        assert_eq!(reason.fix().english(), fix, "{reason:?}");
        let fix = reason.fix();
        let said = lunarlight_said::Says::said(&fix);
        assert_eq!(said.id(), format!("toml.fix.{}", reason.name()));
    }
    // Each error carries its reason's, placed or not, and a program's
    // refusal of a setting its own.
    let messages = [
        ("invalid basic string", Reason::Refused),
        ("duplicate key", Reason::DuplicateKey),
        ("missing field `b`", Reason::MissingField),
        (
            "invalid type: integer `1`, expected a string",
            Reason::InvalidType,
        ),
    ];
    for (message, reason) in messages {
        let placed = Error::refused("a = 1\n", Some(4..5), message);
        let unplaced = Error::refused("a = 1\n", None, message);
        assert_eq!(placed.fix(), Some(reason.fix()), "{message}");
        assert_eq!(unplaced.fix(), Some(reason.fix()), "{message}");
    }
    let refused = Error::setting("a = 1\n", &["a"]);
    assert_eq!(refused.fix(), Some(Reason::RefusedSetting.fix()));
    // The fix is said apart from the message, which keeps its own words.
    assert_eq!(
        Error::refused("a = 1\n", Some(4..5), "duplicate key").to_string(),
        "line 1, column 5: a key is written twice"
    );
}

#[test]
fn a_refusal_with_no_span_has_no_place_and_no_path() {
    let error = Error::refused("a = 1\n", None, "missing field `b`");
    assert_eq!(error.reason(), Kind::Refused(Reason::MissingField));
    assert_eq!(
        (error.at(), error.line(), error.column(), error.path()),
        (None, None, None, None)
    );
    assert_eq!(error.to_string(), "a setting that is needed is missing");
}

#[test]
fn the_message_and_debug_name_neither_the_setting_nor_what_the_reader_quoted() {
    let text = "[server]\ntoken = \"hunter2\"\n";
    let message = "invalid type: string \"hunter2\", expected u16";
    let error = Error::refused(text, Some(17..26), message);
    assert_eq!(
        error.to_string(),
        "line 2, column 9: a value is not of the type its setting takes"
    );
    assert_eq!(
        error.with_path().to_string(),
        "line 2, column 9, setting server.token: a value is not of the type its setting takes"
    );
    let debug = format!("{error:?}");
    assert!(
        !debug.contains("hunter2") && !debug.contains("token"),
        "{debug}"
    );
    assert!(debug.ends_with("steps: Some(2) }"), "{debug}");
}

#[test]
fn a_missing_key_is_named_only_as_serde_writes_it() {
    // Without the closing backtick the message names no key.
    let error = Error::refused("[a]\n", Some(0..3), "missing field `b");
    assert_eq!(error.path(), Some(["a".to_owned()].as_slice()));
    // A missing key of the file's own table is the one step, its table
    // given the empty span at the start, which names no byte of the file.
    let error = Error::refused("x = 1\n", Some(6..6), "missing field `b`");
    assert_eq!(error.path(), Some(["b".to_owned()].as_slice()));
    let error = Error::refused("x = 1\n", Some(0..0), "missing field `b`");
    assert_eq!(error.path(), Some(["b".to_owned()].as_slice()));
    assert_eq!((error.line(), error.column()), (Some(1), Some(1)));
    let error = Error::refused("x = 1\n", Some(0..1), "missing field `b`");
    assert_eq!(error.path().map(<[String]>::len), Some(2));
    // Another reason's backticks are not a key.
    let error = Error::refused("[a]\n", Some(0..3), "unknown field `b`");
    assert_eq!(error.path(), Some(["a".to_owned()].as_slice()));
}

/// The key path at each byte of `text`, as `(byte, dotted path)` where it
/// changes.
fn paths(text: &str) -> Vec<(usize, String)> {
    let mut changes: Vec<(usize, String)> = Vec::new();
    for at in 0..=text.len() {
        let dotted = path(text, at).join(".");
        if changes.last().is_none_or(|(_, last)| *last != dotted) {
            changes.push((at, dotted));
        }
    }
    changes
}

#[test]
fn a_header_is_its_table_and_each_of_its_keys_the_table_that_key_names() {
    let text = "[a.b]\n[[c.d]]\n";
    let changes = paths(text);
    let changes: Vec<(usize, &str)> = changes
        .iter()
        .map(|(at, path)| (*at, path.as_str()))
        .collect();
    assert_eq!(
        changes,
        [
            (0, "a.b"),
            (1, "a"),
            (3, "a.b"),
            (6, "c.d.0"),
            (8, "c"),
            (10, "c.d.0"),
        ]
    );
}

#[test]
fn an_array_of_tables_counts_its_items_within_the_item_of_the_one_it_is_in() {
    let text = "[[a]]\n[[a.b]]\n[[a.b]]\n[[a]]\n[[a.b]]\nx = 1\n[a.c]\ny = 2\n";
    let at = |needle: &str| {
        let offset = text.rfind(needle).expect("in the text");
        path(text, offset).join(".")
    };
    assert_eq!(at("x"), "a.1.b.0.x");
    assert_eq!(at("y"), "a.1.c.y");
    assert_eq!(path(text, 14).join("."), "a.0.b.1");
}

#[test]
fn a_line_s_key_value_and_what_follows_are_its_setting_s() {
    let text = "a.b = [1, { c = 2 }] # note\n\nd = 3";
    let changes = paths(text);
    let changes: Vec<(usize, &str)> = changes
        .iter()
        .map(|(at, path)| (*at, path.as_str()))
        .collect();
    assert_eq!(
        changes,
        [
            (0, "a"),
            (2, "a.b"),
            (7, "a.b.0"),
            (8, "a.b"),
            (10, "a.b.1"),
            (12, "a.b.1.c"),
            (17, "a.b.1"),
            (19, "a.b"),
            (28, ""),
            (29, "d"),
        ]
    );
}

#[test]
fn an_array_counts_a_value_after_a_value_as_the_next_item() {
    let text = "a = [1 \"b\" , , 3]";
    assert_eq!(path(text, 7).join("."), "a.1");
    assert_eq!(path(text, 15).join("."), "a.2");
    // Words parted by spaces are one value, as a date and its time are.
    assert_eq!(path("a = [1979-05-27 07:32:00Z, 2]", 16).join("."), "a.0");
    assert_eq!(path("a = [1979-05-27 07:32:00Z, 2]", 27).join("."), "a.1");
    assert_eq!(path("a = [1 .5, 2]", 7).join("."), "a.1");
    assert_eq!(path("a = [1 \t x, 2]", 9).join("."), "a.0");
}

#[test]
fn a_string_is_read_to_its_closing_quotes() {
    // The `2` after each string is the array's second item: brackets, a
    // `#`, a comma and an escaped quote within a string are the string's.
    let second = [
        r#"a = ["],#\"", 2]"#,
        "a = ['],#', 2]",
        "a = [\"\"\"]\n,\"\"\", 2]",
        "a = ['''x,''''', 2]",
        r#"a = ["""x,""""", 2]"#,
        r#"a = ["""\",""""", 2]"#,
        r#"a = ["\\", 2]"#,
    ];
    for text in second {
        let at = text.rfind('2').expect("a second item");
        assert_eq!(path(text, at).join("."), "a.1", "{text:?}");
    }
    let cases = [
        // A string on one line that nothing closes ends at its line end.
        ("a = \"x\nb = 1", "b"),
        ("a = 'x\nb = 1", "b"),
        // One of several lines goes on to the end of the text.
        ("a = '''x\nb = 1", "a"),
        ("a = \"\"\"x\\", "a"),
    ];
    for (text, expected) in cases {
        let at = text.rfind(['b', 'x']).expect("a needle");
        assert_eq!(path(text, at).join("."), expected, "{text:?}");
    }
}

#[test]
fn a_quoted_key_is_its_text_with_its_escapes_read() {
    let key = |text: &str| path(text, text.find('=').map_or(0, |at| at - 1));
    assert_eq!(key("\"a.b\" = 1"), ["a.b"]);
    assert_eq!(key("'a\\n' = 1"), ["a\\n"]);
    assert_eq!(
        key("\"\\b\\e\\f\\n\\r\\t\\\\\\\"\" = 1"),
        ["\u{8}\u{1b}\u{c}\n\r\t\\\""]
    );
    assert_eq!(key("\"\\x41\\u00e9\\U0001F600\" = 1"), ["Aé😀"]);
    // What escapes nothing is kept, and a code too short or of no
    // character is U+FFFD, as the reader reads it.
    assert_eq!(key("\"\\q\" = 1"), ["\\q"]);
    assert_eq!(key("\"\\u00\" = 1"), ["\u{fffd}"]);
    assert_eq!(key("\"\\u00g\" = 1"), ["\u{fffd}g"]);
    assert_eq!(key("\"\\uD800\" = 1"), ["\u{fffd}"]);
    assert_eq!(key("\"\\UFFFFFFFF\" = 1"), ["\u{fffd}"]);
    assert_eq!(key("\"\\U00110000\" = 1"), ["\u{fffd}"]);
    assert_eq!(key("\"\\uE000\" = 1"), ["\u{e000}"]);
    assert_eq!(key("\"\\uDFFF\" = 1"), ["\u{fffd}"]);
    assert_eq!(key("\"\\U0010FFFF\" = 1"), ["\u{10ffff}"]);
    assert_eq!(key("\"\"\"a\"\"\" = 1"), ["a"]);
    assert_eq!(key("a\"b = 1"), ["a\"b"]);
    assert_eq!(path("\"a\\", 1), ["a\\"]);
}

#[test]
fn each_byte_a_reader_s_lexer_turns_on_is_read_as_it_reads_it() {
    // Each text with the needle whose last place is asked about: spaces,
    // tabs and line ends, a lone `\r` among them, between keys and items,
    // a float's dot, a date's space, the quotes that open and close a
    // string, a comment or a line with no end at the end of the text, and a
    // line with no value.
    let cases = [
        ("a = [1 'x']", "x", "a.1"),
        ("a = [1 \"x\"]", "x", "a.1"),
        ("a = '''x\ny'''\nb = 1", "y", "a"),
        ("a = { b = 'x' }", "x", "a.b"),
        ("a = { b = .5 }", ".", "a.b"),
        ("[a\t.\tb]\nc = 1", "c", "a.b.c"),
        ("  [t]\na = 1", "a", "t.a"),
        ("a = [1,\r\n2]", "2", "a.1"),
        ("a = [\r1, 2]", "2", "a.1"),
        ("a = [1\t, 2]", "2", "a.1"),
        ("a = [1.5, 2]", "2", "a.1"),
        ("a = [1\tx, 2]", "x", "a.0"),
        ("a = [1\tx, 2]", "2", "a.1"),
        ("a = [1  ", " ", "a"),
        ("a = { b.c = 1 }", "b", "a.b"),
        ("a = { b = }", "=", "a.b"),
        ("a = [[1], 2]", "], 2", "a.0"),
        ("a = 1\n# end", "d", ""),
        ("[t]\na = 1 # x", "", "t.a"),
        ("[t]\na = 1\n", "", "t"),
        ("a = \"\"\nb = 1", "b", "b"),
        ("a = ''\nb = 1", "b", "b"),
        ("a = \"x\\\nb = 1", "b", "b"),
        ("a = \"\"\" \"a\" \"\"a \n[t]\n\"\"\"\nb = 1", "b", "b"),
        ("a = [\"\"\"x\"\"\"\"\"\"\"\", 1]", "1", "a.1"),
        ("[\"\"\"a\"\"\"\"]\nb = 1", "b", "a\".b"),
        ("a x [\nb = 1", "b", "b"),
        ("a =\nb = 1", "b", "b"),
    ];
    for (text, needle, expected) in cases {
        let at = text.rfind(needle).unwrap_or(text.len());
        assert_eq!(path(text, at).join("."), expected, "{text:?} at {at}");
    }
}

#[test]
fn what_no_reader_takes_is_read_without_a_stop() {
    let cases = [
        ("a = { ] , = 1 }", 7, "a"),
        ("a = { ] , = 1 }", 12, "a"),
        ("a = { b c = 1 }", 8, "a.b"),
        ("a = { b }", 8, "a"),
        ("a = { b = }", 10, "a"),
        ("a = { b. = 1 }", 7, "a.b"),
        ("a = { .b = 1 }", 11, "a.b"),
        ("a.", 2, "a"),
        ("a = { éé }", 7, "a.éé"),
        ("a = { = 1, ] }", 11, "a"),
        ("a = [ } ]", 6, "a.0"),
        ("a = [ = ]", 6, "a.0"),
        ("a = [ } 😀 ]", 8, "a.1"),
        ("a = ,1", 5, "a"),
        ("a 1\n", 2, "a"),
        ("[a\nb = 1", 1, "a"),
        ("[a\nb = 1", 4, "a.b"),
        ("[]\nb = 1", 1, ""),
        ("[ ]\n", 1, ""),
        ("]\nb = 1", 0, ""),
        ("\u{feff}a = 1", 3, "a"),
        ("\u{feff}", 3, ""),
        // A character whose UTF-8 has two of a byte order mark's three
        // bytes where the mark has them is a key's, not a mark.
        ("\u{fefe}a = 1", 3, "\u{fefe}a"),
        ("\u{1eff}a = 1", 3, "\u{1eff}a"),
        ("\u{ff3f}a = 1", 3, "\u{ff3f}a"),
        ("a = [1,", 99, "a"),
        ("a = {", 99, "a"),
        ("a =", 99, "a"),
        ("", 0, ""),
        ("é = 1", 1, "é"),
    ];
    for (text, at, expected) in cases {
        assert_eq!(path(text, at).join("."), expected, "{text:?} at {at}");
    }
    // Every byte of any of them, and past them, has an answer.
    for (text, _, _) in cases {
        for at in 0..text.len() + 3 {
            let _ = path(text, at);
        }
    }
}

#[test]
fn a_file_nested_deep_is_read_on_a_stack_of_its_own() {
    let deep = format!("a = {}1{}", "[".repeat(100_000), "]".repeat(100_000));
    assert_eq!(path(&deep, 100_004).len(), 100_001);
    let tables = format!("a = {}", "{ b = ".repeat(50_000));
    assert_eq!(path(&tables, tables.len()).len(), 50_001);
}

/// Each key of `table` that holds a value of its own, and each item of an
/// array, with the byte it starts at, a byte inside it, and its key path.
fn leaves(table: &DeTable<'_>, path: &[String], found: &mut Vec<(Range<usize>, Vec<String>)>) {
    for (key, value) in table {
        let mut here = path.to_vec();
        here.push(key.get_ref().to_string());
        match value.get_ref() {
            DeValue::Table(inner) => leaves(inner, &here, found),
            DeValue::Array(items) => {
                for (index, item) in items.iter().enumerate() {
                    let mut at = here.clone();
                    at.push(index.to_string());
                    match item.get_ref() {
                        DeValue::Table(inner) => leaves(inner, &at, found),
                        DeValue::Array(_) => {}
                        _ => found.push((item.span(), at)),
                    }
                }
            }
            _ => {
                found.push((key.span(), here.clone()));
                found.push((value.span(), here));
            }
        }
    }
}

#[test]
fn every_key_and_value_is_at_the_path_the_reader_reads_it_at() {
    let files = [
        "title = \"x\"\n[owner]\nname = \"Tom\"\ndob = 1979-05-27 07:32:00-08:00\n",
        "[a.b.c]\nd = 1\n[a]\ne = 2\n[a.\"f.g\"]\nh = 3\n['i'.j]\nk = 4\n",
        "[[fruits]]\nname = \"apple\"\n[fruits.physical]\ncolor = \"red\"\n[[fruits.varieties]]\nname = \"red delicious\"\n[[fruits.varieties]]\nname = \"granny smith\"\n[[fruits]]\nname = \"banana\"\n[[fruits.varieties]]\nname = \"plantain\"\n",
        "a.b.c = 1\na.d = \"x\"\n\"q.r\".s = true\nsite.\"google.com\" = true\n",
        "points = [ { x = 1, y = 2 }, { x = 7, y = 8, z = { w = [1, 2] } } ]\n",
        "multi = [\n  1, # one\n  2,\n  # nothing\n  [3, 4],\n]\n",
        "s1 = \"\"\"\n[not a table]\nx = 1\n\"\"\"\ns2 = '''\n# no comment ]\n'''\ns3 = \"a\\\"b\"\nafter = 1\n",
        "inline = {\n  a = 1, # one\n  b = { c = [ \"x\", 'y' ] },\n}\n",
        "\u{feff}bom = 1\n[t]\nv = 2\n",
        "crlf = 1\r\n[t]\r\nv = [1,\r\n2]\r\n",
        "\"é\" = 1\n[\"ü\".'ö']\n\"\\u00e9\\n\" = 2\n",
        "f = [1.5, -0.0, inf, nan, 1e10, 0x1F, 1979-05-27, 07:32:00, 1979-05-27T07:32:00.999]\n",
        "quote = \"\"\"a\"\"\"\"\"\nnext = '''b'''''\nlast = 1\n",
    ];
    for file in files {
        let table = DeTable::parse(file).expect("the file is TOML");
        let mut found = Vec::new();
        leaves(table.get_ref(), &[], &mut found);
        assert!(!found.is_empty(), "{file:?}");
        for (span, expected) in found {
            let middle = span.start + (span.end - span.start) / 2;
            for at in [span.start, middle] {
                assert_eq!(path(file, at), expected, "{file:?} at {at}");
            }
        }
    }
}

/// Where the setting at the dotted `path` of `text` is placed, as the
/// line, the column and the text the place starts with. The path is read
/// parted at each `.`, a `.` or a `\` within a step behind a `\`.
fn placed(text: &str, path: &str) -> (Option<usize>, Option<usize>, String) {
    let mut steps = vec![String::new()];
    let mut characters = path.chars();
    while let Some(character) = characters.next() {
        match character {
            '.' => steps.push(String::new()),
            '\\' => steps.last_mut().expect("a step").extend(characters.next()),
            other => steps.last_mut().expect("a step").push(other),
        }
    }
    let error = Error::setting(text, &steps);
    let at = error.at().expect("a place");
    let rest: String = text[at..].chars().take(3).collect();
    (error.line(), error.column(), rest)
}

/// A file, a dotted key path, and the line, the column and the first
/// characters of its place.
type Placed = (&'static str, &'static str, (usize, usize, &'static str));

#[test]
fn a_setting_is_at_the_first_byte_that_names_it_however_it_is_written() {
    let cases: [Placed; 22] = [
        // A key of a table a header opens, and the header's own keys.
        ("[server]\nport = 1\n", "server.port", (2, 1, "por")),
        ("[server]\nport = 1\n", "server", (1, 2, "ser")),
        ("[a.b]\nc = 1\n", "a", (1, 2, "a.b")),
        ("[a.b]\nc = 1\n", "a.b", (1, 4, "b]\n")),
        ("[ a . \"b c\" ]\nd = 1\n", "a.b c.d", (2, 1, "d =")),
        ("[ a . \"b c\" ]\nd = 1\n", "a.b c", (1, 7, "\"b ")),
        // A dotted key, each of its steps where it is written.
        ("a.b.c = 1\n", "a.b.c", (1, 5, "c =")),
        ("a.b.c = 1\n", "a.b", (1, 3, "b.c")),
        ("x = 0\nsite.'b.c' = 1\n", "site.b\\.c", (2, 6, "'b.")),
        ("[t]\nu.v = 1\n", "t.u.v", (2, 3, "v =")),
        // An inline table's entries, and its own dotted keys.
        (
            "server = { port = 1, host = \"h\" }\n",
            "server.host",
            (1, 22, "hos"),
        ),
        ("a = { b.c = 1, d = { e = 2 } }\n", "a.b.c", (1, 9, "c =")),
        ("a = { b.c = 1, d = { e = 2 } }\n", "a.d.e", (1, 22, "e =")),
        // An array's items, by their index, in arrays and inline tables.
        ("a = [1, 2, [3, 4]]\n", "a.1", (1, 9, "2, ")),
        ("a = [1, 2, [3, 4]]\n", "a.2.1", (1, 16, "4]]")),
        (
            "a = [\n  { b = 1 },\n  { b = 2 },\n]\n",
            "a.1",
            (3, 3, "{ b"),
        ),
        (
            "a = [\n  { b = 1 },\n  { b = 2 },\n]\n",
            "a.1.b",
            (3, 5, "b ="),
        ),
        // An entry of an array of tables is the key that names it in its
        // header, the array itself its first; one within another's entry
        // is counted within it.
        ("[[v]]\nid = 1\n[[v]]\nid = 2\n", "v.1", (3, 3, "v]]")),
        ("[[v]]\nid = 1\n[[v]]\nid = 2\n", "v.1.id", (4, 1, "id ")),
        ("[[v]]\nid = 1\n[[v]]\nid = 2\n", "v", (1, 3, "v]]")),
        (
            "[[v]]\n[[v.s]]\n[[v]]\n[[v.s]]\n[[v.s]]\nb = 1\n",
            "v.1.s.1.b",
            (6, 1, "b ="),
        ),
        (
            "[[v]]\n[[v.s]]\n[[v]]\n[[v.s]]\n[[v.s]]\nb = 1\n",
            "v.1.s.1",
            (5, 5, "s]]"),
        ),
    ];
    for (text, path, (line, column, rest)) in cases {
        assert_eq!(
            placed(text, path),
            (Some(line), Some(column), rest.to_owned()),
            "{text:?} {path}"
        );
    }
}

#[test]
fn a_setting_the_file_leaves_out_is_at_the_deepest_table_it_writes() {
    let cases: [Placed; 7] = [
        ("[server]\nport = 1\n", "server.host", (1, 2, "ser")),
        ("[server]\nport = 1\n", "server.tls.cert", (1, 2, "ser")),
        ("a.b = 1\n", "a.c", (1, 1, "a.b")),
        ("a = { b = 1 }\n", "a.c", (1, 1, "a =")),
        ("a = [1, 2]\n", "a.5", (1, 1, "a =")),
        // Through a value that is no table, the value's key.
        ("a = 1\n", "a.b", (1, 1, "a =")),
        // A first step the file leaves out is the file's own table's, at
        // its start, a byte order mark before it or not.
        ("\u{feff}[a]\nb = 1\n", "c.d", (1, 1, "\u{feff}[a")),
    ];
    for (text, path, (line, column, rest)) in cases {
        assert_eq!(
            placed(text, path),
            (Some(line), Some(column), rest.to_owned()),
            "{text:?} {path}"
        );
    }
    let error = Error::setting("", &["a"]);
    assert_eq!(
        (error.at(), error.line(), error.column()),
        (Some(0), Some(1), Some(1))
    );
}

#[test]
fn a_path_written_in_several_places_is_at_the_first() {
    // A table some of whose keys are dotted and others in a header.
    let text = "a.b = 1\n[a.c]\nd = 2\n[a.c.e]\n";
    assert_eq!(placed(text, "a"), (Some(1), Some(1), "a.b".to_owned()));
    assert_eq!(placed(text, "a.c"), (Some(2), Some(4), "c]\n".to_owned()));
    // A header that opens a table after one within it names it.
    let text = "[a.b]\nx = 1\n[a]\ny = 2\n";
    assert_eq!(placed(text, "a"), (Some(1), Some(2), "a.b".to_owned()));
    assert_eq!(placed(text, "a.y"), (Some(4), Some(1), "y =".to_owned()));
    // The table a header opens is where its first header names it.
    let text = "[a]\nx = 1\n[b]\n[a.c]\n";
    assert_eq!(placed(text, "a.z"), (Some(1), Some(2), "a]\n".to_owned()));
}

#[test]
fn a_step_is_the_sought_one_only_after_the_steps_before_it() {
    // A key of the same name in another table is not the setting.
    let text = "x.a = 1\na.a = 2\n";
    assert_eq!(placed(text, "a.a"), (Some(2), Some(3), "a =".to_owned()));
    // After a header, the steps of the table before it are no longer held.
    let text = "[a]\n[c]\nb = 1\n";
    assert_eq!(placed(text, "a.b"), (Some(1), Some(2), "a]\n".to_owned()));
    // Nor after a line, or an array's item, or an inline table's entry.
    let text = "a.x = 1\nb = 1\n";
    assert_eq!(placed(text, "a.b"), (Some(1), Some(1), "a.x".to_owned()));
    let text = "a = [[1], 2]\n";
    assert_eq!(placed(text, "a.0.1"), (Some(1), Some(6), "[1]".to_owned()));
    let text = "a = { x = { y = 1 }, y = 2 }\n";
    assert_eq!(placed(text, "a.x.y"), (Some(1), Some(13), "y =".to_owned()));
    assert_eq!(placed(text, "a.y"), (Some(1), Some(22), "y =".to_owned()));
    // An index is a step written as the reader counts it, from `0`.
    assert_eq!(
        placed("a = [1, 2]\n", "a.01"),
        (Some(1), Some(1), "a =".to_owned())
    );
    // A key that is written as a number is a key all the same.
    let text = "[t]\n\"0\" = 1\n";
    assert_eq!(placed(text, "t.0"), (Some(2), Some(1), "\"0\"".to_owned()));
}

#[test]
fn a_refused_setting_names_its_path_whole_and_neither_message_nor_debug_does() {
    let text = "[server]\ntoken = \"hunter2\"\n";
    let error = Error::setting(text, &["server", "token"]);
    assert_eq!(error.reason(), Kind::Refused(Reason::RefusedSetting));
    assert_eq!(error.kind(), "refused_setting");
    assert_eq!(
        error.to_string(),
        "line 2, column 1: the program refuses the setting"
    );
    assert_eq!(
        error.with_path().to_string(),
        "line 2, column 1, setting server.token: the program refuses the setting"
    );
    let debug = format!("{error:?}");
    assert!(
        !debug.contains("token") && !debug.contains("hunter2"),
        "{debug}"
    );
    // The path asked is the error's, the steps the file leaves out among it.
    let steps = vec!["server".to_owned(), "tls".to_owned(), "cert".to_owned()];
    let error = Error::setting(text, &steps);
    assert_eq!(error.path(), Some(steps.as_slice()));
    assert_eq!((error.line(), error.column()), (Some(1), Some(2)));
    // An empty path is the file's own table, which names no setting.
    let error = Error::setting(text, &[] as &[&str]);
    assert_eq!(
        (error.at(), error.line(), error.column(), error.path()),
        (Some(0), Some(1), Some(1), None)
    );
}

/// Each key of `table` that holds a value of its own, by the byte its key
/// starts at, and each item of an array that is no table, by its own.
fn named(table: &DeTable<'_>, path: &[String], found: &mut Vec<(usize, Vec<String>)>) {
    for (key, value) in table {
        let mut here = path.to_vec();
        here.push(key.get_ref().to_string());
        match value.get_ref() {
            DeValue::Table(inner) => named(inner, &here, found),
            DeValue::Array(items) => {
                for (index, item) in items.iter().enumerate() {
                    let mut at = here.clone();
                    at.push(index.to_string());
                    match item.get_ref() {
                        DeValue::Table(inner) => named(inner, &at, found),
                        DeValue::Array(_) => {}
                        _ => found.push((item.span().start, at)),
                    }
                }
            }
            _ => found.push((key.span().start, here)),
        }
    }
}

/// The files of [`every_key_and_value_is_at_the_path_the_reader_reads_it_at`]
/// and more, each TOML a reader takes.
const FILES: [&str; 15] = [
    "title = \"x\"\n[owner]\nname = \"Tom\"\ndob = 1979-05-27 07:32:00-08:00\n",
    "[a.b.c]\nd = 1\n[a]\ne = 2\n[a.\"f.g\"]\nh = 3\n['i'.j]\nk = 4\n",
    "[[fruits]]\nname = \"apple\"\n[fruits.physical]\ncolor = \"red\"\n[[fruits.varieties]]\nname = \"red delicious\"\n[[fruits.varieties]]\nname = \"granny smith\"\n[[fruits]]\nname = \"banana\"\n[[fruits.varieties]]\nname = \"plantain\"\n",
    "a.b.c = 1\na.d = \"x\"\n\"q.r\".s = true\nsite.\"google.com\" = true\n",
    "points = [ { x = 1, y = 2 }, { x = 7, y = 8, z = { w = [1, 2] } } ]\n",
    "multi = [\n  1, # one\n  2,\n  # nothing\n  [3, 4],\n]\n",
    "s1 = \"\"\"\n[not a table]\nx = 1\n\"\"\"\ns2 = '''\n# no comment ]\n'''\ns3 = \"a\\\"b\"\nafter = 1\n",
    "inline = {\n  a = 1, # one\n  b = { c = [ \"x\", 'y' ] },\n}\n",
    "\u{feff}bom = 1\n[t]\nv = 2\n",
    "crlf = 1\r\n[t]\r\nv = [1,\r\n2]\r\n",
    "\"é\" = 1\n[\"ü\".'ö']\n\"\\u00e9\\n\" = 2\n",
    "f = [1.5, -0.0, inf, nan, 1e10, 0x1F, 1979-05-27, 07:32:00, 1979-05-27T07:32:00.999]\n",
    "quote = \"\"\"a\"\"\"\"\"\nnext = '''b'''''\nlast = 1\n",
    "x.a = 1\na.a = 2\n[b]\nc.d = 3\n[b.e]\nf = 4\n[[g]]\nh = [5, 6]\n[[g]]\nh = [7]\n",
    "[[v]]\nid = 1\n[[v.s]]\nb = 1\n[[v]]\nid = 2\n[[v.s]]\nb = 2\n[[v.s]]\nb = 3\n[v.t]\nc = 4\n",
];

#[test]
fn every_key_and_item_is_placed_where_the_reader_reads_it() {
    for file in FILES {
        let table = DeTable::parse(file).expect("the file is TOML");
        let mut found = Vec::new();
        named(table.get_ref(), &[], &mut found);
        assert!(!found.is_empty(), "{file:?}");
        for (start, steps) in found {
            let sought: Vec<&str> = steps.iter().map(String::as_str).collect();
            assert_eq!(place(file, &sought), start, "{file:?} {steps:?}");
        }
    }
}

#[test]
fn the_path_of_every_byte_is_placed_where_that_path_is_read_back() {
    for file in FILES {
        for at in 0..=file.len() {
            let steps = path(file, at);
            // The file's own table names no setting, and is at the start.
            if steps.is_empty() {
                continue;
            }
            let sought: Vec<&str> = steps.iter().map(String::as_str).collect();
            let found = place(file, &sought);
            assert_eq!(
                path(file, found),
                steps,
                "{file:?} at {at}, placed at {found}"
            );
        }
    }
}

#[test]
fn a_file_nested_deep_or_headed_deep_is_placed_in_the_time_of_its_text() {
    let deep = format!("a = {}1{}", "[".repeat(100_000), "]".repeat(100_000));
    let mut sought = vec!["a"];
    sought.extend(std::iter::repeat_n("0", 100_000));
    assert_eq!(place(&deep, &sought), 100_004);
    // A header of many steps, then many lines under it: each line's steps
    // are pushed onto the header's, not a copy of it.
    let header = format!("[{}]\n", vec!["a"; 50_000].join("."));
    let text = format!("{header}{}", "b = 1\n".repeat(50_000));
    let mut sought = vec!["a"; 50_000];
    sought.push("c");
    assert_eq!(place(&text, &sought), header.len() - 3);
    assert_eq!(path(&text, text.len() - 2).len(), 50_001);
}
