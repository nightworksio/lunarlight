use super::*;

fn front(text: &str) -> FrontMatter {
    FrontMatter::find(text).expect("it has front matter")
}

/// Options of no other limits than `bytes` and `depth`.
fn within(bytes: usize, depth: usize) -> Options {
    Options::new().limits(Limits::default().bytes(bytes).depth(depth))
}

/// Each field as its path joined with dots, its value and its style.
fn read(text: &str) -> Vec<(String, String, Style)> {
    let fields = front(text)
        .fields(text, &Options::new())
        .expect("it is read");
    fields
        .iter()
        .map(|field| {
            assert!(
                text.get(field.at()..).is_some_and(|rest| !rest.is_empty()),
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
    front(text).set(text, path, value, &Options::new())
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
        text\nlist: [a, {title: b}]\ndescription: |\n  Literal\nn: 1\nyes: no\n---\n\n# Heading\n";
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
            // The core schema reads `no` as text, and `1` as no text.
            ("yes".to_owned(), "no".to_owned(), Style::Plain),
        ]
    );
}

#[test]
fn what_is_no_text_under_keys_alone_is_no_field() {
    let text = "---\nname: &x Kelp\ndescription: *x\nlist:\n  - f\n  - g: h\nn: 1\nb: true\nf: 1.5\nempty:\nnull: ~\nlast: i\n---\n";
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
    let text = "---\na: &x !!str Kelp\nb: !t # note\n  'q'\nc: &y |\n  block\nd: !t\n---\n";
    let fields = front(text)
        .fields(text, &Options::new().yaml_tags())
        .expect("it is read");
    let written: Vec<&str> = fields
        .iter()
        .map(|field| text.get(field.at()..).expect("it is in the text"))
        .collect();
    assert_eq!(
        written,
        [
            "Kelp\nb: !t # note\n  'q'\nc: &y |\n  block\nd: !t\n---\n",
            "'q'\nc: &y |\n  block\nd: !t\n---\n",
            "|\n  block\nd: !t\n---\n",
            "\n---\n",
        ]
    );
}

#[test]
fn what_lunarlight_yaml_refuses_is_refused_where_it_is_in_the_document() {
    for (text, kind, at, line) in [
        (
            "---\na: !t b\n---\n",
            Kind::Yaml(lunarlight_yaml::Kind::Tag),
            7,
            2,
        ),
        (
            "---\na: b\n<<: {c: d}\n---\n",
            Kind::Yaml(lunarlight_yaml::Kind::MergeKey),
            9,
            3,
        ),
        (
            "---\na: b\na: c\n---\n",
            Kind::Yaml(lunarlight_yaml::Kind::DuplicateKey),
            9,
            3,
        ),
        (
            "---\n? [a]\n: b\n---\n",
            Kind::Yaml(lunarlight_yaml::Kind::Key),
            6,
            2,
        ),
    ] {
        let error = front(text)
            .fields(text, &Options::new())
            .expect_err("it is refused");
        assert_eq!(error.reason(), kind, "{text:?}");
        assert_eq!((error.at(), error.line()), (at, line), "{text:?}");
    }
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
        // A value written without quotes is spelt as TOML spells one.
        ("+++\nn = 012\n+++\n", 8, 2),
        ("+++\ntitle = 'a'\nd = 1979-13-01\n+++\n", 20, 3),
        ("+++\nlist = [1, 2.]\n+++\n", 15, 2),
        ("+++\n[hero]\nat = 07:32:00Z\n+++\n", 16, 3),
        // One spelt as none is refused before what nests too deep is.
        ("+++\na = { b = { c = 1__0 } }\n+++\n", 20, 2),
        // The parser counts characters, and the place is in bytes.
        ("---\né: [\n---\n", 9, 2),
    ] {
        let error = front(text)
            .fields(text, &Options::new())
            .expect_err("it is refused");
        assert_eq!(error.reason(), Kind::FrontMatter, "{text:?}");
        assert_eq!((error.at(), error.line()), (at, line), "{text:?}");
    }
}

#[test]
fn front_matter_larger_or_deeper_than_the_limits_is_refused() {
    let text = "---\na: b\n---\n";
    let found = front(text);
    assert!(found.fields(text, &within(4, 1)).is_ok());
    let error = found
        .fields(text, &within(3, 1))
        .expect_err("it is refused");
    assert_eq!(error.reason(), Kind::TooLarge { limit: 3 });
    assert_eq!(error.at(), 7);

    for (text, depth, at) in [
        ("---\na:\n  b: [c]\n---\n", 2, 12),
        ("---\n- - x\n---\n", 1, 6),
        ("---\na: b\n---\n", 0, 4),
        ("+++\na = [[1]]\n+++\n", 2, 9),
        ("+++\na = [{ b = 1 }]\n+++\n", 2, 9),
        // A table a header opens is where its key names it.
        ("+++\n[a.b]\nc = 1\n+++\n", 2, 7),
        ("+++\na = { b = 1 }\n+++\n", 1, 8),
        ("+++\n+++\n", 0, 4),
    ] {
        let found = front(text);
        if depth > 0 {
            assert!(
                found.fields(text, &within(1024, depth + 1)).is_ok(),
                "{text:?}"
            );
        }
        let error = found
            .fields(text, &within(1024, depth))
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
        "---\ntitle: 'Hallo: daar'\nhero:\n  name: 'Sea''s'\n  tagline: \"a\\\"b\\\\c\\td\\x01\"\n\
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
        // The core schema reads these as text, as written.
        ("yes", "yes"),
        ("1st", "1st"),
        ("12", "'12'"),
        ("true", "'true'"),
        ("~", "'~'"),
        ("- a", "'- a'"),
        ("a #b", "'a #b'"),
        ("end:", "'end:'"),
        (" a", "' a'"),
        ("", "''"),
        ("a\u{7}", "\"a\\a\""),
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
    // A block is written over by a block, its lines ending as the text's
    // do, as `lunarlight-yaml` writes it.
    let yaml = "---\r\ntitle: |\r\n  a\r\nx: y\r\n---\r\n";
    assert_eq!(
        set(yaml, &["title"], "b\n").expect("it is written"),
        "---\r\ntitle: |\r\n  b\r\nx: y\r\n---\r\n"
    );
    assert_eq!(
        set(yaml, &["title"], "b").expect("it is written"),
        "---\r\ntitle: |-\r\n  b\r\nx: y\r\n---\r\n"
    );
    // A value an alias names would change with it, and is not set.
    let yaml = "---\nname: &x Kelp\ndescription: *x\n---\n";
    let error = set(yaml, &["name"], "Sea").expect_err("it is refused");
    assert_eq!(error.reason(), Kind::Yaml(lunarlight_yaml::Kind::Shared));
    assert_eq!(error.at(), 10);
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
        // A line end right after `'''` is no part of the value.
        ("\nc", "\"\\nc\""),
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
    for text in [
        "---\ntitle:   \"Hello\"   # kept\n---\n",
        "+++\ntitle =   'Hello'   # kept\n+++\n",
    ] {
        assert_eq!(set(text, &["title"], "Hello").expect("it is written"), text);
    }
}

#[test]
fn a_value_that_would_change_another_field_or_the_fences_is_written_otherwise() {
    // In a flow mapping, a comma would end the value.
    let text = "---\na: {b: c, d: e}\n---\n";
    assert_eq!(
        set(text, &["a", "b"], "x, y").expect("it is written"),
        "---\na: {b: 'x, y', d: e}\n---\n"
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
fn a_yaml_block_set_to_nothing_reads_back_as_nothing_whatever_line_follows_it() {
    // A tab is no indentation, so the line after the block holds
    // something, a space deep: a block of no lines would be read from it.
    let text = "---\na: >\n  x\n \t\n---\nBody\n";
    let written = set(text, &["a"], "").expect("it is written");
    assert_eq!(written, "---\na: ''\n \t\n---\nBody\n");
    let values: Vec<String> = read(&written)
        .into_iter()
        .map(|(_, value, _)| value)
        .collect();
    assert_eq!(values, [String::new()]);
}

#[test]
fn a_path_that_names_no_field_is_refused() {
    let text = "---\na: b\nc:\n  d: e\nlist: [f]\n---\n";
    for (path, at) in [
        (&["x"][..], 4),
        (&["c"], 14),
        (&["a", "b"], 7),
        (&["d"], 4),
        (&["list"], 25),
        (&[], 4),
    ] {
        let error = set(text, path, "y").expect_err("it is refused");
        assert_eq!(error.reason(), Kind::NoField, "{path:?}");
        assert_eq!(error.at(), at, "{path:?}");
    }
    assert_eq!(
        kind(set("---\n# a note\n---\n", &["a"], "b")),
        Kind::NoField
    );
    let error = set("+++\na = 1\n+++\n", &["a"], "b").expect_err("it is refused");
    assert_eq!((error.reason(), error.at()), (Kind::NoField, 0));
    let error = set("---\na: b\na: c\n---\n", &["a"], "d").expect_err("it is refused");
    assert_eq!(
        (error.reason(), error.at()),
        (Kind::Yaml(lunarlight_yaml::Kind::DuplicateKey), 9)
    );
    assert_eq!(
        kind(set("---\na: [\n---\n", &["a"], "b")),
        Kind::FrontMatter
    );
    assert_eq!(
        kind(front("---\na: b\n---\n").set("---\na: b\n---\n", &["a"], "c", &within(3, 2))),
        Kind::TooLarge { limit: 3 }
    );
}

#[test]
fn a_value_no_style_writes_as_itself_is_refused() {
    // Every value can be written between double quotes, but not in a front
    // matter that may grow no larger.
    let tight = within(4, 2);
    for (text, at) in [("---\na: b\n---\n", 7), ("---\na: 1\n---\n", 4)] {
        assert!(front(text).set(text, &["a"], "c", &tight).is_ok());
        let error = front(text)
            .set(text, &["a"], "cd", &tight)
            .expect_err("it is refused");
        assert_eq!(
            (error.reason(), error.at()),
            (Kind::Unwritable, at),
            "{text:?}"
        );
    }
    let toml = "+++\na='b'\n+++\n";
    let tight = within(5, 2);
    assert!(front(toml).set(toml, &["a"], "c", &tight).is_ok());
    let error = front(toml)
        .set(toml, &["a"], "cd", &tight)
        .expect_err("it is refused");
    assert_eq!((error.reason(), error.at()), (Kind::Unwritable, 6));
}

#[test]
fn a_value_is_written_where_there_was_none() {
    for (text, written) in [
        ("---\na:\nb: c\n---\n", "---\na: x y\nb: c\n---\n"),
        ("---\na:\n---\n", "---\na: x y\n---\n"),
        // The space after it was there, and stays.
        ("---\na: \n---\n", "---\na: x y \n---\n"),
        ("---\n{a: }\n---\n", "---\n{a: x y }\n---\n"),
        // A block of no lines stays a block, its line a step deeper.
        ("---\na: |\n---\n", "---\na: |-\n  x y\n---\n"),
    ] {
        assert_eq!(
            set(text, &["a"], "x y").expect("it is written"),
            written,
            "{text:?}"
        );
    }
    // A tag is taken only where it is asked for, and a value set over a
    // tagged one takes the place of its tag.
    let text = "---\na: !!str\nb: c\n---\n";
    assert_eq!(
        kind(set(text, &["a"], "x y")),
        Kind::Yaml(lunarlight_yaml::Kind::Tag)
    );
    assert_eq!(
        front(text).set(text, &["a"], "x y", &Options::new().yaml_tags()),
        Ok("---\na: x y\nb: c\n---\n".to_owned())
    );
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
        span: 0..0,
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
        .fields(text, &Options::new())
        .expect("it is read");
    fields.extend(
        front(toml)
            .fields(toml, &Options::new())
            .expect("it is read"),
    );
    let printed: Vec<String> = fields.iter().map(|field| format!("{field:?}")).collect();
    assert_eq!(
        printed,
        [
            "Field { keys: 2, style: Plain, at: 18, .. }",
            "Field { keys: 1, style: Literal, at: 32, .. }",
            "Field { keys: 2, style: LiteralString, at: 19, .. }",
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
