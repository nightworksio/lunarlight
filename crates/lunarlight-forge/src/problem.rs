//! A request that cannot be written, or a forge's answer that cannot be
//! read, explained.

use lunarlight_http::Credential;
use lunarlight_problem::{Code, Explain, Problem};

#[cfg(feature = "ci")]
use crate::AnnotateError;
#[cfg(feature = "contents")]
use crate::WriteError;
use crate::{Error, Kind, messages};

impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let unasked = messages::explained_unasked();
        let refused = messages::explained_refused();
        let (what, means, todo) = match self.reason() {
            Kind::BadUrl
            | Kind::BadRepository
            | Kind::BadName
            | Kind::BadPath
            | Kind::Empty
            | Kind::TooMany => (
                messages::explained_written_what(),
                unasked,
                messages::explained_written_todo(),
            ),
            // A token is refused as every component refuses a credential.
            Kind::BadToken => Credential::explained(),
            Kind::Conflict => (
                messages::explained_conflict_what(),
                messages::explained_unwritten(),
                messages::explained_conflict_todo(),
            ),
            Kind::NotAFile => (
                messages::explained_file_what(),
                refused,
                messages::explained_file_todo(),
            ),
            Kind::Missing => (
                messages::explained_missing_what(),
                messages::explained_missing_means(),
                messages::explained_missing_todo(),
            ),
            Kind::Declined => (
                messages::explained_declined_what(),
                messages::explained_declined_means(),
                messages::explained_declined_todo(),
            ),
            Kind::Unsupported => (
                messages::explained_unsupported_what(),
                unasked,
                messages::explained_unsupported_todo(),
            ),
            Kind::Unauthorized | Kind::Forbidden => (
                messages::explained_token_what(),
                refused,
                messages::explained_token_todo(),
            ),
            Kind::RateLimited => (
                messages::explained_limited_what(),
                refused,
                messages::explained_limited_todo(),
            ),
            Kind::Elsewhere => (
                messages::explained_elsewhere_what(),
                refused,
                messages::explained_elsewhere_todo(),
            ),
            Kind::NotAnEvent => (
                messages::explained_event_what(),
                messages::explained_event_means(),
                messages::explained_event_todo(),
            ),
            Kind::NoToken => (
                messages::explained_no_token_what(),
                refused,
                messages::explained_no_token_todo(),
            ),
            Kind::Unsigned => (
                messages::explained_unsigned_what(),
                unasked,
                messages::explained_unsigned_todo(),
            ),
            Kind::Unanswered(_) => (
                messages::explained_unanswered_what(),
                messages::explained_unanswered_means(),
                messages::explained_unanswered_todo(),
            ),
            _ => (
                messages::explained_unread_what(),
                refused,
                messages::explained_unread_todo(),
            ),
        };
        Problem::saying(code, &what, &means, &todo).detailed(self)
    }
}

#[cfg(feature = "contents")]
impl<E> Explain for WriteError<E> {
    /// A refusal explains itself as the [`Error`] it holds. What the
    /// caller's function failed with is the caller's to explain: the
    /// problem names the file alone.
    fn explain(&self, code: Code) -> Problem {
        match self {
            Self::Refused { error, .. } => error.explain(code),
            Self::Wanted { path, .. } => Problem::saying(
                code,
                &messages::explained_wanted_what(),
                &messages::explained_unwritten(),
                &messages::explained_wanted_todo(),
            )
            .detailed(&messages::wanted_file(path)),
        }
    }
}

#[cfg(feature = "ci")]
impl Explain for AnnotateError {
    /// A change of a check run explains itself as the [`Error`] it holds,
    /// with how many annotations were sent before it as its detail says.
    fn explain(&self, code: Code) -> Problem {
        self.error().explain(code).detailed(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(feature = "ci")]
    use lunarlight_http::HttpError;
    use lunarlight_http::UnansweredKind;
    #[cfg(feature = "ci")]
    use lunarlight_said::Said;
    use lunarlight_said::Says;
    #[cfg(feature = "ci")]
    use lunarlight_secret::SecretText;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        FORGE = "ACME-8" { status: 502, title: "Forge", docs: "Look at the forge." }
    }

    #[cfg(feature = "contents")]
    #[test]
    fn a_set_of_files_not_written_explains_its_refusal_or_names_the_file() {
        let refused: WriteError<String> = WriteError::Refused {
            error: Box::new(Error::answered(Kind::Conflict, 409, None)),
            commits: vec!["c1".to_owned()],
        };
        let problem = refused.explain(FORGE);
        assert!(problem.what().starts_with("The branch holds other"));
        let wanted = WriteError::Wanted {
            path: "a/b".to_owned(),
            error: "no template",
        };
        let problem = wanted.explain(FORGE);
        assert_eq!(problem.code(), FORGE);
        assert_eq!(problem.what(), "What a file should hold could not be told.");
        assert_eq!(problem.detail(), Some("the file at `a/b`"));
        let said = problem.detail_said().map(Said::id);
        assert_eq!(said, Some("forge.wanted.file"));
    }

    #[cfg(feature = "ci")]
    #[test]
    fn a_check_run_not_changed_explains_its_refusal_and_counts_what_was_sent() {
        let http = HttpError::new(
            UnansweredKind::Broken,
            &SecretText::plain("https://api.github.com"),
            "hung up",
        );
        let failed = AnnotateError::from(http);
        let problem = failed.explain(FORGE);
        assert_eq!(problem.code(), FORGE);
        assert!(problem.what().starts_with("The forge did not answer"));
        assert_eq!(problem.detail(), Some(failed.to_string().as_str()));
        assert_eq!(problem.detail_said(), Some(&failed.said()));
        assert!(
            failed
                .to_string()
                .ends_with("after 0 annotations were sent")
        );
    }

    #[test]
    fn each_kind_says_what_it_means_and_what_to_do() {
        for (kind, what) in [
            (Kind::BadRepository, "The forge, the repository"),
            (Kind::Unsupported, "The forge's API cannot"),
            (Kind::Forbidden, "The forge refuses the token"),
            (Kind::RateLimited, "The forge's rate limit"),
            (Kind::Elsewhere, "The forge led to a page"),
            (Kind::BadPath, "The forge, the repository"),
            (Kind::BadToken, "A credential could not be carried"),
            (Kind::Conflict, "The branch holds other"),
            (Kind::NotAFile, "What is at the path"),
            (
                Kind::Missing,
                "What the write or the listing names is not there",
            ),
            (Kind::Declined, "The forge declined"),
            (Kind::NotAnEvent, "The delivery's headers name no event"),
            (Kind::Unsigned, "The app's JWT could not be signed"),
            (Kind::NoToken, "The forge answered with no token"),
            (
                Kind::Unanswered(UnansweredKind::TimedOut),
                "The forge did not answer",
            ),
            (Kind::Malformed, "The forge's answer cannot be read"),
        ] {
            let error = Error::answered(kind, 500, None);
            let problem = error.explain(FORGE);
            assert_eq!(problem.code(), FORGE);
            assert!(problem.what().starts_with(what), "{kind:?}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
            assert_eq!(problem.detail_said(), Some(&Says::said(&error)));
            assert!(problem.said().is_some(), "{kind:?}");
        }
    }
}
