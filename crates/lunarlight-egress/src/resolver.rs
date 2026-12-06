//! The port a name is looked up through, and the same port as a trait object.

use std::fmt;
use std::net::IpAddr;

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
        fn addresses(&self, host: &str) -> impl Future<Output = Result<Vec<IpAddr>, Unresolved>> + Send => addresses_boxed;
    }

    /// [`Resolver`] as a trait object: every `Resolver` is one, its future
    /// boxed, for the caller that chooses a resolver at run time. A
    /// `dyn DynResolver` is a [`Resolver`] again, so code generic over
    /// `Resolver` takes one as it takes any other.
    pub trait DynResolver;
}

/// A name could not be looked up, with the resolver's own account of why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unresolved(pub String);

impl fmt::Display for Unresolved {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "its name could not be looked up: {}", self.0)
    }
}

impl std::error::Error for Unresolved {}
