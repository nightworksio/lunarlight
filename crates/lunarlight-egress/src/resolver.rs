//! The port a name is looked up through, and the same port as a trait object.

use std::fmt;
use std::net::IpAddr;

use lunarlight_said::Message;
use lunarlight_withheld::Quoted;

use crate::messages;

lunarlight_port::port! {
    /// What says which addresses a name stands for.
    ///
    /// A port because a name is looked up by the host's own means, and because
    /// the check has to be the only one that asks: whoever sends the request
    /// afterwards is handed the addresses and never the question.
    ///
    /// A plain trait whose method returns a `Send` future, with no `async-trait`
    /// and no runtime named (ADR-0002). A reference to a resolver, a `Box` of
    /// one and an `Arc` of one are each a resolver.
    pub trait Resolver: Sync {
        /// Every address `host` stands for, none where it stands for nothing.
        ///
        /// # Errors
        ///
        /// When the lookup itself failed.
        fn addresses(&self, host: &str) -> impl Future<Output = Result<Vec<IpAddr>, ResolverError>> + Send => addresses_boxed;

        /// Whether it looks names up at all, as every resolver does but the
        /// two of a host that connects by itself,
        /// [`NoResolver`](crate::NoResolver) and [`Timed`](crate::Timed).
        ///
        /// It is the resolver's own to say, so that whoever is handed a client
        /// knows of its type, and not of what somebody wrote in its policy,
        /// whether names could have been checked.
        fn looks_up(&self) -> bool => looks_up_erased {
            true
        }
    }

    /// [`Resolver`] as a trait object: every `Resolver` is one, its future
    /// boxed, for the caller that chooses a resolver at run time. A
    /// `dyn DynResolver` is a [`Resolver`] again, so code generic over
    /// `Resolver` takes one as it takes any other.
    pub trait DynResolver;
}

/// A name could not be looked up, with the resolver's own account of why.
///
/// A resolver's account may quote what it was configured with, a
/// nameserver's address with its login among it, so the account is kept as
/// a [`Quoted`], with what reads as a credential taken out of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolverError(Quoted);

impl ResolverError {
    /// The name could not be looked up, for `why`.
    #[must_use]
    pub fn new(why: impl fmt::Display) -> Self {
        Self(Quoted::new(why))
    }

    /// Why, without any credential the resolver quoted.
    #[must_use]
    pub fn reason(&self) -> &str {
        self.0.as_str()
    }

    /// The kind of the error, in `snake_case`: the name it has in every
    /// language, whatever its message is worded as. It has one, the
    /// same as the [`InwardError`](crate::outward::InwardError) that carries it.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "unresolved"
    }
}

impl ResolverError {
    fn message(&self) -> Message<'_> {
        messages::inward_unresolved(self.reason())
    }
}

lunarlight_said::says!(ResolverError);

impl std::error::Error for ResolverError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reason_is_kept_as_it_was_given() {
        let unresolved = ResolverError::new(format_args!("no answer in {}s", 5));
        assert_eq!(unresolved.reason(), "no answer in 5s");
        assert_eq!(unresolved.kind(), "unresolved");
        assert_eq!(
            unresolved.to_string(),
            "its name could not be looked up: no answer in 5s"
        );
        assert_eq!(
            lunarlight_said::Says::said(&unresolved).json(),
            r#"{"id":"egress.inward.unresolved","arguments":{"reason":null}}"#
        );
    }

    #[test]
    fn a_login_the_resolver_quotes_is_taken_out() {
        let unresolved = ResolverError::new("dns://ada:hunter2@ns.example refused");
        let said = format!("{unresolved} {unresolved:?} {}", unresolved.reason());
        assert!(!said.contains("hunter2"), "{said}");
        assert!(said.contains("[REDACTED"), "{said}");
    }
}
