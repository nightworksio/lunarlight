//! The port a delivery is remembered through.

use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use jiff::Timestamp;
use lunarlight_secret::withheld::withheld_text;

/// Why a store could not say whether a delivery was seen.
///
/// It holds the store's own words with every credential in them withheld, so
/// neither it nor a refusal that carries it can print one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeenError(String);

impl SeenError {
    /// A store that failed for `reason`. A store's own error can quote what
    /// it connects with, such as a database address with its password, so
    /// what reads as a credential is withheld here, before anything keeps it.
    #[must_use]
    pub fn new(reason: impl Into<String>) -> Self {
        Self(withheld_text(&reason.into()))
    }
}

impl fmt::Display for SeenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for SeenError {}

/// Where the deliveries that were accepted are remembered.
///
/// It is a port because only the application knows what its processes share:
/// a replay is sent to whichever of them did not see the first.
pub trait Seen: Sync {
    /// Remembers `id` up to and including `until`, and answers whether it was
    /// new.
    ///
    /// Looking and remembering are one step, such as an insert that a unique
    /// key refuses. With two steps, two copies that arrive together are both
    /// new.
    fn insert(
        &self,
        id: &str,
        until: Timestamp,
    ) -> impl Future<Output = Result<bool, SeenError>> + Send;
}

/// A future boxed, as a trait object's methods return one.
pub type Boxed<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// [`Seen`] as a trait object: every `Seen` is one, and a `dyn DynSeen` is a
/// [`Seen`] again, so code written against `impl Seen` takes either.
pub trait DynSeen: Sync {
    /// Remembers `id`, and answers whether it was new.
    fn insert_boxed<'a>(
        &'a self,
        id: &'a str,
        until: Timestamp,
    ) -> Boxed<'a, Result<bool, SeenError>>;
}

impl<T: Seen> DynSeen for T {
    fn insert_boxed<'a>(
        &'a self,
        id: &'a str,
        until: Timestamp,
    ) -> Boxed<'a, Result<bool, SeenError>> {
        Box::pin(self.insert(id, until))
    }
}

impl Seen for dyn DynSeen + '_ {
    async fn insert(&self, id: &str, until: Timestamp) -> Result<bool, SeenError> {
        self.insert_boxed(id, until).await
    }
}

/// The trait object a caller moves to another thread is another type to the
/// compiler, and it is a store as well.
impl Seen for dyn DynSeen + Send + '_ {
    async fn insert(&self, id: &str, until: Timestamp) -> Result<bool, SeenError> {
        self.insert_boxed(id, until).await
    }
}

impl<T: Seen + ?Sized> Seen for &T {
    fn insert(
        &self,
        id: &str,
        until: Timestamp,
    ) -> impl Future<Output = Result<bool, SeenError>> + Send {
        (**self).insert(id, until)
    }
}

impl<T: Seen + ?Sized> Seen for Box<T> {
    fn insert(
        &self,
        id: &str,
        until: Timestamp,
    ) -> impl Future<Output = Result<bool, SeenError>> + Send {
        (**self).insert(id, until)
    }
}

/// It asks for `Send` as well, because an `Arc` is `Sync` only when what it
/// shares may also be dropped on another thread.
impl<T: Seen + Send + ?Sized> Seen for Arc<T> {
    fn insert(
        &self,
        id: &str,
        until: Timestamp,
    ) -> impl Future<Output = Result<bool, SeenError>> + Send {
        (**self).insert(id, until)
    }
}
