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

impl Explain for SecretError {
    fn explain(&self, code: Code) -> Problem {
        let needed = messages::secret_needed();
        match self {
            Self::Missing { name } => {
                let what = messages::secret_missing_what(name);
                Problem::saying(code, &what, &needed, &messages::secret_missing_todo(name))
            }
            Self::Clashing { name } => Problem::saying(
                code,
                &messages::secret_clashing_what(name),
                &messages::secret_clashing_means(),
                &messages::secret_clashing_todo(name),
            ),
            Self::Unreadable { name, .. } => {
                let what = messages::secret_unreadable_what(name);
                let todo = messages::secret_unreadable_todo();
                Problem::saying(code, &what, &needed, &todo).detailed(self)
            }
            Self::Unavailable { name, reason } => Problem::saying(
                code,
                &messages::secret_unavailable_what(name),
                &messages::secret_unavailable_means(),
                &messages::secret_unavailable_todo(name),
            )
            .with_detail(reason),
        }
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

impl Explain for Misdirected {
    fn explain(&self, code: Code) -> Problem {
        let what = match (self.reason(), self.secret()) {
            (MisdirectedKind::Plain, Some(name)) => messages::secret_misdirected_plain(name),
            (MisdirectedKind::Plain, None) => messages::secret_misdirected_plain_unnamed(),
            (_, Some(name)) => messages::secret_misdirected_elsewhere(name),
            (_, None) => messages::secret_misdirected_elsewhere_unnamed(),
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
    fn an_unreadable_secret_keeps_its_file_and_the_reason_as_detail() {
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
    fn a_misdirected_secret_is_named_and_keeps_the_refusal_as_detail() {
        let value = "not-a-real-login";
        let secret: Secret<String> = Secret::named(name(), value);
        let secret = secret.only_to(["api.example"]).unwrap();
        let refused = secret.misdirected(Some("evil.example"), true).unwrap();
        let problem = refused.explain(NO_SECRET);
        assert_eq!(problem.code(), NO_SECRET);
        assert_eq!(
            problem.what(),
            "The secret SMTP_LOGIN would have been sent to a host it is not bound to."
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

        let hostless = secret.misdirected(None, true).unwrap().explain(NO_SECRET);
        assert_eq!(
            hostless.what(),
            "The secret SMTP_LOGIN would have been sent to a host it is not bound to."
        );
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
        assert_eq!(
            refused.explain(NO_SECRET).what(),
            "The secret SMTP_LOGIN would have been sent over plain HTTP."
        );
        let unlisted = secret.misdirected(Some("evil.example"), true).unwrap();
        assert_eq!(
            unlisted.explain(NO_SECRET).what(),
            "A secret would have been sent to a host it is not bound to."
        );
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
