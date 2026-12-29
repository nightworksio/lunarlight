use super::*;
use crate::SETTINGS;

fn read(text: &str) -> Result<Settings, Error> {
    let file = File {
        name: SETTINGS,
        text,
    };
    Settings::read(file, Limits::new())
}

fn refused(text: &str) -> String {
    read(text).unwrap_err().with_path().to_string()
}

#[test]
fn the_settings_say_what_is_written_and_what_is_retired() {
    let settings = read(
        "prefix = \"acme\"\n\
         [[written]]\nlanguage = \"rust\"\nfile = \"a.rs\"\n\
         [[written]]\nlanguage = \"typescript\"\nfile = \"a.ts\"\ngroups = [\"tag\"]\n\
         without = [\"tag.long\"]\n\
         [[written]]\nlanguage = \"python\"\nfile = \"a.py\"\n\
         [[written]]\nlanguage = \"go\"\nfile = \"a/a.go\"\n\
         [[written]]\nlanguage = \"swift\"\nfile = \"A.swift\"\n\
         [[written]]\nlanguage = \"java\"\nfile = \"src/main/java/a/A.java\"\n\
         [retired.\"tag.gone\"]\nsince = \"0.2.0\"\n\
         [retired.\"tag.big\"]\nsince = \"0.1.0\"\nsuccessor = \"tag.long\"\n\
         [apart.\"tag.empty\"]\nfrom = \"name.empty\"\nbecause = \"A tag takes no article.\"\n",
    )
    .unwrap();
    let written: Vec<_> = settings
        .written()
        .iter()
        .map(|one| (one.target(), one.file(), one.groups().to_vec()))
        .collect();
    assert_eq!(
        written,
        [
            (Target::Rust, "a.rs", Vec::new()),
            (Target::TypeScript, "a.ts", vec!["tag".to_owned()]),
            (Target::Python, "a.py", Vec::new()),
            (Target::Go, "a/a.go", Vec::new()),
            (Target::Swift, "A.swift", Vec::new()),
            (Target::Java, "src/main/java/a/A.java", Vec::new()),
        ]
    );
    let without: Vec<Vec<String>> = settings
        .written()
        .iter()
        .map(|one| one.without().to_vec())
        .collect();
    assert_eq!(without[..2], [Vec::new(), vec!["tag.long".to_owned()]]);
    let retired: Vec<_> = settings
        .retired()
        .map(|(id, retired)| (id, retired.since(), retired.successor()))
        .collect();
    assert_eq!(
        retired,
        [
            ("tag.big", "0.1.0", Some("tag.long")),
            ("tag.gone", "0.2.0", None),
        ]
    );
    assert!(settings.is_retired("tag.gone"));
    assert!(!settings.is_retired("tag.long"));
    let apart: Vec<_> = settings
        .apart()
        .map(|(id, apart)| (id, apart.from(), apart.because()))
        .collect();
    assert_eq!(
        apart,
        [("tag.empty", "name.empty", "A tag takes no article.")]
    );
}

#[test]
fn a_successor_is_followed_past_each_that_was_retired_after() {
    let settings = read(
        "prefix = \"acme\"\n[retired]\n\
         a = { since = \"1\", successor = \"b\" }\n\
         b = { since = \"2\", successor = \"c\" }\n\
         c = { since = \"3\", successor = \"d\" }\n\
         e = { since = \"1\", successor = \"f\" }\n\
         f = { since = \"2\" }\n\
         g = { since = \"1\", successor = \"h\" }\n\
         h = { since = \"2\", successor = \"g\" }\n",
    )
    .unwrap();
    let followed = ["a", "b", "c", "d", "e", "f", "g"].map(|id| settings.successor(id));
    assert_eq!(
        followed,
        [Some("d"), Some("d"), Some("d"), None, None, None, None]
    );
}

#[test]
fn a_message_is_behind_the_features_of_every_group_it_is_in() {
    let settings = read(
        "prefix = \"acme\"\n[features]\n\
         a = [\"one\"]\n\"a.b\" = [\"two\", \"one\"]\nc = [\"three\"]\n",
    )
    .unwrap();
    assert_eq!(settings.features("a.x"), ["one"]);
    assert_eq!(settings.features("a.b"), ["one", "two"]);
    assert_eq!(settings.features("a.b.c"), ["one", "two"]);
    assert_eq!(settings.features("ab.c"), Vec::<&str>::new());
    assert_eq!(settings.features("b"), Vec::<&str>::new());
}

#[test]
fn a_message_is_a_sentence_where_a_group_it_is_in_is_one() {
    let settings = read("prefix = \"acme\"\nsentences = [\"told\", \"sent.what\"]").unwrap();
    assert_eq!(settings.sentences(), ["told", "sent.what"]);
    let ids = ["told.a", "told", "sent.what", "sent.why", "tolder.a"];
    let sentences = ids.map(|id| settings.is_sentence(id));
    assert_eq!(sentences, [true, true, true, false, false]);
}

#[test]
fn settings_that_are_not_written_so_are_refused_at_their_line() {
    let refusals = [
        (
            "",
            "catalog.toml:1: prefix: this key is needed and not there",
        ),
        (
            "prefix = \"Acme\"",
            "catalog.toml:1: prefix: this is no name of a part of an id or of an argument",
        ),
        (
            "prefix = \"a\"\nprefixes = 1",
            "catalog.toml:2: prefixes: nothing reads this key here",
        ),
        (
            "prefix = \"a\"\nsentences = \"told\"",
            "catalog.toml:2: sentences: the value is of another type than its key takes",
        ),
        (
            "prefix = \"a\"\nwritten = 1",
            "catalog.toml:2: written: the value is of another type than its key takes",
        ),
        (
            "prefix = \"a\"\n[features]\na = \"one\"",
            "catalog.toml:3: features.a: the value is of another type than its key takes",
        ),
        (
            "prefix = \"a\"\n[features]\na = [1]",
            "catalog.toml:3: features.a: the value is of another type than its key takes",
        ),
        (
            "prefix = \"a\"\n[[written]]\nlanguage = \"php\"\nfile = \"a\"",
            "catalog.toml:3: written.0.language: the word is none of those its key takes",
        ),
        (
            "prefix = \"a\"\n[[written]]\nlanguage = \"rust\"\nfile = \"a\"\nto = \"b\"",
            "catalog.toml:5: written.0.to: nothing reads this key here",
        ),
        (
            "prefix = \"a\"\n[retired.b]\nsince = \"1\"\nnext = \"c\"",
            "catalog.toml:4: retired.b.next: nothing reads this key here",
        ),
        (
            "prefix = \"a\"\n[retired]\nb = 1",
            "catalog.toml:3: retired.b: the value is of another type than its key takes",
        ),
        (
            "prefix = \"a\"\n[apart.b]\nfrom = \"c.b\"\nwith = \"d\"",
            "catalog.toml:4: apart.b.with: nothing reads this key here",
        ),
    ];
    for (text, said) in refusals {
        assert_eq!(refused(text), said);
    }
}

#[test]
fn a_file_of_code_is_written_once() {
    let both = |one: &str, other: &str| {
        read(&format!(
            "prefix = \"a\"\n[[written]]\nlanguage = \"rust\"\nfile = \"{one}\"\n\
             [[written]]\nlanguage = \"typescript\"\nfile = \"{other}\""
        ))
        .map(|settings| settings.written().len())
    };
    for (one, other) in [
        ("src/a.rs", "src/a.rs"),
        ("src/a.rs", "./src//a.rs"),
        ("src/b/../a.rs", "src/a.rs"),
        ("../../web/a.ts", "../../web/b/../a.ts"),
    ] {
        assert_eq!(
            both(one, other).unwrap_err().with_path().to_string(),
            "catalog.toml:7: written.1.file: the code of another entry is written to this file"
        );
    }
    for (one, other) in [
        ("src/a.rs", "a.rs"),
        ("../a.rs", "../../a.rs"),
        ("a", "../a"),
        ("a.rs", "../../a.rs"),
    ] {
        assert_eq!(both(one, other), Ok(2), "{one} {other}");
    }
}

#[test]
fn a_target_is_found_by_its_word() {
    assert_eq!(
        Target::ALL.map(Target::name),
        ["rust", "typescript", "python", "go", "swift", "java"]
    );
    assert_eq!(Target::named("typescript"), Some(Target::TypeScript));
}
