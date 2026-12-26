//! Settings that cannot be used, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::Error;

/// Every setting is in the detail, by its name and what is wrong with it,
/// as each is put right on its own.
impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "The application's settings cannot be used.",
            "It did not start, so nothing was done with the settings that are good.",
            "Set each setting that is named as it says, and start the application again.",
        )
        .with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Fault;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        SETTINGS = "ACME-2" { status: 500, title: "No settings", docs: "Set them." }
    }

    #[test]
    fn every_setting_is_named_in_the_detail() {
        let error = Error::new(vec![Fault::missing("A"), Fault::wrong("B", "a path")]);
        let problem = error.explain(SETTINGS);
        assert_eq!(problem.code(), SETTINGS);
        assert_eq!(problem.what(), "The application's settings cannot be used.");
        assert!(problem.means().starts_with("It did not start"));
        assert!(problem.todo().starts_with("Set each setting"));
        assert_eq!(problem.detail(), Some(error.to_string().as_str()));
    }
}
