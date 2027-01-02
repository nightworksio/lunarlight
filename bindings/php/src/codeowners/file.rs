//! `Lunarlight\Codeowners\Codeowners`, a file as its forge reads it, and
//! `Ownership`, the rules that decide a path's owners.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;

use super::{CodeownersError, Forge, Limits, Owner, Rule, Section, Skipped};
use crate::thrown::made_by_factories;

/// A CODEOWNERS file as its forge reads it: the rules it reads, in the
/// file's order, and the lines it skips, each with its reason.
#[php_class]
#[php(name = "Lunarlight\\Codeowners\\Codeowners")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Codeowners {
    file: lunarlight_codeowners::Codeowners,
    forge: Forge,
}

#[php_impl]
impl Codeowners {
    /// The CODEOWNERS file `file`, read as `forge` reads it, within `limits`,
    /// the reader's own where they are left out.
    ///
    /// # Errors
    ///
    /// A `CodeownersError` where the file is past its limits, and then no
    /// part of it is read.
    pub fn __construct(
        forge: Forge,
        file: &str,
        limits: Option<&Limits>,
    ) -> Result<Self, PhpException> {
        lunarlight_codeowners::Codeowners::with(forge.read(), file, Limits::or_own(limits))
            .map(|file| Self { file, forge })
            .map_err(|error| CodeownersError::thrown(&error))
    }

    /// Where `forge` looks for the file, below the repository's root, in the
    /// order it looks: the first that is there is the one it reads.
    pub fn places(forge: Forge) -> Vec<&'static str> {
        lunarlight_codeowners::places(forge.read()).to_vec()
    }

    /// The forge it is read as.
    #[php(getter)]
    pub fn get_forge(&self) -> Forge {
        self.forge
    }

    /// The lines it reads, in the file's order.
    pub fn rules(&self) -> Vec<Rule> {
        let rules = self.file.rules().iter();
        rules.map(|rule| Rule::of(rule, &self.file)).collect()
    }

    /// GitLab's sections, the one before any heading, `codeowners`, first,
    /// and then in the order their names are first written. Empty on GitHub
    /// and Forgejo.
    pub fn sections(&self) -> Vec<Section> {
        self.file.sections().iter().map(Section::of).collect()
    }

    /// The lines it skips, in the file's order.
    ///
    /// # Errors
    ///
    /// An `Error` where one is skipped for a reason PHP has no case for yet,
    /// which no build of the extension's own crate does.
    pub fn skipped(&self) -> Result<Vec<Skipped>, PhpException> {
        self.file.skipped().iter().map(Skipped::of).collect()
    }

    /// The rules that decide the owners of `path`, a path below the
    /// repository's root as git names it: `src/lib.rs`, with no `/` before
    /// it. A path no rule decides has no owner.
    ///
    /// # Errors
    ///
    /// A `CodeownersError` where the path is longer than the limits match.
    pub fn owners(&self, path: &str) -> Result<Ownership, PhpException> {
        let decided = self.file.owners(path);
        let decided = decided.map_err(|error| CodeownersError::thrown(&error))?;
        let rules = decided.rules().iter();
        Ok(Ownership {
            rules: rules.map(|rule| Rule::of(rule, &self.file)).collect(),
            owners: decided.owners().into_iter().cloned().collect(),
        })
    }

    /// The file as its forge reads it, written again: the rules alone, which
    /// read again as the same forge give the same rules, sections and owners
    /// of every path, and skip no line.
    pub fn write(&self) -> String {
        self.file.write()
    }
}

/// The rules that decide a path's owners. Only the extension makes one.
#[php_class]
#[php(name = "Lunarlight\\Codeowners\\Ownership")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Ownership {
    rules: Vec<Rule>,
    owners: Vec<lunarlight_codeowners::Owner>,
}

#[php_impl]
impl Ownership {
    /// The rules, in the file's order: on GitHub the last that matches, on
    /// GitLab the last that matches in each section no exemption takes it out
    /// of, and on Forgejo every one that applies.
    pub fn rules(&self) -> Vec<Rule> {
        self.rules.clone()
    }

    /// Every owner those rules name, each once, in the order they name them.
    pub fn owners(&self) -> Vec<Owner> {
        Owner::each(&self.owners)
    }
}
