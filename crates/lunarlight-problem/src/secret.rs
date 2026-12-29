//! A secret that could not be read, one bound to hosts that are none, and
//! one that would have been sent where it is not bound to, explained.
//!
//! Here and not beside the error, because this crate depends on
//! `lunarlight-secret` and the reverse would be a cycle (SPEC 2.1,
//! principle 5).

use lunarlight_secret::{BoundError, Misdirected, MisdirectedKind, SecretError};

use crate::code::Code;
use crate::messages;
use crate::problem::{Explain, Problem};

/// A secret's name is kept to the detail, which no document holds: an
/// application that answers a stranger with the problem tells nobody the
/// names of its environment variables, or which credential is absent or
/// bound wrong. The sentences say what happened to a secret this needs,
/// and whoever runs it reads which in the detail.
impl Explain for SecretError {
    fn explain(&self, code: Code) -> Problem {
        let needed = messages::secret_needed();
        let problem = match self {
            Self::Missing { .. } => Problem::saying(
                code,
                &messages::secret_missing_what(),
                &needed,
                &messages::secret_missing_todo(),
            ),
            Self::Clashing { .. } => Problem::saying(
                code,
                &messages::secret_clashing_what(),
                &messages::secret_clashing_means(),
                &messages::secret_clashing_todo(),
            ),
            Self::Unreadable { .. } => Problem::saying(
                code,
                &messages::secret_unreadable_what(),
                &needed,
                &messages::secret_unreadable_todo(),
            ),
            Self::Unavailable { .. } => Problem::saying(
                code,
                &messages::secret_unavailable_what(),
                &messages::secret_unavailable_means(),
                &messages::secret_unavailable_todo(),
            ),
        };
        problem.detailed(self)
    }
}

impl Explain for BoundError {
    fn explain(&self, code: Code) -> Problem {
        Problem::saying(
            code,
            &messages::secret_unbound_what(),
            &messages::secret_unbound_means(),
            &messages::secret_unbound_todo(),
        )
        .detailed(self)
    }
}

/// The secret's name, where it has one, is in the refusal, which is the
/// detail, and not in the sentences, as a [`SecretError`]'s is not.
impl Explain for Misdirected {
    fn explain(&self, code: Code) -> Problem {
        let what = match self.reason() {
            MisdirectedKind::Plain => messages::secret_misdirected_plain(),
            _ => messages::secret_misdirected_elsewhere(),
        };
        let means = messages::secret_misdirected_means();
        Problem::saying(code, &what, &means, &messages::secret_misdirected_todo()).detailed(self)
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_secret::Secret;

    use super::*;

    crate::codes! {
        index: "https://acme.example/errors",
        NO_SECRET = "ACME-1" { status: 500, title: "A secret is missing", docs: "Set it." }
    }

    fn name() -> String {
        "SMTP_LOGIN".to_owned()
    }

    /// The secret's name is in none of the three sentences, and nowhere in
    /// the document a stranger may be answered with.
    fn unnamed(problem: &Problem) {
        for said in [problem.what(), problem.means(), problem.todo()] {
            assert!(!said.contains("SMTP_LOGIN"), "{said}");
        }
        assert!(!problem.document().contains("SMTP_LOGIN"));
    }

    #[test]
    fn a_missing_secret_is_named_in_the_detail_alone() {
        let problem = SecretError::Missing { name: name() }.explain(NO_SECRET);
        assert_eq!(problem.code(), NO_SECRET);
        assert_eq!(problem.what(), "A secret this needs is not set.");
        assert_eq!(problem.means(), "What needs it cannot be done without it.");
        assert_eq!(
            problem.todo(),
            "Set the secret the detail names where this platform keeps its secrets."
        );
        assert_eq!(
            problem.detail(),
            Some("no secret is named SMTP_LOGIN; set it where this platform keeps secrets")
        );
        unnamed(&problem);
    }

    #[test]
    fn a_clashing_secret_says_to_keep_one_and_names_the_places_in_the_detail() {
        let problem = SecretError::Clashing { name: name() }.explain(NO_SECRET);
        assert_eq!(
            problem.what(),
            "A secret this needs is given more than one way."
        );
        assert_eq!(
            problem.means(),
            "Which value is meant is unclear, so none of them is used."
        );
        assert_eq!(
            problem.todo(),
            "Keep the secret in one of the places the detail names, and remove it from the others."
        );
        assert_eq!(
            problem.detail(),
            Some(
                "SMTP_LOGIN is given more than one way, among SMTP_LOGIN, SMTP_LOGIN_FILE, \
                 the secrets directory and the secret store; keep one"
            )
        );
        unnamed(&problem);
    }

    #[test]
    fn an_unreadable_secret_keeps_its_name_its_file_and_the_reason_as_detail() {
        let problem = SecretError::Unreadable {
            name: name(),
            path: "/run/secrets/smtp".to_owned(),
            reason: "Permission denied (os error 13)".to_owned(),
        }
        .explain(NO_SECRET);
        assert_eq!(
            problem.what(),
            "The file that holds a secret this needs could not be read."
        );
        assert_eq!(problem.means(), "What needs it cannot be done without it.");
        assert_eq!(
            problem.todo(),
            "Check that the file the detail names exists and that this process may read it."
        );
        assert_eq!(
            problem.detail(),
            Some(
                "SMTP_LOGIN is named in /run/secrets/smtp, which could not be read: \
                 Permission denied (os error 13)"
            )
        );
        assert!(!problem.document().contains("/run"));
        unnamed(&problem);
    }

    #[test]
    fn a_host_that_is_none_says_how_one_is_written_and_keeps_the_fault_as_detail() {
        let secret: Secret<String> = Secret::named(name(), "not-a-real-login");
        let refused = secret
            .only_to(["api.example", "*.api.example"])
            .unwrap_err();
        let problem = refused.explain(NO_SECRET);
        assert_eq!(problem.code(), NO_SECRET);
        assert_eq!(
            problem.what(),
            "A secret is bound to a host that is not a host name or an address on its own."
        );
        assert_eq!(
            problem.means(),
            "The secret is not bound, so nothing that needs it is sent."
        );
        assert_eq!(
            problem.todo(),
            "Write each host as a name or an address alone, such as api.example, with no \
             scheme, port, path or wildcard, as the detail says."
        );
        assert_eq!(problem.detail(), Some(refused.to_string().as_str()));
    }

    #[test]
    fn a_misdirected_secret_is_named_in_the_refusal_kept_as_detail() {
        let value = "not-a-real-login";
        let secret: Secret<String> = Secret::named(name(), value);
        let secret = secret.only_to(["api.example"]).unwrap();
        let refused = secret.misdirected(Some("evil.example"), true).unwrap();
        let problem = refused.explain(NO_SECRET);
        assert_eq!(problem.code(), NO_SECRET);
        assert_eq!(
            problem.what(),
            "A secret would have been sent to a host it is not bound to."
        );
        assert_eq!(
            problem.means(),
            "The request was not sent, so the secret went nowhere."
        );
        assert_eq!(
            problem.todo(),
            "Check the URL the request was made for: a secret goes only to the hosts the code \
             that reads it binds it to, over HTTPS unless that code takes plain HTTP."
        );
        assert_eq!(
            problem.detail(),
            Some(
                "a secret bound to hosts goes to no other, and evil.example is not one of \
                 them, in the secret SMTP_LOGIN"
            )
        );
        assert!(!format!("{problem:?} {problem}").contains(value));
        unnamed(&problem);

        let hostless = secret.misdirected(None, true).unwrap().explain(NO_SECRET);
        assert_eq!(
            hostless.what(),
            "A secret would have been sent to a host it is not bound to."
        );
        unnamed(&hostless);
    }

    #[test]
    fn a_secret_sent_in_the_clear_says_so_named_or_not() {
        let secret: Secret<String> = Secret::new("not-a-real-login");
        let secret = secret.only_to(["api.example"]).unwrap();
        let refused = secret.misdirected(Some("api.example"), false).unwrap();
        let problem = refused.explain(NO_SECRET);
        assert_eq!(
            problem.what(),
            "A secret would have been sent over plain HTTP."
        );
        let named: Secret<String> = Secret::named(name(), "not-a-real-login");
        let named = named.only_to(["api.example"]).unwrap();
        let refused = named.misdirected(Some("api.example"), false).unwrap();
        let problem = refused.explain(NO_SECRET);
        assert_eq!(
            problem.what(),
            "A secret would have been sent over plain HTTP."
        );
        assert!(
            problem
                .detail()
                .is_some_and(|detail| detail.contains("SMTP_LOGIN"))
        );
        unnamed(&problem);
        let unlisted = secret.misdirected(Some("evil.example"), true).unwrap();
        assert_eq!(
            unlisted.explain(NO_SECRET).what(),
            "A secret would have been sent to a host it is not bound to."
        );
    }

    #[test]
    fn a_secret_its_store_could_not_read_keeps_its_name_and_the_reason_as_detail() {
        let problem =
            SecretError::unavailable(name(), "the vault did not answer").explain(NO_SECRET);
        assert_eq!(problem.code(), NO_SECRET);
        assert_eq!(
            problem.what(),
            "A secret this needs could not be read where this platform keeps its secrets."
        );
        assert_eq!(
            problem.means(),
            "What needs it cannot be done without it, and no other place was looked in for it."
        );
        assert_eq!(
            problem.todo(),
            "Check that the secret store answers, and that this process may read the secret the \
             detail names from it."
        );
        assert_eq!(
            problem.detail(),
            Some(
                "SMTP_LOGIN could not be read where this platform keeps secrets: the vault did \
                 not answer"
            )
        );
        unnamed(&problem);
    }
}
