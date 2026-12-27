use super::*;
use crate::Limits;

fn catalog(settings: &str, english: &str) -> Catalog {
    let settings = format!("prefix = \"acme\"\n{settings}");
    let files = [("catalog.toml", settings.as_str()), ("en.toml", english)];
    Catalog::read(files, Limits::new()).unwrap()
}

/// Why no code is written for one message with an argument `x` of `kind`.
fn refused(message: &str, kind: &str) -> String {
    let english = format!(
        "[a]\nnote = \"n\"\nmessage = '''{message}'''\n\
         arguments.x = {{ kind = \"{kind}\", shown = \"public\" }}\n"
    );
    let found = catalog("", &english).code().unwrap_err();
    let [one] = &found[..] else {
        panic!("one finding: {found:?}");
    };
    assert_eq!(one.kind(), FindingKind::Unwritable, "{one}");
    assert_eq!((one.file(), one.id()), (SOURCE, "acme.a"));
    one.what().to_owned()
}

#[test]
fn a_message_that_needs_a_locale_is_not_written() {
    let refusals = [
        (
            "{$x :number minimumFractionDigits=2}",
            "whole",
            "it writes $x with :number, as only a locale's data can",
        ),
        (
            "{$x :integer useGrouping=always}",
            "whole",
            "it writes $x with :integer, as only a locale's data can",
        ),
        (
            "{$x :integer useGrouping=never signDisplay=always}",
            "whole",
            "it writes $x with :integer, as only a locale's data can",
        ),
        (
            "{$x :date}",
            "instant",
            "it writes $x with :date, as only a locale's data can",
        ),
        (
            ".local $y = {$x} {{{$y}}}",
            "text",
            "it declares a .local, which no code is written for",
        ),
        (
            "{#b}{$x}{/b}",
            "text",
            "it has markup, which no code is written for",
        ),
        (
            ".input {$x :number select=ordinal} .match $x one {{a}} two {{b}} few {{c}} * {{d}}",
            "whole",
            "it writes $x with :number, as only a locale's data can",
        ),
        (
            ".input {$x :number} .match $x 1.5 {{a}} one {{b}} * {{c}}",
            "whole",
            "no whole number is 1.5",
        ),
        (
            ".input {$x :date} .match $x a {{a}} * {{b}}",
            "instant",
            "it chooses by $x, whose kind is instant",
        ),
        (
            "{$x}{:acme:now}",
            "text",
            "it writes a function of no argument",
        ),
        (
            "{$x}{a :string}",
            "text",
            "it writes a function of no argument",
        ),
    ];
    for (message, kind, why) in refusals {
        assert_eq!(refused(message, kind), why, "{message}");
    }
}

#[test]
fn a_catalog_with_a_fault_is_not_written() {
    let faulty = "[a]\nnote = \"n\"\nmessage = \"{$x}\"\n[b]\nnote = \"n\"\nmessage = \"{\"\n";
    let found = catalog("", faulty).code().unwrap_err();
    assert!(found.iter().all(|one| one.kind().is_fault()));
    assert_eq!(found[0].kind(), FindingKind::UndeclaredArgument);
}

/// A message that is only left to translate is written all the same.
#[test]
fn work_that_is_left_stops_no_code() {
    let files = [
        (
            "catalog.toml",
            "prefix = \"acme\"\n[[written]]\nlanguage = \"rust\"\nfile = \"a.rs\"\n",
        ),
        ("en.toml", "[a]\nnote = \"n\"\nmessage = \"m\"\n"),
        ("nl.toml", ""),
    ];
    let code = Catalog::read(files, Limits::new()).unwrap().code().unwrap();
    assert_eq!(code.len(), 1);
    assert_eq!(code[0].file(), "a.rs");
}

#[test]
fn two_ids_that_give_one_name_are_not_written() {
    let english =
        "[a.b_c]\nnote = \"n\"\nmessage = \"m\"\n[a_b.c]\nnote = \"n\"\nmessage = \"o\"\n";
    let found = catalog("", english).code().unwrap_err();
    let said: Vec<_> = found.iter().map(ToString::to_string).collect();
    assert_eq!(
        said,
        ["en.toml: acme.a_b.c: its name in code is aBC, which acme.a.b_c has"]
    );
}

#[test]
fn a_name_the_language_keeps_is_written_beside_it() {
    let settings = "[[written]]\nlanguage = \"rust\"\nfile = \"a.rs\"\n\
                    [[written]]\nlanguage = \"typescript\"\nfile = \"a.ts\"\n";
    let english =
        "[type]\nnote = \"n\"\nmessage = \"m\"\n[delete]\nnote = \"n\"\nmessage = \"o\"\n";
    let code = catalog(settings, english).code().unwrap();
    assert!(code[0].text().contains("fn r#type() ->"));
    assert!(code[0].text().contains("fn delete() ->"));
    assert!(code[1].text().contains("function type(): "));
    assert!(code[1].text().contains("function delete_(): "));
}
