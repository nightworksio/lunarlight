//! Why nothing was built, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::Failed;

/// What to do is the step's, and the detail is what the step says, with its
/// name: it is of the project's own files, for whoever runs the build.
impl Explain for Failed {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "The app could not be built.",
            "There is no new build to serve.",
            self.step().todo(),
        )
        .with_detail(&format!("{}: {}", self.kind(), self.why()))
    }
}

#[cfg(test)]
mod tests {
    use crate::Step;

    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        HOST = "ACME-9" { status: 500, title: "Not built", docs: "Mend the step that failed." }
    }

    #[test]
    fn a_step_that_failed_says_what_to_do_about_it() {
        for step in Step::ALL {
            let problem = Failed::at(step, "it is so").explain(HOST);
            assert_eq!(problem.code(), HOST);
            assert_eq!(problem.what(), "The app could not be built.");
            assert_eq!(problem.means(), "There is no new build to serve.");
            assert_eq!(problem.todo(), step.todo());
            let detail = format!("{}: it is so", step.name());
            assert_eq!(problem.detail(), Some(detail.as_str()));
        }
    }
}
