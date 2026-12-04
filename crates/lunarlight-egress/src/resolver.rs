//! The port a name is looked up through, and the same port as a trait object.

use std::fmt;
use std::future::Future;
use std::net::IpAddr;
use std::sync::Arc;

use lunarlight_http::Boxed;

/// What says which addresses a name stands for.
///
/// A port because a name is looked up by the host's own means, and because
/// the check has to be the only one that asks: whoever sends the request
/// afterwards is handed the addresses and never the question.
///
/// A plain trait whose method returns a `Send` future, with no `async-trait`
/// and no runtime named (ADR-0002).
pub trait Resolver: Sync {
    /// Every address `host` stands for, none where it stands for nothing.
    ///
    /// # Errors
    ///
    /// When the lookup itself failed.
    fn addresses(&self, host: &str)
    -> impl Future<Output = Result<Vec<IpAddr>, Unresolved>> + Send;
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

/// [`Resolver`] as a trait object: every `Resolver` is one, its future boxed,
/// for the caller that chooses a resolver at run time.
pub trait DynResolver: Sync {
    /// Every address `host` stands for.
    ///
    /// # Errors
    ///
    /// When the lookup itself failed.
    fn addresses_boxed<'a>(&'a self, host: &'a str) -> Boxed<'a, Result<Vec<IpAddr>, Unresolved>>;
}

impl<R: Resolver> DynResolver for R {
    fn addresses_boxed<'a>(&'a self, host: &'a str) -> Boxed<'a, Result<Vec<IpAddr>, Unresolved>> {
        Box::pin(self.addresses(host))
    }
}

/// A trait object answers as the port it erases, so code generic over
/// [`Resolver`] takes one as it takes any other, through the impls for
/// references and boxes below.
impl Resolver for dyn DynResolver + '_ {
    async fn addresses(&self, host: &str) -> Result<Vec<IpAddr>, Unresolved> {
        self.addresses_boxed(host).await
    }
}

/// The same for an object that may also be sent to another thread, which is
/// a type of its own.
impl Resolver for dyn DynResolver + Send + '_ {
    async fn addresses(&self, host: &str) -> Result<Vec<IpAddr>, Unresolved> {
        self.addresses_boxed(host).await
    }
}

/// A borrowed resolver is a resolver.
impl<R: Resolver + ?Sized> Resolver for &R {
    async fn addresses(&self, host: &str) -> Result<Vec<IpAddr>, Unresolved> {
        (**self).addresses(host).await
    }
}

/// An owned resolver is a resolver.
impl<R: Resolver + ?Sized> Resolver for Box<R> {
    async fn addresses(&self, host: &str) -> Result<Vec<IpAddr>, Unresolved> {
        (**self).addresses(host).await
    }
}

/// A shared resolver is a resolver. It asks `Send` of what it shares because
/// an `Arc` is `Sync`, as a port must be, only where its content is both.
impl<R: Resolver + Send + ?Sized> Resolver for Arc<R> {
    async fn addresses(&self, host: &str) -> Result<Vec<IpAddr>, Unresolved> {
        (**self).addresses(host).await
    }
}

#[cfg(test)]
mod tests;
