//! Layer 2, engines: where Slack's Web API is, and what it means by the error
//! codes it answers with.
//!
//! Slack refuses a call with a code, `{"ok": false, "error": "invalid_auth"}`
//! from a method of its Web API and the bare word from an incoming webhook.
//! What the caller does next depends on which code it is: a refused token is
//! refused again however often it is sent, a rate limit is waited out, a
//! channel that is gone stays gone.
//!
//! A component that posts a message and one that asks for a Socket Mode
//! connection read the same codes, and the two must stop on the same ones:
//! [`Refusal::of`] reads a code into what it means, from one list.
//!
//! ```
//! use lunarlight_slack::{Refusal, is_code};
//!
//! assert_eq!(Refusal::of("token_revoked"), Some(Refusal::Token));
//! assert_eq!(Refusal::of("ratelimited"), Some(Refusal::RateLimited));
//! assert_eq!(Refusal::of("Token_Revoked"), None);
//! assert!(is_code("channel_not_found"));
//! assert!(!is_code("channel not found"));
//! ```
//!
//! A code is compared as Slack writes it, lower case and all; one that is
//! not listed means nothing more than the status it came with. [`is_code`]
//! says whether a word is written as Slack writes a code at all, so that a
//! caller quotes a code in its own error and never whatever else a body
//! held.
//!
//! [`API`] is where the Web API is, the one base that posting a message and
//! asking for a connection both write a method's address below.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so any
// sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]

/// Where Slack's Web API is (<https://docs.slack.dev/apis/web-api/>), with
/// no `/` at its end: a method is at `{API}/{method}`, as
/// `https://slack.com/api/chat.postMessage`.
pub const API: &str = "https://slack.com/api";

/// The longest error code that is read as one: Slack's are a few words
/// joined by `_`, and a longer word is something else.
pub const MOST_CODE: usize = 64;

/// The code with which Slack says the caller asked too often, and which a
/// method answers beside a `Retry-After` header that says how long to wait.
pub const RATE_LIMITED: &str = "ratelimited";

/// The codes with which Slack refuses the token itself, or what it is
/// allowed to do: asking again with the same token is refused again
/// (<https://docs.slack.dev/reference/methods/chat.postMessage/#errors>,
/// <https://docs.slack.dev/reference/methods/apps.connections.open/#errors>).
pub const TOKEN: [&str; 11] = [
    "access_denied",
    "account_inactive",
    "ekm_access_denied",
    "invalid_auth",
    "invalid_token",
    "missing_scope",
    "no_permission",
    "not_allowed_token_type",
    "not_authed",
    "token_expired",
    "token_revoked",
];

/// The codes that say the webhook, the channel or the workspace is gone:
/// removed, turned off or archived (the same pages, and
/// <https://docs.slack.dev/messaging/sending-messages-using-incoming-webhooks/#handling-errors>).
pub const GONE: [&str; 9] = [
    "channel_is_archived",
    "channel_not_found",
    "is_archived",
    "no_active_hooks",
    "no_service",
    "no_service_id",
    "no_team",
    "team_disabled",
    "user_not_found",
];

/// The codes that say the message is too long.
pub const TOO_LARGE: [&str; 2] = ["msg_blocks_too_long", "msg_too_long"];

/// The codes that say Slack failed on its side, which asking again later
/// may get past.
pub const DOWN: [&str; 4] = [
    "fatal_error",
    "internal_error",
    "request_timeout",
    "service_unavailable",
];

/// What a code Slack refused a call with means for what the caller does
/// next. The set is closed, so a caller answers each.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Refusal {
    /// The token is refused, or what it may do does not cover the call: one
    /// of [`TOKEN`].
    Token,
    /// The caller asked too often: [`RATE_LIMITED`].
    RateLimited,
    /// What the call is about is gone: one of [`GONE`].
    Gone,
    /// The message is too long: one of [`TOO_LARGE`].
    TooLarge,
    /// Slack failed on its side: one of [`DOWN`].
    Down,
}

impl Refusal {
    /// Every refusal.
    pub const ALL: [Self; 5] = [
        Self::Token,
        Self::RateLimited,
        Self::Gone,
        Self::TooLarge,
        Self::Down,
    ];

    /// What `code` means, where Slack lists it; nothing where it does not,
    /// and the status it came with is all there is to go by.
    #[must_use]
    pub fn of(code: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|refusal| refusal.codes().contains(&code))
    }

    /// The codes that mean it.
    #[must_use]
    pub const fn codes(self) -> &'static [&'static str] {
        match self {
            Self::Token => &TOKEN,
            Self::RateLimited => &[RATE_LIMITED],
            Self::Gone => &GONE,
            Self::TooLarge => &TOO_LARGE,
            Self::Down => &DOWN,
        }
    }

    /// Its name, as the vectors write it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Token => "token",
            Self::RateLimited => "rate_limited",
            Self::Gone => "gone",
            Self::TooLarge => "too_large",
            Self::Down => "down",
        }
    }
}

/// Whether `word` is written as Slack writes an error code: one to
/// [`MOST_CODE`] lower-case ASCII letters and `_`.
#[must_use]
pub fn is_code(word: &str) -> bool {
    (1..=MOST_CODE).contains(&word.len())
        && word
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte == b'_')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_listed_code_means_its_refusal_and_no_other() {
        for refusal in Refusal::ALL {
            for code in refusal.codes() {
                assert_eq!(Refusal::of(code), Some(refusal), "{code}");
                assert!(is_code(code), "{code}");
            }
        }
        let names: Vec<&str> = Refusal::ALL.into_iter().map(Refusal::name).collect();
        assert_eq!(
            names,
            ["token", "rate_limited", "gone", "too_large", "down"]
        );
    }

    #[test]
    fn a_method_is_written_below_the_api() {
        assert_eq!(
            format!("{API}/chat.postMessage"),
            "https://slack.com/api/chat.postMessage"
        );
    }

    #[test]
    fn a_code_is_compared_as_slack_writes_it() {
        assert_eq!(Refusal::of("invalid_auth"), Some(Refusal::Token));
        assert_eq!(Refusal::of("INVALID_AUTH"), None);
        assert_eq!(Refusal::of(" invalid_auth"), None);
        assert_eq!(Refusal::of("invalid_arguments"), None);
        assert_eq!(Refusal::of(""), None);
    }

    #[test]
    fn a_code_is_a_short_word_of_lower_case_letters_and_underscores() {
        assert!(is_code("invalid_auth"));
        assert!(is_code("_"));
        assert!(!is_code(""));
        assert!(!is_code("Invalid"));
        assert!(!is_code("invalid-auth"));
        assert!(!is_code("invalid auth"));
        assert!(!is_code("error2"));
        assert!(!is_code("é"));
        assert!(is_code(&"a".repeat(MOST_CODE)));
        assert!(!is_code(&"a".repeat(MOST_CODE + 1)));
    }
}
