//! Why a request for a file was refused, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::FileRefused;

/// In the words its answer has. Which of the reasons for a refused grant it
/// was is in the log alone, so its sentence, the detail, does not say.
impl Explain for FileRefused {
    fn explain(&self, code: Code) -> Problem {
        let [what, means, todo] = self.explained();
        Problem::saying(code, &what, &means, &todo).detailed(self)
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_files::GrantError;
    use lunarlight_said::Sentence;

    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        REFUSED = "ACME-1" { status: 403, title: "Refused", docs: "Ask for a new link." }
    }

    #[test]
    fn a_refusal_says_what_to_do_and_its_sentence_is_the_detail() {
        let refused = FileRefused::from(GrantError::Expired);
        let problem = refused.explain(REFUSED);
        assert_eq!(problem.code(), REFUSED);
        assert_eq!(
            [problem.what(), problem.means(), problem.todo()],
            refused.explained().each_ref().map(Sentence::english)
        );
        assert_eq!(problem.detail(), Some(refused.to_string().as_str()));
    }
}
