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

fn set(text: &str, section: Option<&str>, key: &str, value: &str) -> String {
    let mut file = read(text);
    file.set(section, key, value).unwrap();
    file.text().to_owned()
}

#[test]
fn a_qt_file_round_trips_and_reads_its_keys_with_their_groups() {
    let file = read(QT);
    assert_eq!(file.text(), QT);
    assert_eq!(file.get(Some("Preferences"), "WebUI\\Port"), Some("8080"));
    assert_eq!(
        file.get(Some("Preferences"), "WebUI\\Password_PBKDF2"),
        Some("@ByteArray(c2FsdA==:aGFzaA==)")
    );
    assert_eq!(file.get(Some("BitTorrent"), "WebUI\\Port"), None);
    let sections: Vec<&str> = file.sections().collect();
    assert_eq!(sections, ["BitTorrent", "Preferences"]);
    assert_eq!(file.settings().count(), 4);
}

/// Matched by exact names, so a neighbouring entry, another section's or a
/// commented line is not read as it.
#[test]
fn a_key_is_read_in_its_own_section_alone() {
    let file = read(
        "; written by the service\nkey = outside\n[other]\nkey = no\n[server]\nkey = k4\n# key = commented\n",
    );
    assert_eq!(file.get(Some("server"), "key"), Some("k4"));
    assert_eq!(file.get(None, "key"), Some("outside"));
    assert_eq!(file.get(Some("misc"), "key"), None);
    let settings: Vec<_> = file.settings().collect();
    assert_eq!(
        settings,
        [
            (None, "key", "outside"),
            (Some("other"), "key", "no"),
            (Some("server"), "key", "k4")
        ]
    );
}

#[test]
fn a_section_written_twice_is_one_and_the_last_setting_is_read() {
    let file = read("[a]\nk=1\n[b]\nk=2\n[ a ]\nk=3\n=no key\njust words\n[unclosed\n");
    assert_eq!(file.get(Some("a"), "k"), Some("3"));
    let sections: Vec<&str> = file.sections().collect();
    assert_eq!(sections, ["a", "b", "a"]);
}

#[test]
fn a_value_in_double_quotes_is_what_is_between_them() {
    let file = read(
        "a=\"x \\\"y\\\" \\\\z\"\nb=\"\\n stays\"\nc=\"not\" whole\nd=\"open\ne= spaced  \nf=\"\ng=\"ends \\\"\nh=\"\"\ni=\"a\\\n",
    );
    assert_eq!(file.get(None, "a"), Some("x \"y\" \\z"));
    assert_eq!(file.get(None, "b"), Some("\\n stays"));
    assert_eq!(file.get(None, "c"), Some("\"not\" whole"));
    assert_eq!(file.get(None, "d"), Some("\"open"));
    assert_eq!(file.get(None, "e"), Some("spaced"));
    assert_eq!(file.get(None, "f"), Some("\""));
    assert_eq!(file.get(None, "g"), Some("\"ends \\\""));
    assert_eq!(file.get(None, "h"), Some(""));
    assert_eq!(file.get(None, "i"), Some("\"a\\"));
}

#[test]
fn a_value_set_changes_its_own_bytes_and_keeps_the_spacing_before_it() {
    assert_eq!(
        set(QT, Some("Preferences"), "WebUI\\Port", "9090"),
        QT.replace("WebUI\\Port=8080", "WebUI\\Port=9090")
    );
    assert_eq!(
        set("[s]\nk = old ; no\r\n", Some("s"), "k", "new"),
        "[s]\nk = new\r\n"
    );
    assert_eq!(set("k=1\nk=2\n", None, "k", "3"), "k=1\nk=3\n");
}

#[test]
fn a_value_a_reader_would_take_otherwise_is_quoted() {
    for (value, spelled) in [
        ("plain", "plain"),
        ("@ByteArray(a:b)", "@ByteArray(a:b)"),
        ("", ""),
        (" lead", "\" lead\""),
        ("trail\t", "\"trail\t\""),
        ("a,b", "\"a,b\""),
        ("a;b", "\"a;b\""),
        ("a#b", "\"a#b\""),
        ("say \"hi\"", "\"say \\\"hi\\\"\""),
        ("C:\\x", "\"C:\\\\x\""),
    ] {
        let written = set("k=x\n", None, "k", value);
        assert_eq!(written, format!("k={spelled}\n"), "{value:?}");
        assert_eq!(read(&written).get(None, "k"), Some(value));
    }
}

#[test]
fn a_new_key_goes_after_the_last_setting_of_its_section() {
    assert_eq!(
        set(QT, Some("BitTorrent"), "Session\\Queue", "true"),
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
}

#[test]
fn a_new_key_in_no_section_goes_after_the_last_such_key_or_before_the_first_section() {
    assert_eq!(
        set("g=1\n[a]\nx=1\n", None, "h", "2"),
        "g=1\nh=2\n[a]\nx=1\n"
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
    assert_eq!(set("", Some("b"), "k", "1"), "[b]\nk=1\n");
}

#[test]
fn what_no_reader_would_read_back_is_refused() {
    let mut file = read("k=1\n");
    for (section, key, value, kind) in [
        (None, "k", "a\nb", "line_break"),
        (None, "a\rb", "v", "line_break"),
        (Some("s\n"), "k", "v", "line_break"),
        (None, "", "v", "key"),
        (None, " k", "v", "key"),
        (None, "a=b", "v", "key"),
        (None, "[k]", "v", "key"),
        (None, ";k", "v", "key"),
        (None, "#k", "v", "key"),
        (Some(""), "k", "v", "key"),
        (Some("s "), "k", "v", "key"),
    ] {
        let refused = file.set(section, key, value).map_err(|error| error.kind());
        assert_eq!(refused, Err(kind), "{section:?} {key:?} {value:?}");
    }
    assert_eq!(file.text(), "k=1\n");
}

#[test]
fn removing_a_key_drops_its_line_alone() {
    let mut file = read(QT);
    assert!(file.remove(Some("Preferences"), "WebUI\\Username"));
    assert_eq!(file.text(), QT.replace("WebUI\\Username=admin\n", ""));
    assert!(!file.remove(Some("Preferences"), "WebUI\\Username"));
    let mut file = read("a=1\r\nb=2");
    assert!(file.remove(None, "b"));
    assert_eq!(file.text(), "a=1");
    let mut file = read("b=2");
    assert!(file.remove(None, "b"));
    assert_eq!(file.text(), "");
}

#[test]
fn a_file_past_its_limits_is_refused_and_so_is_a_set_that_would_make_one() {
    let refused = Ini::read("a=1\nb=2\n", Limits::new().lines(1)).unwrap_err();
    assert_eq!(refused.kind(), "too_many_lines");
    let mut file = Ini::read("a=1\n", Limits::new().lines(1)).unwrap();
    assert_eq!(
        file.set(None, "b", "2").map_err(|error| error.kind()),
        Err("too_many_lines")
    );
    assert_eq!(file.text(), "a=1\n");
}

#[test]
fn nothing_shows_what_a_setting_says() {
    let file = read("[a]\nTOKEN=hunter2\n");
    assert_eq!(format!("{file:?}"), "Ini { sections: 1, settings: 1, .. }");
}
