use super::*;
use crate::random::Random;
use lunarlight_named::words;

#[test]
fn each_list_is_written_in_order_and_names_a_word_once() {
    let lists = [
        RUST,
        RUST_NOT_RAW,
        ECMASCRIPT,
        ECMASCRIPT_STRICT,
        TYPESCRIPT_TYPES,
        ECMASCRIPT_MEMBERS,
        PHP,
        PHP_TYPES,
        PHP_VARIABLES,
        PHP_MEMBERS,
        PYTHON,
        GO,
        GO_DECLARED,
        JAVA,
        JAVA_TYPES,
        JAVA_INHERITED,
        SWIFT,
        SWIFT_TYPES,
    ];
    for list in lists {
        assert!(list.windows(2).all(|pair| pair[0] < pair[1]), "{list:?}");
    }
    for language in Language::ALL {
        for place in Place::ALL {
            let words = language.reserved(place);
            assert!(
                words.windows(2).all(|pair| pair[0] < pair[1]),
                "{language:?} {place:?}"
            );
        }
    }
    for word in RUST_NOT_RAW {
        assert!(RUST.contains(word));
    }
}

#[test]
fn each_language_keeps_as_many_words_from_each_place_as_its_sources_list() {
    let counts = [
        (Language::Rust, [53, 53, 53, 53]),
        (Language::TypeScript, [48, 3, 58, 48]),
        (Language::Php, [79, 1, 96, 1]),
        (Language::Python, [36, 36, 36, 36]),
        (Language::Go, [72, 26, 72, 26]),
        (Language::Java, [63, 63, 59, 54]),
        (Language::Swift, [74, 74, 76, 74]),
    ];
    for (language, counts) in counts {
        for (place, count) in Place::ALL.into_iter().zip(counts) {
            assert_eq!(
                language.reserved(place).len(),
                count,
                "{language:?} {place:?}"
            );
        }
    }
}

#[test]
fn a_reserved_word_is_found_where_its_language_keeps_it() {
    assert!(Language::Rust.is_reserved("type", Place::Member));
    assert!(Language::Rust.is_reserved("Self", Place::Type));
    assert!(!Language::Rust.is_reserved("union", Place::Type));
    assert!(!Language::Rust.is_reserved("Type", Place::Type));
    assert!(Language::TypeScript.is_reserved("string", Place::Type));
    assert!(!Language::TypeScript.is_reserved("string", Place::Variable));
    assert!(Language::TypeScript.is_reserved("eval", Place::Function));
    assert!(!Language::TypeScript.is_reserved("class", Place::Member));
    assert!(Language::TypeScript.is_reserved("__proto__", Place::Member));
    assert!(!Language::TypeScript.is_reserved("type", Place::Variable));
    assert!(Language::Php.is_reserved("Class", Place::Type));
    assert!(Language::Php.is_reserved("LIST", Place::Function));
    assert!(Language::Php.is_reserved("String", Place::Type));
    assert!(!Language::Php.is_reserved("string", Place::Function));
    assert!(Language::Php.is_reserved("__line__", Place::Function));
    assert!(Language::Php.is_reserved("this", Place::Variable));
    assert!(!Language::Php.is_reserved("This", Place::Variable));
    assert!(!Language::Php.is_reserved("list", Place::Variable));
    assert!(Language::Php.is_reserved("CLASS", Place::Member));
    assert!(!Language::Php.is_reserved("list", Place::Member));
    assert!(Language::Python.is_reserved("None", Place::Variable));
    assert!(!Language::Python.is_reserved("none", Place::Variable));
    assert!(Language::Python.is_reserved("class", Place::Member));
    assert!(!Language::Python.is_reserved("match", Place::Variable));
    assert!(!Language::Python.is_reserved("", Place::Variable));
    assert!(Language::Go.is_reserved("func", Place::Member));
    assert!(Language::Go.is_reserved("string", Place::Type));
    assert!(Language::Go.is_reserved("main", Place::Function));
    assert!(!Language::Go.is_reserved("string", Place::Variable));
    assert!(!Language::Go.is_reserved("len", Place::Member));
    assert!(Language::Java.is_reserved("record", Place::Type));
    assert!(!Language::Java.is_reserved("record", Place::Function));
    assert!(Language::Java.is_reserved("toString", Place::Function));
    assert!(Language::Java.is_reserved("wait", Place::Member));
    assert!(!Language::Java.is_reserved("wait", Place::Variable));
    assert!(Language::Java.is_reserved("new", Place::Variable));
    assert!(Language::Swift.is_reserved("Protocol", Place::Type));
    assert!(!Language::Swift.is_reserved("Protocol", Place::Member));
    assert!(Language::Swift.is_reserved("await", Place::Variable));
    assert!(!Language::Swift.is_reserved("string", Place::Type));
}

#[test]
fn a_reserved_word_is_raw_in_rust_where_it_can_be_and_followed_by_an_underscore_elsewhere() {
    let cases = [
        (Language::Rust, "type", Place::Member, "r#type"),
        (Language::Rust, "gen", Place::Function, "r#gen"),
        (Language::Rust, "self", Place::Variable, "self_"),
        (Language::Rust, "Self", Place::Type, "Self_"),
        (Language::Rust, "crate", Place::Member, "crate_"),
        (Language::Rust, "super", Place::Function, "super_"),
        (Language::Rust, "_", Place::Variable, "__"),
        (Language::Rust, "union", Place::Type, "union"),
        (Language::TypeScript, "class", Place::Variable, "class_"),
        (Language::TypeScript, "class", Place::Member, "class"),
        (
            Language::TypeScript,
            "constructor",
            Place::Member,
            "constructor_",
        ),
        (Language::Php, "List", Place::Type, "List_"),
        (Language::Php, "this", Place::Variable, "this_"),
        (Language::Python, "from", Place::Member, "from_"),
        (Language::Python, "type", Place::Variable, "type"),
        (Language::Go, "type", Place::Member, "type_"),
        (Language::Java, "notify", Place::Function, "notify_"),
        (Language::Swift, "default", Place::Function, "default_"),
    ];
    for (language, word, place, expected) in cases {
        assert_eq!(
            language.unreserved(word, place),
            expected,
            "{language:?} {word}"
        );
    }
    assert!(matches!(
        Language::Rust.unreserved("note", Place::Type),
        Cow::Borrowed("note")
    ));
}

#[test]
fn a_text_becomes_a_name_in_the_casing_asked_for() {
    let cases = [
        (
            Language::Rust,
            "Type",
            Casing::Snake,
            Place::Member,
            Some("r#type"),
        ),
        (
            Language::Rust,
            "self",
            Casing::Pascal,
            Place::Type,
            Some("Self_"),
        ),
        (
            Language::Rust,
            "user id",
            Casing::ScreamingSnake,
            Place::Function,
            Some("USER_ID"),
        ),
        (
            Language::TypeScript,
            "the-class",
            Casing::Camel,
            Place::Variable,
            Some("theClass"),
        ),
        (
            Language::TypeScript,
            "class",
            Casing::Camel,
            Place::Variable,
            Some("class_"),
        ),
        (
            Language::Php,
            "class",
            Casing::Pascal,
            Place::Type,
            Some("Class_"),
        ),
        (
            Language::Php,
            "class",
            Casing::Camel,
            Place::Variable,
            Some("class"),
        ),
        (
            Language::Python,
            "2FA code",
            Casing::Snake,
            Place::Variable,
            Some("_2fa_code"),
        ),
        (
            Language::Python,
            "2FA code",
            Casing::Pascal,
            Place::Type,
            Some("_2faCode"),
        ),
        (
            Language::Python,
            "none",
            Casing::Pascal,
            Place::Variable,
            Some("None_"),
        ),
        (
            Language::TypeScript,
            "--",
            Casing::Camel,
            Place::Variable,
            None,
        ),
        (
            Language::TypeScript,
            "",
            Casing::Snake,
            Place::Variable,
            None,
        ),
        (
            Language::Rust,
            "user id",
            Casing::Kebab,
            Place::Variable,
            None,
        ),
    ];
    for (language, text, casing, place, expected) in cases {
        assert_eq!(
            language.identifier(text, casing, place).as_deref(),
            expected,
            "{language:?} {text:?} {casing:?} {place:?}"
        );
    }
}

/// Whether `name` is a name of ASCII letters, digits and `_` that does not
/// start with a digit, with `r#` before it allowed in Rust.
fn takes(language: Language, name: &str) -> bool {
    let bare = match language {
        Language::Rust => name.strip_prefix("r#").unwrap_or(name),
        _ => name,
    };
    bare.bytes()
        .next()
        .is_some_and(|first| !first.is_ascii_digit())
        && bare
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

#[test]
fn every_name_made_is_one_its_language_takes() {
    let pieces = [
        "type",
        "class",
        "self",
        "Self",
        "this",
        "list",
        "none",
        "None",
        "2",
        "fa",
        " ",
        "-",
        "_",
        "string",
        "__proto__",
        "I",
        "d",
        "\u{e9}",
        "async",
    ];
    let mut random = Random::new(0x5afe_c0de_5afe_c0de);
    for _ in 0..5_000 {
        let text = random.text(&pieces);
        for language in Language::ALL {
            for place in Place::ALL {
                for casing in Casing::ALL {
                    let made = language.identifier(&text, casing, place);
                    let Some(name) = made else {
                        assert!(
                            casing == Casing::Kebab || words(&text).is_empty(),
                            "{text:?}"
                        );
                        continue;
                    };
                    assert!(takes(language, &name), "{language:?} {text:?} gave {name}");
                    let raw = language == Language::Rust && name.starts_with("r#");
                    assert!(raw || !language.is_reserved(&name, place), "{name}");
                }
            }
        }
    }
}

#[test]
fn a_place_and_a_language_are_named_as_the_vectors_name_them() {
    let places: Vec<&str> = Place::ALL.iter().map(|place| place.name()).collect();
    assert_eq!(places, ["function", "member", "type", "variable"]);
    let languages: Vec<&str> = Language::ALL
        .iter()
        .map(|language| language.name())
        .collect();
    assert_eq!(
        languages,
        ["go", "java", "php", "python", "rust", "swift", "typescript"]
    );
    for language in Language::ALL {
        assert_eq!(Language::named(language.name()), Some(language));
    }
    assert_eq!(Language::named("Rust"), None);
    assert_eq!(Language::named("javascript"), None);
}

#[test]
fn each_language_indents_as_its_formatter_does() {
    use crate::writer::Indent;
    assert_eq!(Language::Rust.indent(), Indent::Spaces(4));
    assert_eq!(Language::TypeScript.indent(), Indent::Spaces(2));
    assert_eq!(Language::Php.indent(), Indent::Spaces(4));
    assert_eq!(Language::Python.indent(), Indent::Spaces(4));
    assert_eq!(Language::Go.indent(), Indent::Tab);
    assert_eq!(Language::Java.indent(), Indent::Spaces(4));
    assert_eq!(Language::Swift.indent(), Indent::Spaces(4));
}
