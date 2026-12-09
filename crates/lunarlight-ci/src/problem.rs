//! A step's output that could not be written, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::command::OutputError;

/// The name and the delimiter are the caller's own, and nothing of the
/// value is shown: the error holds its kind alone.
impl Explain for OutputError {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self {
            Self::Name => "Name the output with no line break, `=` or `<` in it.",
            Self::Delimiter | Self::DelimiterInValue => {
                "Draw a new delimiter at random, one line long, as the runner's toolkit does."
            }
        };
        Problem::new(
            code,
            "A step's output could not be written.",
            "Nothing was written, so no later step reads it.",
            todo,
        )
        .with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        NO_OUTPUT = "ACME-1" { status: 500, title: "No output", docs: "Write it again." }
    }

    #[test]
    fn each_output_not_written_says_what_to_change() {
        let drawn = "Draw a new delimiter at random, one line long, as the runner's toolkit does.";
        for (error, todo) in [
            (
                OutputError::Name,
                "Name the output with no line break, `=` or `<` in it.",
            ),
            (OutputError::Delimiter, drawn),
            (OutputError::DelimiterInValue, drawn),
        ] {
            let problem = error.explain(NO_OUTPUT);
            assert_eq!(problem.code(), NO_OUTPUT);
            assert_eq!(problem.what(), "A step's output could not be written.");
            assert_eq!(
                problem.means(),
                "Nothing was written, so no later step reads it."
            );
            assert_eq!(problem.todo(), todo, "{error:?}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
    }
}
