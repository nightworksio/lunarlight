use super::*;

fn front(text: &str) -> FrontMatter {
    FrontMatter::find(text).expect("it has front matter")
}

/// Each field as its path joined with dots, its value and its style.
fn read(text: &str) -> Vec<(String, String, Style)> {
    let fields = front(text)
        .fields(text, Limits::default())
        .expect("it is read");
    fields
        .iter()
        .map(|field| {
            assert_eq!(
                text.get(field.at()).map(str::is_empty),
                Some(false),
                "{field:?} is written somewhere"
            );
            (
                field.path().join("."),
                field.value().to_owned(),
                field.style(),
            )
        })
        .collect()
}

fn set(text: &str, path: &[&str], value: &str) -> Result<String, Error> {
    front(text).set(text, path, value, Limits::default())
}

fn kind(result: Result<impl std::fmt::Debug, Error>) -> Kind {
    result.expect_err("it is refused").reason()
}

#[test]
fn front_matter_is_found_between_its_fences() {
    for (text, language, whole, inner) in [
        ("---\na: b\n---\n# c\n", Language::Yaml, 0..12, 4..8),
        ("+++\na = 1\n+++", Language::Toml, 0..13, 4..9),
        ("---\n---\n", Language::Yaml, 0..7, 4..4),
        (
            "--- \t\r\na\r\n\r\n---\t\r\nb",
            Language::Yaml,
            0..16,
            7..10,
        ),
        ("---\ra\r---\r", Language::Yaml, 0..9, 4..5),
        ("\u{feff}---\na\n---\n", Language::Yaml, 3..12, 7..8),
        ("---\na\n+++\n---\n", Language::Yaml, 0..13, 4..9),
    ] {
        let found = front(text);
        assert_eq!(found.language(), language, "{text:?}");
        assert_eq!(found.whole(), whole, "{text:?}");
        assert_eq!(found.inner(), inner, "{text:?}");
    }
}

#[test]
fn without_both_fences_there_is_no_front_matter() {
    for text in [
        "",
        "---",
        "---\n",
        "---\na\n",
        "----\na\n----\n",
        "--\na\n--\n",
        "***\na\n***\n",
        " ---\na\n---\n",
        "a\n---\nb\n---\n",
        "---\na\n--- x\n",
        "+++\na\n---\n",
        "---x\n---\n",
        "\u{feff}\u{feff}---\n---\n",
    ] {
        assert_eq!(FrontMatter::find(text), None, "{text:?}");
    }
}

#[test]
fn every_text_value_of_yaml_is_a_field_by_its_keys() {
    let text = "---\ntitle: Hello\nhero:\n  name: 'Kelp'\n  other: \"x\"\n  tagline: >-\n    Folded\n    \
        text\nlist: [a, {title: b}]\ndescription: |\n  Literal\nn: 1\n---\n\n# Heading\n";
    assert_eq!(
        read(text),
        [
            ("title".to_owned(), "Hello".to_owned(), Style::Plain),
            ("hero.name".to_owned(), "Kelp".to_owned(), Style::Single),
            ("hero.other".to_owned(), "x".to_owned(), Style::Double),
            (
                "hero.tagline".to_owned(),
                "Folded text".to_owned(),
                Style::Folded
            ),
            (
                "description".to_owned(),
                "Literal\n".to_owned(),
                Style::Literal
            ),
            ("n".to_owned(), "1".to_owned(), Style::Plain),
        ]
    );
}

#[test]
fn what_is_not_under_keys_of_text_is_no_field() {
    let text = "---\nname: &x Kelp\ndescription: *x\n*x : y\n? [a]\n: b\n? {c: d}\n: e\nlist:\n  - f\n  - g: h\nlast: i\n---\n";
    assert_eq!(
        read(text),
        [
            ("name".to_owned(), "Kelp".to_owned(), Style::Plain),
            ("last".to_owned(), "i".to_owned(), Style::Plain),
        ]
    );
    assert_eq!(read("---\njust text\n---\n"), []);
}

#[test]
fn an_anchor_a_tag_or_a_comment_before_a_value_is_not_part_of_it() {
    let text = "---\na: &x !!str Kelp\nb: !t # note\n  'q'\nc: &y |\n  block\n---\n";
    let fields = front(text)
        .fields(text, Limits::default())
        .expect("it is read");
    let written: Vec<&str> = fields
        .iter()
        .map(|field| text.get(field.at()).expect("it is in the text"))
        .collect();
    assert_eq!(written, ["Kelp", "'q'", "|\n  block"]);
}

#[test]
fn every_string_of_toml_in_tables_is_a_field_by_its_keys() {
    let text = "+++\ntitle = \"Hello\"\nn = 1\nf = 1.5\nb = true\nd = 1979-05-27\ninline = { name = 'x' }\n\
        list = [\"a\", { b = \"c\" }]\n[hero]\nname = 'Kelp'\ntagline = \"\"\"\nMore\"\"\"\n\
        description = '''\r\nraw'''\n[[items]]\nname = \"skipped\"\n+++\n\nBody\n";
    assert_eq!(
        read(text),
        [
            ("title".to_owned(), "Hello".to_owned(), Style::Basic),
            (
                "inline.name".to_owned(),
                "x".to_owned(),
                Style::LiteralString
            ),
            (
                "hero.name".to_owned(),
                "Kelp".to_owned(),
                Style::LiteralString
            ),
            (
                "hero.tagline".to_owned(),
                "More".to_owned(),
                Style::MultilineBasic
            ),
            (
                "hero.description".to_owned(),
                "raw".to_owned(),
                Style::MultilineLiteral
            ),
        ]
    );
}

#[test]
fn front_matter_not_in_its_language_is_refused_where_it_goes_wrong() {
    for (text, at, line) in [
        ("---\ntitle: [\n---\n", 12, 2),
        ("+++\ntitle = \n+++\n", 12, 2),
        ("+++\n= 1\n+++\n", 4, 2),
        // The parser counts characters, and the place is in bytes.
        ("---\né: [\n---\n", 9, 2),
    ] {
        let error = front(text)
            .fields(text, Limits::default())
            .expect_err("it is refused");
        assert_eq!(error.reason(), Kind::FrontMatter, "{text:?}");
        assert_eq!((error.at(), error.line()), (at, line), "{text:?}");
    }
}

#[test]
fn front_matter_larger_or_deeper_than_the_limits_is_refused() {
    let text = "---\na: b\n---\n";
    let found = front(text);
    assert!(found.fields(text, Limits::new(4, 1)).is_ok());
    let error = found
        .fields(text, Limits::new(3, 1))
        .expect_err("it is refused");
    assert_eq!(error.reason(), Kind::TooLarge { limit: 3 });
    assert_eq!(error.at(), 7);

    for (text, depth, at) in [
        ("---\na:\n  b: [c]\n---\n", 2, 12),
        ("---\n- - x\n---\n", 1, 6),
        ("---\na: b\n---\n", 0, 4),
        ("+++\na = [[1]]\n+++\n", 2, 9),
        ("+++\na = [{ b = 1 }]\n+++\n", 2, 9),
        ("+++\n[a.b]\nc = 1\n+++\n", 2, 4),
        ("+++\na = { b = 1 }\n+++\n", 1, 8),
        ("+++\n+++\n", 0, 4),
    ] {
        let found = front(text);
        if depth > 0 {
            assert!(
                found.fields(text, Limits::new(1024, depth + 1)).is_ok(),
                "{text:?}"
            );
        }
        let error = found
            .fields(text, Limits::new(1024, depth))
            .map(|_| ())
            .expect_err(text);
        assert_eq!(error.reason(), Kind::TooDeep { limit: depth }, "{text:?}");
        assert_eq!(error.at(), at, "{text:?}");
    }
}

#[test]
fn a_field_is_written_as_the_value_was() {
    let yaml = "---\ntitle: Hello\nhero:\n  name: 'Kelp'\n  tagline: \"q\"\n\
        description: |\n  Line one\n  two\n---\nx\n";
    let mut written = yaml.to_owned();
    for (path, value) in [
        (&["title"][..], "Hallo: daar"),
        (&["hero", "name"][..], "Sea's"),
        (&["hero", "tagline"][..], "a\"b\\c\td\u{1}"),
        (&["description"][..], "Regel een\ntwee\n"),
    ] {
        written = set(&written, path, value).expect("it is written");
    }
    assert_eq!(
        written,
        "---\ntitle: \"Hallo: daar\"\nhero:\n  name: 'Sea''s'\n  tagline: \"a\\\"b\\\\c\\td\\u0001\"\n\
         description: |\n  Regel een\n  twee\n---\nx\n"
    );
    assert_eq!(
        set(yaml, &["title"], "Hallo").expect("it is written"),
        yaml.replace("Hello", "Hallo")
    );

    let toml = "+++\ntitle = \"Hello\"\ndescription = 'x'\n[hero]\nname = '''Kelp'''\n\
        tagline = \"\"\"\nMore\"\"\"\n+++\nx\n";
    let mut written = toml.to_owned();
    for (path, value) in [
        (&["title"][..], "Hallo \"daar\""),
        (&["description"][..], "it's"),
        (&["hero", "name"][..], "Sea"),
        (&["hero", "tagline"][..], "Meer"),
    ] {
        written = set(&written, path, value).expect("it is written");
    }
    assert_eq!(
        written,
        "+++\ntitle = \"Hallo \\\"daar\\\"\"\ndescription = \"it's\"\n[hero]\nname = '''Sea'''\n\
         tagline = \"\"\"\nMeer\"\"\"\n+++\nx\n"
    );
}

#[test]
fn a_plain_value_is_quoted_where_yaml_would_read_it_otherwise() {
    let text = "---\ntitle: Hello\n---\n";
    for (value, written) in [
        ("Hallo daar", "Hallo daar"),
        ("yes", "\"yes\""),
        ("1st", "\"1st\""),
        ("- a", "\"- a\""),
        ("a #b", "\"a #b\""),
        ("end:", "\"end:\""),
        (" a", "\" a\""),
        ("", "\"\""),
        ("a\u{7}", "\"a\\u0007\""),
        ("a\nb", "\"a\\nb\""),
    ] {
        assert_eq!(
            set(text, &["title"], value).expect("it is written"),
            format!("---\ntitle: {written}\n---\n"),
            "{value:?}"
        );
    }
}

#[test]
fn front_matter_is_written_in_its_own_style() {
    // A block keeps its line ends.
    let yaml = "---\nname: &x Kelp\ndescription: *x\ntitle: |\r\n  a\r\n  b\r\n---\r\n";
    assert_eq!(
        set(yaml, &["title"], "c\nd\n").expect("it is written"),
        yaml.replace("  a\r\n  b\r\n", "  c\r\n  d\r\n")
    );
    let yaml = "---\r\ntitle: |\r\n  a\r\nx: y\r\n---\r\n";
    assert_eq!(
        set(yaml, &["title"], "b\n").expect("it is written"),
        yaml.replace("  a", "  b")
    );
    // A value a block cannot hold as it is is written between quotes.
    assert_eq!(
        set(yaml, &["title"], "b").expect("it is written"),
        "---\r\ntitle: \"b\"\r\nx: y\r\n---\r\n"
    );
    // An anchor stays, and its aliases follow the value.
    let yaml = "---\nname: &x Kelp\ndescription: *x\n---\n";
    assert_eq!(
        set(yaml, &["name"], "Sea").expect("it is written"),
        "---\nname: &x Sea\ndescription: *x\n---\n"
    );
    let toml = "+++\ntitle = 'Hello'\ndescription = \"\"\"\nA\nB\"\"\"\nraw = '''a'''\n+++\n";
    assert_eq!(
        set(toml, &["title"], "Hallo").expect("it is written"),
        toml.replace("'Hello'", "'Hallo'")
    );
    assert_eq!(
        set(toml, &["description"], "C\nD").expect("it is written"),
        toml.replace("A\nB", "C\nD")
    );
    // What a literal string cannot hold is written between quotes.
    for (value, written) in [
        ("it's", "\"it's\""),
        ("a\nb", "\"a\\nb\""),
        ("a\u{1}", "\"a\\u0001\""),
    ] {
        assert_eq!(
            set(toml, &["title"], value).expect("it is written"),
            toml.replace("'Hello'", written),
            "{value:?}"
        );
    }
    for (value, written) in [
        ("b'''", "\"b'''\""),
        ("a\u{1}", "\"a\\u0001\""),
        ("c\nd", "'''c\nd'''"),
    ] {
        assert_eq!(
            set(toml, &["raw"], value).expect("it is written"),
            toml.replace("'''a'''", written),
            "{value:?}"
        );
    }
}

#[test]
fn a_value_that_is_the_same_leaves_every_byte() {
    let text = "---\ntitle:   \"Hello\"   # kept\n---\n";
    assert_eq!(set(text, &["title"], "Hello").expect("it is written"), text);
}

#[test]
fn a_value_that_would_change_another_field_or_the_fences_is_written_otherwise() {
    // In a flow mapping, a comma would end the value.
    let text = "---\na: {b: c, d: e}\n---\n";
    assert_eq!(
        set(text, &["a", "b"], "x, y").expect("it is written"),
        "---\na: {b: \"x, y\", d: e}\n---\n"
    );
    // A line of its own that is a fence would close the front matter.
    let text = "+++\na = \"\"\"\nb\"\"\"\n+++\n";
    assert_eq!(
        set(text, &["a"], "c\n+++\nd").expect("it is written"),
        "+++\na = \"\"\"\nc\n+++\nd\"\"\"\n+++\n"
            .replace("\"\"\"\nc\n+++\nd\"\"\"", "\"c\\n+++\\nd\"")
    );
}

#[test]
fn a_path_that_names_no_field_or_two_is_refused() {
    let text = "---\na: b\nc:\n  d: e\nlist: [f]\n---\n";
    for path in [&["x"][..], &["c"], &["a", "b"], &["d"], &["list"], &[]] {
        let error = set(text, path, "y").expect_err("it is refused");
        assert_eq!(error.reason(), Kind::NoField, "{path:?}");
        assert_eq!(error.at(), 0);
    }
    let text = "---\na: b\na: c\n---\n";
    let error = set(text, &["a"], "d").expect_err("it is refused");
    assert_eq!(error.reason(), Kind::DuplicateField);
    assert_eq!(error.at(), 12);
    assert_eq!(
        kind(set("---\na: [\n---\n", &["a"], "b")),
        Kind::FrontMatter
    );
}

#[test]
fn a_value_no_style_writes_as_itself_is_refused() {
    let text = "---\na: b\n---\n";
    // Every value can be written between double quotes, but not in a front
    // matter that may grow no larger.
    let tight = Limits::new(4, 2);
    assert!(front(text).set(text, &["a"], "c", tight).is_ok());
    let error = front(text)
        .set(text, &["a"], "cd", tight)
        .expect_err("it is refused");
    assert_eq!(error.reason(), Kind::Unwritable);
    assert_eq!(error.at(), 7);
}

#[test]
fn a_value_is_written_where_there_was_none() {
    for (text, written) in [
        ("---\na:\nb: c\n---\n", "---\na: x y\nb: c\n---\n"),
        ("---\na:\n---\n", "---\na: x y\n---\n"),
        // The space after it was there, and stays.
        ("---\na: \n---\n", "---\na: x y \n---\n"),
        (
            "---\na: !!str\nb: c\n---\n",
            "---\na: !!str x y\nb: c\n---\n",
        ),
        ("---\n{a: }\n---\n", "---\n{a: x y }\n---\n"),
        ("---\na: |\n---\n", "---\na: \"x y\"\n---\n"),
    ] {
        assert_eq!(
            set(text, &["a"], "x y").expect("it is written"),
            written,
            "{text:?}"
        );
    }
}

#[test]
fn a_document_is_blank_where_its_front_matter_is() {
    let text = "é---\r\na: €\n---\nb";
    assert_eq!(blanked(text, 2..17), "é   \r\n      \n   \nb");
    assert_eq!(blanked(text, 2..17).len(), text.len());
}

#[test]
fn a_path_is_the_keys_that_lead_to_a_field_in_order() {
    let field = Field {
        path: vec!["a".to_owned(), "b".to_owned()],
        value: String::new(),
        at: 0..0,
        layout: Layout::Inline(Style::Plain),
    };
    assert!(field.is(&["a", "b"]));
    assert!(!field.is(&["b", "a"]));
    assert!(!field.is(&["a"]));
    assert!(!field.is(&["a", "b", "c"]));
}

#[test]
fn a_field_prints_where_it_is_and_never_what_it_says() {
    let text = "---\napi:\n  token: hunter2\nnote: |\n  hunter3\n---\n";
    let toml = "+++\n[api]\nsecret = 'hunter4'\n+++\n";
    let mut fields = front(text)
        .fields(text, Limits::default())
        .expect("it is read");
    fields.extend(
        front(toml)
            .fields(toml, Limits::default())
            .expect("it is read"),
    );
    let printed: Vec<String> = fields.iter().map(|field| format!("{field:?}")).collect();
    assert_eq!(
        printed,
        [
            "Field { keys: 2, style: Plain, at: 18..25, .. }",
            "Field { keys: 1, style: Literal, at: 32..43, .. }",
            "Field { keys: 2, style: LiteralString, at: 19..28, .. }",
        ]
    );
    for field in &fields {
        for shown in [format!("{field:?}"), format!("{field:#?}")] {
            for secret in ["hunter", "api", "token", "note", "secret"] {
                assert!(!shown.contains(secret), "{shown} shows {secret}");
            }
        }
    }
}
