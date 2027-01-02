use super::*;
use crate::Limits;

mod typed;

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

/// What the crate alone says is left out of a file, by its group or by its
/// id, and the rest of a group it names is held.
#[test]
fn a_file_leaves_out_what_it_is_without() {
    let english = "[dated.at]\nnote = \"n\"\nmessage = \"{$at :date}\"\n\
                   arguments.at = { kind = \"instant\", shown = \"public\" }\n\
                   [plain.a]\nnote = \"n\"\nmessage = \"m\"\n\
                   [plain.b]\nnote = \"n\"\nmessage = \"m\"\n";
    let without = format!("{RUST}without = [\"dated\", \"plain.b\"]\n");
    let code = catalog(&without, english).code().unwrap();
    assert!(code[0].text().contains("fn plain_a() ->"));
    assert!(!code[0].text().contains("plain_b"));
    assert!(!code[0].text().contains("dated"));
    let named = format!("{RUST}groups = [\"plain\"]\nwithout = [\"plain.a\"]\n");
    let code = catalog(&named, english).code().unwrap();
    assert!(code[0].text().contains("fn plain_b() ->"));
    assert!(!code[0].text().contains("plain_a"));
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

/// The TypeScript string a message of words alone is, written from
/// `message` as the catalog writes it.
fn typescript_words(message: &str) -> String {
    let english = format!("[a]\nnote = \"n\"\nmessage = \"{message}\"\n");
    let code = catalog(BOTH, &english).code().unwrap();
    let text = code[1].text();
    let (_, said) = text.split_once("new said.Message(").unwrap();
    let (_, string) = said.split_once(", ").unwrap();
    string.split_once(");\n").unwrap().0.to_owned()
}

/// A backslash in words alone is written once, in a raw template, where
/// the template writes the words as they are, and in quotes where it
/// cannot.
#[test]
fn a_backslash_is_written_raw_where_a_raw_template_holds_the_words() {
    assert_eq!(typescript_words(r"a \\\\ b"), r"String.raw`a \ b`");
    assert_eq!(typescript_words(r"\\\\ it's"), r"String.raw`\ it's`");
    // At the end it would escape the backtick that closes the template.
    assert_eq!(typescript_words(r"a \\\\"), r"'a \\'");
    // A backtick ends it, and `${` opens a value.
    assert!(!typescript_words(r"\\\\ `a`").starts_with("String.raw"));
    assert!(!typescript_words(r"\\\\ $\\{").starts_with("String.raw"));
    // A line end is escaped in quotes.
    assert!(!typescript_words(r"\\\\\na").starts_with("String.raw"));
    assert_eq!(typescript_words("a b"), "'a b'");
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

/// The settings of a catalog written as a module of `language` in `file`.
fn written_in(language: &str, file: &str) -> String {
    format!("[[written]]\nlanguage = \"{language}\"\nfile = \"{file}\"\n")
}

/// Every shape a message has where the language has no `lunarlight-said`.
const PLAIN: &str = r#"
[closed]
note = "Said on the\n door."
message = "it's \\{closed\\}: \"until\" \\\\"

[count]
note = "n"
message = "{$count :integer useGrouping=never}"
arguments.count = { kind = "whole", shown = "public" }

[empty]
note = "n"
message = ""

[files]
note = "n"
message = """
.input {$count :integer useGrouping=never}
.input {$type :string}
.match $count $type
0 * {{no files}}
one new {{\\{{$count} new file\\}}}
other old {{{$count} old files}}
* * {{{$count}: {$type}}}
"""
arguments.count = { kind = "whole", shown = "public" }
arguments.type = { kind = "name", shown = "public" }

[lone.one]
note = "n"
message = """
.input {$count :integer useGrouping=never}
.match $count
one {{a file}}
* {{files}}
"""
arguments.count = { kind = "whole", shown = "public" }

[string]
note = "n"
message = "{$str}"
arguments.str = { kind = "text", shown = "private", holds = "name" }

[told]
note = "n"
message = "\u202e{$because}\n\u00a0{$strconv}"
arguments.because = { kind = "message", shown = "public" }
arguments.strconv = { kind = "text", shown = "public", holds = "name" }
"#;

#[test]
fn a_module_of_python_answers_texts() {
    let code = catalog(&written_in("python", "a.py"), PLAIN);
    let code = code.code().unwrap();
    let (head, functions) = code[0].text().split_once("\n\n\n").unwrap();
    assert!(Code::is_written(head));
    let passed_over = "\n\"\"\"\n\n# fmt: off\n# ruff: noqa: E501, RUF100";
    assert!(head.ends_with(passed_over), "{head}");
    assert_eq!(
        functions,
        r#"def closed() -> str:
    """Said on the
    door.
    """
    return 'it\'s {closed}: "until" \\'


def count(count: int) -> str:
    """n"""
    return str(count)


def empty() -> str:
    """n"""
    return ""


def files(count: int, type: str) -> str:
    """n"""
    if count == 0:
        return "no files"
    if abs(count) == 1 and type == "new":
        return f"{{{count} new file}}"
    if abs(count) != 1 and type == "old":
        return f"{count} old files"
    return f"{count}: {type}"


def lone_one(count: int) -> str:
    """n"""
    if abs(count) == 1:
        return "a file"
    return "files"


def string(str_: str) -> str:
    """n"""
    return str_


def told(because: str, strconv: str) -> str:
    """n"""
    return f"\u202e{because}\n\xa0{strconv}"
"#
    );
}

#[test]
fn a_file_of_go_answers_texts() {
    let code = catalog(&written_in("go", "../go/shop/a.go"), PLAIN);
    let code = code.code().unwrap();
    let head = "// Code generated from `messages/en.toml` by `lunarlight-catalog`. \
                DO NOT EDIT.\n\npackage shop\n\nimport \"strconv\"\n\n// What this package says";
    assert!(code[0].text().starts_with(head), "{}", code[0].text());
    assert!(Code::is_written(code[0].text()));
    let (_, functions) = code[0].text().split_once("another thing.\n\n").unwrap();
    assert_eq!(
        functions.replace('\t', "    "),
        r#"// closed: Said on the door.
func closed() string {
    return "it's {closed}: \"until\" \\"
}

// count: n
func count(count int64) string {
    return strconv.FormatInt(count, 10)
}

// empty: n
func empty() string {
    return ""
}

// files: n
func files(count int64, type_ string) string {
    if count == 0 {
        return "no files"
    }
    if (count == 1 || count == -1) && type_ == "new" {
        return "{" + strconv.FormatInt(count, 10) + " new file}"
    }
    if count != 1 && count != -1 && type_ == "old" {
        return strconv.FormatInt(count, 10) + " old files"
    }
    return strconv.FormatInt(count, 10) + ": " + type_
}

// loneOne: n
func loneOne(count int64) string {
    if count == 1 || count == -1 {
        return "a file"
    }
    return "files"
}

// string_: n
func string_(str string) string {
    return str
}

// told: n
func told(because, strconv_ string) string {
    return "\U0000202e" + because + "\n\U000000a0" + strconv_
}
"#
    );
    assert!(code[0].text().contains("{\n\treturn \"\"\n}"));
}

/// Go compiles no file that imports what it does not use.
#[test]
fn a_file_of_go_imports_what_it_calls() {
    let english = "[a]\nnote = \"n\"\nmessage = \"\"\"\n.input {$x :integer useGrouping=never}\n\
                   .match $x\none {{a}}\n* {{b}}\n\"\"\"\n\
                   arguments.x = { kind = \"whole\", shown = \"public\" }\n";
    let settings = written_in("go", "shop/a.go");
    let code = catalog(&settings, english).code().unwrap();
    assert!(!code[0].text().contains("import"), "{}", code[0].text());
    let code = catalog(&settings, &english.replace("{{a}}", "{{{$x}}}"));
    let code = code.code().unwrap();
    assert!(code[0].text().contains("\nimport \"strconv\"\n"));
}

#[test]
fn what_only_said_writes_is_refused_where_there_is_none() {
    let one = |message: &str, kind: &str| {
        let holds = if matches!(kind, "text" | "list") {
            ", holds = \"name\""
        } else {
            ""
        };
        format!(
            "[a]\nnote = \"n\"\nmessage = '''{message}'''\n\
             arguments.x = {{ kind = \"{kind}\", shown = \"public\"{holds} }}\n"
        )
    };
    let lacks = |kind: &str| {
        format!("$x is a {kind}, which only lunarlight-said writes, and the language has none")
    };
    let writes = |how: &str| {
        format!("it writes $x {how}, as only lunarlight-said does, and the language has none")
    };
    let past = "it chooses by 9223372036854775808, which 64 bits do not hold".to_owned();
    for (english, why) in [
        (one("{$x}", "list"), lacks("list")),
        (one("{$x}", "lasting"), lacks("lasting")),
        (one("{$x}", "bytes"), lacks("bytes")),
        (one("{$x}", "decimal"), lacks("decimal")),
        (one("{$x}", "instant"), lacks("instant")),
        (one("{$x :lunarlight:quoted}", "text"), writes("in quotes")),
        (one("{$x :integer}", "whole"), writes("with commas")),
        (
            one(
                ".input {$x :integer} .match $x one {{{$x}}} * {{b}}",
                "whole",
            ),
            writes("with commas"),
        ),
        (
            one(
                ".input {$x :integer} .match $x 9223372036854775808 {{a}} one {{b}} * {{c}}",
                "whole",
            ),
            past,
        ),
    ] {
        assert!(catalog(RUST, &english).code().is_ok(), "{english}");
        for (language, file) in [
            ("python", "a.py"),
            ("go", "shop/a.go"),
            ("swift", "A.swift"),
            ("java", "src/main/java/shop/A.java"),
        ] {
            let found = catalog(&written_in(language, file), &english).code();
            let found = found.unwrap_err();
            let said: Vec<_> = found.iter().map(ToString::to_string).collect();
            assert_eq!(said, [format!("en.toml: acme.a: {why}")], "{language}");
        }
    }
    // A file that does not hold the message is written.
    let other = "[b]\nnote = \"n\"\nmessage = \"m\"\n";
    let english = format!("{}{other}", one("{$x}", "list"));
    let plain = format!("{}groups = [\"b\"]\n", written_in("python", "a.py"));
    assert!(catalog(&plain, &english).code().is_ok());
}

/// The application's own words are a text to every language, and to
/// `lunarlight-said` a phrase.
#[test]
fn a_phrase_is_written_in_every_language() {
    let english = "[a]\nnote = \"n\"\nmessage = \"the bot will {$x}\"\n\
                   arguments.x = { kind = \"phrase\", shown = \"public\" }\n";
    let rust = catalog(RUST, english).code().unwrap();
    assert!(
        rust[0].text().contains("fn a(x: Phrase<'_>)"),
        "{}",
        rust[0].text()
    );
    for (language, file, said) in [
        ("python", "a.py", "x: str"),
        ("go", "shop/a.go", "x string"),
        ("swift", "A.swift", "_ x: String"),
        ("java", "src/main/java/shop/A.java", "String x"),
        ("typescript", "a.ts", "said.phrase(x)"),
    ] {
        let code = catalog(&written_in(language, file), english)
            .code()
            .unwrap();
        assert!(
            code[0].text().contains(said),
            "{language}: {}",
            code[0].text()
        );
    }
}

#[test]
fn a_file_of_go_is_in_a_directory_named_as_a_package_is() {
    for file in ["a.go", "go/type/a.go", "go/web-hook/a.go", "../a.go"] {
        let found = catalog(&written_in("go", file), "").code().unwrap_err();
        let said: Vec<_> = found.iter().map(ToString::to_string).collect();
        assert_eq!(
            said,
            [format!(
                "catalog.toml: {file}: the file is in no directory whose name a Go package can have"
            )]
        );
    }
    assert!(catalog(&written_in("python", "a.py"), "").code().is_ok());
}
