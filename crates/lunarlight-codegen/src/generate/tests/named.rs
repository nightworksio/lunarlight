//! The names phpstan keeps for itself, which only a shape of PHP goes around.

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
    for language in Language::ALL {
        let plain = Generator::new(language);
        assert!(holds(plain.clone(), "Scalar"), "{language:?}");
        assert!(!holds(plain.clone(), "Scalar_"), "{language:?}");
        if language != Language::Php {
            assert!(!holds(plain.shapes(), "Scalar_"), "{language:?}");
        }
    }
}
