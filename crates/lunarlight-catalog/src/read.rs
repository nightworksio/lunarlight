//! The tables of a catalog's files, each value read as the type its key
//! takes and refused at its place.

use lunarlight_toml::{Toml, Value};

use crate::{Error, ErrorKind, Limits, MOST_ID_BYTES};

/// The keys of an entry, which are no part of an id: a table named as one
/// would be read as the entry's own.
const KEYS: [&str; 5] = ["arguments", "message", "note", "source", "state"];

/// The key that makes a table a message and not a group of them.
const MESSAGE: &str = "message";

/// A file of a catalog, by its name in the catalog's directory.
#[derive(Clone, Copy)]
pub(crate) struct File<'t> {
    pub(crate) name: &'t str,
    pub(crate) text: &'t str,
}

impl File<'_> {
    /// What the file holds, within `limits`.
    pub(crate) fn root(&self, limits: Limits) -> Result<Value, Error> {
        let bounds = lunarlight_toml::Limits::new().bytes(limits.most_bytes());
        let read = Toml::read(self.text, bounds).map_err(|error| {
            let path = error.path().unwrap_or_default();
            Error::new(
                ErrorKind::Toml(error.reason()),
                self.name,
                path,
                error.line(),
            )
        })?;
        // A float or a date is no value a catalog has a key for.
        read.get::<&str>(&[]).ok_or_else(|| {
            let unread = read.settings().find(|(_, value)| value.is_none());
            let (path, _) = unread.unwrap_or_default();
            self.error(ErrorKind::WrongType, &path)
        })
    }

    /// What is wrong at the key path `path`, on the line it is written on.
    pub(crate) fn error(&self, reason: ErrorKind, path: &[String]) -> Error {
        let line = lunarlight_toml::Error::setting(self.text, path).line();
        Error::new(reason, self.name, path, line.filter(|_| !path.is_empty()))
    }
}

/// A table of a file, at its key path.
pub(crate) struct Table<'t> {
    file: File<'t>,
    path: Vec<String>,
    entries: &'t [(String, Value)],
}

impl<'t> Table<'t> {
    /// The table `value` is, where it is one.
    pub(crate) fn of(file: File<'t>, path: Vec<String>, value: &'t Value) -> Result<Self, Error> {
        match value {
            Value::Table(entries) | Value::Inline(entries) => Ok(Self {
                file,
                path,
                entries,
            }),
            _ => Err(file.error(ErrorKind::WrongType, &path)),
        }
    }

    /// The key path of the table.
    pub(crate) fn path(&self) -> &[String] {
        &self.path
    }

    /// What is wrong with the table itself.
    pub(crate) fn refused(&self, reason: ErrorKind) -> Error {
        self.file.error(reason, &self.path)
    }

    /// What is wrong at `key` of the table.
    pub(crate) fn error(&self, reason: ErrorKind, key: &str) -> Error {
        self.file.error(reason, &self.below(key))
    }

    fn below(&self, key: &str) -> Vec<String> {
        let mut path = self.path.clone();
        path.push(key.to_owned());
        path
    }

    /// Refuses a key that is none of `known`.
    pub(crate) fn only(&self, known: &[&str]) -> Result<(), Error> {
        let unknown = self
            .entries
            .iter()
            .find(|(key, _)| !known.contains(&key.as_str()));
        unknown.map_or(Ok(()), |(key, _)| {
            Err(self.error(ErrorKind::UnknownKey, key))
        })
    }

    fn get(&self, key: &str) -> Option<&'t Value> {
        let held = self.entries.iter().find(|(held, _)| held == key);
        held.map(|(_, value)| value)
    }

    /// The text at `key`, or nothing where there is none.
    pub(crate) fn text(&self, key: &str) -> Result<Option<&'t str>, Error> {
        self.get(key)
            .map(|value| match value {
                Value::Text(text) => Ok(text.as_str()),
                _ => Err(self.error(ErrorKind::WrongType, key)),
            })
            .transpose()
    }

    /// The whole number of one or more at `key`, or nothing where there is
    /// none: a count, which a number of none or fewer is not.
    pub(crate) fn count(&self, key: &str) -> Result<Option<u64>, Error> {
        self.get(key)
            .map(|value| match value {
                Value::Integer(count) => u64::try_from(*count)
                    .ok()
                    .filter(|count| *count > 0)
                    .ok_or_else(|| self.error(ErrorKind::WrongType, key)),
                _ => Err(self.error(ErrorKind::WrongType, key)),
            })
            .transpose()
    }

    /// The text at `key`, which is needed.
    pub(crate) fn needed(&self, key: &str) -> Result<&'t str, Error> {
        self.text(key)?
            .ok_or_else(|| self.error(ErrorKind::MissingKey, key))
    }

    /// The texts of the list at `key`, none where there is no list.
    pub(crate) fn texts(&self, key: &str) -> Result<Vec<String>, Error> {
        let wrong = || self.error(ErrorKind::WrongType, key);
        self.list(key)?
            .iter()
            .map(|item| match item {
                Value::Text(text) => Ok(text.clone()),
                _ => Err(wrong()),
            })
            .collect()
    }

    /// The items of the list at `key`, none where there is no list.
    pub(crate) fn list(&self, key: &str) -> Result<&'t [Value], Error> {
        match self.get(key) {
            None => Ok(&[]),
            Some(Value::List(items)) => Ok(items),
            Some(_) => Err(self.error(ErrorKind::WrongType, key)),
        }
    }

    /// The tables of the list of them at `key`.
    pub(crate) fn listed(&self, key: &str) -> Result<Vec<Self>, Error> {
        let items = self.list(key)?.iter().enumerate();
        items
            .map(|(at, item)| {
                let mut path = self.below(key);
                path.push(at.to_string());
                Self::of(self.file, path, item)
            })
            .collect()
    }

    /// The entries of the table at `key`, each a key with the table below
    /// it, none where there is no table.
    pub(crate) fn tables(&self, key: &str) -> Result<Vec<(&'t str, Self)>, Error> {
        match self.below_at(key)? {
            None => Ok(Vec::new()),
            Some(table) => table.each(),
        }
    }

    /// The table at `key`, or nothing where there is none.
    pub(crate) fn below_at(&self, key: &str) -> Result<Option<Self>, Error> {
        self.get(key)
            .map(|value| Self::of(self.file, self.below(key), value))
            .transpose()
    }

    /// Each key of the table, with its texts, where each is a list of them.
    pub(crate) fn lists(&self) -> Result<Vec<(String, Vec<String>)>, Error> {
        self.entries
            .iter()
            .map(|(key, _)| Ok((key.clone(), self.texts(key)?)))
            .collect()
    }

    /// Each key of the table with the table it holds, where each is one.
    fn each(&self) -> Result<Vec<(&'t str, Self)>, Error> {
        self.entries
            .iter()
            .map(|(key, value)| {
                let table = Self::of(self.file, self.below(key), value)?;
                Ok((key.as_str(), table))
            })
            .collect()
    }

    /// Whether the table is a message, and not a group of them.
    fn is_message(&self) -> bool {
        self.get(MESSAGE)
            .is_some_and(|value| !matches!(value, Value::Table(_) | Value::Inline(_)))
    }

    /// Each message below the table, read by `read`, onto `into`: a table
    /// that has a `message` is one, and any other is a group of them. An id
    /// is bounded, so the groups nest no deeper than its bytes.
    pub(crate) fn messages<T>(
        &self,
        limits: Limits,
        read: &impl Fn(&Self) -> Result<T, Error>,
        into: &mut Vec<T>,
    ) -> Result<(), Error> {
        for (key, table) in self.each()? {
            if !named(key) || KEYS.contains(&key) || table.path.join(".").len() > MOST_ID_BYTES {
                return Err(self.error(ErrorKind::BadName, key));
            }
            if !table.is_message() {
                table.messages(limits, read, into)?;
                continue;
            }
            if into.len() >= limits.most_messages() {
                let limit = limits.most_messages();
                return Err(self.error(ErrorKind::TooManyMessages { most: limit }, key));
            }
            into.push(read(&table)?);
        }
        Ok(())
    }
}

/// Whether `name` is lower-case ASCII letters, digits and `_` after a
/// letter, which every language writes as a name in a casing of its own.
pub(crate) fn named(name: &str) -> bool {
    name.starts_with(|first: char| first.is_ascii_lowercase())
        && name
            .chars()
            .all(|one| one.is_ascii_lowercase() || one.is_ascii_digit() || one == '_')
}
