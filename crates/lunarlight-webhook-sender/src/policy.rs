//! What a client is held to before a webhook is sent through it.

use std::time::Duration;

use lunarlight_egress::{Egress, OneLabel, Outward, Resolver, SpecialUse};
use lunarlight_said::Message;

use crate::messages;

/// Why no webhook is sent through a client: its policy lets a request go
/// where a subscriber's address must not lead, or wait without end.
///
/// A subscriber writes its own address, so it is one anybody may choose.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum PolicyError {
    /// It lets a request lead to an internal address, or to a host of the
    /// network by a name it lets in.
    Inward,
    /// It leaves names unchecked where it has a resolver that could look them
    /// up, so that a name a subscriber owns may lead inside. A host that has
    /// none, as a Worker and a Spin component have none, can do no better, and
    /// its client is taken.
    Unchecked,
    /// It follows redirects, so that what is signed for one host is sent
    /// to another. Standard Webhooks has a redirect be a failure.
    Following,
    /// It has no total, so that a subscriber that answers a byte at a time
    /// holds its place for ever.
    Untimed,
}

impl PolicyError {
    /// The kind's name, in `snake_case`, the one a caller matches.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::Inward => "inward",
            Self::Unchecked => "unchecked",
            Self::Following => "following",
            Self::Untimed => "untimed",
        }
    }
}

/// The longest one request may take through `client`, its connection's
/// opening among it, where a webhook may be sent through it.
pub(crate) fn longest<H, R: Resolver>(client: &Egress<H, R>) -> Result<Duration, PolicyError> {
    let policy = client.policy();
    let inward = policy.outward == Outward::InternalAllowed
        || policy.special_use != SpecialUse::Refused
        || policy.one_label != OneLabel::NONE;
    if inward {
        return Err(PolicyError::Inward);
    }
    if policy.outward == Outward::NamesUnchecked && client.can_check_names() {
        return Err(PolicyError::Unchecked);
    }
    if policy.redirects > 0 {
        return Err(PolicyError::Following);
    }
    let total = policy.total.ok_or(PolicyError::Untimed)?;
    Ok(policy.connect.get().saturating_add(total.get()))
}

impl PolicyError {
    const fn message(self) -> Message<'static> {
        match self {
            Self::Inward => messages::unheld_inward(),
            Self::Unchecked => messages::unheld_unchecked(),
            Self::Following => messages::unheld_following(),
            Self::Untimed => messages::unheld_untimed(),
        }
    }
}

lunarlight_said::says!(PolicyError);

impl std::error::Error for PolicyError {}

#[cfg(test)]
mod tests {
    use lunarlight_egress::{NoResolver, Policy};
    use lunarlight_said::Says as _;
    use lunarlight_testkit::FakeResolver;

    use super::*;

    /// What a client held to `policy` that looks names up may take.
    fn longest_of(policy: Policy) -> Result<Duration, PolicyError> {
        longest(&Egress::new((), FakeResolver::default(), policy))
    }

    #[test]
    fn a_policy_that_keeps_a_webhook_out_of_the_network_is_taken() {
        let both = Duration::from_secs(40);
        assert_eq!(longest_of(Policy::STANDARD), Ok(both), "10 s and 30 s");
        let hosted = Policy::STANDARD.outward(Outward::NamesUnchecked);
        let hosted = Egress::new((), NoResolver, hosted);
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
            (
                Policy::STANDARD.outward(Outward::NamesUnchecked),
                "unchecked",
            ),
            (followed, "following"),
            (Policy::STANDARD.without_total(), "untimed"),
        ];
        let mut said = Vec::new();
        for (policy, kind) in refused {
            let unheld = longest_of(policy).unwrap_err();
            assert_eq!(unheld.kind(), kind);
            assert_eq!(unheld.said().id(), format!("webhook_sender.unheld.{kind}"));
            said.push(unheld.to_string());
        }
        said.dedup();
        assert_eq!(
            said,
            [
                "the client's policy lets a webhook lead into the network",
                "the client leaves names unchecked that it could look up",
                "the client's policy follows redirects",
                "the client's policy gives an answer no total time",
            ]
        );
    }
}
