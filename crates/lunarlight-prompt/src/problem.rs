//! Why a question has no answer, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::PromptError;

/// What it means that a question has no answer.
const UNANSWERED: &str = "The program has no answer, and does not go on without one.";

/// None of it holds what was typed, as the error does not.
impl Explain for PromptError {
    fn explain(&self, code: Code) -> Problem {
        let (what, todo) = match self {
            Self::Closed => (
                "The input ended before the question was answered.",
                "Answer each question the program asks, or hand it a line for each.",
            ),
            Self::TooLong => (
                "The answer is longer than one is read.",
                "Give a shorter answer.",
            ),
            Self::NotText => ("The answer is not text.", "Give the answer in UTF-8."),
            Self::Wrong => (
                "No answer the question takes was given.",
                "Run the program again, and answer as the question says.",
            ),
            Self::NoChoices => (
                "There is nothing to choose from.",
                "Give the program what it offers a choice of.",
            ),
            Self::NoDefault => (
                "The answer that is taken where none is given is none of the choices.",
                "Name one of the choices as the default.",
            ),
            Self::NoTerminal => (
                "A secret is asked for, and there is no terminal to type it at.",
                "Run the program at a terminal, or hand it the secret the way it takes one from a script.",
            ),
            Self::Echoing => (
                "The terminal would show a secret as it is typed.",
                "Run the program at a terminal whose echo can be turned off.",
            ),
            Self::Failed(_) => (
                "The question could not be asked, or its answer not read.",
                "Look at the program's input and output, as the detail says.",
            ),
        };
        Problem::new(code, what, UNANSWERED, todo).with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        HOST = "ACME-9" { status: 500, title: "No answer", docs: "Answer it." }
    }

    #[test]
    fn each_reason_a_question_has_no_answer_says_what_to_do() {
        for (error, what, means, todo) in [
            (
                PromptError::Closed,
                "The input ended before the question was answered.",
                "The program has no answer, and does not go on without one.",
                "Answer each question the program asks, or hand it a line for each.",
            ),
            (
                PromptError::TooLong,
                "The answer is longer than one is read.",
                "The program has no answer, and does not go on without one.",
                "Give a shorter answer.",
            ),
            (
                PromptError::NotText,
                "The answer is not text.",
                "The program has no answer, and does not go on without one.",
                "Give the answer in UTF-8.",
            ),
            (
                PromptError::Wrong,
                "No answer the question takes was given.",
                "The program has no answer, and does not go on without one.",
                "Run the program again, and answer as the question says.",
            ),
            (
                PromptError::NoChoices,
                "There is nothing to choose from.",
                "The program has no answer, and does not go on without one.",
                "Give the program what it offers a choice of.",
            ),
            (
                PromptError::NoDefault,
                "The answer that is taken where none is given is none of the choices.",
                "The program has no answer, and does not go on without one.",
                "Name one of the choices as the default.",
            ),
            (
                PromptError::NoTerminal,
                "A secret is asked for, and there is no terminal to type it at.",
                "The program has no answer, and does not go on without one.",
                "Run the program at a terminal, or hand it the secret the way it takes one from a script.",
            ),
            (
                PromptError::Echoing,
                "The terminal would show a secret as it is typed.",
                "The program has no answer, and does not go on without one.",
                "Run the program at a terminal whose echo can be turned off.",
            ),
            (
                PromptError::from(std::io::Error::other("gone")),
                "The question could not be asked, or its answer not read.",
                "The program has no answer, and does not go on without one.",
                "Look at the program's input and output, as the detail says.",
            ),
        ] {
            let problem = error.explain(HOST);
            assert_eq!(problem.code(), HOST);
            assert_eq!(
                (problem.what(), problem.means(), problem.todo()),
                (what, means, todo)
            );
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
    }
}
