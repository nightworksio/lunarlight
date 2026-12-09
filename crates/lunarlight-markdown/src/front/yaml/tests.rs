use super::*;

#[test]
fn every_text_value_under_keys_is_a_field_and_nothing_else() {
    let text = "title: Hello\nhero:\n  name: &x 'Kelp'\n  links: [a, b]\n  deeper: {c: \"d\"}\n\
        list:\n  - e\nalias: *x\nn: 12\nyes: no\nempty:\nlast: |\n  g\n";
    let mut found = fields(text, &Options::new()).expect("it is read");
    // The mappings are read from a list, and the caller puts the fields in
    // the order they are written.
    found.sort_by_key(|(_, _, at, _)| at.start);
    let shown: Vec<(String, &str, usize, Style)> = found
        .iter()
        .map(|(path, value, at, layout)| {
            assert_eq!(at.start, at.end, "{path:?} is placed at its start");
            let Layout::Inline(style) = layout else {
                panic!("{layout:?} is no YAML style")
            };
            (path.join("."), value.as_str(), at.start, *style)
        })
        .collect();
    let expected: Vec<(String, &str, usize, Style)> = [
        ("title", "Hello", 7, Style::Plain),
        ("hero.name", "Kelp", 30, Style::Single),
        ("hero.deeper.c", "d", 67, Style::Double),
        ("yes", "no", 105, Style::Plain),
        ("last", "g\n", 121, Style::Literal),
    ]
    .into_iter()
    .map(|(path, value, at, style)| (path.to_owned(), value, at, style))
    .collect();
    assert_eq!(shown, expected);
    assert_eq!(fields(" # a note\n", &Options::new()), Ok(Vec::new()));
    assert_eq!(fields("just text", &Options::new()), Ok(Vec::new()));
    assert_eq!(fields("- a: b", &Options::new()), Ok(Vec::new()));
}

#[test]
fn an_alias_to_a_key_or_a_mapping_is_no_field() {
    let text = "&k a: *k\nm: &m {b: c}\ncopy: *m\n";
    let mut found = fields(text, &Options::new()).expect("it is read");
    // The mappings are read from a list, and the caller puts the fields in
    // the order they are written.
    found.sort_by_key(|(_, _, at, _)| at.start);
    let paths: Vec<String> = found.iter().map(|(path, ..)| path.join(".")).collect();
    assert_eq!(paths, ["m.b"]);
}

#[test]
fn what_the_reader_refuses_is_refused_by_its_name() {
    for (text, kind, at) in [
        ("a: [", Kind::FrontMatter, 4),
        ("a: !t b", Kind::Yaml(lunarlight_yaml::Kind::Tag), 3),
        ("<<: {a: b}", Kind::Yaml(lunarlight_yaml::Kind::MergeKey), 0),
        (
            "a: b\na: c",
            Kind::Yaml(lunarlight_yaml::Kind::DuplicateKey),
            5,
        ),
        ("[a]: b", Kind::Yaml(lunarlight_yaml::Kind::Key), 0),
        (
            "a: 99999999999999999999",
            Kind::Yaml(lunarlight_yaml::Kind::Overflow),
            3,
        ),
        (
            "a: b\n...\n--- c",
            Kind::Yaml(lunarlight_yaml::Kind::Documents),
            9,
        ),
    ] {
        assert_eq!(fields(text, &Options::new()), Err((kind, at)), "{text:?}");
    }
    let tags = Options::new().tags(true);
    let found = fields("a: !t b\nc: !t\n", &tags).expect("tags are taken");
    let shown: Vec<(&str, usize)> = found
        .iter()
        .map(|(_, value, at, _)| (value.as_str(), at.start))
        .collect();
    assert_eq!(shown, [("b", 6), ("", 13)]);
}

#[test]
fn a_refusal_markdown_has_a_name_for_is_named_by_it() {
    for (reason, named) in [
        (lunarlight_yaml::Kind::Syntax, Kind::FrontMatter),
        (
            lunarlight_yaml::Kind::TooLarge { limit: 3 },
            Kind::TooLarge { limit: 3 },
        ),
        (
            lunarlight_yaml::Kind::TooDeep { limit: 2 },
            Kind::TooDeep { limit: 2 },
        ),
        (lunarlight_yaml::Kind::Empty, Kind::NoField),
        (lunarlight_yaml::Kind::NoPath, Kind::NoField),
        (lunarlight_yaml::Kind::Mismatch, Kind::NoField),
        (lunarlight_yaml::Kind::NotScalar, Kind::NoField),
        (
            lunarlight_yaml::Kind::Shared,
            Kind::Yaml(lunarlight_yaml::Kind::Shared),
        ),
        (
            lunarlight_yaml::Kind::TooMany { limit: 1 },
            Kind::Yaml(lunarlight_yaml::Kind::TooMany { limit: 1 }),
        ),
    ] {
        assert_eq!(kind(reason), named, "{reason:?}");
    }
}

#[test]
fn a_value_is_set_as_the_yaml_editor_writes_it() {
    let options = Options::new();
    assert_eq!(
        set("a: 'b'\nc: d # note\n", &["a"], "it's", &options),
        Ok("a: 'it''s'\nc: d # note\n".to_owned())
    );
    for (text, path, kind, at) in [
        ("a: b", &["c"][..], Kind::NoField, 0),
        ("a: [b]", &["a"], Kind::NoField, 3),
        ("a: b", &["a", "c"], Kind::NoField, 3),
        ("", &["a"], Kind::NoField, 0),
        (
            "a: &x b\nc: *x",
            &["a"],
            Kind::Yaml(lunarlight_yaml::Kind::Shared),
            3,
        ),
        ("a: [", &["a"], Kind::FrontMatter, 4),
    ] {
        assert_eq!(
            set(text, path, "e", &options),
            Err((kind, Some(at))),
            "{text:?} {path:?}"
        );
    }
}

#[test]
fn a_bound_only_what_would_be_written_passes_is_unwritable() {
    let tight = Options::new().limits(lunarlight_yaml::Limits::default().bytes(4).depth(2));
    assert_eq!(set("a: b", &["a"], "c", &tight), Ok("a: c".to_owned()));
    assert_eq!(
        set("a: b", &["a"], "cd", &tight),
        Err((Kind::Unwritable, None))
    );
    // A text past the bound already is refused for that, where it is.
    assert_eq!(
        set("a: bc", &["a"], "d", &tight),
        Err((Kind::TooLarge { limit: 4 }, Some(4)))
    );
    // Thirty-seven bytes whose values say forty-four, each alias counted.
    let text = "a: &x bbbbbbbbbb\nb: [*x, *x, *x]\nd: e";
    let roomy = Options::new().limits(lunarlight_yaml::Limits::default().bytes(44).depth(8));
    assert_eq!(
        set(text, &["d"], "f", &roomy),
        Ok(text.replace("d: e", "d: f"))
    );
    assert_eq!(
        set(text, &["d"], "ff", &roomy),
        Err((Kind::Unwritable, None))
    );
    let narrow = Options::new().limits(lunarlight_yaml::Limits::default().bytes(43).depth(8));
    assert!(matches!(
        set(text, &["d"], "f", &narrow),
        Err((
            Kind::Yaml(lunarlight_yaml::Kind::TooLong { limit: 43 }),
            Some(_)
        ))
    ));
}

#[test]
fn a_tagged_value_written_as_nothing_is_looked_for_up_to_the_next_key() {
    let tags = Options::new().tags(true);
    for (text, at) in [("x: !t\n'': c\n", 5), ("m:\n  a: !t\n'': c\n", 10)] {
        let found = fields(text, &tags).expect("it is read");
        let first: Vec<(usize, &Layout)> = found
            .iter()
            .filter(|(_, value, ..)| value.is_empty())
            .map(|(_, _, place, layout)| (place.start, layout))
            .collect();
        assert_eq!(first, [(at, &Layout::Inline(Style::Plain))], "{text:?}");
    }
}
