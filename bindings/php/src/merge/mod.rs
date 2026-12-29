//! `Lunarlight\Merge\…`: two maps merged by their keys, and two texts by
//! their lines, over what both started from, each with its conflicts
//! named, over the crate.
//!
//! A map is an array, its keys read as the strings PHP writes them as, and
//! a value is `null`, a boolean, a number, a string or an array of them. A
//! text is taken as UTF-8, each piece that is none read as U+FFFD. What a
//! map or a text holds is behind a method, as either may hold what its
//! owner keeps to themselves, and a refusal holds nothing of a text.

mod error;
mod keyed;
mod text;

use ext_php_rs::builders::ModuleBuilder;
use ext_php_rs::prelude::*;
use lunarlight_merge::ConflictKind;

use crate::failure;
use crate::identity::Classes;

pub(crate) use error::{MergeError, Reason};
pub(crate) use keyed::{Conflict, Keyed, Merged};
pub(crate) use text::{Hunk, Limits, TextMerge};

/// One of the two sides of a merge, its value the name it has in every
/// language.
#[php_enum]
#[php(name = "Lunarlight\\Merge\\Side")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// The side a merge is made for.
    #[php(value = "ours")]
    Ours,
    /// The side that is merged in.
    #[php(value = "theirs")]
    Theirs,
}

impl Side {
    /// The case the crate's side is.
    pub(crate) const fn of(side: lunarlight_merge::Side) -> Self {
        match side {
            lunarlight_merge::Side::Ours => Self::Ours,
            lunarlight_merge::Side::Theirs => Self::Theirs,
        }
    }
}

/// One of the three texts of a merge, its value the name it has in every
/// language.
#[php_enum]
#[php(name = "Lunarlight\\Merge\\Version")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Version {
    /// What both sides started from.
    #[php(value = "base")]
    Base,
    /// The side a merge is made for.
    #[php(value = "ours")]
    Ours,
    /// The side that is merged in.
    #[php(value = "theirs")]
    Theirs,
}

impl Version {
    /// The case the crate's version is.
    pub(crate) const fn of(version: lunarlight_merge::Version) -> Self {
        match version {
            lunarlight_merge::Version::Base => Self::Base,
            lunarlight_merge::Version::Ours => Self::Ours,
            lunarlight_merge::Version::Theirs => Self::Theirs,
        }
    }
}

/// How two sides disagree about a key, its value the name the kind has in
/// every language.
#[php_enum]
#[php(name = "Lunarlight\\Merge\\Kind")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// The base holds the key, and each side changed it to another value.
    #[php(value = "both_edited")]
    BothEdited,
    /// The base holds the key, one side changed its value and the other
    /// removed it.
    #[php(value = "edited_and_deleted")]
    EditedAndDeleted,
    /// The base does not hold the key, and each side added it with another
    /// value.
    #[php(value = "both_added")]
    BothAdded,
}

impl Kind {
    /// The case the crate's kind is, by the name both have. A kind PHP has
    /// no case for yet is an `Error` that names it, which no build of the
    /// extension's own crate makes: it is made before it is known to be
    /// needed, as a closure for it would be code no conflict runs.
    pub(crate) fn of(kind: ConflictKind) -> Result<Self, PhpException> {
        let unknown = failure::uncased(kind.name());
        Self::try_from(kind.name()).ok().ok_or(unknown)
    }
}

/// The classes of the component.
pub(crate) fn register(module: ModuleBuilder) -> ModuleBuilder {
    module
        .enumeration::<Side>()
        .enumeration::<Version>()
        .enumeration::<Kind>()
        .enumeration::<Reason>()
        .identity_class::<MergeError>()
        .identity_class::<Limits>()
        .identity_class::<Conflict>()
        .identity_class::<Merged>()
        .identity_class::<Keyed>()
        .identity_class::<Hunk>()
        .identity_class::<TextMerge>()
}
