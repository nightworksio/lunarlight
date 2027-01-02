//! Layer 1, values: what a vendor's own words for a refusal mean, the
//! same to every client of the vendor.
//!
//! A service names why it refused in words of its own beside the status: Google
//! by the gRPC `status` and the `reason` of an error's details, or in its older
//! APIs by the `reason` of each of its `errors`.
//!
//! One vendor answers several clients: Google is Gmail to `mail`, Cloud
//! Translation to `translate` and Gemini to `llm`. A client that read the words
//! alone could take `dailyLimitExceeded` for a rate limit, which a wait cures,
//! where another takes it for a quota spent, which a wait does not.
//!
//! So a vendor's words are listed here once, each with its [`Meaning`], and
//! each client maps a meaning to a kind of its own.
//!
//! - [`Meaning`]: a quota spent, a credential refused, a rate limit reached, a
//!   service overloaded for now, or one that failed on its side.
//! - [`google::meaning`] reads Google's words: the gRPC status codes, the
//!   reasons of `ErrorInfo`, and the reasons of the `errors` its older APIs
//!   write. [`google::WORDS`] lists them.
//!
//! `tables.json` holds every word with the name of its meaning, for the twins'
//! tests to read.
//!
//! It names nothing: it reads a word, never a response, so the status and
//! the headers stay the client's to read.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so any
// sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]

pub mod google;

#[cfg(test)]
mod tables;

lunarlight_named::set! {
    /// What a vendor's word for a refusal means, whichever client reads it.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    #[non_exhaustive]
    pub enum Meaning {
        /// The account has spent what it may, or pays for nothing: a wait
        /// does not cure it.
        Quota = "quota",
        /// The key or the token was refused, or may not do what was asked.
        Unauthorized = "unauthorized",
        /// A rate limit was reached: a wait cures it.
        RateLimited = "rate_limited",
        /// The service is overloaded for now.
        Overloaded = "overloaded",
        /// The service failed on its side.
        Failed = "failed",
    }
}

#[cfg(test)]
mod tests {
    use super::Meaning;

    #[test]
    fn each_meaning_has_a_name_of_its_own() {
        let names = Meaning::ALL.map(Meaning::name);
        assert_eq!(
            names,
            [
                "quota",
                "unauthorized",
                "rate_limited",
                "overloaded",
                "failed"
            ]
        );
    }
}
