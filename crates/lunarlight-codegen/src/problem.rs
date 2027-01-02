//! Why a generator keeps no file, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::{Collided, GenerateError, ScopeError, Shown, Unread};

/// A file the grammar did not read is the generator's fault, never the
/// schema's: nothing was written, and the schema is what reproduces it.
/// The detail is the file's path and what the grammar said of it.
impl Explain for Unread {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "A generated file could not be read back as code.",
            "No file was written.",
            "Report it with the schema the types were generated from: the generator wrote code its language does not read.",
        )
        .with_detail(&self.to_string())
    }
}

/// Two names that are one are the schema's to part: nothing was written, and
/// the detail says every two.
impl Explain for Collided {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "Two names of a schema are written alike.",
            "No file was written.",
            "Rename one of each two in the schema, or ask the generator to number them.",
        )
        .with_detail(&self.to_string())
    }
}

/// A shape prints whole, so a secret is kept out of one only by the types
/// that are no shape: nothing was written, and the detail names each type.
impl Explain for Shown {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "A type that holds a secret would print it.",
            "No file was written.",
            "Generate classes, or ask for Python's shapes with secrets, which say what not to print.",
        )
        .with_detail(&self.to_string())
    }
}

/// Each reason as it explains itself.
impl Explain for GenerateError {
    fn explain(&self, code: Code) -> Problem {
        match self {
            Self::Unwritten(_) => Problem::new(
                code,
                "No types are written in this language.",
                "No file was written.",
                "Ask for a language the generator writes: PHP, Python, Rust or TypeScript.",
            )
            .with_detail(&self.to_string()),
            Self::Collided(collided) => collided.explain(code),
            Self::Shown(shown) => shown.explain(code),
            Self::Unread(unread) => unread.explain(code),
        }
    }
}

/// A name a scope does not take is the texts' to mend: nothing was named
/// for the source, and the detail says which and why.
impl Explain for ScopeError {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "A text cannot be given a name.",
            "Nothing was named for it.",
            "Change the text so that it gives a name of its own, or ask for names that are taken to be numbered.",
        )
        .with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_schema::Schema;

    use super::*;
    use crate::{Casing, Generator, Language, Place, Scope};

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        UNWRITTEN = "ACME-1" { status: 500, title: "Not generated", docs: "Report it." }
    }

    #[test]
    fn a_file_not_read_back_says_nothing_was_written_and_names_the_file() {
        let schema = r#"{"$defs": {"Pet": {"type": "object"}}}"#;
        let model = Schema::read(schema).unwrap().model().unwrap();
        let unkept = Generator::new(Language::Python)
            .kept(&model, |_| Err("unexpected indent".to_owned()))
            .unwrap_err();
        let problem = unkept.explain(UNWRITTEN);
        assert_eq!(problem.code(), UNWRITTEN);
        assert_eq!(
            problem.what(),
            "A generated file could not be read back as code."
        );
        assert_eq!(problem.means(), "No file was written.");
        assert_eq!(
            problem.todo(),
            "Report it with the schema the types were generated from: the generator wrote code its language does not read."
        );
        assert_eq!(
            problem.detail(),
            Some("__init__.py is not read back: unexpected indent")
        );
    }

    #[test]
    fn a_language_with_no_types_says_which_have_some() {
        let schema = r#"{"$defs": {"a-b": {"type": "object"}, "a_b": {"type": "object"}}}"#;
        let model = Schema::read(schema).unwrap().model().unwrap();
        for language in Language::ALL {
            let unkept = Generator::new(language).files(&model).unwrap_err();
            let written = Generator::LANGUAGES.contains(&language);
            assert_eq!(unkept.kind() == "collided", written, "{language:?}");
            if written {
                continue;
            }
            assert_eq!(unkept.kind(), "unwritten");
            let problem = unkept.explain(UNWRITTEN);
            assert_eq!(problem.code(), UNWRITTEN);
            assert_eq!(problem.what(), "No types are written in this language.");
            assert_eq!(problem.means(), "No file was written.");
            assert_eq!(
                problem.todo(),
                "Ask for a language the generator writes: PHP, Python, Rust or TypeScript."
            );
            let said = format!("no types are written in {}", language.name());
            assert_eq!(problem.detail(), Some(said.as_str()));
        }
    }

    #[test]
    fn two_names_written_alike_say_which_and_how_to_part_them() {
        let schema = r#"{"$defs": {"a-b": {"type": "object"}, "a_b": {"type": "object"}}}"#;
        let model = Schema::read(schema).unwrap().model().unwrap();
        let unkept = Generator::new(Language::Php)
            .kept(&model, |_| Ok(()))
            .unwrap_err();
        let problem = unkept.explain(UNWRITTEN);
        assert_eq!(problem.code(), UNWRITTEN);
        assert_eq!(problem.what(), "Two names of a schema are written alike.");
        assert_eq!(problem.means(), "No file was written.");
        assert_eq!(
            problem.todo(),
            "Rename one of each two in the schema, or ask the generator to number them."
        );
        assert_eq!(problem.detail(), Some("`AB` names both `a-b` and `a_b`"));
    }

    #[test]
    fn a_shape_that_would_print_a_secret_says_which_and_what_to_do() {
        let schema = r#"{"$defs": {"Key": {"type": "string", "x-secret": true}}}"#;
        let limits = lunarlight_schema::Limits::new();
        let model = Schema::read_marking("", &[("", schema)], limits, "x-secret")
            .unwrap()
            .model()
            .unwrap();
        let unkept = Generator::new(Language::Php)
            .shapes()
            .files(&model)
            .unwrap_err();
        let problem = unkept.explain(UNWRITTEN);
        assert_eq!(problem.code(), UNWRITTEN);
        assert_eq!(problem.what(), "A type that holds a secret would print it.");
        assert_eq!(problem.means(), "No file was written.");
        assert_eq!(
            problem.todo(),
            "Generate classes, or ask for Python's shapes with secrets, which say what not to print."
        );
        assert_eq!(
            problem.detail(),
            Some("`Key` would print a secret as a shape")
        );
    }

    #[test]
    fn a_name_not_taken_says_which_text_and_how_to_mend_it() {
        let mut scope = Scope::new(Language::Php, Place::Type);
        let pascal = Casing::Pascal;
        scope.reported("pet owner", pascal, "pet owner").unwrap();
        let unnamed = scope
            .reported("pet_owner", pascal, "pet_owner")
            .unwrap_err();
        let problem = unnamed.explain(UNWRITTEN);
        assert_eq!(problem.code(), UNWRITTEN);
        assert_eq!(problem.what(), "A text cannot be given a name.");
        assert_eq!(problem.means(), "Nothing was named for it.");
        assert_eq!(
            problem.todo(),
            "Change the text so that it gives a name of its own, or ask for names that are taken to be numbered."
        );
        assert_eq!(
            problem.detail(),
            Some("`PetOwner` names both `pet owner` and `pet_owner`")
        );
    }
}
