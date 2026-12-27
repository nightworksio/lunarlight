use super::*;
use crate::{Limits, source_of};

/// What is found in the catalog of these files, each its kind and its
/// sentence.
fn found(settings: &str, english: &str, dutch: Option<&str>) -> Vec<String> {
    let settings = format!("prefix = \"acme\"\n{settings}");
    let mut files = vec![(SETTINGS, settings.as_str()), (SOURCE, english)];
    files.extend(dutch.map(|dutch| ("nl.toml", dutch)));
    let catalog = Catalog::read(files, Limits::new()).unwrap();
    check(&catalog)
        .iter()
        .map(|finding| format!("{} {finding}", finding.kind().name()))
        .collect()
}

/// A message of English, with the arguments it declares.
fn english(message: &str, arguments: &str) -> String {
    format!("[a]\nnote = \"n\"\nmessage = '''{message}'''\n{arguments}\n")
}

/// A reviewed translation of `english`.
fn dutch(message: &str, english: &str) -> String {
    let source = source_of(english);
    format!("[a]\nmessage = '''{message}'''\nstate = \"reviewed\"\nsource = \"{source}\"\n")
}

const COUNT: &str = "arguments.n = { kind = \"whole\", shown = \"public\" }";

#[test]
fn a_whole_catalog_has_nothing_to_look_at() {
    let files = ".input {$n :integer}\n.match $n\none {{{$n} file}}\n* {{{$n} files}}";
    let bestanden = ".input {$n :integer}\n.match $n\none {{{$n} bestand}}\n* {{{$n} bestanden}}";
    let said = found("", &english(files, COUNT), Some(&dutch(bestanden, files)));
    assert_eq!(said, Vec::<String>::new());
}

#[test]
fn a_message_that_cannot_be_read_says_each_reason() {
    let said = found("", &english("{$ {$", ""), None);
    assert_ne!(said, Vec::<String>::new());
    for one in said {
        assert!(one.starts_with("bad_message en.toml: acme.a: "), "{one}");
    }
}

#[test]
fn what_a_message_lacks_in_its_language_is_found() {
    let polish = ".input {$n :integer}\n.match $n\none {{a}}\nfew {{b}}\n* {{c}}";
    assert_eq!(
        found("", &english(polish, COUNT), None),
        ["unsound en.toml: acme.a: unused category \"few\""]
    );
    assert_eq!(
        found("", &english("{#b}bold", ""), None),
        ["unsound en.toml: acme.a: unpaired markup \"b\""]
    );
}

#[test]
fn an_argument_is_declared_and_used_or_found() {
    assert_eq!(
        found("", &english("m", COUNT), None),
        ["unused_argument en.toml: acme.a: it declares $n and does not use it"]
    );
    assert_eq!(
        found("", &english("{$n} {$m}", COUNT), None),
        ["undeclared_argument en.toml: acme.a: it uses $m and does not declare it"]
    );
}

#[test]
fn a_function_for_another_kind_is_found_in_each_language() {
    let first = english("{$n :string}", COUNT);
    assert_eq!(
        found("", &first, None),
        ["misused_argument en.toml: acme.a: $n is a whole, which :string does not write"]
    );
    let said = found(
        "",
        &english("{$n}", COUNT),
        Some(&dutch("{$n :string}", "{$n}")),
    );
    assert_eq!(
        said,
        ["misused_argument nl.toml: acme.a: $n is a whole, which :string does not write",]
    );
    // In a declaration, and where it is written.
    let within = ".input {$n :date} {{{$n :time}}}";
    let said = found("", &english(within, COUNT), None);
    assert_eq!(
        said,
        [
            "misused_argument en.toml: acme.a: $n is a whole, which :date does not write",
            "misused_argument en.toml: acme.a: $n is a whole, which :time does not write",
        ]
    );
}

/// A variant is looked into as a message is, however many there are.
#[test]
fn a_function_for_another_kind_is_found_in_each_variant() {
    let files = ".input {$n :integer}\n.match $n\none {{{$n :date}}}\n* {{{$n :time}}}";
    let mut said = found("", &english(files, COUNT), None);
    said.sort();
    assert_eq!(
        said,
        [
            "misused_argument en.toml: acme.a: $n is a whole, which :date does not write",
            "misused_argument en.toml: acme.a: $n is a whole, which :time does not write",
        ]
    );
}

#[test]
fn a_translation_has_the_arguments_and_the_markup_of_its_english() {
    let text = "{#b}{$n}{/b}";
    let said = found("", &english(text, COUNT), Some(&dutch("{$m}", text)));
    assert_eq!(
        said,
        [
            "other_arguments nl.toml: acme.a: missing argument \"n\"",
            "other_arguments nl.toml: acme.a: unknown argument \"m\"",
            "other_arguments nl.toml: acme.a: missing markup \"b\"",
        ]
    );
}

#[test]
fn what_is_left_to_translate_is_no_fault() {
    let two = "[a]\nnote = \"n\"\nmessage = \"open\"\n[b]\nnote = \"n\"\nmessage = \"m\"\n";
    let nl = "[a]\nmessage = \"open\"\nstate = \"draft\"\nsource = \"old\"\n";
    let said = found("", two, Some(nl));
    let source = source_of("open");
    assert_eq!(
        said,
        [
            format!(
                "stale nl.toml: acme.a: the English was reworded after it was translated; its source is {source}"
            ),
            "draft nl.toml: acme.a: no reader of the language has approved it".to_owned(),
            "missing nl.toml: acme.b: nobody has translated it".to_owned(),
        ]
    );
    let work = [FindingKind::Stale, FindingKind::Missing, FindingKind::Draft];
    assert_eq!(work.map(FindingKind::is_fault), [false; 3]);
    let faults = [
        FindingKind::BadMessage,
        FindingKind::Unsound,
        FindingKind::UndeclaredArgument,
        FindingKind::UnusedArgument,
        FindingKind::MisusedArgument,
        FindingKind::OtherArguments,
        FindingKind::RetiredId,
        FindingKind::LostSuccessor,
        FindingKind::UnknownId,
        FindingKind::Unwritable,
    ];
    assert_eq!(faults.map(FindingKind::is_fault), [true; 10]);
    assert_eq!(FindingKind::Unwritable.name(), "unwritable");
}

#[test]
fn a_retired_id_is_never_said_again_and_leads_somewhere() {
    let retired = "[retired]\n\
                   a = { since = \"1\" }\n\
                   b = { since = \"1\", successor = \"c\" }\n\
                   c = { since = \"2\", successor = \"gone\" }\n\
                   d = { since = \"2\", successor = \"a\" }\n\
                   e = { since = \"2\", successor = \"open\" }\n";
    let open = "[a]\nnote = \"n\"\nmessage = \"m\"\n[open]\nnote = \"n\"\nmessage = \"m\"\n";
    assert_eq!(
        found(retired, open, None),
        [
            "retired_id en.toml: acme.a: the id is retired, and is never given to a message again",
            "lost_successor catalog.toml: acme.b: it names c as said in its place, which leads to no message",
            "lost_successor catalog.toml: acme.c: it names gone as said in its place, which leads to no message",
            "lost_successor catalog.toml: acme.d: it names a as said in its place, which leads to no message",
        ]
    );
}

#[test]
fn a_translation_of_no_message_says_what_is_said_in_its_place() {
    let retired = "[retired.old]\nsince = \"1\"\nsuccessor = \"a\"\n";
    let nl = format!(
        "{}[old]\nmessage = \"m\"\nstate = \"draft\"\nsource = \"\"\n\
         [never]\nmessage = \"m\"\nstate = \"draft\"\nsource = \"\"\n",
        dutch("m", "m")
    );
    assert_eq!(
        found(retired, &english("m", ""), Some(&nl)),
        [
            "unknown_id nl.toml: acme.old: the message is retired, and a is said in its place",
            "unknown_id nl.toml: acme.never: the catalog has no such message",
        ]
    );
}

#[test]
fn a_finding_is_read_by_its_parts() {
    let catalog = Catalog::read(
        [
            (SETTINGS, "prefix = \"acme\""),
            (SOURCE, &*english("m", COUNT)),
        ],
        Limits::new(),
    )
    .unwrap();
    let [finding] = &check(&catalog)[..] else {
        panic!("one finding");
    };
    assert_eq!(
        (finding.kind(), finding.file(), finding.id(), finding.what()),
        (
            FindingKind::UnusedArgument,
            SOURCE,
            "acme.a",
            "it declares $n and does not use it"
        )
    );
}
