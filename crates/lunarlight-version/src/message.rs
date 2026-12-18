//! What a dependency bot's commit message proposes: every package it bumps,
//! from and to, read from the message's text and from the metadata block
//! Dependabot appends to it.
//!
//! A pull request's title names one package, and Dependabot's group title,
//! `Bump the cargo group across 1 directory with 2 updates`, names none. The
//! packages are in the message's body, in the lines
//! `Updates `serde` from 1.0.1 to 1.0.2` of a group, in the sentence
//! `Bumps [serde](https://…) from 1.0.1 to 1.0.2.` of a single update, and
//! in the block of YAML after a `---` line:
//!
//! ```text
//! ---
//! updated-dependencies:
//! - dependency-name: serde
//!   dependency-version: 1.0.2
//!   dependency-type: direct:production
//!   update-type: version-update:semver-patch
//!   dependency-group: cargo
//! ...
//! ```
//!
//! The block says what the prose does not, the kind of dependency and of
//! update, and omits what it does, the version a package goes from. A
//! message is text a person may have edited and a bot may have cut short, so
//! neither is trusted over the other without saying so: for each package the
//! text names, [`Update::evidence`] says whether the block agrees
//! ([`Evidence::Both`]), has no version to say ([`Evidence::Text`]) or
//! gives another version ([`Evidence::TextOverMetadata`]), and then the
//! text's versions stand, as they are what the reader of the message sees.
//! A block that names the package without a version it reads still gives
//! its kind of dependency and of update. A package only the block names is
//! [`Evidence::Metadata`], with no version it goes from. A name, in the
//! block as in the text, is a package's only where it is one word with no
//! comma, as a title's is. The block is read as the few lines of YAML
//! Dependabot writes, never as YAML: no anchors, no nesting, nothing to run
//! away with.
//!
//! The subject must be a dependency bot's too, so that a person's commit
//! that happens to hold a line like these is none: a title [`Bump::read`]
//! reads, a group's title, or a list of the packages the body names
//! (`Bump a and b`). Anything else is `None`, never an error.
//!
//! A message is read only up to [`MOST_MESSAGE_BYTES`], and no more than
//! [`MOST_UPDATES`] packages are kept, with the number the group's title
//! declares in [`Bumps::declared`] so that a caller sees a cut list.

use crate::Bump;
use crate::title::{find, named_package, opened, starts, version};

/// The most bytes of a message that are read. Release notes and changelogs
/// make Dependabot's bodies long, and a group of dozens of updates longer; a
/// bigger text is no commit of a bot's.
pub const MOST_MESSAGE_BYTES: usize = 262_144;

/// The most packages kept from one message.
pub const MOST_UPDATES: usize = 256;

/// The most bytes of a package's name, or of a value of the metadata block,
/// that are kept: npm holds a name to 214 bytes. A longer one is no
/// registry's, and its line is not read. The package of a subject that is
/// the whole of what a message says is held to [`MOST_TITLE_BYTES`](crate::MOST_TITLE_BYTES) instead,
/// as [`Bump::read`] holds it.
pub const MOST_FIELD_BYTES: usize = 256;

/// Which part of a message says a package moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Evidence {
    /// The text names it, and the metadata block says no version of it:
    /// the block does not name it, is not there, or names it without a
    /// version that reads as one, and then the block's other fields stand.
    Text,
    /// The metadata block names it and the text does not.
    Metadata,
    /// Both name it, and to the same version.
    Both,
    /// Both name it, to different versions: the text's stand.
    TextOverMetadata,
}

impl Evidence {
    /// The name the vectors write it as.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Metadata => "metadata",
            Self::Both => "both",
            Self::TextOverMetadata => "text_over_metadata",
        }
    }
}

/// One package a message bumps.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Update {
    /// The package and its versions, as [`Bump`] holds them: `to` is
    /// always there, and `from` is `None` where only the metadata block
    /// names the package.
    pub bump: Bump,
    /// The block's `dependency-type`: `direct:production`, `indirect`, …
    pub dependency_type: Option<String>,
    /// The block's `update-type`: `version-update:semver-minor`, …
    pub update_type: Option<String>,
    /// The block's `dependency-group`.
    pub group: Option<String>,
    /// Which part of the message says it.
    pub evidence: Evidence,
}

/// What a dependency bot's commit message proposes.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Bumps {
    /// The group the subject names, `cargo` for `Bump the cargo group …`.
    pub group: Option<String>,
    /// The number of updates the subject says there are, where it says, and
    /// it is no more than `u32::MAX`: a message cut short, or past
    /// [`MOST_UPDATES`], holds fewer.
    pub declared: Option<u32>,
    /// The packages, in the order the text names them, then those only the
    /// metadata block names.
    pub updates: Vec<Update>,
}

/// What the block says of one package.
#[derive(Default)]
struct Entry {
    name: String,
    version: Option<String>,
    dependency_type: Option<String>,
    update_type: Option<String>,
    group: Option<String>,
    used: bool,
}

/// What the subject of a message is.
enum Subject {
    /// A title [`Bump::read`] reads.
    Single(Bump),
    /// `Bump the x group …`.
    Group(String, Option<u32>),
    /// `Bump a, b and c`, the packages the body names.
    List,
}

impl Bumps {
    /// The packages `message` bumps, where it is a dependency bot's:
    /// `None` for any other message, or one past [`MOST_MESSAGE_BYTES`],
    /// never an error.
    #[must_use]
    pub fn read(message: &str) -> Option<Self> {
        if message.len() > MOST_MESSAGE_BYTES {
            return None;
        }
        let mut lines = message.lines();
        let subject = lines.next()?;
        let mut texts: Vec<Bump> = Vec::new();
        let mut entries: Vec<Entry> = Vec::new();
        let mut rest = lines.peekable();
        while let Some(line) = rest.next() {
            if line == "---"
                && rest
                    .next_if(|next| next.trim_end() == "updated-dependencies:")
                    .is_some()
            {
                entries = block(&mut rest);
            } else if let Some(bump) = sentence(line)
                && !texts.contains(&bump)
                && texts.len() < MOST_UPDATES
            {
                texts.push(bump);
            }
        }
        let (subject, group, declared) = match subject_of(subject, &texts, &entries)? {
            Subject::Single(bump) => (Some(bump), None, None),
            Subject::Group(group, declared) => (None, Some(group), declared),
            Subject::List => (None, None, None),
        };
        if let Some(bump) = subject
            && texts.is_empty()
        {
            texts.push(bump);
        }
        let mut updates: Vec<Update> = texts
            .into_iter()
            .map(|bump| merged(bump, &mut entries))
            .collect();
        for entry in entries.iter_mut().filter(|entry| !entry.used) {
            let Some(to) = entry.version.take().and_then(|to| version(&to, false)) else {
                continue;
            };
            if updates.len() < MOST_UPDATES {
                updates.push(Update {
                    bump: Bump {
                        package: entry.name.clone(),
                        from: None,
                        to: Some(to),
                    },
                    dependency_type: entry.dependency_type.take(),
                    update_type: entry.update_type.take(),
                    group: entry.group.take(),
                    evidence: Evidence::Metadata,
                });
            }
        }
        (!updates.is_empty()).then_some(Self {
            group,
            declared,
            updates,
        })
    }
}

/// `bump` with what the block says of it, taking the block's entry for the
/// package: the first that agrees on the version, else the first with no
/// version that reads, else the first.
fn merged(bump: Bump, entries: &mut [Entry]) -> Update {
    let said = |entry: &Entry| {
        let written = entry.version.as_deref();
        match written.and_then(|written| version(written, false)) {
            Some(written) if bump.to.as_ref() == Some(&written) => Evidence::Both,
            Some(_) => Evidence::TextOverMetadata,
            None => Evidence::Text,
        }
    };
    let named = |entry: &Entry| !entry.used && entry.name == bump.package;
    let found = [Evidence::Both, Evidence::Text, Evidence::TextOverMetadata]
        .into_iter()
        .find_map(|evidence| {
            let at = entries
                .iter()
                .position(|entry| named(entry) && said(entry) == evidence)?;
            Some((at, evidence))
        });
    let found = found.and_then(|(at, evidence)| Some((entries.get_mut(at)?, evidence)));
    let Some((entry, evidence)) = found else {
        return Update {
            bump,
            dependency_type: None,
            update_type: None,
            group: None,
            evidence: Evidence::Text,
        };
    };
    entry.used = true;
    Update {
        bump,
        dependency_type: entry.dependency_type.take(),
        update_type: entry.update_type.take(),
        group: entry.group.take(),
        evidence,
    }
}

/// What the subject is, where it is a bot's and the body agrees with it.
fn subject_of(subject: &str, texts: &[Bump], entries: &[Entry]) -> Option<Subject> {
    if let Some(bump) = Bump::read(subject) {
        return Some(Subject::Single(bump));
    }
    let subject = subject
        .split_ascii_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let form = opened(&subject)?;
    let rest = ["bump ", "update "]
        .into_iter()
        .find(|verb| starts(form, verb))
        .and_then(|verb| form.get(verb.len()..))?;
    if starts(rest, "the ") {
        let rest = rest.get("the ".len()..)?;
        let group = rest.get(..find(rest, " group")?)?;
        if group.is_empty() || group.contains(' ') {
            return None;
        }
        let declared = find(rest, " with ")
            .and_then(|at| rest.get(at.checked_add(" with ".len())?..))
            .and_then(|tail| tail.split(' ').next())
            .and_then(|count| count.parse().ok());
        return Some(Subject::Group(group.to_owned(), declared));
    }
    let listed = find(rest, " in ").map_or(Some(rest), |at| rest.get(..at))?;
    let names: Vec<String> = listed
        .split(", ")
        .flat_map(|part| part.split(" and "))
        .map(str::to_owned)
        .collect();
    let packages = |name: &String| {
        texts.iter().any(|bump| &bump.package == name)
            || entries.iter().any(|entry| &entry.name == name)
    };
    let everyone = texts
        .iter()
        .map(|bump| &bump.package)
        .chain(entries.iter().map(|entry| &entry.name))
        .all(|package| names.contains(package));
    (names.len() > 1 && names.iter().all(packages) && everyone).then_some(Subject::List)
}

/// The update a line of the body says, in the sentence of a single update
/// or the line of a group.
fn sentence(line: &str) -> Option<Bump> {
    let line = line.trim_end();
    let (named, rest, ends_with_stop) = if starts(line, "updates `") {
        let rest = line.get("updates `".len()..)?;
        let (named, rest) = rest.split_once('`')?;
        (named, rest, false)
    } else if starts(line, "bumps ") && !starts(line, "bumps the ") {
        let rest = line.get("bumps ".len()..)?;
        let (named, rest) = if let Some(link) = rest.strip_prefix('[') {
            let (named, rest) = link.split_once("](")?;
            (named, rest.split_once(')')?.1)
        } else if let Some(code) = rest.strip_prefix('`') {
            code.split_once('`')?
        } else {
            rest.split_at_checked(rest.find(' ')?)?
        };
        (named, rest, true)
    } else {
        return None;
    };
    let rest = if ends_with_stop {
        rest.strip_suffix('.')?
    } else {
        rest
    };
    if !named_package(named)
        || named.len() > MOST_FIELD_BYTES
        || rest.len() > MOST_FIELD_BYTES.saturating_mul(2)
    {
        return None;
    }
    let (from, to) = if let Some(moved) = rest.strip_prefix(" from ") {
        let (from, to) = moved.split_once(" to ")?;
        (Some(version(from, false)?), to)
    } else {
        (None, rest.strip_prefix(" to ")?)
    };
    Some(Bump {
        package: named.to_owned(),
        from,
        to: Some(version(to, false)?),
    })
}

/// The entries of the metadata block, up to its closing `...` line or the
/// first line that is none of its.
fn block<'a>(lines: &mut impl Iterator<Item = &'a str>) -> Vec<Entry> {
    let mut entries: Vec<Entry> = Vec::new();
    for line in lines {
        let (starts_one, field) = match line.strip_prefix("- ") {
            Some(field) => (true, field),
            None if line.starts_with(' ') => (false, line.trim_start()),
            None => break,
        };
        if starts_one {
            if entries.len() >= MOST_UPDATES {
                break;
            }
            entries.push(Entry::default());
        }
        let Some(entry) = entries.last_mut() else {
            break;
        };
        let Some((key, value)) = field.split_once(':') else {
            continue;
        };
        let value = unquoted(value.trim());
        if value.len() > MOST_FIELD_BYTES {
            continue;
        }
        let value = Some(value.to_owned()).filter(|value| !value.is_empty());
        match key {
            "dependency-name" => entry.name = value.unwrap_or_default(),
            "dependency-version" => entry.version = value,
            "dependency-type" => entry.dependency_type = value,
            "update-type" => entry.update_type = value,
            "dependency-group" => entry.group = value,
            _ => {}
        }
    }
    entries.retain(|entry| named_package(&entry.name));
    entries
}

/// `value` without the quotes YAML may put around it.
fn unquoted(value: &str) -> &str {
    ['"', '\'']
        .into_iter()
        .find_map(|quote| value.strip_prefix(quote)?.strip_suffix(quote))
        .unwrap_or(value)
}

#[cfg(test)]
mod tests;
