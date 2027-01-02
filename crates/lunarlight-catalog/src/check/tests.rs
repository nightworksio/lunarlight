use std::fmt::Write as _;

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

#[test]
fn a_function_is_held_to_the_kind_it_writes() {
    let of = |kind: &str| format!("arguments.n = {{ kind = \"{kind}\", shown = \"public\" }}");
    let priced = english("{$n :percent}", &of("decimal"));
    assert_eq!(found("", &priced, None), Vec::<String>::new());
    for (kind, function) in [
        ("decimal", "date"),
        ("message", "string"),
        ("phrase", "lunarlight:quoted"),
        ("bytes", "integer"),
    ] {
        let text = english(&format!("{{$n :{function}}}"), &of(kind));
        assert_eq!(
            found("", &text, None),
            [format!(
                "misused_argument en.toml: acme.a: $n is a {kind}, which :{function} does not write"
            )]
        );
    }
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
fn a_translation_that_cannot_be_read_is_found_in_its_file() {
    let said = found("", &english("{$n}", COUNT), Some(&dutch("{$n", "{$n}")));
    assert_ne!(said, Vec::<String>::new());
    for one in said {
        assert!(one.starts_with("bad_message nl.toml: acme.a: "), "{one}");
    }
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
        FindingKind::UnsaidText,
        FindingKind::BareWords,
        FindingKind::PrivateInSentence,
        FindingKind::OtherArguments,
        FindingKind::UnknownGroup,
        FindingKind::RetiredId,
        FindingKind::LostSuccessor,
        FindingKind::DroppedId,
        FindingKind::UnknownId,
        FindingKind::Unwritable,
        FindingKind::Disagreed,
        FindingKind::NeedlessApart,
    ];
    assert_eq!(faults.map(FindingKind::is_fault), [true; 17]);
    assert_eq!(FindingKind::Unwritable.name(), "unwritable");
    assert_eq!(FindingKind::Disagreed.name(), "disagreed");
    assert_eq!(FindingKind::NeedlessApart.name(), "needless_apart");
    assert_eq!(FindingKind::DroppedId.name(), "dropped_id");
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

#[test]
fn a_text_says_whose_it_is() {
    let nobody = english(
        "{$n}",
        "arguments.n = { kind = \"text\", shown = \"public\" }",
    );
    assert_eq!(
        found("", &nobody, None),
        [
            "unsaid_text en.toml: acme.a: $n is a text, and says neither that it holds a name nor somebody else's words; a sentence of our own is a message, and the application's own words a phrase"
        ]
    );
    // The application's own words are neither, and no stranger's.
    let phrase = "arguments.n = { kind = \"phrase\", shown = \"public\" }";
    assert_eq!(
        found("", &english("the bot will {$n :string}", phrase), None),
        Vec::<String>::new()
    );
    let words = "arguments.n = { kind = \"text\", shown = \"public\", holds = \"words\" }";
    assert_eq!(
        found("", &english("{$n}", words), None),
        [
            "bare_words en.toml: acme.a: $n is somebody else's words, and no colon or quote introduces them"
        ]
    );
}

/// Words within a plural, and after markup, are held to it too.
#[test]
fn words_are_introduced_wherever_they_are_shown() {
    let declared = "arguments.n = { kind = \"text\", shown = \"public\", holds = \"words\" }\n\
                    arguments.m = { kind = \"whole\", shown = \"public\" }";
    let plural = |other: &str| {
        format!(".input {{$m :integer}}\n.match $m\none {{{{it: {{$n}}}}}}\n* {{{{{other}}}}}")
    };
    for (other, kinds) in [
        ("they: {$n}", 0),
        ("they {$n}", 1),
        ("they: {#b}{$n}{/b}", 0),
        ("they {#b}{$n}{/b}", 1),
    ] {
        let text = english(&plural(other), declared);
        assert_eq!(found("", &text, None).len(), kinds, "{other}");
    }
}

#[test]
fn a_sentence_has_no_private_argument() {
    let declared = "arguments.n = { kind = \"text\", shown = \"private\", holds = \"name\" }\n\
                    arguments.m = { kind = \"text\", shown = \"public\", holds = \"name\" }";
    let text = english("{$n} {$m}", declared);
    assert_eq!(
        found("sentences = [\"a\"]\n", &text, None),
        ["private_in_sentence en.toml: acme.a: a stranger reads it in English, and $n is private"]
    );
    let two = format!("{text}[b]\nnote = \"n\"\nmessage = \"m\"\n");
    assert_eq!(
        found("sentences = [\"b\"]\n", &two, None),
        Vec::<String>::new()
    );
}

#[test]
fn a_group_no_message_is_in_is_found_under_each_key() {
    let settings = "sentences = [\"a.b\", \"a\"]\n\
                    [features]\n\"a.bc\" = [\"x\"]\nab = [\"x\"]\n\
                    [[written]]\nlanguage = \"rust\"\nfile = \"a.rs\"\ngroups = [\"a\", \"c\"]\n\
                    without = [\"a.bc\", \"d\"]\n";
    let text = "[a.bc]\nnote = \"n\"\nmessage = \"m\"\n";
    let none = |key: &str, group: &str| {
        format!(
            "unknown_group catalog.toml: acme.{group}: `{key}` names the group, and no message is in it"
        )
    };
    assert_eq!(
        found(settings, text, None),
        [
            none("sentences", "a.b"),
            none("features", "ab"),
            none("written.groups", "c"),
            none("written.without", "d")
        ]
    );
}

/// A catalog with a message of each of `messages`, and each of `retired`.
fn version(prefix: &str, messages: &[&str], retired: &[&str]) -> Catalog {
    let retired: Vec<String> = retired
        .iter()
        .map(|id| format!("{id} = {{ since = \"1\" }}\n"))
        .collect();
    let settings = format!("prefix = \"{prefix}\"\n[retired]\n{}", retired.concat());
    let messages: Vec<String> = messages
        .iter()
        .map(|id| format!("[{id}]\nnote = \"n\"\nmessage = \"m\"\n"))
        .collect();
    let messages = messages.concat();
    let files = [(SETTINGS, settings.as_str()), (SOURCE, messages.as_str())];
    Catalog::read(files, Limits::new()).unwrap()
}

#[test]
fn an_id_that_was_said_or_retired_before_is_listed_for_good() {
    let said = |before: &Catalog, now: &Catalog| -> Vec<String> {
        let found = dropped(before, now);
        assert!(found.iter().all(|one| one.kind() == FindingKind::DroppedId));
        found.iter().map(ToString::to_string).collect()
    };
    let before = version("acme", &["a", "b", "c"], &["d", "e"]);
    let whole = version("acme", &["a", "new"], &["b", "c", "d", "e"]);
    assert_eq!(said(&before, &whole), Vec::<String>::new());
    assert_eq!(said(&before, &before), Vec::<String>::new());
    // A retired id that is said again was taken off the list too.
    let now = version("acme", &["a", "e"], &["b"]);
    assert_eq!(
        said(&before, &now),
        [
            "catalog.toml: acme.c: it was said before, and is neither a message nor retired",
            "catalog.toml: acme.d: it was retired before, and is no longer listed as retired",
            "catalog.toml: acme.e: it was retired before, and is no longer listed as retired",
        ]
    );
    let renamed = version("shop", &["a", "b", "c"], &["d", "e"]);
    assert_eq!(said(&before, &renamed).len(), 5);
}

/// A message of English that says its most, with the arguments it declares.
fn limited(message: &str, most: u64, arguments: &str) -> String {
    format!("[a]\nnote = \"n\"\nmessage = '''{message}'''\nmost = {most}\n{arguments}\n")
}

const LASTS: &str = "arguments.lasts = { kind = \"lasting\", shown = \"public\", most = 12 }";

#[test]
fn a_message_within_its_most_in_every_language_has_nothing_to_look_at() {
    let snooze = "Snooze {$lasts}";
    let said = found(
        "",
        &limited(snooze, 20, LASTS),
        Some(&dutch("Sluimer {$lasts}", snooze)),
    );
    assert_eq!(said, Vec::<String>::new());
}

#[test]
fn a_message_longer_than_its_most_is_found_in_its_language() {
    let snooze = "Snooze {$lasts}";
    assert_eq!(
        found("", &limited(snooze, 18, LASTS), None),
        ["too_long en.toml: acme.a: it is 19 characters at its longest, and at most 18"]
    );
    let said = found(
        "",
        &limited(snooze, 19, LASTS),
        Some(&dutch("Sluimer voor {$lasts}", snooze)),
    );
    assert_eq!(
        said,
        ["too_long nl.toml: acme.a: it is 25 characters at its longest, and at most 19"]
    );
}

#[test]
fn its_longest_variant_is_held_to_it() {
    let hours = ".input {$n :integer}\n.match $n\none {{an hour}}\n* {{{$n} hours}}";
    let count = "arguments.n = { kind = \"whole\", shown = \"public\", most = 3 }";
    assert_eq!(
        found("", &limited(hours, 9, count), None),
        Vec::<String>::new()
    );
    assert_eq!(
        found("", &limited(hours, 8, count), None),
        ["too_long en.toml: acme.a: it is 9 characters at its longest, and at most 8"]
    );
}

#[test]
fn an_argument_with_no_most_of_its_own_is_found_and_nothing_is_guessed() {
    let said = found(
        "",
        &limited(
            "Snooze {$lasts}",
            75,
            "arguments.lasts = { kind = \"lasting\", shown = \"public\" }",
        ),
        None,
    );
    assert_eq!(
        said,
        [
            "unmeasured en.toml: acme.a: it is at most 75 characters, and $lasts says no most of its own"
        ]
    );
    // A translation is measured by the English's arguments, and found nothing more of.
    let snooze = "Snooze {$lasts}";
    let unsaid = "arguments.lasts = { kind = \"lasting\", shown = \"public\" }";
    let said = found(
        "",
        &limited(snooze, 1, unsaid),
        Some(&dutch("Sluimer {$lasts}", snooze)),
    );
    assert_eq!(said.len(), 1, "{said:?}");
}

#[test]
fn a_value_of_no_known_length_is_found() {
    assert_eq!(
        found("", &limited("a{:string}", 5, ""), None),
        [
            "unmeasured en.toml: acme.a: it is at most 5 characters, and writes a value of no known length"
        ]
    );
}

#[test]
fn a_message_with_no_most_is_not_measured() {
    let unsaid = "arguments.lasts = { kind = \"lasting\", shown = \"public\" }";
    assert_eq!(
        found("", &english("Snooze {$lasts}", unsaid), None),
        Vec::<String>::new()
    );
}

#[test]
fn a_private_argument_is_as_long_as_what_stands_in_its_place_at_least() {
    let name =
        "arguments.who = { kind = \"text\", shown = \"private\", holds = \"name\", most = 3 }";
    assert_eq!(
        found("", &limited("hi {$who}", 13, name), None),
        Vec::<String>::new()
    );
    assert_eq!(
        found("", &limited("hi {$who}", 12, name), None),
        ["too_long en.toml: acme.a: it is 13 characters at its longest, and at most 12"]
    );
    let public =
        "arguments.who = { kind = \"text\", shown = \"public\", holds = \"name\", most = 3 }";
    assert_eq!(
        found("", &limited("hi {$who}", 6, public), None),
        Vec::<String>::new()
    );
}

#[test]
fn a_language_read_from_the_right_counts_the_marks_around_each_value() {
    let snooze = "Snooze {$lasts}";
    let arabic = format!(
        "[a]\nmessage = '''غفوة {{$lasts}}'''\nstate = \"reviewed\"\nsource = \"{}\"\n",
        source_of(snooze)
    );
    let settings = "prefix = \"acme\"\n";
    let english = limited(snooze, 19, LASTS);
    let files = [
        (SETTINGS, settings),
        (SOURCE, english.as_str()),
        ("ar.toml", arabic.as_str()),
    ];
    let catalog = Catalog::read(files, Limits::new()).unwrap();
    let said: Vec<String> = check(&catalog).iter().map(ToString::to_string).collect();
    assert_eq!(said, Vec::<String>::new());
    let tight = limited(snooze, 18, LASTS);
    let files = [
        (SETTINGS, settings),
        (SOURCE, tight.as_str()),
        ("ar.toml", arabic.as_str()),
    ];
    let catalog = Catalog::read(files, Limits::new()).unwrap();
    let said: Vec<String> = check(&catalog).iter().map(ToString::to_string).collect();
    assert_eq!(
        said,
        [
            "en.toml: acme.a: it is 19 characters at its longest, and at most 18",
            "ar.toml: acme.a: it is 19 characters at its longest, and at most 18",
        ]
    );
}

#[test]
fn a_translation_that_writes_another_value_is_found_once_as_having_other_arguments() {
    let snooze = "Snooze {$lasts}";
    let said = found(
        "",
        &limited(snooze, 20, LASTS),
        Some(&dutch("Sluimer {$lang}", snooze)),
    );
    let kinds: Vec<&str> = said
        .iter()
        .map(|one| one.split(' ').next().unwrap_or_default())
        .collect();
    assert_eq!(kinds, ["other_arguments", "other_arguments"], "{said:?}");
}

/// A catalog of `prefix` whose settings end in `settings`, with a message of
/// each of `messages`, an id and its English, and their Dutch, where it has
/// some.
fn of(prefix: &str, settings: &str, messages: &[(&str, &str, Option<&str>)]) -> Catalog {
    let settings = format!("prefix = \"{prefix}\"\n{settings}");
    let mut english = String::new();
    let mut dutch = String::new();
    for (id, message, translated) in messages {
        writeln!(english, "[{id}]\nnote = \"n\"\nmessage = \"{message}\"").unwrap();
        if let Some(translated) = translated {
            let source = source_of(message);
            writeln!(
                dutch,
                "[{id}]\nmessage = \"{translated}\"\nstate = \"reviewed\"\nsource = \"{source}\""
            )
            .unwrap();
        }
    }
    let files = [
        (SETTINGS, settings.as_str()),
        (SOURCE, english.as_str()),
        ("nl.toml", dutch.as_str()),
    ];
    Catalog::read(files, Limits::new()).unwrap()
}

/// What `agreed` finds in `catalogs`, each its kind and its sentence.
fn agreeing(catalogs: &[&Catalog]) -> Vec<String> {
    agreed(catalogs)
        .iter()
        .map(|finding| format!("{} {finding}", finding.kind().name()))
        .collect()
}

#[test]
fn one_english_is_said_one_way_in_every_catalog() {
    let shop = of(
        "shop",
        "",
        &[("shut", "it is closed", Some("het is dicht"))],
    );
    let door = of(
        "door",
        "",
        &[
            ("shut", "it is closed", Some("het is gesloten")),
            ("open", "it is open", Some("het is open")),
        ],
    );
    let gate = of(
        "gate",
        "",
        &[("shut", "it is closed", Some("het is dicht"))],
    );
    let quiet = of("quiet", "", &[("shut", "it is closed", None)]);
    assert_eq!(agreeing(&[&shop, &gate, &quiet]), Vec::<String>::new());
    // Each is held to the first before it, so the one that differs is
    // found once, and the one after it that agrees with the first is not.
    assert_eq!(
        agreeing(&[&shop, &door, &gate]),
        [
            "disagreed nl.toml: door.shut: shop.shut says the same English, which this language says as \"het is dicht\"; say it one way, or keep the two apart in catalog.toml"
        ]
    );
    assert_eq!(agreeing(&[&door]), Vec::<String>::new());
}

#[test]
fn a_pair_kept_apart_is_said_two_ways_and_says_why() {
    let apart = "[apart.shut]\nfrom = \"shop.shut\"\nbecause = \"A door is shut in Dutch, a shop closed.\"\n";
    let shop = of(
        "shop",
        "",
        &[("shut", "it is closed", Some("het is dicht"))],
    );
    let door = of(
        "door",
        apart,
        &[("shut", "it is closed", Some("het is gesloten"))],
    );
    assert_eq!(agreeing(&[&shop, &door]), Vec::<String>::new());
    assert_eq!(agreeing(&[&door, &shop]), Vec::<String>::new());
    // The other catalog is not given, so the pair is left as it is.
    assert_eq!(agreeing(&[&door]), Vec::<String>::new());
    let (id, kept) = door.settings().apart().next().unwrap();
    assert_eq!(
        (id, kept.from(), kept.because()),
        (
            "shut",
            "shop.shut",
            "A door is shut in Dutch, a shop closed."
        )
    );
}

#[test]
fn a_pair_kept_apart_for_nothing_is_found() {
    let apart = |from: &str| format!("[apart.shut]\nfrom = \"{from}\"\nbecause = \"b\"\n");
    let shop = of(
        "shop",
        "",
        &[
            ("shut", "it is closed", Some("het is dicht")),
            ("open", "it is open", None),
        ],
    );
    let alike = of(
        "door",
        &apart("shop.shut"),
        &[("shut", "it is closed", Some("het is dicht"))],
    );
    let other = of(
        "door",
        &apart("shop.open"),
        &[("shut", "it is closed", None)],
    );
    let gone = of(
        "door",
        &apart("shop.gone"),
        &[("shut", "it is closed", None)],
    );
    let stranger = of(
        "door",
        &apart("cafe.shut"),
        &[("shut", "it is closed", None)],
    );
    let none = of("door", &apart("shop.shut"), &[("open", "it is open", None)]);
    assert_eq!(
        agreeing(&[&shop, &alike]),
        [
            "needless_apart catalog.toml: door.shut: shop.shut is said as this message is in every language; take the pair off the list"
        ]
    );
    assert_eq!(
        agreeing(&[&shop, &other]),
        ["needless_apart catalog.toml: door.shut: shop.open is no message of the same English"]
    );
    assert_eq!(
        agreeing(&[&shop, &gone]),
        ["needless_apart catalog.toml: door.shut: shop.gone is no message of the same English"]
    );
    assert_eq!(agreeing(&[&shop, &stranger]), Vec::<String>::new());
    assert_eq!(
        agreeing(&[&shop, &none]),
        [
            "needless_apart catalog.toml: door.shut: the catalog has no message of the id it keeps apart"
        ]
    );
}

/// A message of English that says a number, a name in quotes and the most
/// characters it is.
fn asked() -> String {
    let arguments = "most = 20\n\
         arguments.n = { kind = \"whole\", shown = \"public\", most = 2 }\n\
         arguments.who = { kind = \"text\", holds = \"words\", shown = \"public\", most = 4 }";
    english("{$n}: {$who}", arguments)
}

#[test]
fn one_translation_says_what_the_check_of_its_catalog_says_of_it() {
    let text = asked();
    for (message, kind) in [
        ("{$n}: {$who}", None),
        ("{$", Some(FindingKind::BadMessage)),
        ("{#b}{$n}: {$who}", Some(FindingKind::Unsound)),
        ("{$n :string}: {$who}", Some(FindingKind::MisusedArgument)),
        ("{$n} {$who}", Some(FindingKind::BareWords)),
        ("er zijn er zoveel {$n}: {$who}", Some(FindingKind::TooLong)),
        ("{$n}", Some(FindingKind::OtherArguments)),
    ] {
        for (state, source) in [
            (State::Reviewed, source_of("{$n}: {$who}")),
            (State::Draft, "0".to_owned()),
        ] {
            let other = format!(
                "[a]\nmessage = '''{message}'''\nstate = \"{}\"\nsource = \"{source}\"\n",
                state.name()
            );
            let files = [
                (SETTINGS, "prefix = \"acme\""),
                (SOURCE, text.as_str()),
                ("nl.toml", other.as_str()),
            ];
            let catalog = Catalog::read(files, Limits::new()).unwrap();
            let entry = catalog.message("a").unwrap();
            let written = Translated::of(entry, message, state).made_from(&source);
            assert_eq!(
                catalog.translations()[0].messages(),
                std::slice::from_ref(&written)
            );
            let language = "nl".parse().unwrap();
            let alone = check_translation(entry, &language, &written);
            let within: Vec<Finding> = check(&catalog)
                .into_iter()
                .filter(|one| one.file() == "nl.toml")
                .map(|one| Finding::new(one.kind(), one.file(), "a".to_owned(), one.what()))
                .collect();
            assert_eq!(alone, within, "{message}");
            let left = |kind| alone.iter().any(|one| one.kind() == kind);
            assert!(kind.is_none_or(left), "{message}");
            let draft = state == State::Draft;
            assert_eq!(left(FindingKind::Draft), draft, "{message}");
            assert_eq!(left(FindingKind::Stale), draft, "{message}");
            assert_eq!(alone.is_empty(), kind.is_none() && !draft, "{message}");
        }
    }
}

/// A text a translator typed is anything, so one that is no message is
/// something found and never a refusal.
#[test]
fn a_text_that_does_not_parse_is_found_and_so_is_one_too_long_or_of_other_arguments() {
    let text = asked();
    let files = [(SETTINGS, "prefix = \"acme\""), (SOURCE, text.as_str())];
    let catalog = Catalog::read(files, Limits::new()).unwrap();
    let entry = catalog.message("a").unwrap();
    for (message, kind) in [
        ("{$n", FindingKind::BadMessage),
        ("}", FindingKind::BadMessage),
        (".match", FindingKind::BadMessage),
        ("er zijn er veel te veel {$n}: {$who}", FindingKind::TooLong),
        ("{$n}: {$wie}", FindingKind::OtherArguments),
        ("", FindingKind::OtherArguments),
    ] {
        let written = Translated::of(entry, message, State::Reviewed);
        let found = check_translation(entry, &"nl".parse().unwrap(), &written);
        assert!(found.iter().any(|one| one.kind() == kind), "{message}");
        assert!(found.iter().all(|one| one.id() == "a"), "{message}");
    }
}

/// What is wrong with the English is said of the catalog it is of, and a
/// translation of it is still looked at for its own sake.
#[test]
fn one_translation_of_an_english_that_cannot_be_read_is_held_to_what_it_declares() {
    let text = english("{$", COUNT);
    let files = [(SETTINGS, "prefix = \"acme\""), (SOURCE, text.as_str())];
    let catalog = Catalog::read(files, Limits::new()).unwrap();
    let entry = catalog.message("a").unwrap();
    let written = Translated::of(entry, "{$n :string} {$m}", State::Reviewed);
    assert_eq!((written.id(), written.source()), ("a", &*entry.source()));
    let found: Vec<String> = check_translation(entry, &"pt-BR".parse().unwrap(), &written)
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(
        found,
        ["pt-BR.toml: a: $n is a whole, which :string does not write"]
    );
}
