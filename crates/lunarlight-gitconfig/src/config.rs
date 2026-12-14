//! A config file's settings, and what a caller asks of them.

use std::fmt;

use crate::read::settings;
use crate::{Error, Limits, Remote};

/// One setting, as the file writes it.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Entry {
    pub(crate) section: String,
    pub(crate) subsection: Option<String>,
    pub(crate) key: String,
    pub(crate) value: Option<String>,
    pub(crate) line: usize,
}

impl Entry {
    /// Its section's name, in lower case: `remote`. Empty for a setting
    /// written before any section, which no name reaches.
    #[must_use]
    pub fn section(&self) -> &str {
        &self.section
    }

    /// Its subsection, as written: `origin` in `[remote "origin"]`.
    #[must_use]
    pub fn subsection(&self) -> Option<&str> {
        self.subsection.as_deref()
    }

    /// Its name, in lower case: `url`.
    #[must_use]
    pub fn key(&self) -> &str {
        &self.key
    }

    /// Its value, its quotes and escapes read; `None` for a name written
    /// with no `=`, which git reads as true.
    #[must_use]
    pub fn value(&self) -> Option<&str> {
        self.value.as_deref()
    }

    /// The line of its file it starts on, counted from 1.
    #[must_use]
    pub const fn line(&self) -> usize {
        self.line
    }

    /// Whether `name`, read as git reads one, names it.
    fn named(&self, name: &Name) -> bool {
        self.section.eq_ignore_ascii_case(&name.section)
            && self.subsection == name.subsection
            && self.key.eq_ignore_ascii_case(&name.key)
    }
}

impl fmt::Debug for Entry {
    /// Its section and key, and how long its subsection and value are, but
    /// not what they say: a URL may carry a credential, and so may a header
    /// a config adds. A subsection is often a URL, as in
    /// `[url "https://user:token@host/"]` or `[credential "https://…"]`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Entry")
            .field("section", &self.section)
            .field(
                "subsection_bytes",
                &self.subsection.as_ref().map(String::len),
            )
            .field("key", &self.key)
            .field("value_bytes", &self.value.as_ref().map(String::len))
            .field("line", &self.line)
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
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct GitConfig {
    entries: Vec<Entry>,
}

impl fmt::Debug for GitConfig {
    /// How many settings it has, and not what they say.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GitConfig")
            .field("settings", &self.entries.len())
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
        settings(text, limits).map(|entries| Self { entries })
    }

    /// Every setting, in the order the file writes them.
    #[must_use]
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// Every setting `name` names, in order: `remote.origin.fetch`, the
    /// section and the key in any case, the subsection as written. A name
    /// with no dot names none.
    pub fn all<'a>(&'a self, name: &str) -> impl Iterator<Item = &'a Entry> + use<'a> {
        let name = Name::read(name);
        self.entries
            .iter()
            .filter(move |entry| name.as_ref().is_some_and(|name| entry.named(name)))
    }

    /// The setting `name` names that git reads: the last of them, as a
    /// later one overrides an earlier.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&Entry> {
        self.all(name).last()
    }

    /// The subsections of `section` the file names, each once, in the order
    /// it first names them: the remotes of `remote`, the branches of
    /// `branch`.
    #[must_use]
    pub fn subsections(&self, section: &str) -> Vec<&str> {
        let mut found: Vec<&str> = Vec::new();
        for entry in &self.entries {
            if let Some(subsection) = entry.subsection.as_deref()
                && entry.section.eq_ignore_ascii_case(section)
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
        self.entries.iter().filter_map(included).collect()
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
        let mut entries = Vec::with_capacity(self.entries.len());
        for entry in self.entries {
            let file = included(&entry).and_then(|include| read(&include));
            entries.push(entry);
            if let Some(file) = file {
                entries.extend(file.entries);
            }
        }
        Self { entries }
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
            .entries
            .iter()
            .find(|entry| {
                entry.section == "remote"
                    && entry.subsection.as_deref() == Some(name)
                    && entry.key == "url"
            })?
            .value
            .as_deref()?;
        let mut rewrite: Option<(&str, &str)> = None;
        for entry in &self.entries {
            if let (Some(base), Some(instead)) =
                (entry.subsection.as_deref(), entry.value.as_deref())
                && entry.section == "url"
                && entry.key == "insteadof"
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
                self.entries
                    .iter()
                    .rev()
                    .find(|entry| {
                        entry.section == section
                            && entry.subsection.is_none()
                            && entry.key == field
                            && entry.value.is_some()
                    })
                    .and_then(|entry| entry.value.clone())
            })
        };
        Identity {
            name: of("name"),
            email: of("email"),
        }
    }
}

/// The file `entry` includes, where it is an include's `path` with a value.
fn included(entry: &Entry) -> Option<Include> {
    if entry.key != "path" {
        return None;
    }
    let condition = match (entry.section.as_str(), &entry.subsection) {
        ("include", None) => None,
        ("includeif", Some(condition)) => Some(condition.clone()),
        _ => return None,
    };
    Some(Include {
        path: entry.value.clone()?,
        condition,
    })
}

#[cfg(test)]
mod tests;
