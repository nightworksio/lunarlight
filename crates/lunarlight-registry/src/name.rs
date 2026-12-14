//! How each registry writes a package's name and a namespace of its
//! packages, and the forms a name is asked in.

use std::ops::RangeInclusive;

use lunarlight_http::is_segment_value;

use crate::error::{Error, Kind};
use crate::registry::Registry;

/// The most bytes of a package's name or a namespace read: npm's names are
/// at most 214, and Docker Hub's repositories 255.
pub const MOST_NAME: usize = 256;

/// The namespace of Docker Hub's official images, which a repository named
/// without one is in.
pub const OFFICIAL: &str = "library";

/// Whether `text` is `count` names joined by `/`, each of ASCII letters,
/// digits, `.`, `_` and `-`, and each one a whole segment of a path, as
/// http's [`is_segment_value`] tells: none empty, `.` or `..`, so that no
/// name climbs out of the path it is put in.
fn names(text: &str, count: &RangeInclusive<usize>) -> bool {
    let mut seen = 0_usize;
    for name in text.split('/') {
        let written = is_segment_value(name)
            && name
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'));
        if !written {
            return false;
        }
        seen = seen.saturating_add(1);
    }
    count.contains(&seen)
}

/// Whether `name` begins and ends with a letter or a digit, as PEP 508
/// writes a Python project's name.
fn bounded(name: &str) -> bool {
    let edge = |byte: Option<&u8>| byte.is_some_and(u8::is_ascii_alphanumeric);
    edge(name.as_bytes().first()) && edge(name.as_bytes().last())
}

/// `text` as `registry` asks for a package: checked as it names one, and
/// on Docker Hub with [`OFFICIAL`] before a repository named alone.
///
/// # Errors
///
/// [`Kind::BadName`] where `text` is longer than [`MOST_NAME`] or not
/// written as the registry names a package: `vendor/name` on Packagist, a
/// crate's name, an npm package's `name` or `@scope/name`, a Python
/// project's name beginning and ending with a letter or a digit, or a
/// Docker Hub repository with or without its namespace.
pub(crate) fn package(registry: Registry, text: &str) -> Result<String, Error> {
    let written = text.len() <= MOST_NAME
        && match registry {
            Registry::Npm => match text.strip_prefix('@') {
                Some(scoped) => names(scoped, &(2..=2)),
                None => names(text, &(1..=1)),
            },
            Registry::CratesIo => names(text, &(1..=1)),
            Registry::Packagist => names(text, &(2..=2)),
            Registry::PyPi => names(text, &(1..=1)) && bounded(text),
            Registry::DockerHub => names(text, &(1..=2)),
        };
    if !written {
        return Err(Error::new(Kind::BadName));
    }
    Ok(match registry {
        Registry::DockerHub if !text.contains('/') => format!("{OFFICIAL}/{text}"),
        _ => text.to_owned(),
    })
}

/// A namespace of a registry's packages, as the registry writes one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Namespace {
    /// An npm scope, without its `@`, whose organization lists its
    /// packages.
    Scope(String),
    /// A Packagist vendor.
    Vendor(String),
    /// A crates.io user, by login.
    User(String),
    /// A crates.io team, as `github:<org>:<team>`.
    Team(String),
    /// A Docker Hub namespace.
    Hub(String),
}

impl Namespace {
    /// `text` read as a namespace of `registry`'s: `@scope` on npm, a
    /// vendor on Packagist, `user:<login>` or `team:github:<org>:<team>`
    /// on crates.io, and a namespace on Docker Hub.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] on `PyPI`, which lists no namespace, and
    /// [`Kind::BadNamespace`] where `text` is longer than [`MOST_NAME`] or
    /// not written as the registry writes a namespace.
    pub(crate) fn read(registry: Registry, text: &str) -> Result<Self, Error> {
        let one = |name: &str| {
            (name.len() <= MOST_NAME && names(name, &(1..=1))).then(|| name.to_owned())
        };
        let read = match registry {
            Registry::PyPi => return Err(Error::new(Kind::Unsupported)),
            Registry::Npm => text.strip_prefix('@').and_then(one).map(Self::Scope),
            Registry::Packagist => one(text).map(Self::Vendor),
            Registry::DockerHub => one(text).map(Self::Hub),
            Registry::CratesIo => Self::owner(text),
        };
        read.ok_or_else(|| Error::new(Kind::BadNamespace))
    }

    /// A crates.io owner as crates.io writes one: `user:<login>` or
    /// `team:github:<org>:<team>`.
    fn owner(text: &str) -> Option<Self> {
        if text.len() > MOST_NAME {
            return None;
        }
        if let Some(login) = text.strip_prefix("user:") {
            return names(login, &(1..=1)).then(|| Self::User(login.to_owned()));
        }
        let team = text.strip_prefix("team:")?;
        let mut parts = team.split(':');
        let one = |part: Option<&str>| part.is_some_and(|part| names(part, &(1..=1)));
        (parts.next() == Some("github")
            && one(parts.next())
            && one(parts.next())
            && parts.next().is_none())
        .then(|| Self::Team(team.to_owned()))
    }

    /// Whether `package`, a name a listing of the namespace gives, is a
    /// package of it: of the scope, the vendor or the namespace, its case
    /// aside, as each registry takes names in any case.
    pub(crate) fn holds(&self, package: &str) -> bool {
        let under = |owner: &str, prefix: &str| {
            package.len() > prefix.len().saturating_add(owner.len()).saturating_add(1)
                && package
                    .get(..prefix.len().saturating_add(owner.len()).saturating_add(1))
                    .is_some_and(|start| start.eq_ignore_ascii_case(&format!("{prefix}{owner}/")))
        };
        match self {
            Self::Scope(scope) => under(scope, "@"),
            Self::Vendor(owner) | Self::Hub(owner) => under(owner, ""),
            Self::User(_) | Self::Team(_) => true,
        }
    }
}

/// `name` as PEP 503 normalizes a Python project's name: in lower case,
/// each run of `-`, `_` and `.` written as one `-`. Two names that
/// normalize alike name one project, and an index answers at the
/// normalized name.
///
/// ```
/// use lunarlight_registry::normalized_project;
///
/// assert_eq!(normalized_project("Python_Dateutil"), "python-dateutil");
/// assert_eq!(normalized_project("zope.interface"), "zope-interface");
/// assert_eq!(normalized_project("a-_.b"), "a-b");
/// ```
#[must_use]
pub fn normalized_project(name: &str) -> String {
    let mut normal = String::with_capacity(name.len());
    let mut parted = false;
    for character in name.chars() {
        if matches!(character, '-' | '_' | '.') {
            parted = true;
            continue;
        }
        if parted && !normal.is_empty() {
            normal.push('-');
        }
        parted = false;
        normal.push(character.to_ascii_lowercase());
    }
    normal
}

#[cfg(test)]
mod tests;
