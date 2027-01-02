//! What a cache answers: a value, and how it came by it.

use std::fmt;

use lunarlight_secret::REDACTED;
use lunarlight_store::{StoreError, Unfit};

/// A value a cache served, and how it came by it.
///
/// `Debug` does not show the value, which is the application's own.
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Served<V, E> {
    /// The value.
    pub value: V,
    /// How it was come by.
    pub how: How<E>,
}

impl<V, E> Served<V, E> {
    /// `value`, come by as `how` says.
    pub(crate) const fn new(value: V, how: How<E>) -> Self {
        Self { value, how }
    }
}

impl<V, E: fmt::Debug> fmt::Debug for Served<V, E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Served")
            .field("value", &format_args!("{REDACTED}"))
            .field("how", &self.how)
            .finish()
    }
}

/// How a value was come by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum How<E> {
    /// It was kept, and is fresh.
    Fresh,
    /// It was kept and is stale, and is served while it is worked out again.
    Stale,
    /// It was worked out for this reader, and what became of keeping it.
    Worked(Kept),
    /// It was kept and is stale, and is served in place of the failure this
    /// holds, of working it out again.
    InPlaceOf(E),
}

/// What became of keeping a value that was worked out. Whatever it is, the
/// value is served.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Kept {
    /// It is kept for the next reader.
    Kept,
    /// It is not kept, since the key was written or forgotten while it was
    /// worked out.
    Overtaken,
    /// It is longer than the cache keeps.
    TooLarge,
    /// Its record could not be written in its format, for this reason.
    Unfit(Unfit),
    /// The store failed.
    Failed(StoreError),
}

/// What a cache has at a key, as [`Cache::look`](crate::Cache::look)
/// answers it.
///
/// `Debug` does not show the value.
#[derive(Clone, PartialEq, Eq)]
pub enum Look<V> {
    /// A value that is fresh.
    Fresh(V),
    /// A value that is stale, and may be served while it is worked out
    /// again: whoever serves it calls
    /// [`Cache::refresh`](crate::Cache::refresh).
    Stale(V),
    /// Nothing that may be served as it is, a store that failed among it.
    Miss,
}

impl<V> fmt::Debug for Look<V> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Fresh(_) => "Fresh(..)",
            Self::Stale(_) => "Stale(..)",
            Self::Miss => "Miss",
        })
    }
}

/// What came of working a value out again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refreshed {
    /// It was worked out, and what became of keeping it.
    Worked(Kept),
    /// It is fresh already.
    Fresh,
    /// Somebody else is working it out.
    Busy,
    /// The store failed, so there was nowhere to keep it and nothing was
    /// worked out.
    Failed(StoreError),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_shown_holds_a_value() {
        let served = Served {
            value: "hunter2",
            how: How::InPlaceOf("down"),
        };
        let shown = format!("{served:?}");
        assert!(!shown.contains("hunter2"), "{shown}");
        assert!(shown.contains(r#"how: InPlaceOf("down")"#), "{shown}");
        assert_eq!(format!("{:?}", Look::Fresh("hunter2")), "Fresh(..)");
        assert_eq!(format!("{:?}", Look::Stale("hunter2")), "Stale(..)");
        assert_eq!(format!("{:?}", Look::<()>::Miss), "Miss");
    }
}
