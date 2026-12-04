//! A key-value store whose writes are conditional on what was read.

use std::fmt;
use std::future::Future;
use std::sync::Arc;

use lunarlight_secret::{Boxed, REDACTED};

use crate::error::StoreError;

/// The version a key-value store keeps beside a value.
///
/// It is the store's own word for it, and says nothing to anyone else: two are
/// the same or they are not, and neither is the later one.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Versionstamp(pub String);

/// A value and its versionstamp.
#[derive(Clone, PartialEq, Eq)]
pub struct Stamped {
    /// The value.
    pub value: Vec<u8>,
    /// Its versionstamp.
    pub versionstamp: Versionstamp,
}

/// The value is not shown: the application may keep a credential in it.
impl fmt::Debug for Stamped {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Stamped")
            .field("value", &format_args!("{REDACTED}"))
            .field("versionstamp", &self.versionstamp)
            .finish()
    }
}

/// A key and its value.
#[derive(Clone, PartialEq, Eq)]
pub struct Pair {
    /// The key.
    pub key: Vec<String>,
    /// The value.
    pub value: Vec<u8>,
}

/// Neither half is shown. A session is kept under its own token as often as
/// not, so a key is no safer to print than a value.
impl fmt::Debug for Pair {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Pair")
            .field("key", &format_args!("{REDACTED}"))
            .field("value", &format_args!("{REDACTED}"))
            .finish()
    }
}

/// A key-value store with versioned reads and an atomic check.
///
/// A key is a list of parts, and two keys are the same where their parts are:
/// `["a/b"]` is not `["a", "b"]`, whatever the store joins them with.
///
/// Nothing here writes without a condition. A write that takes no account of
/// what is there loses whatever another writer put there in between, and the
/// two lines it saves are the two a reader of the code needs.
pub trait Kv: Sync {
    /// The value at `key`, and its versionstamp.
    ///
    /// # Errors
    ///
    /// When the store could not be reached, as [`StoreError`] says.
    fn get(
        &self,
        key: &[String],
    ) -> impl Future<Output = Result<Option<Stamped>, StoreError>> + Send;

    /// Sets `key` to `value` if its versionstamp is `expected`, or if it is
    /// absent when `expected` is `None`. Answers the new versionstamp, which
    /// `key` never had before, or `None` when the check failed and nothing was
    /// written.
    ///
    /// Of any number of writers that expect the same, one is answered a
    /// versionstamp.
    ///
    /// # Errors
    ///
    /// When the store could not be reached or does not hold such a value. One
    /// that became unreachable may have kept the value all the same, which
    /// reading it again tells.
    fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> impl Future<Output = Result<Option<Versionstamp>, StoreError>> + Send;

    /// Deletes `key` if its versionstamp is `expected`. Answers whether it did:
    /// nothing is deleted when the check failed or the key is absent.
    ///
    /// # Errors
    ///
    /// When the store could not be reached, as [`StoreError`] says.
    fn delete_if(
        &self,
        key: &[String],
        expected: Versionstamp,
    ) -> impl Future<Output = Result<bool, StoreError>> + Send;

    /// Every key that starts with the parts of `prefix` and has more of its
    /// own, with its value, in no order. The whole store where `prefix` is
    /// empty.
    ///
    /// All of them are read into memory, so keep what may grow without end
    /// under a prefix that is never listed.
    ///
    /// # Errors
    ///
    /// When the store could not be reached, as [`StoreError`] says.
    fn list(&self, prefix: &[String])
    -> impl Future<Output = Result<Vec<Pair>, StoreError>> + Send;
}

/// [`Kv`] as a trait object: every `Kv` is one.
///
/// `Kv` itself cannot be made into an object, because each of its methods
/// returns a future of a type of its own. This is the same port with the
/// futures boxed, for the caller that chooses a store at run time. The port
/// never boxes; only the caller that asks for an object pays for one.
pub trait DynKv: Sync {
    /// The value at `key`, as [`Kv::get`] answers it.
    ///
    /// # Errors
    ///
    /// As [`Kv::get`] says.
    fn get_boxed<'a>(&'a self, key: &'a [String])
    -> Boxed<'a, Result<Option<Stamped>, StoreError>>;

    /// Sets `key` if its versionstamp is `expected`, as [`Kv::set_if`] does.
    ///
    /// # Errors
    ///
    /// As [`Kv::set_if`] says.
    fn set_if_boxed<'a>(
        &'a self,
        key: &'a [String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> Boxed<'a, Result<Option<Versionstamp>, StoreError>>;

    /// Deletes `key` if its versionstamp is `expected`, as [`Kv::delete_if`]
    /// does.
    ///
    /// # Errors
    ///
    /// As [`Kv::delete_if`] says.
    fn delete_if_boxed<'a>(
        &'a self,
        key: &'a [String],
        expected: Versionstamp,
    ) -> Boxed<'a, Result<bool, StoreError>>;

    /// Every key under `prefix`, as [`Kv::list`] answers them.
    ///
    /// # Errors
    ///
    /// As [`Kv::list`] says.
    fn list_boxed<'a>(&'a self, prefix: &'a [String]) -> Boxed<'a, Result<Vec<Pair>, StoreError>>;
}

impl<K: Kv> DynKv for K {
    fn get_boxed<'a>(
        &'a self,
        key: &'a [String],
    ) -> Boxed<'a, Result<Option<Stamped>, StoreError>> {
        Box::pin(self.get(key))
    }

    fn set_if_boxed<'a>(
        &'a self,
        key: &'a [String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> Boxed<'a, Result<Option<Versionstamp>, StoreError>> {
        Box::pin(self.set_if(key, value, expected))
    }

    fn delete_if_boxed<'a>(
        &'a self,
        key: &'a [String],
        expected: Versionstamp,
    ) -> Boxed<'a, Result<bool, StoreError>> {
        Box::pin(self.delete_if(key, expected))
    }

    fn list_boxed<'a>(&'a self, prefix: &'a [String]) -> Boxed<'a, Result<Vec<Pair>, StoreError>> {
        Box::pin(self.list(prefix))
    }
}

/// `Kv` for a type that stands for another store: each method asks the one it
/// stands for. The five impls below differ in that and in nothing else.
macro_rules! stands_for {
    ($(#[$why:meta])* [$($generics:tt)*] $type:ty: $get:ident $set_if:ident $delete_if:ident $list:ident, $this:ident => $store:expr) => {
        $(#[$why])*
        impl<$($generics)*> Kv for $type {
            async fn get(
                &self,
                key: &[String],
            ) -> Result<Option<Stamped>, StoreError> {
                let $this = self;
                $store.$get(key).await
            }

            async fn set_if(
                &self,
                key: &[String],
                value: Vec<u8>,
                expected: Option<Versionstamp>,
            ) -> Result<Option<Versionstamp>, StoreError> {
                let $this = self;
                $store.$set_if(key, value, expected).await
            }

            async fn delete_if(
                &self,
                key: &[String],
                expected: Versionstamp,
            ) -> Result<bool, StoreError> {
                let $this = self;
                $store.$delete_if(key, expected).await
            }

            async fn list(
                &self,
                prefix: &[String],
            ) -> Result<Vec<Pair>, StoreError> {
                let $this = self;
                $store.$list(prefix).await
            }
        }
    };
}

stands_for! {
    /// A trait object answers as the store it erases, so code generic over
    /// [`Kv`] takes a `&dyn DynKv` or a `Box<dyn DynKv>` as it takes any other
    /// store, through the impls for references and boxes below.
    [] dyn DynKv + '_: get_boxed set_if_boxed delete_if_boxed list_boxed, this => this
}
stands_for! {
    /// The same for an object that may also be sent to another thread, which is
    /// a type of its own.
    [] dyn DynKv + Send + '_: get_boxed set_if_boxed delete_if_boxed list_boxed, this => this
}
stands_for! {
    /// A borrowed store is a store.
    [K: Kv + ?Sized] &K: get set_if delete_if list, this => (**this)
}
stands_for! {
    /// An owned store is a store: `Box<dyn DynKv>` is how a host hands over the
    /// one it chose.
    [K: Kv + ?Sized] Box<K>: get set_if delete_if list, this => (**this)
}
stands_for! {
    /// A shared store is a store. It asks `Send` of what it shares because an
    /// `Arc` is `Sync`, as a port must be, only where its content is both.
    [K: Kv + Send + ?Sized] Arc<K>: get set_if delete_if list, this => (**this)
}

#[cfg(test)]
mod tests;
