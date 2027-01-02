//! A token that could not be had, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::{AccessTokenError, Error, Reason, messages};

/// A setting is the caller's to correct; an answer is the service's, and
/// says whether asking again may help.
impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self.reason() {
            Reason::Setting => (
                messages::explained_bad_setting_what(),
                messages::explained_bad_setting_means(),
                messages::explained_bad_setting_todo(),
            ),
            Reason::Url => (
                messages::explained_bad_url_what(),
                messages::explained_bad_url_means(),
                messages::explained_bad_url_todo(),
            ),
            Reason::Refused => (
                messages::explained_refused_what(),
                messages::explained_ungranted(),
                messages::explained_refused_todo(),
            ),
            Reason::RateLimited => (
                messages::explained_rate_limited_what(),
                messages::explained_busy_means(),
                messages::explained_busy_todo(),
            ),
            Reason::Busy => (
                messages::explained_busy_what(),
                messages::explained_busy_means(),
                messages::explained_busy_todo(),
            ),
            Reason::TooLarge => (
                messages::explained_too_large_what(),
                messages::explained_too_large_means(),
                messages::explained_endpoint(),
            ),
            Reason::Malformed => (
                messages::explained_malformed_what(),
                messages::explained_malformed_means(),
                messages::explained_endpoint(),
            ),
            Reason::Tokenless => (
                messages::explained_tokenless_what(),
                messages::explained_ungranted(),
                messages::explained_tokenless_todo(),
            ),
            Reason::Issuer => (
                messages::explained_wrong_issuer_what(),
                messages::explained_wrong_issuer_means(),
                messages::explained_wrong_issuer_todo(),
            ),
            Reason::Resource => (
                messages::explained_wrong_resource_what(),
                messages::explained_wrong_resource_means(),
                messages::explained_wrong_resource_todo(),
            ),
            Reason::State => (
                messages::explained_wrong_state_what(),
                messages::explained_wrong_state_means(),
                messages::explained_wrong_state_todo(),
            ),
            Reason::Unsigned => (
                messages::explained_unsigned_what(),
                messages::explained_unsent(),
                messages::explained_unsigned_todo(),
            ),
            Reason::Unrandom => (
                messages::explained_unrandom_what(),
                messages::explained_unsent(),
                messages::explained_unrandom_todo(),
            ),
            Reason::Unanswered => (
                messages::explained_unanswered_what(),
                messages::explained_unanswered_means(),
                messages::explained_unanswered_todo(),
            ),
            Reason::UnknownKey => (
                messages::explained_unknown_key_what(),
                messages::explained_unchecked(),
                messages::explained_unknown_key_todo(),
            ),
            Reason::UnfitKey => (
                messages::explained_unfit_key_what(),
                messages::explained_unchecked(),
                messages::explained_unfit_key_todo(),
            ),
        };
        Problem::saying(code, &what, &means, &todo)
    }
}

/// Every refusal of a token is one sentence to whoever presented it, as its
/// challenge says one [fault](AccessTokenError::fault) for each: an answer that tells a
/// wrong audience from a wrong signature helps whoever forges one. Which it was
/// is the detail, which is for the log and in no answer.
///
/// A scope that is missing is told, since the token is good, and so is that a
/// token could not be checked, without the words of its issuer.
impl Explain for AccessTokenError {
    fn explain(&self, code: Code) -> Problem {
        let undone = messages::explained_access_undone();
        let (what, means, todo) = match self {
            Self::Unchecked(_) => (
                messages::explained_access_unchecked_what(),
                messages::explained_access_unchecked_means(),
                messages::explained_access_unchecked_todo(),
            ),
            Self::Scope => (
                messages::explained_access_scope_what(),
                undone,
                messages::explained_access_scope_todo(),
            ),
            _ => (
                messages::explained_access_refused_what(),
                undone,
                messages::explained_access_refused_todo(),
            ),
        };
        Problem::saying(code, &what, &means, &todo).detailed(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        OAUTH = "ACME-4" { status: 502, title: "No token", docs: "Correct the setting." }
    }

    #[test]
    fn each_reason_is_explained_under_the_callers_code() {
        for reason in [
            Reason::Setting,
            Reason::Url,
            Reason::Refused,
            Reason::RateLimited,
            Reason::Busy,
            Reason::TooLarge,
            Reason::Malformed,
            Reason::Tokenless,
            Reason::Issuer,
            Reason::Resource,
            Reason::State,
            Reason::Unsigned,
            Reason::Unrandom,
            Reason::Unanswered,
            Reason::UnknownKey,
            Reason::UnfitKey,
        ] {
            let problem = Error::from(reason).explain(OAUTH);
            assert_eq!(problem.code(), OAUTH);
            assert!(!problem.what().is_empty(), "{reason:?}");
            assert!(!problem.means().is_empty(), "{reason:?}");
            assert!(!problem.todo().is_empty(), "{reason:?}");
            assert_eq!(problem.detail(), None, "{reason:?}");
            // What happened is of the reason alone; what it means and what to
            // do may be another's too.
            let said = problem.said().unwrap();
            assert_eq!(
                said.what().id(),
                format!("oauth.explained.{}.what", reason.name())
            );
        }
        assert_eq!(
            Error::from(Reason::State).explain(OAUTH).todo(),
            "Sign in again from the start."
        );
    }

    /// The three sentences `refused` is answered with, its detail being its own.
    fn said(refused: &AccessTokenError) -> [String; 3] {
        let problem = refused.explain(OAUTH);
        assert_eq!(problem.code(), OAUTH);
        assert_eq!(problem.detail(), Some(refused.to_string().as_str()));
        [problem.what(), problem.means(), problem.todo()].map(str::to_owned)
    }

    #[test]
    fn each_refusal_of_a_token_is_one_sentence_and_its_reason_the_detail() {
        let one = said(&AccessTokenError::Malformed);
        assert_eq!(one[0], "The access token is not accepted.");
        for refused in [
            AccessTokenError::Type,
            AccessTokenError::Algorithm,
            AccessTokenError::Issuer,
            AccessTokenError::Bound,
            AccessTokenError::Audience,
            AccessTokenError::Expired,
            AccessTokenError::NotYet,
            AccessTokenError::UnknownKey,
            AccessTokenError::UnfitKey,
            AccessTokenError::Signature,
            AccessTokenError::Inactive,
        ] {
            assert_eq!(said(&refused), one, "{refused:?}");
        }
        let scope = said(&AccessTokenError::Scope);
        assert_eq!(
            scope[0],
            "The access token lacks a scope this request needs."
        );
        assert_eq!(scope[1], one[1]);
    }

    #[test]
    fn a_token_that_was_not_checked_may_be_good_and_its_issuer_s_words_are_the_detail() {
        let unchecked = AccessTokenError::from(Error::from(Reason::Busy));
        let [what, means, todo] = said(&unchecked);
        assert_eq!(what, "The access token could not be checked.");
        assert!(means.ends_with("the token may be good."));
        assert_eq!(todo, "Send the request again later.");
    }
}
