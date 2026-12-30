//! What a dependency bot's pull request proposes, read from its title: the
//! package, the version it goes from where the title says, and the version
//! it goes to.
//!
//! Dependabot, Renovate and the bots beside them each write a title of
//! their own, and a repository may put a conventional commit's type before
//! it. A reader that knows one bot's form takes the same bump from another
//! bot for a different one, or for none, and a reader that takes the words
//! of a bot's topic, `Rust crate jiff` or `actions/checkout action`, for
//! the package's name counts one package as several. So the forms are read
//! here, into the package as its registry names it:
//!
//! - Dependabot: `Bump serde from 1.0.1 to 1.0.2`, with ` in /web` or
//!   ` in the actions group` after it, and
//!   `Update rubocop requirement from ~> 0.80 to ~> 0.81`, whose versions
//!   are requirements and may hold a space.
//! - Renovate: `Update dependency left-pad to v2.0.1`, with the topic words
//!   of each manager left out of the package (`Rust crate`, `module`,
//!   `helm release`, `terraform`, and `action`, `Docker tag`, `Docker
//!   digest`, `digest` and `orb` after it), and `Pin dependency x to 1.2.3`.
//! - Snyk: `Upgrade axios from 0.21.1 to 0.21.4` and `Security upgrade …`.
//! - pyup, Scala Steward and Depfu: `Update django from 1.11 to 1.11.3`,
//!   `Update sbt to 1.9.7`, `Update rubocop to version 1.50.0` and
//!   `Pin pytest to latest version 7.0.0`.
//!
//! Before the form may stand tags in brackets (`[Security]`, `[Snyk]`), a
//! conventional commit's type (`build(deps): `, `chore(deps-dev)!: `) and a
//! gitmoji (`:arrow_up:`, `⬆️`); after it a suffix of the bots' (` in …`,
//! ` (major)`, ` [SECURITY]`, ` - autoclosed`). A keyword is read in either
//! case, and a run of white space as one space.
//!
//! A title that is no such form is `None`, never an error: most pull
//! requests are no bot's, and a title is what a person typed. So a reading
//! is held to what a bot writes: a package of one word once its topic is
//! left out (a group, `the npm group with 2 updates`, or a list,
//! `cats-core, cats-free`, is none), and a version with a digit in it and,
//! but in a requirement, no space (`Update README to v2 format` is none).
//! A version is kept as the title writes it, but for a `v` before a digit,
//! which Renovate writes before every version and Dependabot before none,
//! so `v2.0.1` and `2.0.1` are one. A title is read only up to
//! [`MOST_TITLE_BYTES`].

use crate::tag::{numbers, padded};
use crate::{BumpPattern, Limits, Scheme, Step, Version};

/// The most bytes of a title that is read: GitHub holds a pull request's
/// title to 256 characters, which UTF-8 writes in at most 1024 bytes. A
/// longer text is no bot's title, and is `None` before it is read.
pub const MOST_TITLE_BYTES: usize = 1024;

/// The words a bot's title opens with, each read in either case, and the
/// form that follows them.
const VERBS: [(&str, Form); 5] = [
    ("bump ", Form::Moved),
    ("security upgrade ", Form::Moved),
    ("upgrade ", Form::Moved),
    ("update ", Form::Either),
    ("pin ", Form::To),
];

/// What follows a title's opening word.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Form {
    /// `<package> from <from> to <to>`.
    Moved,
    /// `<package> to <to>`.
    To,
    /// Either.
    Either,
}

/// The words before a package's name that are a Renovate manager's topic,
/// not the name.
const TOPIC_BEFORE: [&str; 5] = [
    "dependency ",
    "rust crate ",
    "module ",
    "helm release ",
    "terraform ",
];

/// The words after a package's name that are a Renovate manager's topic.
/// `Docker digest` stands before `digest`, so that the longer is left out
/// whole.
const TOPIC_AFTER: [&str; 5] = [
    " action",
    " docker tag",
    " docker digest",
    " digest",
    " orb",
];

/// The words Dependabot writes after a package whose versions are
/// requirements.
const REQUIREMENT: &str = " requirement";

/// The words before a version that say it is one: Depfu's and pyup's.
const VERSION_BEFORE: [&str; 2] = ["latest version ", "version "];

/// Where a bot's suffix starts after the version a title goes to.
const SUFFIXES: [&str; 4] = [" in ", " (", " [", " - "];

/// The most numbers a version has whose step [`Bump::size`] tells: the
/// first, the second and the third are what most projects name the major,
/// the minor and the patch, and what a fourth means is each project's own.
const SIZED_NUMBERS: usize = 3;

/// The change a dependency bot's pull request proposes.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Bump {
    /// The package, as its registry names it: `serde`, `@types/node`,
    /// `actions/checkout`, `github.com/x/y`.
    pub package: String,
    /// The version it goes from, where the title says: Dependabot, Snyk and
    /// pyup say, Renovate does not.
    pub from: Option<String>,
    /// The version it goes to, a requirement, or a digest: every bot's
    /// title says, and a [`BumpPattern`] that names no `{to}` does not.
    pub to: Option<String>,
}

impl Bump {
    /// The package, as its registry names it: `serde`, `@types/node`,
    /// `actions/checkout`, `github.com/x/y`.
    #[must_use]
    pub fn package(&self) -> &str {
        &self.package
    }

    /// The version it goes from, where the title says: Dependabot, Snyk and
    /// pyup say, Renovate does not.
    #[must_use]
    pub fn from(&self) -> Option<&str> {
        self.from.as_deref()
    }

    /// The version it goes to, a requirement, or a digest: every bot's
    /// title says, and a [`BumpPattern`] that names no `{to}` does not.
    #[must_use]
    pub fn to(&self) -> Option<&str> {
        self.to.as_deref()
    }

    /// The change `title` proposes, where it is a dependency bot's: `None`
    /// for any other title, never an error.
    #[must_use]
    pub fn read(title: &str) -> Option<Self> {
        if title.len() > MOST_TITLE_BYTES {
            return None;
        }
        let title = title.split_ascii_whitespace().collect::<Vec<_>>().join(" ");
        let form = opened(&title)?;
        let (verb, shape) = VERBS.into_iter().find(|(verb, _)| starts(form, verb))?;
        let rest = form.get(verb.len()..)?;
        let (named, from, to) = match (shape, find(rest, " from ")) {
            (Form::Moved | Form::Either, Some(at)) => {
                let named = rest.get(..at)?;
                let moved = rest.get(at.checked_add(" from ".len())?..)?;
                let (from, to) = moved.split_at(find(moved, " to ")?);
                (named, Some(from), to.get(" to ".len()..)?)
            }
            (Form::To | Form::Either, None) => {
                let at = find(rest, " to ")?;
                (
                    rest.get(..at)?,
                    None,
                    rest.get(at.checked_add(" to ".len())?..)?,
                )
            }
            _ => return None,
        };
        let requirement = ends(named, REQUIREMENT);
        let package = if requirement {
            named.get(..named.len().checked_sub(REQUIREMENT.len())?)?
        } else {
            topic_left_out(named)
        };
        if !named_package(package) {
            return None;
        }
        let to = VERSION_BEFORE
            .into_iter()
            .find_map(|words| starts(to, words).then(|| to.get(words.len()..)).flatten())
            .unwrap_or(to);
        let to = suffix_left_out(to);
        let from = match from {
            Some(from) => Some(version(from, requirement)?),
            None => None,
        };
        Some(Self {
            package: package.to_owned(),
            from,
            to: Some(version(to, requirement)?),
        })
    }

    /// The change `title` proposes, read by the first of `patterns` that
    /// reads it, and by [`Bump::read`] where none does: a configuration's
    /// own patterns come first, so that one can read a title the bots'
    /// forms would read another way.
    #[must_use]
    pub fn read_with(title: &str, patterns: &[BumpPattern]) -> Option<Self> {
        patterns
            .iter()
            .find_map(|pattern| pattern.read(title))
            .or_else(|| Self::read(title))
    }

    /// How far it moves its package, read in `scheme`: the first part of
    /// the version that differs. `None` where the title says no version it
    /// goes from, or either version is not one of `scheme` within `limits`.
    #[must_use]
    pub fn step(&self, scheme: Scheme, limits: &Limits) -> Option<Step> {
        let from = Version::read(scheme, self.from.as_deref()?, limits).ok()?;
        let to = Version::read(scheme, self.to.as_deref()?, limits).ok()?;
        Some(from.step(&to))
    }

    /// How far it moves its package where the scheme of its versions is
    /// not known, as a bot's title across every registry leaves it: the
    /// first of the major, the minor and the patch number that moved, a
    /// number a version does not have read as zero, or [`Step::Same`]
    /// where none did. `None` where the title says no version it goes from
    /// or to, or either is not one to three numbers joined by dots and
    /// nothing else: a pre-release, a requirement or a fourth number is
    /// read in its scheme by [`Bump::step`], never guessed at here.
    #[must_use]
    pub fn size(&self) -> Option<Step> {
        let sized = |version: Option<&str>| {
            numbers(version?).filter(|numbers| numbers.len() <= SIZED_NUMBERS)
        };
        let (from, to) = (sized(self.from.as_deref())?, sized(self.to.as_deref())?);
        Some(
            padded(&from, &to)
                .position(|(from, to)| from != to)
                .map_or(Step::Same, Step::of_number),
        )
    }
}

/// `title` without the tags, the conventional commit's type and the gitmoji
/// before a bot's form, in any order and as many as there are.
pub(crate) fn opened(title: &str) -> Option<&str> {
    let mut rest = title;
    // Every turn but the last takes a byte or more off, so the title's
    // length bounds the turns; one that takes nothing off ends them.
    for _ in 0..=title.len() {
        let before = rest.len();
        if let Some(tagged) = rest.strip_prefix('[') {
            rest = tagged.split_once("] ")?.1;
        }
        if let Some(typed) = conventional(rest) {
            rest = typed;
        }
        if let Some(emoji) = rest.strip_prefix(':')
            && let Some((code, after)) = emoji.split_once(": ")
            && !code.is_empty()
            && code
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte == b'_')
        {
            rest = after;
        }
        if let Some(arrow) = rest.strip_prefix('\u{2b06}') {
            rest = arrow
                .strip_prefix('\u{fe0f}')
                .unwrap_or(arrow)
                .trim_start_matches(' ');
        }
        if rest.len() == before {
            break;
        }
    }
    Some(rest)
}

/// `text` after a conventional commit's type, its scope and its `!`, where
/// it opens with them: `chore(deps-dev)!: `.
fn conventional(text: &str) -> Option<&str> {
    let kind = text
        .bytes()
        .position(|byte| !byte.is_ascii_alphabetic())
        .filter(|end| *end > 0)?;
    let mut rest = text.get(kind..)?;
    if let Some(scoped) = rest.strip_prefix('(') {
        rest = scoped.split_once(')')?.1;
    }
    rest = rest.strip_prefix('!').unwrap_or(rest);
    rest.strip_prefix(": ")
}

/// A package's name without the words of a Renovate manager's topic.
fn topic_left_out(named: &str) -> &str {
    let named = TOPIC_BEFORE
        .into_iter()
        .find_map(|words| {
            starts(named, words)
                .then(|| named.get(words.len()..))
                .flatten()
        })
        .unwrap_or(named);
    TOPIC_AFTER
        .into_iter()
        .find_map(|words| {
            ends(named, words)
                .then(|| named.get(..named.len().saturating_sub(words.len())))
                .flatten()
        })
        .unwrap_or(named)
}

/// A version without the bot's suffix after it.
fn suffix_left_out(to: &str) -> &str {
    SUFFIXES
        .into_iter()
        .filter_map(|suffix| find(to, suffix))
        .min()
        .and_then(|at| to.get(..at))
        .unwrap_or(to)
}

/// Whether `name` is a package's name: one word, with no comma. No
/// registry's name holds a space or a comma, and a list of packages is
/// written with both, so a name that holds one is a list or no name at all.
pub(crate) fn named_package(name: &str) -> bool {
    !name.is_empty() && !name.contains([' ', ','])
}

/// `written` as a version, without a `v` before a digit, where it is one a
/// bot writes: with a digit, and no space unless it is a requirement.
pub(crate) fn version(written: &str, requirement: bool) -> Option<String> {
    let written = written.trim_matches(' ');
    if !written.bytes().any(|byte| byte.is_ascii_digit()) || (!requirement && written.contains(' '))
    {
        return None;
    }
    Some(bare(written).to_owned())
}

/// `written` without a `v` or `V` before a digit, which Renovate writes
/// before every version and Dependabot before none, so that `v2.0.1` and
/// `2.0.1` are one version.
pub(crate) fn bare(written: &str) -> &str {
    written
        .strip_prefix(['v', 'V'])
        .filter(|rest| rest.starts_with(|character: char| character.is_ascii_digit()))
        .unwrap_or(written)
}

/// Whether `text` starts with the ASCII `words`, in either case.
pub(crate) fn starts(text: &str, words: &str) -> bool {
    text.as_bytes()
        .get(..words.len())
        .is_some_and(|start| start.eq_ignore_ascii_case(words.as_bytes()))
}

/// Whether `text` ends with the ASCII `words`, in either case.
fn ends(text: &str, words: &str) -> bool {
    text.len()
        .checked_sub(words.len())
        .and_then(|at| text.as_bytes().get(at..))
        .is_some_and(|end| end.eq_ignore_ascii_case(words.as_bytes()))
}

/// Where the ASCII `words` first stand in `text`, in either case. A byte of
/// ASCII is never inside a character of UTF-8, so the place is a boundary
/// of one.
pub(crate) fn find(text: &str, words: &str) -> Option<usize> {
    text.as_bytes()
        .windows(words.len())
        .position(|window| window.eq_ignore_ascii_case(words.as_bytes()))
}

#[cfg(test)]
mod tests;
