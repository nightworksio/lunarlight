//! A request that cannot be written, or a forge's answer that cannot be
//! read, explained.

use lunarlight_http::Credential;
use lunarlight_problem::{Code, Explain, Problem};

use crate::{AnnotateError, Error, Kind, WriteError};

/// What it means that the caller's own input was refused: nothing was
/// asked of the forge.
const UNASKED: &str = "Nothing was asked of the forge.";

/// What it means that the forge was asked and its answer refused.
const REFUSED: &str = "Nothing the forge answered was used.";

impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self.reason() {
            Kind::BadUrl
            | Kind::BadRepository
            | Kind::BadName
            | Kind::BadPath
            | Kind::Empty
            | Kind::TooMany => (
                "The forge, the repository or what was asked of it is not written as the forge reads it.",
                UNASKED,
                "Name the API by its HTTPS URL, the repository as `owner/name` or a GitLab project's full path, give each title, branch, tag, message and app's issuer, and each file by its path, once.",
            ),
            // A token is refused as every component refuses a credential.
            Kind::BadToken => Credential::EXPLAINED,
            Kind::Conflict => (
                "The branch holds other than the write expected.",
                "Nothing was written.",
                "Read what the branch holds now, then write again against it.",
            ),
            Kind::NotAFile => (
                "What is at the path is not a file: a directory, a link or a submodule.",
                REFUSED,
                "Name the path of a file.",
            ),
            Kind::Missing => (
                "What the write or the listing names is not there: the repository, the branch, the commit, the run, the job, the variable or the pull request, or the project a listing's later page reads.",
                "Nothing was written, and a listing cut short is not answered as if it were whole.",
                "Make the branch, or name what is there, and read a listing again from its first page.",
            ),
            Kind::Declined => (
                "The forge declined to do what was asked.",
                "Nothing was done.",
                "Read what the forge said of it, put that right, then ask again.",
            ),
            Kind::Unsupported => (
                "The forge's API cannot do what was asked.",
                UNASKED,
                "Ask it another way the forge takes, such as without labels by name on Forgejo or without a draft on GitLab.",
            ),
            Kind::Unauthorized | Kind::Forbidden => (
                "The forge refuses the token, or what it may do.",
                REFUSED,
                "Give a token that may read or write the repository, with the scopes the forge asks for.",
            ),
            Kind::RateLimited => (
                "The forge's rate limit was reached.",
                REFUSED,
                "Wait until it resets, then ask again; with a token the limit is higher.",
            ),
            Kind::Elsewhere => (
                "The forge led to a page outside the API it was asked of.",
                REFUSED,
                "Name the API at the address the forge writes its own links with.",
            ),
            Kind::NotAnEvent => (
                "The delivery's headers name no event of a forge this reads.",
                "Nothing of the delivery was read.",
                "Send the forge's webhook here with its own headers, and read it as the forge that sends it.",
            ),
            Kind::NoToken => (
                "The forge answered with no token a header can carry.",
                REFUSED,
                "Ask for the token again later, and report the forge if it answers the same.",
            ),
            Kind::Unsigned => (
                "The app's JWT could not be signed.",
                UNASKED,
                "Give the app's private key, as GitHub wrote it, to a signer that signs RS256 with it, and sign at the time it is now.",
            ),
            Kind::Unanswered(_) => (
                "The forge did not answer.",
                "The request may or may not have reached it.",
                "Check that the forge can be reached from here, then try again.",
            ),
            _ => (
                "The forge's answer cannot be read.",
                REFUSED,
                "Try again later, and report the forge if it answers the same.",
            ),
        };
        Problem::new(code, what, means, todo).with_detail(&self.to_string())
    }
}

impl<E> Explain for WriteError<E> {
    /// A refusal explains itself as the [`Error`] it holds. What the
    /// caller's function failed with is the caller's to explain: the
    /// problem names the file alone.
    fn explain(&self, code: Code) -> Problem {
        match self {
            Self::Refused { error, .. } => error.explain(code),
            Self::Wanted { path, .. } => Problem::new(
                code,
                "What a file should hold could not be told.",
                "Nothing was written.",
                "Read why the function that says what each file holds failed, put that right, then write again.",
            )
            .with_detail(&format!("the file at `{path}`")),
        }
    }
}

impl Explain for AnnotateError {
    /// A change of a check run explains itself as the [`Error`] it holds,
    /// with how many annotations were sent before it as its detail says.
    fn explain(&self, code: Code) -> Problem {
        self.error().explain(code).with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lunarlight_http::{HttpError, UnansweredKind};
    use lunarlight_secret::SecretText;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        FORGE = "ACME-8" { status: 502, title: "Forge", docs: "Look at the forge." }
    }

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
    }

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
        }
    }
}
