//! A post that was not cut, its request not written, or its message not
//! posted, explained.

use lunarlight_http::Credential;
use lunarlight_problem::{Code, Explain, Problem};

use crate::{Error, Kind};

/// What it means that the post or the target was refused before anything
/// was sent: the vendor was asked nothing.
const UNASKED: &str = "Nothing was sent to the chat.";

/// What it means that the vendor was asked and did not take the message:
/// no one reads it.
const UNPOSTED: &str = "The chat did not take the message, and no one reads it.";

/// What it means that a delivery was not read: nothing it asks is done.
const UNHEARD: &str = "Nothing it asks is done, and no answer is sent.";

/// What happened, what it means and what to do, where a body the caller
/// wrote is not one that is sent.
const UNWRITTEN: (&str, &str, &str) = (
    "The body is not JSON a receiver is sent.",
    UNASKED,
    "Write the body with a JSON writer, each key of an object once, with no byte order mark before it, nested at most 64 deep and at most 1 MiB long.",
);

/// How a request a target with no token cannot write is explained.
const TOKENLESS: (&str, &str, &str) = (
    "The request needs a token, and the target holds none.",
    UNASKED,
    "Sign the target with the bot's token, or ask it only for the answers to commands and presses, which need none.",
);
/// How a reason a server's audit log does not keep is explained.
const UNREASONED: (&str, &str, &str) = (
    "The reason for the act is not one the server's audit log keeps.",
    UNASKED,
    "Say why in one line of at most 512 characters.",
);

impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self.reason() {
            Kind::NoTitle | Kind::BadLink | Kind::BadMarker => (
                "The post's title, its link or its marker is not one a chat shows.",
                UNASKED,
                "Give the post a title, a link that is https:// or http:// with its address percent-encoded, and a marker, and a name to mark under, of lower-case letters and digits.",
            ),
            Kind::BadMention | Kind::TooManyMentions => (
                "The post mentions someone the chat cannot mention.",
                UNASKED,
                "Name each person or group by the chat's own id for them, a group only on Slack and Discord, no one on Mastodon, and at most 100 of them.",
            ),
            // A token is refused as every component refuses a credential.
            Kind::BadToken => Credential::EXPLAINED,
            Kind::BadUrl
            | Kind::BadPlace
            | Kind::BadLanguage
            | Kind::BadPriority
            | Kind::BadTag
            | Kind::BadCommand => (
                "The webhook, the API, the channel, the room, the language, the priority, the tag or the command is not one a request is written for.",
                UNASKED,
                "Give the webhook's URL as the chat shows it, an API by its HTTPS URL, a channel, a room or a topic by its id, a language as two or three lower-case letters, a priority and tags the chat takes, and a command's prefix as one word.",
            ),
            Kind::BadId | Kind::Unthreaded | Kind::NoPart | Kind::NoKey | Kind::Unsupported => (
                "The message is asked for out of its thread.",
                UNASKED,
                "Send the messages of a thread in order, to the target that cut it, each with the answers to those before it, give a Matrix post a key, and write each Discord id as Discord writes one.",
            ),
            Kind::BadProfile => (
                "The post's profile does not write the chat's markup safely.",
                UNASKED,
                "Start the profile from the vendor's own and change only how it looks: its marks to one or two of *, _ or ~, its bullet, tasks and rule to spaces, -, *, +, _, =, ., ,, ;, ?, ^, % and signs such as dashes, bullets, arrows, mathematical operators, box drawing, shapes, dingbats and emoji, and its fences only where the vendor's fences code.",
            ),
            Kind::NoToken => TOKENLESS,
            Kind::BadPayload => UNWRITTEN,
            Kind::BadReason => UNREASONED,
            Kind::Markdown => (
                "The post's Markdown cannot be read.",
                UNASKED,
                "Write the text as Markdown the reader takes, by the reason the error names.",
            ),
            Kind::TooNarrow | Kind::TooManyParts => (
                "The post does not fit the messages the chat takes.",
                UNASKED,
                "Shorten the title, the link or the text, or raise the limits where the chat takes more.",
            ),
            Kind::RateLimited | Kind::Down => (
                "The chat asks to be asked again later.",
                UNPOSTED,
                "Send the message again once the wait it asked for has passed.",
            ),
            Kind::AuthFailed => (
                "The chat did not take the credential, or it may not post there.",
                UNPOSTED,
                "Give a token or a webhook the chat issued, allowed to post where the post goes.",
            ),
            Kind::Gone => (
                "The webhook or the channel is gone.",
                UNPOSTED,
                "Stop posting to it, and give the webhook or the channel that takes its place.",
            ),
            Kind::TooLarge => (
                "The chat answered that the message is larger than it takes.",
                UNPOSTED,
                "Lower the limits the post is cut to, since the chat takes less than they say.",
            ),
            Kind::Refused => (
                "The chat refused the request.",
                UNPOSTED,
                "Read the chat's code for the refusal, and change the request or the target.",
            ),
            Kind::BadButton | Kind::TooManyButtons => (
                "A button is not one the chat shows.",
                UNASKED,
                "Give each button a label and a link or an id the chat takes, and a message no more buttons than the chat shows.",
            ),
            Kind::BadName | Kind::TooManyChoices => (
                "A name or a list of choices is not one the chat takes.",
                UNASKED,
                "Name each thread, command, option and role as the chat names one, each once, describe each command and option within the chat's bounds, and offer no more choices, options or commands than it takes.",
            ),
            Kind::Unvouched | Kind::Unread => (
                "What came in is not a command or a press its chat vouched for.",
                UNHEARD,
                "Answer it with a refusal, and check the key, the signing secret or the token it is checked with is the chat's own.",
            ),
        };
        let problem = Problem::new(code, what, means, todo).with_detail(&self.to_string());
        match self.retry_after() {
            Some(wait) => problem.with_retry_after(wait),
            None => problem,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Vendor;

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
        assert_eq!(problem.retry_after(), None);
    }

    #[test]
    fn each_kind_of_the_chat_s_answer_says_what_it_means_and_what_to_do() {
        let answered =
            |kind| Error::of(kind, Vendor::Slack).answered(400, Some("no_service"), None, None);
        for (error, what) in [
            (answered(Kind::RateLimited), "The chat asks"),
            (answered(Kind::Down), "The chat asks"),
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
