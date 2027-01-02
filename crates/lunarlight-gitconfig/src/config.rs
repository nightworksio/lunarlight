//! A config file's settings, and what a caller asks of them.

use std::fmt;
use std::hash::{Hash, Hasher};

use crate::read::settings;
use crate::{Error, Limits, Remote};

/// A section's header, held once for every setting under it: a header
/// may be most of a file, as a subsection can be as long as the file
/// allows, and a copy for each setting under it would cost its length
/// that many times over.
#[derive(Clone, Default)]
pub(crate) struct Header {
    pub(crate) section: String,
    pub(crate) subsection: Option<String>,
}

/// What a setting holds of its own, its header named by where it is in
/// its config's headers, or `None` for a setting written before any.
#[derive(Clone)]
pub(crate) struct Setting {
    pub(crate) header: Option<usize>,
    pub(crate) key: String,
    pub(crate) value: Option<String>,
    pub(crate) line: usize,
}

/// The header of a setting written before any section: no name and no
/// subsection.
static NO_HEADER: Header = Header {
    section: String::new(),
    subsection: None,
};

/// One setting, as the file writes it, read in the config it is part of.
#[derive(Clone, Copy)]
pub struct Entry<'a> {
    header: &'a Header,
    setting: &'a Setting,
}

impl<'a> Entry<'a> {
    /// `setting`, its header found in `headers`.
    fn of(headers: &'a [Header], setting: &'a Setting) -> Self {
        let header = setting
            .header
            .and_then(|at| headers.get(at))
            .unwrap_or(&NO_HEADER);
        Self { header, setting }
    }

    /// Its section's name, in lower case: `remote`. Empty for a setting
    /// written before any section, which no name reaches.
    #[must_use]
    pub fn section(self) -> &'a str {
        &self.header.section
    }

    /// Its subsection, as written: `origin` in `[remote "origin"]`.
    #[must_use]
    pub fn subsection(self) -> Option<&'a str> {
        self.header.subsection.as_deref()
    }

    /// Its name, in lower case: `url`.
    #[must_use]
    pub fn key(self) -> &'a str {
        &self.setting.key
    }

    /// Its value, its quotes and escapes read; `None` for a name written
    /// with no `=`, which git reads as true.
    #[must_use]
    pub fn value(self) -> Option<&'a str> {
        self.setting.value.as_deref()
    }

    /// The line of its file it starts on, counted from 1.
    #[must_use]
    pub const fn line(self) -> usize {
        self.setting.line
    }

    /// What it says and where, which two entries are equal by.
    fn said(self) -> (&'a str, Option<&'a str>, &'a str, Option<&'a str>, usize) {
        (
            self.section(),
            self.subsection(),
            self.key(),
            self.value(),
            self.line(),
        )
    }

    /// Whether `name`, read as git reads one, names it.
    fn named(self, name: &Name) -> bool {
        self.header.section.eq_ignore_ascii_case(&name.section)
            && self.header.subsection == name.subsection
            && self.setting.key.eq_ignore_ascii_case(&name.key)
    }
}

/// Two entries are equal where they say the same at the same line, of
/// one config or of two.
impl PartialEq for Entry<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.said() == other.said()
    }
}

impl Eq for Entry<'_> {}

impl Hash for Entry<'_> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.said().hash(state);
    }
}

impl fmt::Debug for Entry<'_> {
    /// Its section and key, and how long its subsection and value are, but
    /// not what they say: a URL may carry a credential, and so may a header
    /// a config adds. A subsection is often a URL, as in
    /// `[url "https://user:token@host/"]` or `[credential "https://…"]`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Entry")
            .field("section", &self.section())
            .field("subsection_bytes", &self.subsection().map(str::len))
            .field("key", &self.key())
            .field("value_bytes", &self.value().map(str::len))
            .field("line", &self.line())
            .finish()
    }
}

/// A setting's name as git writes one: `section.key` or
/// `section.subsection.key`, the subsection everything between the first
/// dot and the last.
struct Name {
    section: String,
    subsection: Option<String>,
    key: String,
}

impl Name {
    /// `name` read, where it has a section and a key.
    fn read(name: &str) -> Option<Self> {
        let (section, rest) = name.split_once('.')?;
        let (subsection, key) = match rest.rsplit_once('.') {
            Some((subsection, key)) => (Some(subsection.to_owned()), key),
            None => (None, rest),
        };
        Some(Self {
            section: section.to_owned(),
            subsection,
            key: key.to_owned(),
        })
    }
}

/// A file another config file includes, as `[include]` or
/// `[includeIf "<condition>"]` names it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Include {
    /// The file's path, as written: relative to the file that names it,
    /// or starting with `~/` for the user's home.
    pub path: String,
    /// The condition under which git reads it, as written after
    /// `includeIf`: `gitdir:~/work/`, `onbranch:main`, `hasconfig:…`.
    /// `None` for one that `[include]` names, which git always reads.
    pub condition: Option<String>,
}

/// Who a commit is by or made by, as the config names them.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub struct Identity {
    /// The name, where the config gives one.
    pub name: Option<String>,
    /// The email address, where the config gives one.
    pub email: Option<String>,
}

/// A git config file's settings, in the order it writes them.
///
/// Each header is held once, and each setting names the one it is under,
/// so what a file is read into is linear in the file however many
/// settings share a long header.
#[derive(Clone)]
pub struct GitConfig {
    headers: Vec<Header>,
    settings: Vec<Setting>,
}

/// Two configs are equal where they hold the same entries in the same
/// order, however their headers are held.
impl PartialEq for GitConfig {
    fn eq(&self, other: &Self) -> bool {
        self.entries().eq(other.entries())
    }
}

impl Eq for GitConfig {}

impl Hash for GitConfig {
    fn hash<H: Hasher>(&self, state: &mut H) {
        for entry in self.entries() {
            entry.hash(state);
        }
    }
}

impl fmt::Debug for GitConfig {
    /// How many settings it has, and not what they say.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GitConfig")
            .field("settings", &self.settings.len())
            .finish_non_exhaustive()
    }
}

impl GitConfig {
    /// The config file `text`, as git reads it.
    ///
    /// # Errors
    ///
    /// [`Kind::TooLarge`](crate::Kind::TooLarge) past `limits`; otherwise
    /// the first line git refuses too, by what is wrong with it.
    pub fn read(text: &str, limits: Limits) -> Result<Self, Error> {
        settings(text, limits).map(|(headers, settings)| Self { headers, settings })
    }

    /// Every setting, in the order the file writes them.
    pub fn entries(
        &self,
    ) -> impl ExactSizeIterator<Item = Entry<'_>> + DoubleEndedIterator + Clone + '_ {
        self.settings
            .iter()
            .map(|setting| Entry::of(&self.headers, setting))
    }

    /// Every setting `name` names, in order: `remote.origin.fetch`, the
    /// section and the key in any case, the subsection as written. A name
    /// with no dot names none.
    pub fn all<'a>(&'a self, name: &str) -> impl Iterator<Item = Entry<'a>> + use<'a> {
        let name = Name::read(name);
        self.entries()
            .filter(move |entry| name.as_ref().is_some_and(|name| entry.named(name)))
    }

    /// The setting `name` names that git reads: the last of them, as a
    /// later one overrides an earlier.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<Entry<'_>> {
        self.all(name).last()
    }

    /// The subsections of `section` the file names, each once, in the order
    /// it first names them: the remotes of `remote`, the branches of
    /// `branch`.
    #[must_use]
    pub fn subsections(&self, section: &str) -> Vec<&str> {
        let mut found: Vec<&str> = Vec::new();
        for entry in self.entries() {
            if let Some(subsection) = entry.subsection()
                && entry.section().eq_ignore_ascii_case(section)
                && !found.contains(&subsection)
            {
                found.push(subsection);
            }
        }
        found
    }

    /// The files it includes, in order. Reading them is the caller's, as
    /// is whether a condition holds: the config names paths and conditions
    /// on the caller's machine, which this crate does not see.
    #[must_use]
    pub fn includes(&self) -> Vec<Include> {
        self.entries().filter_map(included).collect()
    }

    /// The config with the files it includes in their places, each where
    /// its `path` is written, so that a setting after it overrides the
    /// file's and the file's override what is before it, as git reads
    /// them.
    ///
    /// `read` is asked for each [`Include`] in order and answers with the
    /// config of that file, or `None` to leave it out: one whose condition
    /// does not hold, or that is not there, as git leaves out a file it
    /// cannot find. The caller reads a file and its own includes with
    /// this, and so holds the depth: git stops at ten.
    #[must_use]
    pub fn with_includes(self, mut read: impl FnMut(&Include) -> Option<Self>) -> Self {
        let Self {
            mut headers,
            settings: own,
        } = self;
        let mut settings = Vec::with_capacity(own.len());
        for setting in own {
            let file = included(Entry::of(&headers, &setting)).and_then(|include| read(&include));
            settings.push(setting);
            if let Some(file) = file {
                // The file's headers follow those held so far, and its
                // settings name them where they now are.
                let after = headers.len();
                headers.extend(file.headers);
                settings.extend(file.settings.into_iter().map(|setting| Setting {
                    header: setting.header.map(|at| at.saturating_add(after)),
                    ..setting
                }));
            }
        }
        Self { headers, settings }
    }

    /// The URL the remote `name` fetches from: the first `url` of
    /// `[remote "<name>"]`, as git fetches from the first, with the
    /// longest `insteadOf` of a `[url "<base>"]` that starts it put in for
    /// the base, as git rewrites it.
    ///
    /// The URL may carry a credential, as `https://user:token@host/…`;
    /// what [`GitConfig::remote`] reads of it does not.
    #[must_use]
    pub fn remote_url(&self, name: &str) -> Option<String> {
        let url = self
            .entries()
            .find(|entry| {
                entry.section() == "remote"
                    && entry.subsection() == Some(name)
                    && entry.key() == "url"
            })?
            .value()?;
        let mut rewrite: Option<(&str, &str)> = None;
        for entry in self.entries() {
            if let (Some(base), Some(instead)) = (entry.subsection(), entry.value())
                && entry.section() == "url"
                && entry.key() == "insteadof"
                && url.starts_with(instead)
                && rewrite.is_none_or(|(_, longest)| instead.len() > longest.len())
            {
                rewrite = Some((base, instead));
            }
        }
        Some(match rewrite {
            Some((base, instead)) => {
                format!("{base}{}", url.get(instead.len()..).unwrap_or_default())
            }
            None => url.to_owned(),
        })
    }

    /// Where the remote `name` is, read from [`GitConfig::remote_url`]: the
    /// host of its forge and the repository's path there.
    #[must_use]
    pub fn remote(&self, name: &str) -> Option<Remote> {
        Remote::read(&self.remote_url(name)?)
    }

    /// Who a commit is by: `author.name` and `author.email` where the config
    /// gives them, else `user.name` and `user.email`, as git chooses them
    /// before the environment, which is the caller's.
    #[must_use]
    pub fn author(&self) -> Identity {
        self.identity("author")
    }

    /// Who makes a commit: `committer.name` and `committer.email`, else
    /// `user.name` and `user.email`.
    #[must_use]
    pub fn committer(&self) -> Identity {
        self.identity("committer")
    }

    /// `role`'s name and email, else the user's.
    fn identity(&self, role: &str) -> Identity {
        let of = |field: &str| {
            [role, "user"].into_iter().find_map(|section| {
                self.entries()
                    .rev()
                    .find(|entry| {
                        entry.section() == section
                            && entry.subsection().is_none()
                            && entry.key() == field
                            && entry.value().is_some()
                    })
                    .and_then(Entry::value)
                    .map(str::to_owned)
            })
        };
        Identity {
            name: of("name"),
            email: of("email"),
        }
    }
}

/// The file `entry` includes, where it is an include's `path` with a value.
fn included(entry: Entry<'_>) -> Option<Include> {
    if entry.key() != "path" {
        return None;
    }
    let condition = match (entry.section(), entry.subsection()) {
        ("include", None) => None,
        ("includeif", Some(condition)) => Some(condition.to_owned()),
        _ => return None,
    };
    Some(Include {
        path: entry.value()?.to_owned(),
        condition,
    })
}

#[cfg(test)]
mod tests;
