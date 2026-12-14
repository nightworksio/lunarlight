//! A file a generator wrote that its language's grammar did not read back,
//! explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::Unread;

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

#[cfg(test)]
mod tests {
    use lunarlight_schema::Schema;

    use super::*;
    use crate::{Generator, Language};

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        UNWRITTEN = "ACME-1" { status: 500, title: "Not generated", docs: "Report it." }
    }

    #[test]
    fn a_file_not_read_back_says_nothing_was_written_and_names_the_file() {
        let schema = r#"{"$defs": {"Pet": {"type": "object"}}}"#;
        let model = Schema::read(schema).unwrap().model().unwrap();
        let unread = Generator::new(Language::Python)
            .kept(&model, |_| Err("unexpected indent".to_owned()))
            .unwrap_err();
        let problem = unread.explain(UNWRITTEN);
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
            Some(format!("{} is not read back: unexpected indent", unread.path()).as_str())
        );
    }
}
