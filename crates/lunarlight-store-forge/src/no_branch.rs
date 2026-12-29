//! That the store's branch is not there, told apart from any other refusal.

use std::error::Error;
use std::fmt;

use lunarlight_store::StoreError;

/// The store's branch is not there, or the token is not shown it: what a
/// write that is refused for it came from.
///
/// A store's error says on which side it failed, and a write on a branch
/// that is not there is refused as many others are. What mends this one is
/// a branch, and not another token or value, so a caller that makes the
/// branch, or asks its user to, tells it with [`caused`](Self::caused). It
/// is what a store that makes its branch refuses with too, where the forge
/// makes none in the repository, as [`BranchKv::making_branch`] says.
///
/// A read of a branch that is not there finds nothing, and is no error.
///
/// [`BranchKv::making_branch`]: crate::BranchKv::making_branch
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NoBranch;

impl NoBranch {
    /// What went wrong, as a word.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "no_branch"
    }

    /// Whether `error` came from the store's branch not being there.
    #[must_use]
    pub fn caused(error: &StoreError) -> bool {
        error.source().is_some_and(<dyn Error>::is::<Self>)
    }

    /// The refusal of a write for it.
    pub(crate) fn refused() -> StoreError {
        StoreError::refused(Self).with_source(Self)
    }
}

impl fmt::Display for NoBranch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the store's branch is not there, or the token is not shown it")
    }
}

impl Error for NoBranch {}
