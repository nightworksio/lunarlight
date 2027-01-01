use super::*;

/// Each setting `text` writes, as its section, subsection, key and value.
fn read(text: &str) -> Vec<(String, Option<String>, String, Option<String>)> {
    let (headers, settings) = settings(text, Limits::new()).unwrap();
    settings
        .into_iter()
        .map(|setting| {
            let header = setting
                .header
                .map(|at| headers[at].clone())
                .unwrap_or_default();
            (
                header.section,
                header.subsection,
                setting.key,
                setting.value,
            )
        })
        .collect()
}

fn one(
    section: &str,
    subsection: Option<&str>,
    key: &str,
    value: Option<&str>,
) -> (String, Option<String>, String, Option<String>) {
    (
        section.to_owned(),
        subsection.map(str::to_owned),
        key.to_owned(),
        value.map(str::to_owned),
    )
}

/// The kind of the refusal of `text`, the byte it names and its line.
fn refused(text: &str) -> (&'static str, usize, usize) {
    let error = settings(text, Limits::new()).err().unwrap();
    (error.kind(), error.at(), error.line())
}

#[test]
fn a_section_s_name_is_any_case_and_a_quoted_subsection_its_own() {
    assert_eq!(
        read("[Remote \"Origin\"]\n\tURL = a\n"),
        [one("remote", Some("Origin"), "url", Some("a"))]
    );
    assert_eq!(
        read("[remote.Origin]\nurl = a\n"),
        [one("remote", Some("origin"), "url", Some("a"))],
        "the older form holds its subsection in lower case"
    );
    assert_eq!(
        read("[a.b \"c\"]\nk\n[x.]\nk\n"),
        [
            one("a", Some("b.c"), "k", None),
            one("x", Some(""), "k", None)
        ]
    );
    assert_eq!(
        read("[s \t \"q\\\"u\\\\o\\te\"]\nk\n"),
        [one("s", Some("q\"u\\ote"), "k", None)],
        "a backslash before any character is that character"
    );
    assert_eq!(
        read("[core] bare = true\n"),
        [one("core", None, "bare", Some("true"))]
    );
    assert_eq!(read("[core]# a note\nk\n"), [one("core", None, "k", None)]);
    assert_eq!(read("[a-1]\nk\n"), [one("a-1", None, "k", None)]);
}

#[test]
fn a_header_git_does_not_read_is_refused_at_its_last_byte() {
    for (text, at, line) in [
        ("[core\n", 5, 1),
        ("[core", 4, 1),
        ("\n[]\n", 2, 2),
        ("[co re]\n", 4, 1),
        ("[core \"x]\n", 9, 1),
        ("[core \"x\n", 8, 1),
        ("[core \"x\\\n\"]\n", 9, 1),
        ("[core \"x\\", 8, 1),
        ("[core \"x\" ]\n", 9, 1),
        ("[core \"x\"", 8, 1),
        ("[core x]\n", 6, 1),
        ("[core\n\"x\"]\n", 5, 1),
        ("[core ", 5, 1),
        ("[ \"x\"]\n", 5, 1),
        ("[co_re]\n", 3, 1),
        ("[é]\n", 1, 1),
        ("\u{feff}[core", 7, 1),
    ] {
        assert_eq!(refused(text), ("header", at, line), "{text:?}");
    }
}

#[test]
fn a_value_is_read_as_git_reads_one() {
    let value = |written: &str| {
        let text = format!("[s]\nk ={written}\n");
        read(&text).pop().unwrap().3
    };
    assert_eq!(value(" a b  ").as_deref(), Some("a b"));
    assert_eq!(value("\ta\t\tb\t").as_deref(), Some("a\t\tb"));
    assert_eq!(value(" \" a \" ").as_deref(), Some(" a "));
    assert_eq!(value(" a\" b\"c ").as_deref(), Some("a bc"));
    assert_eq!(value(" a # b").as_deref(), Some("a"));
    assert_eq!(value(" a ; b").as_deref(), Some("a"));
    assert_eq!(value(" \"a # b\" ; c").as_deref(), Some("a # b"));
    assert_eq!(
        value(" \\t\\n\\b\\\\\\\"").as_deref(),
        Some("\t\n\u{8}\\\"")
    );
    assert_eq!(value("").as_deref(), Some(""));
    assert_eq!(value("  ").as_deref(), Some(""));
    assert_eq!(value("\"\"").as_deref(), Some(""));
    assert_eq!(value(" é ü ").as_deref(), Some("é ü"));
    assert_eq!(value(" a \\\n  b ").as_deref(), Some("a   b"));
    assert_eq!(value(" a\\\r\nb").as_deref(), Some("ab"));
    assert_eq!(
        value(" a\rb").as_deref(),
        Some("a\rb"),
        "a lone \\r is white space, kept inside a value"
    );
    assert_eq!(value(" a \r ").as_deref(), Some("a"));
    assert_eq!(read("[s]\nk = a\\").pop().unwrap().3.as_deref(), Some("a"));
}

#[test]
fn a_name_alone_has_no_value() {
    assert_eq!(
        read("[s]\n  k  \nl\t\n[t]m"),
        [
            one("s", None, "k", None),
            one("s", None, "l", None),
            one("t", None, "m", None)
        ]
    );
}

#[test]
fn a_name_git_does_not_read_is_refused() {
    assert_eq!(refused("[s]\nk # note\n"), ("key", 6, 2));
    assert_eq!(refused("[s]\n1k = a\n"), ("key", 4, 2));
    assert_eq!(refused("[s]\nk_1 = a\n"), ("key", 5, 2));
    assert_eq!(refused("[s]\nk\r= a\n"), ("key", 5, 2));
    assert_eq!(refused("[s]\n\n= a\n"), ("key", 5, 3));
    assert_eq!(refused("[s]\nk.x = a\n"), ("key", 5, 2));
}

#[test]
fn a_value_git_does_not_read_is_refused() {
    assert_eq!(refused("[s]\nk = \\x\n"), ("escape", 9, 2));
    assert_eq!(refused("[s]\nk = \"a\n"), ("unclosed", 10, 2));
    assert_eq!(refused("[s]\nk = \"a"), ("unclosed", 9, 2));
    assert_eq!(refused("[s]\nk = \"a\\\nb\n"), ("unclosed", 13, 3));
    assert_eq!(
        read("[s]\nk = a # \"\n").pop().unwrap().3.as_deref(),
        Some("a"),
        "a quote in a comment opens nothing"
    );
}

#[test]
fn comments_blank_lines_and_a_byte_order_mark_are_passed_over() {
    assert_eq!(
        read("\u{feff}# a\n; b\n\n  \t\n[s]\n\tk = v ; c\n\t# d\n"),
        [one("s", None, "k", Some("v"))]
    );
    assert_eq!(
        read("[s]\r\nk = v\r\nl = w"),
        [
            one("s", None, "k", Some("v")),
            one("s", None, "l", Some("w"))
        ]
    );
    assert_eq!(read(""), []);
    assert_eq!(
        read("k = v\n"),
        [one("", None, "k", Some("v"))],
        "a setting before any section is kept"
    );
}

#[test]
fn each_setting_knows_its_line() {
    let (_, entries) = settings("[s]\n\nk = \\\n a\nl\r\nm", Limits::new()).unwrap();
    let lines: Vec<usize> = entries.iter().map(|entry| entry.line).collect();
    assert_eq!(lines, [3, 5, 6]);
    assert_eq!(refused("[s]\r\n\r\nk = \"\r\n"), ("unclosed", 12, 3));
}

#[test]
fn a_file_is_held_to_its_most_bytes() {
    let text = "[s]\nk = v\n";
    assert!(settings(text, Limits::new().bytes(text.len())).is_ok());
    let error = settings(text, Limits::new().bytes(text.len() - 1))
        .err()
        .unwrap();
    assert_eq!(
        (error.reason(), error.at(), error.line()),
        (
            Kind::TooLarge {
                most: text.len() - 1
            },
            text.len() - 1,
            2
        ),
        "refused at the first byte past the bound, the last line end"
    );
}

#[test]
fn a_header_is_held_once_for_every_setting_under_it() {
    // A long subsection over many short settings, as a file can be written
    // to make a copy for each setting cost its length that many times.
    let long = "x".repeat(4096);
    let text = format!("[a \"{long}\"]\n{}", "b\n".repeat(1000));
    let (headers, settings) = settings(&text, Limits::new()).unwrap();
    assert_eq!(headers.len(), 1);
    assert_eq!(headers[0].subsection.as_deref(), Some(long.as_str()));
    assert_eq!(settings.len(), 1000);
    assert!(settings.iter().all(|setting| setting.header == Some(0)));
}

#[test]
fn a_header_is_kept_only_once_a_setting_is_under_it() {
    let (headers, held) = settings("k\n[a]\n[b]\nk\nk\n[c]\n", Limits::new()).unwrap();
    assert_eq!(headers.len(), 1);
    assert_eq!(
        (headers[0].section.as_str(), &headers[0].subsection),
        ("b", &None)
    );
    let under: Vec<Option<usize>> = held.iter().map(|setting| setting.header).collect();
    assert_eq!(under, [None, Some(0), Some(0)]);
    let (headers, held) = settings("[a]\nk\n[b]\nk\n", Limits::new()).unwrap();
    assert_eq!(headers.len(), 2);
    let under: Vec<Option<usize>> = held.iter().map(|setting| setting.header).collect();
    assert_eq!(under, [Some(0), Some(1)]);
}
