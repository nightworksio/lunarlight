//! The port a secret is read through, and the same port as a trait object.

use crate::error::SecretError;
use crate::secret::Secret;

lunarlight_port::port! {
    /// Where secrets are read: the environment on a runner, a platform's
    /// secrets on a serverless platform.
    ///
    /// A plain trait whose method returns a `Send` future, with no
    /// `async-trait` and no runtime named, so one implementation serves a
    /// threaded server, a Worker and a Spin component alike (ADR-0002). A
    /// component that needs a credential takes a `Secrets` and asks it by name;
    /// it never reads the environment itself, which is what lets it build where
    /// there is none.
    ///
    /// A reference to a port, a `Box` of one and an `Arc` of one are each the
    /// port, and so is a `dyn DynSecrets`: `Box<dyn DynSecrets>` is how a host
    /// hands over the one it chose.
    pub trait Secrets: Sync {
        /// The secret named `name`.
        fn get(
            &self,
            name: &str,
        ) -> impl Future<Output = Result<Secret<String>, SecretError>> + Send => get_boxed;
    }

    /// [`Secrets`] as a trait object: every `Secrets` is one.
    ///
    /// `Secrets` itself cannot be made into an object, because its method
    /// returns a future of a type of its own. This is the same port with the
    /// future boxed, for the caller that chooses where secrets come from at run
    /// time. The port never boxes; only the caller that asks for an object pays
    /// for one.
    pub trait DynSecrets;
}

#[cfg(test)]
mod tests;
