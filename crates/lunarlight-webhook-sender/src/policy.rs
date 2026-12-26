//! What a client is held to before a webhook is sent through it.

use std::fmt;
use std::time::Duration;

use lunarlight_egress::{OneLabel, Outward, Policy, SpecialUse};

/// Why no webhook is sent through a client: its policy lets a request go
/// where a subscriber's address must not lead, or wait without end.
///
/// A subscriber writes its own address, so it is one anybody may choose.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Unheld {
    /// It lets a request lead to an internal address, or to a host of the
    /// network by a name it lets in.
    Inward,
    /// It follows redirects, so that what is signed for one host is sent
    /// to another. Standard Webhooks has a redirect be a failure.
    Following,
    /// It has no total, so that a subscriber that answers a byte at a time
    /// holds its place for ever.
    Untimed,
}

impl Unheld {
    /// The kind's name, in `snake_case`, the one a caller matches.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::Inward => "inward",
            Self::Following => "following",
            Self::Untimed => "untimed",
        }
    }
}

/// The longest one request may take under `policy`, its connection's
/// opening among it, where a webhook may be sent under it.
pub(crate) fn longest(policy: &Policy) -> Result<Duration, Unheld> {
    let inward = policy.outward == Outward::InternalAllowed
        || policy.special_use != SpecialUse::Refused
        || policy.one_label != OneLabel::NONE;
    if inward {
        return Err(Unheld::Inward);
    }
    if policy.redirects > 0 {
        return Err(Unheld::Following);
    }
    let total = policy.total.ok_or(Unheld::Untimed)?;
    Ok(policy.connect.get().saturating_add(total.get()))
}

impl fmt::Display for Unheld {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Inward => "the client's policy lets a webhook lead into the network",
            Self::Following => "the client's policy follows redirects",
            Self::Untimed => "the client's policy gives an answer no total time",
        })
    }
}

impl std::error::Error for Unheld {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_policy_that_keeps_a_webhook_out_of_the_network_is_taken() {
        let both = Duration::from_secs(40);
        assert_eq!(longest(&Policy::STANDARD), Ok(both), "10 s and 30 s");
        let hosted = Policy::STANDARD.outward(Outward::NamesUnchecked);
        assert_eq!(longest(&hosted), Ok(both), "a host that looks names up");
    }

    #[test]
    fn each_policy_that_does_not_is_refused_by_what_it_lets_through() {
        let named = OneLabel::new(["db"]).unwrap();
        let followed = Policy {
            redirects: 1,
            ..Policy::STANDARD
        };
        let refused = [
            (Policy::STANDARD.outward(Outward::InternalAllowed), "inward"),
            (Policy::STANDARD.special_use_looked_up(), "inward"),
            (Policy::STANDARD.one_label(named), "inward"),
            (followed, "following"),
            (Policy::STANDARD.without_total(), "untimed"),
        ];
        let mut said = Vec::new();
        for (policy, kind) in refused {
            let unheld = longest(&policy).unwrap_err();
            assert_eq!(unheld.kind(), kind);
            said.push(unheld.to_string());
        }
        said.dedup();
        assert_eq!(
            said,
            [
                "the client's policy lets a webhook lead into the network",
                "the client's policy follows redirects",
                "the client's policy gives an answer no total time",
            ]
        );
    }
}
