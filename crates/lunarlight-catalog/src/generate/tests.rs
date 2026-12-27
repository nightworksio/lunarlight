use super::*;
use crate::Limits;

fn catalog(settings: &str, english: &str) -> Catalog {
    let settings = format!("prefix = \"acme\"\n{settings}");
    let files = [("catalog.toml", settings.as_str()), ("en.toml", english)];
    Catalog::read(files, Limits::new()).unwrap()
}

/// The settings of a catalog written as one Rust module.
const RUST: &str = "[[written]]\nlanguage = \"rust\"\nfile = \"a.rs\"\n";

/// Why no code is written for one message with an argument `x` of `kind`.
fn refused(message: &str, kind: &str) -> String {
    let holds = if kind == "text" {
        ", holds = \"name\""
    } else {
        ""
    };
    let english = format!(
        "[a]\nnote = \"n\"\nmessage = '''{message}'''\n\
         arguments.x = {{ kind = \"{kind}\", shown = \"public\"{holds} }}\n"
    );
    let found = catalog(RUST, &english).code().unwrap_err();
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
        // Each of these reads otherwise to `lunarlight-messageformat` than
        // the nearest code would.
        (
            ".input {$x :number} .match $x |-0| {{a}} one {{b}} * {{c}}",
            "whole",
            "no whole number is -0",
        ),
        (
            ".input {$x :string} .match $x \u{e9} {{a}} * {{b}}",
            "text",
            "it chooses by \"\u{e9}\", which is not ASCII",
        ),
        (
            ".input {$x :string} .match $x OK {{a}} * {{b}}",
            "text",
            "it chooses by \"OK\", which a text beyond ASCII is read as too",
        ),
        (
            ".input {$x :string} .match $x |;| {{a}} * {{b}}",
            "name",
            "it chooses by \";\", which a text beyond ASCII is read as too",
        ),
        (
            ".input {$x :string} .match $x |`| {{a}} * {{b}}",
            "text",
            "it chooses by \"`\", which a text beyond ASCII is read as too",
        ),
        (
            ".input {$x :lunarlight:quoted} .match $x a {{a}} * {{b}}",
            "text",
            "it chooses by $x, which is quoted",
        ),
        (
            ".input {$x :lunarlight:quoted} {{{$x :string}}}",
            "text",
            "it writes $x once it is quoted",
        ),
        (
            ".input {$x :offset add=1} {{{$x :integer}}}",
            "whole",
            "it writes $x with :offset, as only a locale's data can",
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
    let found = catalog(RUST, english).code().unwrap_err();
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

/// A date is rendered from the catalog, where a renderer has the locale's
/// data, so only a file that would hold the message refuses it.
#[test]
fn a_message_no_file_holds_may_need_a_locale() {
    let english = "[dated.at]\nnote = \"n\"\nmessage = \"{$at :date}\"\n\
                   arguments.at = { kind = \"instant\", shown = \"public\" }\n\
                   [plain.a]\nnote = \"n\"\nmessage = \"m\"\n";
    assert_eq!(catalog("", english).code(), Ok(Vec::new()));
    let plain = format!("{RUST}groups = [\"plain\"]\n");
    let code = catalog(&plain, english).code().unwrap();
    assert!(code[0].text().contains("fn plain_a() ->"));
    assert!(!code[0].text().contains("dated"));
    assert_eq!(catalog(RUST, english).code().unwrap_err().len(), 1);
}

/// The settings of a catalog written as a module of each language.
const BOTH: &str = "[[written]]\nlanguage = \"rust\"\nfile = \"a.rs\"\n\
                    [[written]]\nlanguage = \"typescript\"\nfile = \"a.ts\"\n";

#[test]
fn two_arguments_that_give_one_name_are_not_written() {
    for (one, other, name) in [("a_b", "a__b", "aB"), ("type", "type_", "type")] {
        let shown = "{ kind = \"text\", shown = \"public\", holds = \"name\" }";
        let english = format!(
            "[a]\nnote = \"n\"\nmessage = \"{{${one}}}{{${other}}}\"\n\
             arguments.{one} = {shown}\narguments.{other} = {shown}\n"
        );
        let found = catalog(BOTH, &english).code().unwrap_err();
        let said: Vec<_> = found.iter().map(ToString::to_string).collect();
        assert_eq!(
            said,
            [format!(
                "en.toml: acme.a: the name of ${other} in code is {name}, which ${one} has"
            )]
        );
    }
}

/// Words written apart may open together what neither does alone.
#[test]
fn words_that_meet_open_no_value_of_a_template() {
    let english = "[a]\nnote = \"n\"\nmessage = \"${|{|}run()\\\\} {$x}\"\n\
                   arguments.x = { kind = \"text\", shown = \"public\", holds = \"name\" }\n";
    let code = catalog(BOTH, english).code().unwrap();
    assert!(code[0].text().contains("format!(\"${{run()}} {x}\")"));
    assert!(
        code[1].text().contains(r"`\${run()} ${x}`"),
        "{}",
        code[1].text()
    );
}

#[test]
fn a_message_named_as_the_import_is_written_beside_it() {
    let english = "[said]\nnote = \"n\"\nmessage = \"m\"\n";
    let code = catalog(BOTH, english).code().unwrap();
    assert!(code[0].text().contains("fn said() ->"));
    assert!(code[1].text().contains("function said_(): "));
}

/// A reader of comments takes the word an id ends in for a task left open.
#[test]
fn the_comment_of_a_function_names_no_id() {
    let english = "[a.todo]\nnote = \"One.\"\nmessage = \"m\"\n";
    let code = catalog(BOTH, english).code().unwrap();
    assert!(
        code[0]
            .text()
            .contains("/// One.\npub(crate) const fn a_todo()")
    );
    assert!(
        code[1]
            .text()
            .contains("/** One. */\nexport function aTodo()")
    );
}

/// `rustdoc` runs a block of code as a test, whoever wrote it.
#[test]
fn a_note_is_no_block_of_code() {
    let english = "[a]\nnote = \"One.\\n\\n    run();\\r\\t- ```\\n~~~\"\nmessage = \"m\"\n";
    let code = catalog(RUST, english).code().unwrap();
    let doc =
        "/// One.\n///\n/// run();\n/// - \\`\\`\\`\n/// \\~\\~\\~\npub(crate) const fn a() ->";
    assert!(code[0].text().contains(doc), "{}", code[0].text());
}

#[test]
fn code_says_at_its_head_that_it_is_written() {
    let code = catalog(BOTH, "").code().unwrap();
    for one in &code {
        assert!(Code::is_written(one.text()), "{}", one.file());
    }
    assert!(!Code::is_written(""));
    assert!(!Code::is_written("// edited by hand\n"));
    let late = format!("{}{}", "\n".repeat(HEAD_LINES), code[0].text());
    assert!(!Code::is_written(&late));
}

/// The lines of the module written of `english` that import a type, with the
/// condition over each.
fn imported(features: &str, english: &str) -> Vec<String> {
    let settings = format!("sentences = [\"open\"]\n[features]\n{features}\n{RUST}");
    let written = catalog(&settings, english).code().unwrap();
    let head = written[0].text().split("\n\n").nth(1).unwrap();
    head.lines().map(str::to_owned).collect()
}

/// A type nothing names without a feature is not imported without it, which a
/// compiler would warn of.
#[test]
fn what_only_a_feature_s_functions_name_is_imported_with_the_feature() {
    let one = |id: &str| format!("[{id}]\nnote = \"n\"\nmessage = \"m\"\n");
    let counted = "[shut.count]\nnote = \"n\"\nmessage = \"{$x :integer}\"\n\
                   arguments.x = { kind = \"whole\", shown = \"public\" }\n";
    let english = [
        one("open.a"),
        one("open.b"),
        one("plain"),
        counted.to_owned(),
    ]
    .concat();
    assert_eq!(
        imported("open = [\"problem\"]\nshut = [\"sign\"]", &english),
        [
            "use lunarlight_said::Message;",
            "#[cfg(feature = \"problem\")]",
            "use lunarlight_said::Sentence;",
            "#[cfg(feature = \"sign\")]",
            "use lunarlight_said::Whole;",
        ]
    );
    // Two ways to it, one of which asks for more than another there is.
    let english = [one("open.a"), one("open.b"), one("open.c"), one("plain")].concat();
    assert_eq!(
        imported(
            "\"open.a\" = [\"x\", \"y\"]\n\"open.b\" = [\"y\"]\n\"open.c\" = [\"z\"]",
            &english
        ),
        [
            "use lunarlight_said::Message;",
            "#[cfg(any(feature = \"y\", feature = \"z\"))]",
            "use lunarlight_said::Sentence;",
        ]
    );
    // A sentence takes a message within it as a sentence too, and no other.
    let within = "[open.a]\nnote = \"n\"\nmessage = \"it is {$b}\"\n\
                  arguments.b = { kind = \"message\", shown = \"public\" }\n";
    assert_eq!(
        imported("", &format!("{within}{}", one("plain"))),
        ["use lunarlight_said::{Message, Sentence};"]
    );
    // One that needs none has it there always.
    assert_eq!(
        imported("\"open.a\" = [\"x\"]", &english),
        ["use lunarlight_said::{Message, Sentence};"]
    );
}
