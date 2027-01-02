//! The names phpstan keeps for itself, which only a shape of PHP goes around,
//! and what a type is named in a language that has no types of its own here.

use super::*;

#[test]
fn a_name_phpstan_keeps_is_kept_by_all_but_a_shape_of_php() {
    let text =
        r#"{"$defs": {"Scalar": {"type": "object", "properties": {"id": {"type": "string"}}}}}"#;
    let holds = |generator: Generator, name: &str| {
        let files = generator.files(&model(text)).unwrap();
        files.iter().any(|file| file.text.contains(name))
    };
    assert!(holds(Generator::new(Language::Php).shapes(), "Scalar_"));
    for language in Generator::LANGUAGES {
        let plain = Generator::new(language);
        assert!(holds(plain.clone(), "Scalar"), "{language:?}");
        assert!(!holds(plain.clone(), "Scalar_"), "{language:?}");
        if language != Language::Php {
            assert!(!holds(plain.shapes(), "Scalar_"), "{language:?}");
        }
    }
}

/// What writes a client beside types may write one in any language, so each
/// names a type, whether a generator writes it or not.
#[test]
fn a_type_has_a_name_in_every_language() {
    let model = model(
        r#"{"$defs": {
            "string": {"type": "object", "properties": {"user-id": {"type": "string"}}},
            "pet owner": {"type": "object", "properties": {"user-id": {"type": "string"}}}
        }}"#,
    );
    for (language, string) in [
        (Language::Go, "String"),
        (Language::Java, "String"),
        (Language::Swift, "String"),
        (Language::Php, "String_"),
    ] {
        let names: Vec<String> = names(&model, language).into_values().collect();
        assert_eq!(names, ["PetOwner", string], "{language:?}");
    }
}

/// A field is named in the casing its language names one in, and a name
/// taken twice has a number in it.
#[test]
fn a_field_is_cased_as_its_language_names_one() {
    for (language, first, second) in [
        (Language::Go, "UserId", "UserId2"),
        (Language::Java, "userId", "userId2"),
        (Language::Swift, "userId", "userId2"),
        (Language::Python, "user_id", "user_id_2"),
    ] {
        let mut fields = plan::Members::fields(language, &[]);
        assert_eq!(fields.take("user-id", "x").name, first, "{language:?}");
        assert_eq!(fields.take("user id", "x").name, second, "{language:?}");
    }
}
