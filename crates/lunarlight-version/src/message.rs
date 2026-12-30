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
//! update, which [`Update::semver_step`] reads as a [`Step`], and omits
//! what it does, the version a package goes from. A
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
//! away with. Every block a message holds is read, as a squashed commit
//! may hold more than one, its list at the line's start or indented, and
//! a block no `...` closes ends at the first line that is none of its,
//! which is read as text.
//!
//! The subject must be a dependency bot's too, so that a person's commit
//! that happens to hold a line like these is none: a title [`Bump::read`]
//! reads, a group's title, or the packages the body names and no other
//! (`Bump a and b`). Anything else is `None`, never an error. One package
//! alone (`Bump a`), as Dependabot titles a group of one update, says less
//! of whose subject it is than a list does, so it is read only where the
//! text and the block both name it. After the packages the subject says
//! only where they move, a directory or a group, and the number of a pull
//! request: with anything else after them it is no subject of theirs.
//!
//! A title [`Bump::read`] reads is an update of its own, after the text's,
//! unless the text says the same move: a title's major is not judged by a
//! body's patch of the same package, nor by another package alone.
//!
//! A message is read only up to [`MOST_MESSAGE_BYTES`], and no more than
//! [`MOST_UPDATES`] packages are kept.
//!
//! # What is left out
//!
//! A caller that judges every package a bot bumps, as a rule that lets
//! patch bumps alone through does, is wrong where a package is missing:
//! it judges a group bumping `a` a patch and `b` a major by `a` alone. So
//! nothing is left out without saying so. An entry of the block whose
//! version does not read, or that says none, is kept with no version it
//! goes to, as its kind of update may still be known. So is a line of the
//! text in a sentence's form whose versions do not read, beside anything
//! else that names its package, as it may move it in another directory.
//! What cannot be kept, an entry or a sentence whose name is no package's,
//! a second name in one entry, a name outside every entry or every block
//! (after a blank, a comment, a tab or a lone `-` ends one early), a
//! package that only a line in no sentence's form names (a group's line
//! and its table list each, by its link) and anything past
//! [`MOST_UPDATES`], is counted in [`Bumps::left_out`], and
//! [`Bumps::complete`] is false where anything is left out or the title,
//! or a group's line of the body (`Bumps the x group with 2 updates`),
//! declares more updates than there are packages kept, each name once
//! however it is spelled. A caller that lets through what it judges
//! asks [`Bumps::complete`] first.

use std::collections::BTreeSet;
use std::iter::Peekable;

use crate::title::{find, named_package, opened, starts, version};
use crate::{Bump, Step};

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
    /// Where its sentence does not read, it says no version either.
    Text,
    /// The metadata block names it and the text does not: no version it
    /// goes from, and none it goes to where the block says none that reads.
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
    /// The package and its versions, as [`Bump`] holds them. Where only
    /// the metadata block names the package, `from` is `None`, and so is
    /// `to` where the block says no version that reads; both are `None`
    /// for a sentence of the text that does not read. The
    /// package is kept rather than left out, so that a caller judging what
    /// moves sees it, and refuses a move whose size it cannot tell.
    pub bump: Bump,
    /// The block's `dependency-type`: `direct:production`, `indirect`, …
    pub dependency_type: Option<String>,
    /// The block's `update-type`: `version-update:semver-minor`, …, as
    /// the block writes it; [`Update::semver_step`] reads it.
    pub update_type: Option<String>,
    /// The block's `dependency-group`.
    pub group: Option<String>,
    /// Which part of the message says it.
    pub evidence: Evidence,
}

/// The `update-type` the metadata block writes for each step it names.
const SEMVER_STEPS: [(&str, Step); 3] = [
    ("version-update:semver-major", Step::Major),
    ("version-update:semver-minor", Step::Minor),
    ("version-update:semver-patch", Step::Patch),
];

impl Update {
    /// The package and its versions, as [`Bump`] holds them. Where only
    /// the metadata block names the package, [`Bump::from`] is `None`, and
    /// so is [`Bump::to`] where the block says no version that reads; both
    /// are `None` for a sentence of the text that does not read. The
    /// package is kept rather than left out, so that a caller judging what
    /// moves sees it, and refuses a move whose size it cannot tell.
    #[must_use]
    pub fn bump(&self) -> &Bump {
        &self.bump
    }

    /// The block's `dependency-type`: `direct:production`, `indirect`, …
    #[must_use]
    pub fn dependency_type(&self) -> Option<&str> {
        self.dependency_type.as_deref()
    }

    /// The block's `update-type`: `version-update:semver-minor`, …, as
    /// the block writes it; [`Update::semver_step`] reads it.
    #[must_use]
    pub fn update_type(&self) -> Option<&str> {
        self.update_type.as_deref()
    }

    /// The block's `dependency-group`.
    #[must_use]
    pub fn group(&self) -> Option<&str> {
        self.group.as_deref()
    }

    /// Which part of the message says it.
    #[must_use]
    pub const fn evidence(&self) -> Evidence {
        self.evidence
    }

    /// The step the block's `update-type` names: [`Step::Major`],
    /// [`Step::Minor`] or [`Step::Patch`] for Dependabot's
    /// `version-update:semver-major`, `-minor` and `-patch`, and `None`
    /// where the block says no type or one of no step.
    ///
    /// It is what the bot says of the move, read where the versions are
    /// not, as for a package the block names with no version it goes from.
    /// Where both versions are known, [`Bump::size`] and [`Bump::step`] read
    /// the move from them, and a caller that trusts neither alone asks both.
    #[must_use]
    pub fn semver_step(&self) -> Option<Step> {
        let written = self.update_type.as_deref()?;
        SEMVER_STEPS
            .into_iter()
            .find_map(|(name, step)| (name == written).then_some(step))
    }
}

/// What a dependency bot's commit message proposes.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Bumps {
    /// The group the subject names, `cargo` for `Bump the cargo group …`.
    pub group: Option<String>,
    /// The number of updates the message says there are, held to
    /// `u32::MAX`: the greatest of the subject's and of each line of the
    /// body that counts a group's (`Bumps the x group with 2 updates`), a
    /// directory at a time where it moves in more than one. `None` where
    /// neither says. A message cut short, or past [`MOST_UPDATES`], holds
    /// fewer, which [`Bumps::complete`] tells.
    pub declared: Option<u32>,
    /// The packages, in the order the text names them, then the title's
    /// where the text does not say it, those only the metadata block names,
    /// and those of the text's sentences that do not read. A package may
    /// be missing from it: ask
    /// [`Bumps::complete`] before judging the message by it.
    pub updates: Vec<Update>,
    /// How many entries of the metadata block and sentences of the text
    /// name a package that `updates` does not hold: an entry with no name,
    /// an entry or a sentence whose name is no package's (empty, two words,
    /// a comma, past [`MOST_FIELD_BYTES`]), a second name in one entry, a
    /// name outside every entry or every block, and every entry, sentence
    /// or title past [`MOST_UPDATES`]. Each entry and each line counts
    /// once, so a package two of them name counts twice.
    ///
    /// A package only a line in no sentence's form names counts too, once
    /// however many such lines name it.
    pub left_out: usize,
}

/// What the block says of one package.
#[derive(Default)]
struct Entry {
    name: String,
    version: Option<String>,
    dependency_type: Option<String>,
    update_type: Option<String>,
    group: Option<String>,
    /// Whether a `dependency-name` field has been read, so that a second
    /// one is counted rather than taken for the first.
    named: bool,
    used: bool,
}

/// What the lines after the subject say.
struct Body<'m> {
    /// The bumps of the text, each once.
    texts: Vec<Bump>,
    /// The packages of the text's sentences that do not read, each once.
    unread: Vec<&'m str>,
    /// The entries of every block, in order.
    entries: Vec<Entry>,
    /// The sentences and entries that name a package neither holds.
    left_out: usize,
    /// The greatest number of updates a group's line says there are.
    declared: Option<u32>,
    /// The packages the lines that are no sentence name, each as
    /// [`folded`] writes it.
    named: BTreeSet<String>,
}

/// The bumps of `rest`, the lines after the subject, each once, and the
/// entries of every block.
fn body_of<'m, I: Iterator<Item = &'m str>>(mut rest: Peekable<I>) -> Body<'m> {
    let mut body = Body {
        texts: Vec::new(),
        unread: Vec::new(),
        entries: Vec::new(),
        left_out: 0,
        declared: None,
        named: BTreeSet::new(),
    };
    // Whether the line before is one of a `Bumps` sentence that goes on, as
    // a message whose lines are wrapped writes it.
    let mut goes_on = false;
    while let Some(line) = rest.next() {
        let listed = named_by(line, goes_on);
        goes_on = !line.trim_end().ends_with('.')
            && (starts(line, "bumps ") || (goes_on && continues(line)));
        if line.trim_end() == "---"
            && rest
                .next_if(|next| next.trim_end() == "updated-dependencies:")
                .is_some()
        {
            let left = block(&mut rest, &mut body.entries);
            body.left_out = body.left_out.saturating_add(left);
            continue;
        }
        match sentence(line) {
            Some(Said::Read(bump)) if !body.texts.contains(&bump) => {
                capped(&mut body.texts, bump, &mut body.left_out);
            }
            Some(Said::Unread(named)) if listed.len() < 2 => {
                let package = named_package(named) && named.len() <= MOST_FIELD_BYTES;
                if !package {
                    body.left_out = body.left_out.saturating_add(1);
                } else if !body.unread.contains(&named) {
                    capped(&mut body.unread, named, &mut body.left_out);
                }
            }
            // A block's name outside every block, after a line that ended
            // one early (a blank, a comment, a tab, a lone `-`), is a
            // package no entry holds.
            None if names_a_package(line) => body.left_out = body.left_out.saturating_add(1),
            None | Some(Said::Unread(_)) => {
                body.declared = body.declared.max(declared_by(line));
                body.named.extend(listed.into_iter().map(folded));
            }
            Some(Said::Read(_)) => {}
        }
    }
    body
}

/// Whether `line` goes on with the sentence of the line before it: one that
/// is not blank and opens no item of a list and no sentence of its own.
fn continues(line: &str) -> bool {
    !line.trim().is_empty() && !line.starts_with("- ") && !starts(line, "updates ")
}

/// The packages `line` names where it is no sentence of one update, so that
/// one no sentence and no entry says is not passed over without a word: the
/// links of a `Bumps` line, which a group's and that of packages updated
/// together list, of a line such a one goes on in, where `goes_on`, and of
/// `Updates the requirements on`; the first link of a table's row; and the
/// name of a sentence its stop or its closing backtick is missing from.
fn named_by(line: &str, goes_on: bool) -> Vec<&str> {
    let links = || {
        let mut parts: Vec<&str> = line.split("](").collect();
        parts.pop();
        parts
            .into_iter()
            .filter_map(|part| Some(part.rsplit_once('[')?.1))
    };
    if line.starts_with("| [") {
        return links().take(1).collect();
    }
    let bumps = starts(line, "bumps ");
    if bumps || (goes_on && continues(line)) || starts(line, "updates the requirements on ") {
        let linked: Vec<&str> = links().collect();
        if !linked.is_empty() || !bumps || starts(line, "bumps the ") {
            return linked;
        }
    } else if !starts(line, "updates `") {
        return Vec::new();
    }
    let mut words = line.split(' ').skip(1);
    match (words.next(), words.next()) {
        (Some(name), Some("from" | "to")) => {
            let quoted = name.split('`').find(|part| !part.is_empty());
            vec![quoted.unwrap_or(name)]
        }
        _ => Vec::new(),
    }
}

/// Puts `item` after `into` while it holds fewer than [`MOST_UPDATES`],
/// and counts it in `left_out` otherwise, so that no list grows past the
/// bound and nothing past it goes unsaid.
fn capped<T>(into: &mut Vec<T>, item: T, left_out: &mut usize) {
    if into.len() < MOST_UPDATES {
        into.push(item);
    } else {
        *left_out = left_out.saturating_add(1);
    }
}

/// What a line of the body in a sentence's form says.
enum Said<'a> {
    /// The update it says.
    Read(Bump),
    /// The name it gives, of a sentence that does not read: a name that is
    /// no package's, or versions that are none.
    Unread(&'a str),
}

/// What the subject of a message is.
enum Subject {
    /// A title [`Bump::read`] reads.
    Single(Bump),
    /// `Bump the x group …`.
    Group(String, Option<u32>),
    /// `Bump a, b and c`, or `Bump a`, the packages the body names.
    List,
}

impl Bumps {
    /// The group the subject names, `cargo` for `Bump the cargo group …`.
    #[must_use]
    pub fn group(&self) -> Option<&str> {
        self.group.as_deref()
    }

    /// The number of updates the message says there are, held to
    /// `u32::MAX`: the greatest of the subject's and of each line of the
    /// body that counts a group's (`Bumps the x group with 2 updates`), a
    /// directory at a time where it moves in more than one. `None` where
    /// neither says. A message cut short, or past [`MOST_UPDATES`], holds
    /// fewer, which [`Bumps::complete`] tells.
    #[must_use]
    pub const fn declared(&self) -> Option<u32> {
        self.declared
    }

    /// The packages, in the order the text names them, then the title's
    /// where the text does not say it, those only the metadata block names,
    /// and those of the text's sentences that do not read. A package may
    /// be missing from it: ask
    /// [`Bumps::complete`] before judging the message by it.
    #[must_use]
    pub fn updates(&self) -> &[Update] {
        &self.updates
    }

    /// How many entries of the metadata block and sentences of the text
    /// name a package that [`Bumps::updates`] does not hold: an entry with no name,
    /// an entry or a sentence whose name is no package's (empty, two words,
    /// a comma, past [`MOST_FIELD_BYTES`]), a second name in one entry, a
    /// name outside every entry or every block, and every entry, sentence
    /// or title past [`MOST_UPDATES`]. Each entry and each line counts
    /// once, so a package two of them name counts twice.
    ///
    /// A package only a line in no sentence's form names counts too, once
    /// however many such lines name it.
    #[must_use]
    pub const fn left_out(&self) -> usize {
        self.left_out
    }

    /// The packages `message` bumps, where it is a dependency bot's:
    /// `None` for any other message, one past [`MOST_MESSAGE_BYTES`], or
    /// one of which no package is kept, never an error.
    #[must_use]
    pub fn read(message: &str) -> Option<Self> {
        if message.len() > MOST_MESSAGE_BYTES {
            return None;
        }
        let mut lines = message.lines();
        let subject = lines.next()?;
        let Body {
            mut texts,
            unread,
            mut entries,
            mut left_out,
            declared: counted,
            named,
        } = body_of(lines.peekable());
        let (subject, group, declared) = match subject_of(subject, &texts, &unread, &entries)? {
            Subject::Single(bump) => (Some(bump), None, None),
            Subject::Group(group, declared) => (None, Some(group), declared),
            Subject::List => (None, None, None),
        };
        // The title is an update of its own unless the text says the same
        // move: a title that names another package, or the same one to
        // another version, is not passed over for the body's milder one.
        if let Some(bump) = subject
            && !texts.iter().any(|text| said_by(&bump, text))
        {
            capped(&mut texts, bump, &mut left_out);
        }
        let mut updates: Vec<Update> = texts
            .into_iter()
            .map(|bump| merged(bump, &mut entries))
            .collect();
        for entry in entries.into_iter().filter(|entry| !entry.used) {
            let update = Update {
                bump: Bump {
                    package: entry.name,
                    from: None,
                    to: entry.version.and_then(|to| version(&to, false)),
                },
                dependency_type: entry.dependency_type,
                update_type: entry.update_type,
                group: entry.group,
                evidence: Evidence::Metadata,
            };
            capped(&mut updates, update, &mut left_out);
        }
        // A sentence that does not read is kept beside what else names its
        // package, as it may be the same package in another directory.
        for named in unread {
            let update = Update {
                bump: Bump {
                    package: named.to_owned(),
                    from: None,
                    to: None,
                },
                dependency_type: None,
                update_type: None,
                group: None,
                evidence: Evidence::Text,
            };
            capped(&mut updates, update, &mut left_out);
        }
        let held: BTreeSet<String> = updates
            .iter()
            .map(|update| folded(&update.bump.package))
            .collect();
        left_out = left_out.saturating_add(named.difference(&held).count());
        // A message of which nothing is kept is none, whatever it leaves
        // out: a caller that lets through what it reads then lets nothing
        // through it could not read.
        (!updates.is_empty()).then_some(Self {
            group,
            declared: declared.max(counted),
            updates,
            left_out,
        })
    }

    /// Whether `updates` holds every package the message names: nothing is
    /// [`left_out`](Self::left_out), and the message
    /// [`declared`](Self::declared) no more updates than there are packages
    /// kept. Dependabot counts a group's updates by the packages' names, each once however many directories
    /// it moves in, so the count is held to the names, not to `updates`,
    /// where a package in two directories is two: a duplicate cannot stand
    /// in for a package that is missing. A name counts once however it is
    /// spelled, in any case and with `-`, `_` or `.` alike. A message a bot cut short, a block a person
    /// edited and a group past [`MOST_UPDATES`] are not complete, and a
    /// caller that judges every package a message bumps refuses one that is
    /// not, rather than judge it by the packages it could read.
    ///
    /// Complete is not certain: an update may still say no version it goes
    /// to, and the text's and the block's versions may differ, which
    /// [`Update::evidence`] tells.
    #[must_use]
    pub fn complete(&self) -> bool {
        let packages: BTreeSet<String> = self
            .updates
            .iter()
            .map(|update| folded(&update.bump.package))
            .collect();
        self.left_out == 0
            && self.declared.is_none_or(|declared| {
                usize::try_from(declared).is_ok_and(|declared| declared <= packages.len())
            })
    }
}

/// `package` as one name however a registry lets it be spelled: in lower
/// case, and each run of `-`, `_` and `.` as one `-`, as `PyPI` reads a
/// name. Two spellings of one package count once, so that the text's
/// `Serde` and the block's `serde` cannot stand for two packages a group's
/// count declares; two packages that fold alike count once too, which can
/// only make a message less complete.
fn folded(package: &str) -> String {
    let mut folded = String::with_capacity(package.len());
    for character in package.to_lowercase().chars() {
        if matches!(character, '-' | '_' | '.') {
            if !folded.ends_with('-') {
                folded.push('-');
            }
        } else {
            folded.push(character);
        }
    }
    folded
}

/// Whether `key`, what goes before a field's colon, is `dependency-name`
/// as YAML may write it: quoted, with white space around it, or in another
/// case. A name is the one field that, missed, hides a package.
fn is_name_key(key: &str) -> bool {
    unquoted(key.trim().trim_start_matches('-').trim()).eq_ignore_ascii_case("dependency-name")
}

/// Whether `line`, outside a block, is a block's `dependency-name` field,
/// with or without the `-` of an entry before it.
fn names_a_package(line: &str) -> bool {
    line.split_once(':')
        .is_some_and(|(key, _)| is_name_key(key))
}

/// Whether `text`, a bump the body says, says the move of `title`, the
/// subject's: the same package to the same version, from the same one
/// where both say where from.
fn said_by(title: &Bump, text: &Bump) -> bool {
    text.package == title.package
        && text.to == title.to
        && (title.from.is_none() || text.from.is_none() || text.from == title.from)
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
fn subject_of(
    subject: &str,
    texts: &[Bump],
    unread: &[&str],
    entries: &[Entry],
) -> Option<Subject> {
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
        let (group, declared) = group_of(rest.get("the ".len()..)?)?;
        return Some(Subject::Group(group.to_owned(), declared));
    }
    let rest = without_number(rest);
    let (listed, tail) = match find(rest, " in ") {
        Some(at) => rest.split_at_checked(at)?,
        None => (rest, ""),
    };
    if !is_tail(tail) {
        return None;
    }
    let names: Vec<String> = listed
        .split(", ")
        .flat_map(|part| part.split(" and "))
        .map(str::to_owned)
        .collect();
    let in_text = |name: &String| texts.iter().any(|bump| &bump.package == name);
    let in_block = |name: &String| entries.iter().any(|entry| &entry.name == name);
    let agreed = match names.as_slice() {
        [one] => in_text(one) && in_block(one),
        several => several.iter().all(|name| in_text(name) || in_block(name)),
    };
    // A sentence that does not read names its package all the same, so one
    // the subject does not name is another package.
    let everyone = texts
        .iter()
        .map(|bump| bump.package.as_str())
        .chain(entries.iter().map(|entry| entry.name.as_str()))
        .chain(unread.iter().copied())
        .all(|package| names.iter().any(|name| name == package));
    (agreed && everyone).then_some(Subject::List)
}

/// `subject` without the ` (#12)` a forge puts after the title of a pull
/// request it squashes into one commit.
fn without_number(subject: &str) -> &str {
    subject
        .strip_suffix(')')
        .and_then(|subject| subject.rsplit_once(" (#"))
        .filter(|(_, number)| is_number(number))
        .map_or(subject, |(subject, _)| subject)
}

/// Whether `text` is one or more digits.
fn is_number(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit())
}

/// Whether `tail`, what a subject says after the packages it names, is
/// nothing but where they move: ` in /web`, ` in the x group` with
/// ` across 2 directories` after it or not, or the first and then the
/// second. Any other may name a package, a version or a count, which would
/// be passed over without a word.
fn is_tail(tail: &str) -> bool {
    let tail = tail.to_ascii_lowercase();
    let words: Vec<&str> = tail.split(' ').skip(1).collect();
    let after = match words.as_slice() {
        ["in", directory, after @ ..] if directory.starts_with('/') => after,
        words => words,
    };
    match after {
        [] | ["in", "the", _, "group"] => true,
        [
            "in",
            "the",
            _,
            "group",
            "across",
            count,
            "directory" | "directories",
        ] => is_number(count),
        _ => false,
    }
}

/// The group `rest`, what follows `Bump the ` in a subject, names, and the
/// number of updates it says the group holds. `None` where it names no
/// group, or one of two words.
fn group_of(rest: &str) -> Option<(&str, Option<u32>)> {
    let group = rest.get(..find(rest, " group")?)?;
    (!group.contains(' ')).then(|| (group, count_of(rest)))
}

/// The number of updates `rest`, which names a group, says after its
/// ` with ` that it holds.
fn count_of(rest: &str) -> Option<u32> {
    let at = find(rest, " with ")?.checked_add(" with ".len())?;
    counted(rest.get(at..)?.split(' ').next()?)
}

/// The number of updates `line` of the body says a group holds, as
/// `Bumps the x group with 2 updates: …` does, with the packages after it
/// or the directory between, whatever the group is called and where it has
/// no name.
fn declared_by(line: &str) -> Option<u32> {
    find(line, " group").filter(|_| starts(line, "bumps the "))?;
    count_of(line)
}

/// The count a group's title writes, `+` before it or not, held to
/// `u32::MAX`: no message holds that many updates, so one that says more is
/// one whose updates are not all kept, as [`Bumps::complete`] tells, rather
/// than one that declares none.
fn counted(count: &str) -> Option<u32> {
    let digits = count.strip_prefix('+').unwrap_or(count);
    is_number(digits).then(|| digits.parse().unwrap_or(u32::MAX))
}

/// What a line of the body says in the sentence of a single update or the
/// line of a group: the update, or the name of a sentence in that form that
/// does not read, so that the package is not passed over without a word.
/// `None` for a line in neither form.
fn sentence(line: &str) -> Option<Said<'_>> {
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
    Some(moved(named, rest).map_or(Said::Unread(named), Said::Read))
}

/// The bump of a sentence that names `named` and says `rest` after it,
/// where both read: a package's name and ` from <from> to <to>` or
/// ` to <to>` within their bytes.
fn moved(named: &str, rest: &str) -> Option<Bump> {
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

/// The entries of a metadata block, up to its closing `...` line or the
/// first line that is none of its, put after `entries`, and how many it
/// leaves out: those whose name is no package's, those past
/// [`MOST_UPDATES`], a second name in one entry, and a name outside every
/// entry. An entry starts at `- `, at the line's start or indented, as YAML
/// writes a list either way. The line that ends the block is left to be
/// read as text, where its closing `...` says nothing. An entry past the
/// bound is read to its end all the same, so that it is counted and the
/// block's lines are not read as text.
fn block<'a, I: Iterator<Item = &'a str>>(
    lines: &mut Peekable<I>,
    entries: &mut Vec<Entry>,
) -> usize {
    let mut left_out: usize = 0;
    let mut open: Option<Entry> = None;
    while let Some(line) = lines.next_if(|line| line.starts_with("- ") || line.starts_with(' ')) {
        let trimmed = line.trim_start();
        let (starts_one, field) = match trimmed.strip_prefix("- ") {
            Some(field) => (true, field),
            None => (false, trimmed),
        };
        if starts_one {
            left_out = left_out.saturating_add(closed(open.replace(Entry::default()), entries));
        }
        let Some((key, value)) = field.split_once(':') else {
            continue;
        };
        let value = unquoted(value.trim());
        let Some(entry) = open.as_mut() else {
            // A name outside every entry is a package no entry holds.
            left_out = left_out.saturating_add(usize::from(is_name_key(key)));
            continue;
        };
        if is_name_key(key) {
            if entry.named {
                left_out = left_out.saturating_add(1);
            } else {
                entry.named = true;
                // A name past the bytes is kept as none, so that the entry
                // is counted when it closes.
                if value.len() <= MOST_FIELD_BYTES {
                    value.clone_into(&mut entry.name);
                }
            }
            continue;
        }
        if value.len() > MOST_FIELD_BYTES {
            continue;
        }
        let value = Some(value.to_owned()).filter(|value| !value.is_empty());
        match key {
            "dependency-version" => entry.version = value,
            "dependency-type" => entry.dependency_type = value,
            "update-type" => entry.update_type = value,
            "dependency-group" => entry.group = value,
            _ => {}
        }
    }
    left_out.saturating_add(closed(open, entries))
}

/// `entry`, one the block has read to its end, put after `entries` where its
/// name is a package's and there is room, and the number it leaves out, one
/// or none.
fn closed(entry: Option<Entry>, entries: &mut Vec<Entry>) -> usize {
    let Some(entry) = entry else {
        return 0;
    };
    if named_package(&entry.name) && entries.len() < MOST_UPDATES {
        entries.push(entry);
        0
    } else {
        1
    }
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
