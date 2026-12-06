//! A secret that could not be read, explained.
//!
//! Here and not beside the error, because this crate depends on
//! `lunarlight-secret` and the reverse would be a cycle (SPEC 2.1,
//! principle 5).

use lunarlight_secret::SecretError;

use crate::code::Code;
use crate::problem::{Explain, Problem};

impl Explain for SecretError {
    fn explain(&self, code: Code) -> Problem {
        match self {
            Self::Missing { name } => Problem::new(
                code,
                format!("No secret is named {name}."),
                "What needs it cannot be done without it.",
                format!("Set {name} where this platform keeps its secrets."),
            ),
            Self::Clashing { name } => Problem::new(
                code,
                format!("The secret {name} is given more than one way."),
                "Which value is meant is unclear, so none of them is used.",
                format!(
                    "Keep one of {name}, {name}_FILE, the file in the secrets directory and the one in the secret store, and remove the others."
                ),
            ),
            Self::Unreadable { name, path, reason } => Problem::new(
                code,
                format!("The file that holds the secret {name} could not be read."),
                "What needs it cannot be done without it.",
                format!("Check that {path} exists and that this process may read it."),
            )
            .with_detail(reason),
            Self::Unavailable { name, reason } => Problem::new(
                code,
                format!(
                    "The secret {name} could not be read where this platform keeps its secrets."
                ),
                "What needs it cannot be done without it, and no other place was looked in for it.",
                format!(
                    "Check that the secret store answers, and that this process may read {name} from it."
                ),
            )
            .with_detail(reason),
            // Any other way the secret crate names is still a secret that
            // could not be read, and its own sentence says how.
            _ => Problem::new(
                code,
                format!("The secret {} could not be read.", self.name()),
                "What needs it cannot be done without it.",
                format!("Check how this platform gives {}: {self}.", self.name()),
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    crate::codes! {
        index: "https://acme.example/errors",
        NO_SECRET = "ACME-1" { status: 500, title: "A secret is missing", docs: "Set it." }
    }

    fn name() -> String {
        "SMTP_LOGIN".to_owned()
    }

    #[test]
    fn a_missing_secret_says_which_and_where_to_set_it() {
        let problem = SecretError::Missing { name: name() }.explain(NO_SECRET);
        assert_eq!(problem.code(), NO_SECRET);
        assert_eq!(problem.what(), "No secret is named SMTP_LOGIN.");
        assert_eq!(problem.means(), "What needs it cannot be done without it.");
        assert_eq!(
            problem.todo(),
            "Set SMTP_LOGIN where this platform keeps its secrets."
        );
        assert_eq!(problem.detail(), None);
    }

    #[test]
    fn a_clashing_secret_says_what_to_keep_one_of() {
        let problem = SecretError::Clashing { name: name() }.explain(NO_SECRET);
        assert_eq!(
            problem.what(),
            "The secret SMTP_LOGIN is given more than one way."
        );
        assert_eq!(
            problem.means(),
            "Which value is meant is unclear, so none of them is used."
        );
        assert_eq!(
            problem.todo(),
            "Keep one of SMTP_LOGIN, SMTP_LOGIN_FILE, the file in the secrets directory and the one in the secret store, and remove the others."
        );
        assert_eq!(problem.detail(), None);
    }

    #[test]
    fn an_unreadable_secret_says_which_file_and_keeps_the_reason_as_detail() {
        let problem = SecretError::Unreadable {
            name: name(),
            path: "/run/secrets/smtp".to_owned(),
            reason: "Permission denied (os error 13)".to_owned(),
        }
        .explain(NO_SECRET);
        assert_eq!(
            problem.what(),
            "The file that holds the secret SMTP_LOGIN could not be read."
        );
        assert_eq!(problem.means(), "What needs it cannot be done without it.");
        assert_eq!(
            problem.todo(),
            "Check that /run/secrets/smtp exists and that this process may read it."
        );
        assert_eq!(problem.detail(), Some("Permission denied (os error 13)"));
    }

    #[test]
    fn a_secret_its_store_could_not_read_says_which_and_keeps_the_reason_as_detail() {
        let problem =
            SecretError::unavailable(name(), "the vault did not answer").explain(NO_SECRET);
        assert_eq!(problem.code(), NO_SECRET);
        assert_eq!(
            problem.what(),
            "The secret SMTP_LOGIN could not be read where this platform keeps its secrets."
        );
        assert_eq!(
            problem.means(),
            "What needs it cannot be done without it, and no other place was looked in for it."
        );
        assert_eq!(
            problem.todo(),
            "Check that the secret store answers, and that this process may read SMTP_LOGIN from it."
        );
        assert_eq!(problem.detail(), Some("the vault did not answer"));
    }
}
