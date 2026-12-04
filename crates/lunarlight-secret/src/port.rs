//! The port a secret is read through, and the same port as a trait object.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use crate::error::SecretError;
use crate::secret::Secret;

/// Where secrets are read: the environment on a runner, a platform's secrets
/// on a serverless platform.
///
/// A plain trait whose method returns a `Send` future, with no `async-trait`
/// and no runtime named, so one implementation serves a threaded server, a
/// Worker and a Spin component alike (ADR-0002). A component that needs a
/// credential takes a `Secrets` and asks it by name; it never reads the
/// environment itself, which is what lets it build where there is none.
pub trait Secrets: Sync {
    /// The secret named `name`.
    fn get(&self, name: &str) -> impl Future<Output = Result<Secret<String>, SecretError>> + Send;
}

/// A future boxed, as a trait object's methods return one.
pub type Boxed<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// [`Secrets`] as a trait object: every `Secrets` is one.
///
/// `Secrets` itself cannot be made into an object, because its method
/// returns a future of a type of its own. This is the same port with the
/// future boxed, for the caller that chooses where secrets come from at run
/// time. The port never boxes; only the caller that asks for an object pays
/// for one.
pub trait DynSecrets: Sync {
    /// The secret named `name`.
    fn get_boxed<'a>(&'a self, name: &'a str) -> Boxed<'a, Result<Secret<String>, SecretError>>;
}

impl<S: Secrets> DynSecrets for S {
    fn get_boxed<'a>(&'a self, name: &'a str) -> Boxed<'a, Result<Secret<String>, SecretError>> {
        Box::pin(self.get(name))
    }
}

/// A trait object answers as the port it erases, so code generic over
/// [`Secrets`] takes a `&dyn DynSecrets` or a `Box<dyn DynSecrets>` as it
/// takes any other implementation, through the impls for references and
/// boxes below.
impl Secrets for dyn DynSecrets + '_ {
    async fn get(&self, name: &str) -> Result<Secret<String>, SecretError> {
        self.get_boxed(name).await
    }
}

/// The same for an object that may also be sent to another thread, which is
/// a type of its own.
impl Secrets for dyn DynSecrets + Send + '_ {
    async fn get(&self, name: &str) -> Result<Secret<String>, SecretError> {
        self.get_boxed(name).await
    }
}

/// A borrowed port is the port.
impl<S: Secrets + ?Sized> Secrets for &S {
    fn get(&self, name: &str) -> impl Future<Output = Result<Secret<String>, SecretError>> + Send {
        (**self).get(name)
    }
}

/// An owned port is the port: `Box<dyn DynSecrets>` is how a host hands over
/// the one it chose.
impl<S: Secrets + ?Sized> Secrets for Box<S> {
    fn get(&self, name: &str) -> impl Future<Output = Result<Secret<String>, SecretError>> + Send {
        (**self).get(name)
    }
}

/// A shared port is the port. It asks `Send` of what it shares because an
/// `Arc` is `Sync`, as a port must be, only where its content is both.
impl<S: Secrets + Send + ?Sized> Secrets for Arc<S> {
    fn get(&self, name: &str) -> impl Future<Output = Result<Secret<String>, SecretError>> + Send {
        (**self).get(name)
    }
}

#[cfg(test)]
mod tests;
