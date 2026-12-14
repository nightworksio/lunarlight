use super::*;

/// A program's settings, as Qt writes them, with a person's comment.
const QT: &str = "\
[BitTorrent]
Session\\Port=6881

; set by hand, keep
[Preferences]
WebUI\\Port=8080
WebUI\\Password_PBKDF2=\"@ByteArray(c2FsdA==:aGFzaA==)\"
WebUI\\Username=admin
";

fn read(text: &str) -> Ini {
    Ini::read(text, Limits::new()).unwrap()
}

fn text(value: &str) -> Value {
    Value::Text(value.to_owned())
}

/// `text` with `key` of `section` put to the text `value`; where `text`
/// sets it, setting it makes the same text, and otherwise is refused.
fn set(text: &str, section: Option<&str>, key: &str, value: &str) -> String {
    let mut file = read(text);
    file.put(section, key, &Value::Text(value.to_owned()))
        .unwrap();
    let mut set = read(text);
    match set.set(section, key, &Value::Text(value.to_owned())) {
        Ok(()) => assert_eq!(set.text(), file.text()),
        Err(error) => assert_eq!((error.kind(), set.text()), ("no_path", text)),
    }
    file.text().to_owned()
}

#[test]
fn a_qt_file_round_trips_and_reads_its_keys_with_their_groups() {
    let file = read(QT);
    assert_eq!(file.text(), QT);
    assert_eq!(
        file.get(Some("Preferences"), "WebUI/Port"),
        Some(&text("8080"))
    );
    assert_eq!(
        file.get(Some("Preferences"), "WebUI/Password_PBKDF2"),
        Some(&Value::Bytes(b"c2FsdA==:aGFzaA==".to_vec()))
    );
    assert_eq!(file.get(Some("BitTorrent"), "WebUI/Port"), None);
    let sections: Vec<Option<&str>> = file.sections().collect();
    assert_eq!(sections, [Some("BitTorrent"), Some("Preferences")]);
    assert_eq!(file.settings().count(), 4);
}

#[test]
fn a_key_is_read_in_its_own_section_and_general_holds_the_keys_in_none() {
    let file = read(
        "key = outside\n[other]\nkey = no\n[GENERAL]\ng=1\n[%General]\nkey = group\n[server]\nkey = k4\n",
    );
    assert_eq!(file.get(Some("server"), "key"), Some(&text("k4")));
    assert_eq!(file.get(None, "key"), Some(&text("outside")));
    assert_eq!(file.get(None, "g"), Some(&text("1")));
    assert_eq!(file.get(Some("General"), "key"), Some(&text("group")));
    let sections: Vec<Option<&str>> = file.sections().collect();
    assert_eq!(
        sections,
        [Some("other"), None, Some("General"), Some("server")]
    );
}

#[test]
fn comments_lines_and_sections_are_read_as_qt_reads_them() {
    let file = read(
        "; a comment\n  ;indented\n#key=not a comment\nk = v ; a comment\nq = \"a ; b\"\nm = \"one\ntwo\"\nc = a\\\nb\n[ s p ] trailing\nx%20y=1\n=no key\njust words\n[unclosed\nu=2\n",
    );
    assert_eq!(file.get(None, "#key"), Some(&text("not a comment")));
    assert_eq!(file.get(None, "k"), Some(&text("v")));
    assert_eq!(file.get(None, "q"), Some(&text("a ; b")));
    assert_eq!(file.get(None, "m"), Some(&text("one\ntwo")));
    assert_eq!(file.get(None, "c"), Some(&text("ab")));
    assert_eq!(file.get(Some("s p"), "x y"), Some(&text("1")));
    assert_eq!(file.get(Some("unclosed"), "u"), Some(&text("2")));
    assert_eq!(file.settings().count(), 7);
}

#[test]
fn a_value_set_changes_its_own_bytes_and_keeps_the_spacing_and_comment() {
    assert_eq!(
        set(QT, Some("Preferences"), "WebUI/Port", "9090"),
        QT.replace("WebUI\\Port=8080", "WebUI\\Port=9090")
    );
    assert_eq!(
        set("[s]\nk = old ; no\r\n", Some("s"), "k", "new"),
        "[s]\nk = new ; no\r\n"
    );
    assert_eq!(set("k=1\nk=2\n", None, "k", "3"), "k=1\nk=3\n");
    assert_eq!(
        set("m = \"one\ntwo\"\nn=1\n", None, "m", "x"),
        "m = x\nn=1\n"
    );
}

#[test]
fn a_value_is_written_as_qt_writes_it() {
    for (value, spelled) in [
        ("plain", "plain"),
        ("", ""),
        (" lead", "\" lead\""),
        ("a,b", "\"a,b\""),
        ("a;b", "\"a;b\""),
        ("a#b", "a#b"),
        ("say \"hi\"", "say \\\"hi\\\""),
        ("C:\\x", "C:\\\\x"),
        ("two\nlines", "two\\nlines"),
        ("@home", "@@home"),
    ] {
        let written = set("k=x\n", None, "k", value);
        assert_eq!(written, format!("k={spelled}\n"), "{value:?}");
        assert_eq!(read(&written).get(None, "k"), Some(&text(value)));
    }
}

#[test]
fn a_value_of_each_type_is_set_as_qt_writes_it() {
    let mut file = read("[a]\nk=x\n");
    let values = [
        (Value::Bytes(vec![b'a', 0xFF]), "@ByteArray(a\\xff)"),
        (Value::Rect(1, 2, 3, 4), "@Rect(1 2 3 4)"),
        (Value::List(vec![text("x"), text("y z")]), "x, y z"),
        (Value::List(Vec::new()), "@Invalid()"),
    ];
    for (value, spelled) in values {
        file.set(Some("a"), "k", &value).unwrap();
        assert_eq!(file.text(), format!("[a]\nk={spelled}\n"));
    }
    let refused = file.set(Some("a"), "k", &Value::List(vec![Value::List(Vec::new())]));
    assert_eq!(refused.map_err(|error| error.kind()), Err("nested"));
}

#[test]
fn a_new_key_goes_after_the_last_setting_of_its_section() {
    assert_eq!(
        set(QT, Some("BitTorrent"), "Session/Queue", "true"),
        QT.replace(
            "Session\\Port=6881\n",
            "Session\\Port=6881\nSession\\Queue=true\n"
        )
    );
    assert_eq!(
        set("[a]\n\n[b]\n", Some("a"), "k", "1"),
        "[a]\nk=1\n\n[b]\n"
    );
    assert_eq!(
        set("[a]\nx = 1\n[b]\ny=2\n[a]\n", Some("a"), "k", "1"),
        "[a]\nx = 1\n[b]\ny=2\n[a]\nk = 1\n"
    );
    assert_eq!(set("[a]\nx=1", Some("a"), "k", "1"), "[a]\nx=1\nk=1\n");
    assert_eq!(
        set("[a]\nx=1\n[b]\ny=2", Some("a"), "k", "1"),
        "[a]\nx=1\nk=1\n[b]\ny=2"
    );
    assert_eq!(
        set("[a]\n", Some("a"), "my key=", "1"),
        "[a]\nmy%20key%3D=1\n"
    );
}

#[test]
fn a_new_key_in_no_section_goes_after_the_last_such_key_or_before_the_first_section() {
    assert_eq!(
        set("g=1\n[a]\nx=1\n", None, "h", "2"),
        "g=1\nh=2\n[a]\nx=1\n"
    );
    assert_eq!(
        set("[General]\ng=1\n[a]\nx=1\n", None, "h", "2"),
        "[General]\ng=1\nh=2\n[a]\nx=1\n"
    );
    assert_eq!(
        set("; c\r\n[a]\r\nx=1\r\n", None, "h", "2"),
        "; c\r\nh=2\r\n[a]\r\nx=1\r\n"
    );
    assert_eq!(set("[a]\nx=1\n", None, "h", "2"), "h=2\n[a]\nx=1\n");
    assert_eq!(set("", None, "h", "2"), "h=2\n");
    assert_eq!(set("; only", None, "h", "2"), "; only\nh=2\n");
}

#[test]
fn a_new_section_goes_at_the_end_after_a_blank_line() {
    assert_eq!(
        set("[a]\nx = 1\n", Some("b"), "k", "1"),
        "[a]\nx = 1\n\n[b]\nk = 1\n"
    );
    assert_eq!(
        set("[a]\nx=1", Some("b"), "k", "1"),
        "[a]\nx=1\n\n[b]\nk=1\n"
    );
    assert_eq!(
        set("[a]\r\n\r\n", Some("b"), "k", "1"),
        "[a]\r\n\r\n[b]\r\nk=1\r\n"
    );
    assert_eq!(set("", Some("b c"), "k", "1"), "[b%20c]\nk=1\n");
    assert_eq!(set("", Some("General"), "k", "1"), "[%General]\nk=1\n");
    assert_eq!(set("", Some("GENERAL"), "k", "1"), "[%GENERAL]\nk=1\n");
    assert_eq!(
        read("[%GENERAL]\nk=1\n").get(Some("GENERAL"), "k"),
        Some(&text("1"))
    );
}

#[test]
fn an_empty_key_or_section_is_refused() {
    let mut file = read("k=1\n");
    assert_eq!(
        file.put(None, "", &text("v")).map_err(|error| error.kind()),
        Err("key")
    );
    assert_eq!(
        file.put(Some(""), "k", &text("v"))
            .map_err(|error| error.kind()),
        Err("key")
    );
    assert_eq!(file.text(), "k=1\n");
}

#[test]
fn removing_a_key_drops_its_lines_alone() {
    let mut file = read(QT);
    file.remove(Some("Preferences"), "WebUI/Username").unwrap();
    assert_eq!(file.text(), QT.replace("WebUI\\Username=admin\n", ""));
    let refused = file
        .remove(Some("Preferences"), "WebUI/Username")
        .unwrap_err();
    assert_eq!(
        (
            refused.kind(),
            refused.at(),
            refused.path().map(<[String]>::len)
        ),
        ("no_path", None, Some(3))
    );
    let mut file = read("a=1\r\nb=2");
    file.remove(None, "b").unwrap();
    assert_eq!(file.text(), "a=1");
    let mut file = read("b=2");
    file.remove(None, "b").unwrap();
    assert_eq!(file.text(), "");
    // Every line of the key goes, in every header of its section.
    let mut file = read("[s]\nk=1\n[t]\nk=0\n[s]\nk=2\n");
    file.remove(Some("s"), "k").unwrap();
    assert_eq!(file.text(), "[s]\n[t]\nk=0\n[s]\n");
}

#[test]
fn a_value_is_set_only_where_the_section_sets_its_key() {
    let mut file = read("[s]\nk=1\n");
    for (section, key) in [(Some("s"), "j"), (None, "k"), (Some("t"), "k")] {
        let refused = file.set(section, key, &text("2")).unwrap_err();
        assert_eq!((refused.kind(), refused.at()), ("no_path", None));
    }
    assert_eq!(file.text(), "[s]\nk=1\n");
}

#[test]
fn a_key_is_inserted_only_where_its_section_does_not_set_it() {
    let mut file = read("[s]\n  k = 1\n");
    file.insert(Some("s"), "j", &text("2")).unwrap();
    assert_eq!(file.text(), "[s]\n  k = 1\nj = 2\n");
    let refused = file.insert(Some("s"), "k", &text("3")).unwrap_err();
    assert_eq!(
        (
            refused.kind(),
            refused.at(),
            refused.path().map(<[String]>::len)
        ),
        ("key_exists", Some(6), Some(2))
    );
    file.insert(None, "k", &text("4")).unwrap();
    assert_eq!(file.text(), "k = 4\n[s]\n  k = 1\nj = 2\n");
}

#[test]
fn a_key_is_renamed_on_every_line_that_sets_it_in_its_section() {
    let mut file = read("[s]\nWebUI\\Port=1 ; c\n[t]\nWebUI\\Port=0\n[s]\nWebUI\\Port=2\n");
    file.rename(Some("s"), "WebUI/Port", "Web UI/Port").unwrap();
    assert_eq!(
        file.text(),
        "[s]\nWeb%20UI\\Port=1 ; c\n[t]\nWebUI\\Port=0\n[s]\nWeb%20UI\\Port=2\n"
    );
    assert_eq!(file.get(Some("s"), "Web UI/Port"), Some(&text("2")));
    file.rename(Some("t"), "WebUI/Port", "WebUI/Port").unwrap();
    let refused = file
        .rename(Some("s"), "Web UI/Port", "x")
        .map(|()| file.text().to_owned());
    assert_eq!(
        refused,
        Ok("[s]\nx=1 ; c\n[t]\nWebUI\\Port=0\n[s]\nx=2\n".to_owned())
    );
    let mut file = read("a=1\nb=2\n");
    let refused = file.rename(None, "a", "b").unwrap_err();
    assert_eq!((refused.kind(), refused.at()), ("key_exists", Some(4)));
    for (section, from, to, kind) in [
        (None, "c", "d", "no_path"),
        (None, "a", "", "key"),
        (Some(""), "a", "d", "key"),
    ] {
        assert_eq!(
            file.rename(section, from, to).map_err(|error| error.kind()),
            Err(kind),
            "{from:?} {to:?}"
        );
    }
    assert_eq!(file.text(), "a=1\nb=2\n");
}

#[test]
fn a_file_past_its_limits_is_refused_and_so_is_a_set_that_would_make_one() {
    let refused = Ini::read("a=1\nb=2\n", Limits::new().lines(1)).unwrap_err();
    assert_eq!(refused.kind(), "too_many_lines");
    let mut file = Ini::read("a=1\n", Limits::new().lines(1)).unwrap();
    assert_eq!(
        file.put(None, "b", &text("2"))
            .map_err(|error| error.kind()),
        Err("too_many_lines")
    );
    assert_eq!(file.text(), "a=1\n");
}

#[test]
fn the_helpers_answer_at_the_edges_of_a_text() {
    assert_eq!(after_line("a\rb", 1), 2);
    assert_eq!(after_line("a\r\nb", 1), 3);
    assert_eq!(after_line("a", 1), 1);
    assert!(logical("  \n ; c\n", 0).is_none());
    assert_eq!(section("general"), None);
    assert_eq!(section("%GENERAL"), Some("GENERAL".to_owned()));
}

#[test]
fn nothing_shows_what_a_setting_says() {
    let file = read("[a]\nTOKEN=hunter2\n");
    assert_eq!(format!("{file:?}"), "Ini { sections: 1, settings: 1, .. }");
}

#[test]
fn a_new_key_a_line_left_open_would_take_is_refused_where_that_line_starts() {
    for (text, section, at) in [
        ("a=x\\\n", None, 0),
        ("a=x\\", None, 0),
        ("[s]\na=x\\\n", Some("s"), 4),
        ("a=\"open\n", None, 0),
        ("a=\"open\n", Some("s"), 0),
        ("k=1\njust \"words\n", Some("s"), 4),
    ] {
        let mut file = read(text);
        let refused = file
            .put(section, "b", &Value::Text("2".to_owned()))
            .unwrap_err();
        assert_eq!(
            (refused.kind(), refused.at()),
            ("unclosed", Some(at)),
            "{text:?}"
        );
        assert_eq!(file.text(), text);
    }
    let mut file = read("a=x\\\nb=1\n");
    file.set(None, "a", &text("y")).unwrap();
    assert_eq!(file.text(), "a=y\n");
}
