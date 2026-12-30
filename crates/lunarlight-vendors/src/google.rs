//! Google's words for a refusal: the gRPC status codes its APIs answer
//! with, the `reason` of the `ErrorInfo` in an error's details, and the
//! `reason` of each of the `errors` its older APIs, Gmail's among them,
//! write.
//!
//! Each is written as Google writes it, and compared so: `keyInvalid` and
//! `API_KEY_INVALID` are two words for one meaning.

use crate::Meaning;

/// Google's words, each with what it means, as Google's documentation of
/// its errors says: "Errors" of the Cloud APIs' design guide for the
/// status codes and the reasons of `ErrorInfo`, and "Resolve errors" of
/// Gmail's API for the reasons of its `errors`.
///
/// `dailyLimitExceeded` is a quota: the limit holds for the rest of the
/// day, so a wait of moments does not cure it, and a client that sends
/// again would be refused all day.
pub const WORDS: [(&str, Meaning); 17] = [
    ("BILLING_DISABLED", Meaning::Quota),
    ("dailyLimitExceeded", Meaning::Quota),
    ("quotaExceeded", Meaning::Quota),
    ("API_KEY_INVALID", Meaning::Unauthorized),
    ("keyInvalid", Meaning::Unauthorized),
    ("UNAUTHENTICATED", Meaning::Unauthorized),
    ("PERMISSION_DENIED", Meaning::Unauthorized),
    ("SERVICE_DISABLED", Meaning::Unauthorized),
    ("ACCESS_TOKEN_EXPIRED", Meaning::Unauthorized),
    ("RATE_LIMIT_EXCEEDED", Meaning::RateLimited),
    ("rateLimitExceeded", Meaning::RateLimited),
    ("userRateLimitExceeded", Meaning::RateLimited),
    ("RESOURCE_EXHAUSTED", Meaning::RateLimited),
    ("UNAVAILABLE", Meaning::Overloaded),
    ("INTERNAL", Meaning::Failed),
    ("DEADLINE_EXCEEDED", Meaning::Failed),
    ("backendError", Meaning::Failed),
];

/// What Google means by `word`, where it is one of [`WORDS`].
///
/// ```
/// use lunarlight_vendors::{Meaning, google};
///
/// assert_eq!(google::meaning("dailyLimitExceeded"), Some(Meaning::Quota));
/// assert_eq!(google::meaning("RESOURCE_EXHAUSTED"), Some(Meaning::RateLimited));
/// assert_eq!(google::meaning("resource_exhausted"), None);
/// ```
#[must_use]
pub fn meaning(word: &str) -> Option<Meaning> {
    WORDS
        .iter()
        .find(|&&(written, _)| written == word)
        .map(|&(_, meaning)| meaning)
}

#[cfg(test)]
mod tests {
    use super::{WORDS, meaning};
    use crate::Meaning;

    #[test]
    fn every_word_means_what_the_list_says() {
        for (word, meant) in WORDS {
            assert_eq!(meaning(word), Some(meant), "{word}");
        }
    }

    #[test]
    fn a_word_is_read_as_it_is_written() {
        for word in [
            "",
            "dailylimitexceeded",
            "Unavailable",
            "INTERNAL ",
            "badRequest",
        ] {
            assert_eq!(meaning(word), None, "{word}");
        }
    }

    #[test]
    fn no_word_is_listed_twice_and_every_meaning_is_named() {
        for (at, (word, _)) in WORDS.iter().enumerate() {
            assert!(
                !WORDS[..at].iter().any(|(other, _)| other == word),
                "{word}"
            );
        }
        for meant in Meaning::ALL {
            assert!(
                WORDS.iter().any(|&(_, meaning)| meaning == meant),
                "{meant:?}"
            );
        }
    }
}
