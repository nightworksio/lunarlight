//! A file as its forge reads it, and the owners of a path.

use std::collections::BTreeSet;

use lunarlight_glob::Glob;
use regex::RegexSet;

use crate::{Error, Forge, Limits, Owner, Skipped, forgejo, github, gitlab};

/// A CODEOWNERS file as its forge reads it: the lines it reads, in the
/// file's order, and the lines it skips, each with its reason. Made only by
/// [`Codeowners::read`] and [`Codeowners::with`].
///
/// Its `Debug` shows what was read, which is the file's own text: the
/// file names paths and people, never a secret.
#[derive(Debug, Clone)]
pub struct Codeowners {
    forge: Forge,
    limits: Limits,
    rules: Vec<Rule>,
    matchers: Vec<Matcher>,
    sections: Vec<Section>,
    /// GitLab: each section's rules, as indices into `rules`, in the order
    /// GitLab asks them.
    sectioned: Vec<Vec<usize>>,
    skipped: Vec<Skipped>,
    /// Forgejo: every rule's expression, compiled together, in the rules'
    /// order.
    set: Option<RegexSet>,
}

/// What reading one forge's file gives, before it is a [`Codeowners`].
#[derive(Debug, Default)]
pub(crate) struct Parts {
    pub(crate) rules: Vec<Rule>,
    pub(crate) matchers: Vec<Matcher>,
    pub(crate) sections: Vec<Section>,
    pub(crate) sectioned: Vec<Vec<usize>>,
    pub(crate) skipped: Vec<Skipped>,
    pub(crate) set: Option<RegexSet>,
}

/// How a rule's pattern is matched.
#[derive(Debug, Clone)]
pub(crate) enum Matcher {
    /// A path any of these globs matches.
    Globs(Vec<Glob>),
    /// No path: a GitLab pattern whose class never closes, or holds nothing.
    Never,
    /// The file's expression of the same index, in its set.
    Expression,
}

impl Matcher {
    fn matches(&self, path: &str) -> bool {
        match self {
            Self::Globs(globs) => globs.iter().any(|glob| glob.matches(path)),
            Self::Never | Self::Expression => false,
        }
    }
}

/// A line the file's forge reads: its pattern and its owners.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Rule {
    pub(crate) line: usize,
    pub(crate) pattern: String,
    pub(crate) negated: bool,
    pub(crate) owners: Vec<Owner>,
    pub(crate) section: Option<usize>,
    pub(crate) optional: bool,
    pub(crate) approvals: u32,
}

impl Rule {
    /// The line's number, from 1.
    #[must_use]
    pub const fn line(&self) -> usize {
        self.line
    }

    /// The pattern as the line writes it, without the `!` that negates it.
    #[must_use]
    pub fn pattern(&self) -> &str {
        &self.pattern
    }

    /// Whether a `!` opens the pattern: on GitLab an exemption, which takes
    /// a path it matches out of its section; on Forgejo a rule that applies
    /// to each path its expression does not match.
    #[must_use]
    pub const fn negated(&self) -> bool {
        self.negated
    }

    /// The owners it names, in the order the forge reads them: on GitLab a
    /// line naming none takes its heading's. It may name none, and then the
    /// paths it decides have no owner.
    #[must_use]
    pub fn owners(&self) -> &[Owner] {
        &self.owners
    }

    /// GitLab: the section it is in, as an index into
    /// [`Codeowners::sections`]. `None` on GitHub and Forgejo.
    #[must_use]
    pub const fn section(&self) -> Option<usize> {
        self.section
    }

    /// GitLab: whether its heading is optional, `^[Name]`, so that its
    /// owners' approval is not required.
    #[must_use]
    pub const fn optional(&self) -> bool {
        self.optional
    }

    /// GitLab: how many approvals its heading asks for, `[Name][2]`, and 0
    /// where it asks for no number.
    #[must_use]
    pub const fn approvals(&self) -> u32 {
        self.approvals
    }
}

/// A GitLab section: the entries under one or more headings of its name.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Section {
    pub(crate) name: String,
    pub(crate) optional: bool,
}

impl Section {
    /// Its name, as its first heading writes it: `codeowners` for the
    /// entries before any heading.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Whether it is optional: it has entries, and every one of them is
    /// under an optional heading. One heading of its name that is not
    /// optional makes the section required, as GitLab reads it.
    #[must_use]
    pub const fn optional(&self) -> bool {
        self.optional
    }
}

/// The rules that decide a path's owners.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ownership<'file> {
    rules: Vec<&'file Rule>,
}

impl<'file> Ownership<'file> {
    /// The rules that decide the path's owners, in the file's order: on
    /// GitHub the last that matches, on GitLab the last that matches in
    /// each section no exemption takes it out of, and on Forgejo every one
    /// that applies.
    #[must_use]
    pub fn rules(&self) -> &[&'file Rule] {
        &self.rules
    }

    /// Every owner those rules name, each once, in the order they name
    /// them.
    #[must_use]
    pub fn owners(&self) -> Vec<&'file Owner> {
        // A set beside the list, as on Forgejo a file anyone who can push
        // writes may put many thousands of owners behind one path.
        let mut seen: BTreeSet<&Owner> = BTreeSet::new();
        let mut owners: Vec<&Owner> = Vec::new();
        for owner in self.rules.iter().flat_map(|rule| &rule.owners) {
            if seen.insert(owner) {
                owners.push(owner);
            }
        }
        owners
    }
}

impl Codeowners {
    /// The CODEOWNERS file `text`, read as `forge` reads it, within
    /// [`Limits::new`].
    ///
    /// # Errors
    ///
    /// As [`Codeowners::with`].
    pub fn read(forge: Forge, text: &str) -> Result<Self, Error> {
        Self::with(forge, text, Limits::new())
    }

    /// The CODEOWNERS file `text`, read as `forge` reads it, within
    /// `limits`.
    ///
    /// # Errors
    ///
    /// [`Error::TooLong`] or [`Error::TooManyLines`] where the file is past
    /// `limits`, and [`Error::Compiled`] where a Forgejo file's expressions
    /// compile to more than they allow together. No part of such a file is
    /// read.
    pub fn with(forge: Forge, text: &str, limits: Limits) -> Result<Self, Error> {
        if text.len() > limits.most_bytes() {
            return Err(Error::TooLong {
                bytes: text.len(),
                most: limits.most_bytes(),
            });
        }
        let lines = text.lines().count();
        if lines > limits.most_lines() {
            return Err(Error::TooManyLines {
                lines,
                most: limits.most_lines(),
            });
        }
        let parts = match forge {
            Forge::GitHub => github::read(text, limits),
            Forge::GitLab => gitlab::read(text, limits),
            Forge::Forgejo => forgejo::read(text, limits)?,
        };
        Ok(Self {
            forge,
            limits,
            rules: parts.rules,
            matchers: parts.matchers,
            sections: parts.sections,
            sectioned: parts.sectioned,
            skipped: parts.skipped,
            set: parts.set,
        })
    }

    /// The forge it is read as.
    #[must_use]
    pub const fn forge(&self) -> Forge {
        self.forge
    }

    /// The lines it reads, in the file's order.
    #[must_use]
    pub fn rules(&self) -> &[Rule] {
        &self.rules
    }

    /// GitLab: its sections, the one before any heading, `codeowners`,
    /// first, and then in the order their names are first written. Empty on
    /// GitHub and Forgejo.
    #[must_use]
    pub fn sections(&self) -> &[Section] {
        &self.sections
    }

    /// The lines it skips, in the file's order, each with its reason.
    #[must_use]
    pub fn skipped(&self) -> &[Skipped] {
        &self.skipped
    }

    /// The file as its forge reads it, written again: each rule on a line
    /// of its own, in the order of the rules, and on GitLab the headings
    /// that open its sections, with nothing the forge skips, and a comment
    /// only where one keeps the end of a line from being trimmed away.
    ///
    /// Read again as the same forge, within limits that hold it, it gives
    /// the same rules, by pattern, negation, owners, section and what the
    /// section asks, the same sections and the same owners of every path;
    /// each rule's line is its line in what is written, and no line is
    /// skipped. So a caller that keeps a file between two reads keeps
    /// this, which holds only what decides a path's owners, and reads it
    /// again for the matchers, which are not kept.
    ///
    /// A GitLab entry that took its owners from its heading is written
    /// with them after its pattern, and a heading names none, but for an
    /// entry whose pattern ends in `\`, which is written under a heading
    /// of its own that names them, as no owner can follow it on its line.
    #[must_use]
    pub fn write(&self) -> String {
        match self.forge {
            Forge::GitHub => github::write(&self.rules),
            Forge::GitLab => gitlab::write(&self.rules, &self.sections),
            Forge::Forgejo => forgejo::write(&self.rules),
        }
    }

    /// The rules that decide the owners of `path`, a path below the
    /// repository's root as git names it: `src/lib.rs`, with no `/` before
    /// it. A path no rule decides has no owner.
    ///
    /// # Errors
    ///
    /// [`Error::PathTooLong`] where `path` is longer than
    /// [`Limits::path_bytes`] allows.
    pub fn owners(&self, path: &str) -> Result<Ownership<'_>, Error> {
        if path.len() > self.limits.most_path_bytes() {
            return Err(Error::PathTooLong {
                bytes: path.len(),
                most: self.limits.most_path_bytes(),
            });
        }
        let rules = match self.forge {
            Forge::GitHub => self.last(path),
            Forge::GitLab => self.sectioned(path),
            Forge::Forgejo => self.every(path),
        };
        Ok(Ownership { rules })
    }

    /// GitHub: the last rule that matches.
    fn last(&self, path: &str) -> Vec<&Rule> {
        self.rules
            .iter()
            .zip(&self.matchers)
            .rev()
            .find(|(_, matcher)| matcher.matches(path))
            .map(|(rule, _)| rule)
            .into_iter()
            .collect()
    }

    /// GitLab: in each section the last entry that matches, unless an
    /// exemption of the section matches.
    fn sectioned(&self, path: &str) -> Vec<&Rule> {
        let mut decided = Vec::new();
        for entries in &self.sectioned {
            let mut last = None;
            // Each index is one the reader wrote beside its rule and matcher.
            let indexed = entries
                .iter()
                .filter_map(|&at| self.rules.get(at).zip(self.matchers.get(at)));
            for (rule, matcher) in indexed {
                if !matcher.matches(path) {
                    continue;
                }
                if rule.negated {
                    last = None;
                    break;
                }
                last = Some(rule);
            }
            decided.extend(last);
        }
        decided.sort_by_key(|rule| rule.line);
        decided
    }

    /// Forgejo: every rule whose expression matches, and every negated one
    /// whose expression does not.
    fn every(&self, path: &str) -> Vec<&Rule> {
        let Some(set) = &self.set else {
            return Vec::new();
        };
        let mut matched = vec![false; self.rules.len()];
        for at in &set.matches(path) {
            if let Some(hit) = matched.get_mut(at) {
                *hit = true;
            }
        }
        self.rules
            .iter()
            .zip(matched)
            .filter(|(rule, hit)| *hit != rule.negated)
            .map(|(rule, _)| rule)
            .collect()
    }
}

#[cfg(test)]
pub(crate) mod tests;
