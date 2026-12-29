//! `Lunarlight\Codeowners\…`: a CODEOWNERS file read as GitHub, GitLab or
//! Forgejo reads it, the owners of a path, and each line the forge skips,
//! over the crate.
//!
//! The file names paths and people, never a secret, so what is read of it
//! is shown as it is. An owner may be an email address, which is a
//! person's: what a caller prints is the caller's to decide. A refusal
//! holds numbers alone.

mod error;
mod file;
mod limits;
mod rule;

use ext_php_rs::builders::ModuleBuilder;
use ext_php_rs::prelude::*;

use crate::identity::Classes;

pub(crate) use error::{CodeownersError, Reason};
pub(crate) use file::{Codeowners, Ownership};
pub(crate) use limits::Limits;
pub(crate) use rule::{Owner, OwnerKind, Rule, Section, Skipped, SkippedReason};

/// The forge a file is read as, by the name every language spells it with.
#[php_enum]
#[php(name = "Lunarlight\\Codeowners\\Forge")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Forge {
    /// GitHub, a GitHub Enterprise Server or a GHE.com tenant.
    #[php(value = "github")]
    GitHub,
    /// GitLab.com, or a self-managed GitLab.
    #[php(value = "gitlab")]
    GitLab,
    /// Forgejo, such as Codeberg, and Gitea.
    #[php(value = "forgejo")]
    Forgejo,
}

impl Forge {
    /// The crate's forge this case is.
    pub(crate) const fn read(self) -> lunarlight_codeowners::Forge {
        match self {
            Self::GitHub => lunarlight_codeowners::Forge::GitHub,
            Self::GitLab => lunarlight_codeowners::Forge::GitLab,
            Self::Forgejo => lunarlight_codeowners::Forge::Forgejo,
        }
    }
}

/// The classes of the component.
pub(crate) fn register(module: ModuleBuilder) -> ModuleBuilder {
    module
        .enumeration::<Forge>()
        .enumeration::<OwnerKind>()
        .enumeration::<SkippedReason>()
        .enumeration::<Reason>()
        .identity_class::<CodeownersError>()
        .identity_class::<Limits>()
        .identity_class::<Owner>()
        .identity_class::<Rule>()
        .identity_class::<Section>()
        .identity_class::<Skipped>()
        .identity_class::<Ownership>()
        .identity_class::<Codeowners>()
}
