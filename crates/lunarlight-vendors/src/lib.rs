//! Layer 1, values: what a vendor's own words for a refusal mean, the
//! same to every client of the vendor.
//!
//! A service names why it refused in words of its own beside the status:
//! Google by the gRPC `status` and the `reason` of an error's details, or
//! in its older APIs by the `reason` of each of its `errors`. One vendor
//! answers several clients: Google is Gmail to `mail`, Cloud Translation to
//! `translate` and Gemini to `llm`. A client that read the words alone
//! could take `dailyLimitExceeded` for a rate limit, which a wait cures,
//! where another takes it for a quota spent, which a wait does not. So a
//! vendor's words are listed here once, each with its [`Meaning`], and each
//! client maps a meaning to a kind of its own.
//!
//! - [`google::meaning`] reads Google's words, and [`google::WORDS`] lists
//!   them.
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

/// What a vendor's word for a refusal means, whichever client reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Meaning {
    /// The account has spent what it may, or pays for nothing: a wait
    /// does not cure it.
    Quota,
    /// The key or the token was refused, or may not do what was asked.
    Unauthorized,
    /// A rate limit was reached: a wait cures it.
    RateLimited,
    /// The service is overloaded for now.
    Overloaded,
    /// The service failed on its side.
    Failed,
}

impl Meaning {
    /// Every meaning, in this order.
    pub const ALL: [Self; 5] = [
        Self::Quota,
        Self::Unauthorized,
        Self::RateLimited,
        Self::Overloaded,
        Self::Failed,
    ];

    /// Its name, as the tables write it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Quota => "quota",
            Self::Unauthorized => "unauthorized",
            Self::RateLimited => "rate_limited",
            Self::Overloaded => "overloaded",
            Self::Failed => "failed",
        }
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
