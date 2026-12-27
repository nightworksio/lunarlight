//! A type that has no document of its own, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::error::{Error, Kind};

/// The type's author wrote it, and mends it.
impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self.reason() {
            Kind::Conflict => "Give each of the two types a name of its own.",
            Kind::Format => "Name a format that is known for the value's type.",
            Kind::Shape => "Write the type's schema as one of the type `object`.",
            Kind::Schema => "Mend the schema of the type, or of one it names.",
        };
        let said = [
            "A type's schema cannot be listed.",
            "Whatever takes the type is not told what its values are.",
            todo,
        ];
        Problem::of(code, said, self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::Unknown;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        UNTYPED = "ACME-1" { status: 500, title: "No schema", docs: "Mend the type." }
    }

    #[test]
    fn each_kind_says_what_to_mend_and_its_sentence_is_the_detail() {
        let schema = r#"{"type": "string", "format": "phone"}"#;
        let unknown = Unknown::find("Note", schema).unwrap();
        let errors = [
            Error::conflict("Note"),
            Error::unknown(unknown),
            Error::shape("Note"),
            Error::unread("Note"),
        ];
        let todos = errors.map(|error| {
            let problem = error.explain(UNTYPED);
            assert_eq!(problem.code(), UNTYPED);
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
            problem.todo().to_owned()
        });
        assert_eq!(
            todos,
            [
                "Give each of the two types a name of its own.",
                "Name a format that is known for the value's type.",
                "Write the type's schema as one of the type `object`.",
                "Mend the schema of the type, or of one it names.",
            ]
        );
    }
}
