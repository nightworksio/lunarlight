//! A push that could not be written, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::{Error, Kind};

/// What every refusal means: nothing went to the push service.
const UNSENT: &str = "Nothing was sent to the push service.";

impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let (what, todo) = match self.reason() {
            Kind::Endpoint => (
                "The subscription's endpoint is not a push service's URL.",
                "Drop the subscription, and ask the browser to subscribe again: a push service's endpoint is an https URL with a host and no login.",
            ),
            Kind::Subscription => (
                "The subscription is not one a browser writes.",
                "Store what the browser's PushSubscription.toJSON() wrote, whole: its endpoint and its keys p256dh and auth.",
            ),
            Kind::Keys => (
                "The subscription's keys cannot be read.",
                "Drop the subscription, and ask the browser to subscribe again; store its keys p256dh and auth as it wrote them, in base64url.",
            ),
            Kind::Topic => (
                "The topic is not one a push service takes.",
                "Name the topic with 1 to 32 letters, digits, - and _.",
            ),
            Kind::Ttl => (
                "The message is asked to be kept longer than a push service reads.",
                "Ask for a TTL of at most 2147483648 seconds; a push service keeps a message for weeks at most whatever it is asked.",
            ),
            Kind::TooLong => (
                "The message is too long for one push.",
                "Send less in the message, or less padding, and have the service worker fetch the rest when it arrives.",
            ),
            Kind::Lifetime => (
                "The VAPID token would not last as long as a push service allows.",
                "Have each token last at least a second and at most 24 hours; 12 hours is usual.",
            ),
            Kind::Sealing => (
                "The message could not be sealed for the browser.",
                "Drop the subscription if its key is refused, and ask the browser to subscribe again; otherwise send from a host that has a source of random bytes.",
            ),
            Kind::Signing => (
                "The VAPID token could not be signed with the application server's key.",
                "Give the key with its own public half, as the Web Push library that made it wrote the pair.",
            ),
        };
        Problem::new(code, what, UNSENT, todo).with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_crypto::CryptoError;

    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        UNPUSHED = "ACME-1" { status: 422, title: "Not pushed", docs: "Push again." }
    }

    #[test]
    fn each_refusal_says_what_happened_and_what_to_do() {
        let cases = [
            (Error::new(Kind::Endpoint), "subscribe again"),
            (Error::new(Kind::Subscription), "toJSON()"),
            (Error::new(Kind::Keys), "p256dh and auth"),
            (Error::new(Kind::Topic), "1 to 32"),
            (Error::new(Kind::Ttl), "2147483648"),
            (Error::new(Kind::TooLong), "less padding"),
            (Error::new(Kind::Lifetime), "24 hours"),
            (
                Error::refused(Kind::Sealing, CryptoError::Refused { name: None }),
                "random bytes",
            ),
            (
                Error::refused(Kind::Signing, CryptoError::Refused { name: None }),
                "public half",
            ),
        ];
        for (error, todo) in cases {
            let problem = error.explain(UNPUSHED);
            assert_eq!(problem.code(), UNPUSHED);
            assert_eq!(problem.means(), UNSENT);
            assert_ne!(problem.what(), "");
            assert!(problem.todo().contains(todo), "{error:?}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
    }
}
