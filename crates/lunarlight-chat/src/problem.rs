//! A post that was not cut, its request not written, or its message not
//! posted, explained.

use lunarlight_http::{Credential, ServiceAnswer};
use lunarlight_problem::{Code, Explain, Problem};
use lunarlight_said::Sentence;

use crate::{Error, Kind, messages};

impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let kind = self.reason();
        let (what, todo) = told(kind);
        let problem = Problem::saying(code, &what, &means(kind), &todo).detailed(self);
        match self.retry_after() {
            Some(wait) => problem.with_retry_after(wait),
            None => problem,
        }
    }
}

/// What a refusal of `kind` means for the post or the delivery.
fn means(kind: Kind) -> Sentence<'static> {
    match kind {
        Kind::BadToken => Credential::explained().1,
        // The vendor was asked and did not take the message: no one reads it.
        Kind::RateLimited
        | Kind::Down
        | Kind::AuthFailed
        | Kind::Gone
        | Kind::TooLarge
        | Kind::Refused => messages::explained_unposted(),
        // A delivery was not read: nothing it asks is done.
        Kind::Unvouched | Kind::Unread => messages::explained_unheard(),
        // The post or the target was refused before the vendor was asked.
        _ => ServiceAnswer::explained_unasked(),
    }
}

/// What happened in a refusal of `kind`, and what to do about it.
fn told(kind: Kind) -> (Sentence<'static>, Sentence<'static>) {
    match kind {
        Kind::NoTitle | Kind::BadLink | Kind::BadMarker => (
            messages::explained_post_what(),
            messages::explained_post_todo(),
        ),
        Kind::BadMention | Kind::TooManyMentions => (
            messages::explained_mention_what(),
            messages::explained_mention_todo(),
        ),
        // A token is refused as every component refuses a credential.
        Kind::BadToken => {
            let (what, _, todo) = Credential::explained();
            (what, todo)
        }
        Kind::BadUrl
        | Kind::BadPlace
        | Kind::BadLanguage
        | Kind::BadPriority
        | Kind::BadTag
        | Kind::BadCommand => (
            messages::explained_request_what(),
            messages::explained_request_todo(),
        ),
        Kind::BadId | Kind::Unthreaded | Kind::NoPart | Kind::NoKey | Kind::Unsupported => (
            messages::explained_thread_what(),
            messages::explained_thread_todo(),
        ),
        Kind::BadProfile => (
            messages::explained_profile_what(),
            messages::explained_profile_todo(),
        ),
        Kind::NoToken => (
            messages::explained_no_token_what(),
            messages::explained_no_token_todo(),
        ),
        Kind::BadPayload => (
            messages::explained_payload_what(),
            messages::explained_payload_todo(),
        ),
        Kind::BadReason => (
            messages::explained_reason_what(),
            messages::explained_reason_todo(),
        ),
        Kind::Markdown => (
            messages::explained_markdown_what(),
            messages::explained_markdown_todo(),
        ),
        Kind::TooNarrow | Kind::TooManyParts => (
            messages::explained_fit_what(),
            messages::explained_fit_todo(),
        ),
        // A wait is asked for as every service asks for one.
        Kind::RateLimited | Kind::Down => {
            let (what, _, todo) = ServiceAnswer::explained_waiting();
            (what, todo)
        }
        Kind::AuthFailed => (
            messages::explained_auth_what(),
            messages::explained_auth_todo(),
        ),
        Kind::Gone => (
            messages::explained_gone_what(),
            messages::explained_gone_todo(),
        ),
        Kind::TooLarge => (
            messages::explained_large_what(),
            messages::explained_large_todo(),
        ),
        Kind::Refused => (
            messages::explained_refused_what(),
            messages::explained_refused_todo(),
        ),
        Kind::BadButton | Kind::TooManyButtons => (
            messages::explained_button_what(),
            messages::explained_button_todo(),
        ),
        Kind::BadName | Kind::TooManyChoices => (
            messages::explained_name_what(),
            messages::explained_name_todo(),
        ),
        Kind::Unvouched | Kind::Unread => (
            messages::explained_unvouched_what(),
            messages::explained_unvouched_todo(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_said::{Said, Says};

    use super::*;
    use crate::Vendor;

    const UNASKED: &str = "Nothing was asked of the service.";
    const UNPOSTED: &str = "The chat did not take the message, and no one reads it.";
    const UNHEARD: &str = "Nothing it asks is done, and no answer is sent.";

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        CHAT = "ACME-12" { status: 502, title: "Chat", docs: "Look at the chat." }
    }

    fn explained(error: &Error, what: &str, means: &str) {
        let problem = error.explain(CHAT);
        assert_eq!(problem.code(), CHAT);
        assert!(problem.what().starts_with(what), "{error:?}");
        assert_eq!(problem.means(), means, "{error:?}");
        assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        assert_eq!(
            problem.detail_said().map(Said::json),
            Some(Says::said(error).json())
        );
        assert!(problem.said().is_some(), "{error:?}");
        assert_eq!(problem.retry_after(), None);
    }

    #[test]
    fn each_kind_of_the_chat_s_answer_says_what_it_means_and_what_to_do() {
        let answered =
            |kind| Error::of(kind, Vendor::Slack).answered(400, Some("no_service"), None, None);
        for (error, what) in [
            (answered(Kind::RateLimited), "The service asks"),
            (answered(Kind::Down), "The service asks"),
            (answered(Kind::AuthFailed), "The chat did not take"),
            (answered(Kind::Gone), "The webhook or the channel is gone"),
            (answered(Kind::TooLarge), "The chat answered"),
            (answered(Kind::Refused), "The chat refused"),
        ] {
            explained(&error, what, UNPOSTED);
        }
    }

    #[test]
    fn each_kind_found_before_asking_says_what_it_means_and_what_to_do() {
        for (error, what, means) in [
            (Error::new(Kind::NoTitle), "The post's title", UNASKED),
            (Error::new(Kind::BadLink), "The post's title", UNASKED),
            (Error::new(Kind::BadMarker), "The post's title", UNASKED),
            (Error::new(Kind::BadPayload), "The body is not", UNASKED),
            (
                Error::of(Kind::NoToken, Vendor::Discord),
                "The request needs a token",
                UNASKED,
            ),
            (
                Error::of(Kind::BadReason, Vendor::Discord),
                "The reason for the act",
                UNASKED,
            ),
            (
                Error::of(Kind::BadMention, Vendor::Teams),
                "The post mentions",
                UNASKED,
            ),
            (
                Error::of(Kind::TooManyMentions, Vendor::Discord),
                "The post mentions",
                UNASKED,
            ),
            (
                Error::of(Kind::BadUrl, Vendor::Teams),
                "The webhook, the API",
                UNASKED,
            ),
            (
                Error::of(Kind::BadPlace, Vendor::Matrix),
                "The webhook, the API",
                UNASKED,
            ),
            (
                Error::of(Kind::BadLanguage, Vendor::Mastodon),
                "The webhook, the API",
                UNASKED,
            ),
            (
                Error::of(Kind::BadPriority, Vendor::Ntfy),
                "The webhook, the API",
                UNASKED,
            ),
            (
                Error::of(Kind::BadTag, Vendor::Ntfy),
                "The webhook, the API",
                UNASKED,
            ),
            (
                Error::of(Kind::BadToken, Vendor::Slack),
                "A credential could not be carried",
                "No request carries it, so it is sent nowhere.",
            ),
            (
                Error::of(Kind::Unthreaded, Vendor::Matrix),
                "The message is asked",
                UNASKED,
            ),
            (
                Error::of(Kind::BadId, Vendor::Slack),
                "The message is asked",
                UNASKED,
            ),
            (
                Error::of(Kind::NoPart, Vendor::Slack),
                "The message is asked",
                UNASKED,
            ),
            (
                Error::of(Kind::NoKey, Vendor::Matrix),
                "The message is asked",
                UNASKED,
            ),
            (
                Error::of(Kind::Unsupported, Vendor::Slack),
                "The message is asked",
                UNASKED,
            ),
            (
                Error::of(Kind::Markdown, Vendor::Discord),
                "The post's Markdown",
                UNASKED,
            ),
            (
                Error::of(Kind::TooNarrow, Vendor::Discord),
                "The post does not fit",
                UNASKED,
            ),
            (
                Error::of(Kind::TooManyParts, Vendor::Discord),
                "The post does not fit",
                UNASKED,
            ),
        ] {
            explained(&error, what, means);
        }
    }

    #[test]
    fn each_kind_of_what_comes_in_says_what_it_means_and_what_to_do() {
        for (error, what, means) in [
            (
                Error::of(Kind::BadCommand, Vendor::Matrix),
                "The webhook, the API",
                UNASKED,
            ),
            (
                Error::of(Kind::Unvouched, Vendor::Slack),
                "What came in",
                UNHEARD,
            ),
            (
                Error::of(Kind::Unread, Vendor::Teams),
                "What came in",
                UNHEARD,
            ),
        ] {
            explained(&error, what, means);
        }
    }

    #[test]
    fn each_kind_of_a_button_or_a_name_says_what_it_means_and_what_to_do() {
        for (kind, what) in [
            (Kind::BadButton, "A button is not"),
            (Kind::TooManyButtons, "A button is not"),
            (Kind::BadName, "A name or a list"),
            (Kind::TooManyChoices, "A name or a list"),
            (Kind::BadProfile, "The post's profile"),
        ] {
            explained(&Error::of(kind, Vendor::Discord), what, UNASKED);
        }
    }

    #[test]
    fn a_wait_the_chat_asked_for_is_the_problem_s() {
        let wait = std::time::Duration::from_secs(3);
        let error =
            Error::of(Kind::RateLimited, Vendor::Discord).answered(429, None, Some(wait), None);
        assert_eq!(error.explain(CHAT).retry_after(), Some(wait));
    }
}
