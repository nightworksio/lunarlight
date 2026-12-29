//! The migrations an application carries: each a version, a name and the
//! text of its statements, with a checksum of that text.

use std::fmt;
use std::sync::Arc;

use lunarlight_crypto::Digest;
use lunarlight_said::Message;
use lunarlight_store::{Dialect, EXACT_INTEGER, scan};

use crate::messages;

/// The checksum of a migration's `text`: the SHA-256 of its UTF-8, with
/// each `\r\n` read as `\n`, written as 64 lower-case hexadecimal digits.
///
/// It tells a migration that was changed after it ran from the one that
/// ran, and is kept in the record beside it for as long as the database
/// lives. A changed text that came to the same checksum would pass as the
/// one that ran and never run, so the hash is one no change of a text can
/// be made to come to, the same in every build and in every language that
/// reads the record. No key is needed: nothing here is secret.
/// A checkout that writes its line ends as `\r\n` has changed nothing, so
/// those are read as the `\n` another checkout writes.
#[must_use]
pub fn checksum(text: &str) -> String {
    Digest::of(text.replace("\r\n", "\n")).hex()
}

/// One step from a layout of the database to the next.
///
/// Its text is the application's, and is not shown: a migration may seed a
/// table with what it holds.
#[derive(Clone, PartialEq, Eq)]
pub struct Migration {
    version: i64,
    name: String,
    text: String,
    checksum: String,
}

impl fmt::Debug for Migration {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Migration")
            .field("version", &self.version)
            .field("name", &self.name)
            .field("checksum", &self.checksum)
            .finish_non_exhaustive()
    }
}

impl Migration {
    /// The migration `version`, called `name`, whose statements are
    /// `text`, each ended by a `;`.
    ///
    /// # Errors
    ///
    /// [`SetError::Version`] where `version` is not from 1 to 2^53 - 1,
    /// the largest integer every host carries exactly.
    pub fn new(
        version: i64,
        name: impl Into<String>,
        text: impl Into<String>,
    ) -> Result<Self, SetError> {
        if !(1..=EXACT_INTEGER).contains(&version) {
            return Err(SetError::Version { version });
        }
        let text = text.into();
        Ok(Self {
            version,
            name: name.into(),
            checksum: checksum(&text),
            text,
        })
    }

    /// The migration that the file `file` holds, whose text is `text`. The
    /// file is named for its version and its name: `0001_notes.sql` is
    /// version 1, called `notes`.
    ///
    /// # Errors
    ///
    /// [`SetError::File`] where `file` is not named so, its digits among
    /// them where they are more than any version, which no number but the
    /// file's own name would say; and as [`new`](Self::new) where its
    /// version is not one.
    pub fn from_file(file: &str, text: impl Into<String>) -> Result<Self, SetError> {
        let unnamed = || SetError::File {
            file: file.to_owned(),
        };
        let stem = file.strip_suffix(".sql").ok_or_else(unnamed)?;
        let (digits, name) = stem.split_once('_').ok_or_else(unnamed)?;
        if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) || name.is_empty()
        {
            return Err(unnamed());
        }
        let version = digits.parse().map_err(|_| unnamed())?;
        Self::new(version, name, text)
    }

    /// Its version: where it stands among the others.
    #[must_use]
    pub const fn version(&self) -> i64 {
        self.version
    }

    /// Its name, which says what it does in a few words.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The text of its statements.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The [`checksum`] of its text.
    #[must_use]
    pub fn checksum(&self) -> &str {
        &self.checksum
    }

    /// Its statements, as a database that speaks `dialect` reads the text.
    #[must_use]
    pub fn statements(&self, dialect: Dialect) -> Vec<&str> {
        scan::statements(&self.text, dialect)
    }
}

/// The migrations of one list, in the order of their versions.
///
/// The list has a name, its history, so that the application and each part
/// of it with tables of its own keep a list each in one database.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Migrations {
    history: String,
    list: Vec<Migration>,
}

impl Migrations {
    /// The list `history`, of `migrations` in the order of their versions,
    /// whatever order they are given in.
    ///
    /// # Errors
    ///
    /// [`SetError::Twice`] where two have one version.
    pub fn new(
        history: impl Into<String>,
        migrations: impl IntoIterator<Item = Migration>,
    ) -> Result<Self, SetError> {
        let mut list: Vec<Migration> = migrations.into_iter().collect();
        list.sort_by_key(Migration::version);
        let twice = list.windows(2).find_map(|pair| match pair {
            [first, second] if first.version == second.version => Some(first.version),
            _ => None,
        });
        if let Some(version) = twice {
            return Err(SetError::Twice { version });
        }
        Ok(Self {
            history: history.into(),
            list,
        })
    }

    /// The list `history`, of the migrations of `files`, each a file's
    /// name and its text, as [`Migration::from_file`] reads them. The
    /// [`migrations!`](crate::migrations!) macro hands it the files it
    /// embeds.
    ///
    /// # Errors
    ///
    /// As [`Migration::from_file`] and [`new`](Self::new).
    pub fn from_files<'a>(
        history: impl Into<String>,
        files: impl IntoIterator<Item = (&'a str, &'a str)>,
    ) -> Result<Self, SetError> {
        let migrations: Result<Vec<Migration>, SetError> = files
            .into_iter()
            .map(|(file, text)| Migration::from_file(file, text))
            .collect();
        Self::new(history, migrations?)
    }

    /// The name of the list.
    #[must_use]
    pub fn history(&self) -> &str {
        &self.history
    }

    /// Its migrations, in the order of their versions.
    #[must_use]
    pub fn list(&self) -> &[Migration] {
        &self.list
    }

    /// Its migration `version`, where it has one.
    #[must_use]
    pub fn get(&self, version: i64) -> Option<&Migration> {
        self.list
            .binary_search_by_key(&version, Migration::version)
            .ok()
            .and_then(|at| self.list.get(at))
    }
}

/// The lists of migrations an application keeps in one database, one of
/// each history.
///
/// Two lists of one history would be run over one record, each finding
/// the other's migrations unlisted, and a command could not tell them
/// apart, so a list of a history it holds is refused as it is added.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Histories {
    lists: Vec<Arc<Migrations>>,
}

impl Histories {
    /// None yet.
    #[must_use]
    pub const fn new() -> Self {
        Self { lists: Vec::new() }
    }

    /// `migrations` added, and handed back to be shared by what runs them.
    ///
    /// # Errors
    ///
    /// [`SetError::History`] where a list of its history is held already.
    pub fn add(&mut self, migrations: Migrations) -> Result<Arc<Migrations>, SetError> {
        if self.get(migrations.history()).is_some() {
            return Err(SetError::History {
                history: migrations.history,
            });
        }
        let shared = Arc::new(migrations);
        self.lists.push(Arc::clone(&shared));
        Ok(shared)
    }

    /// The list of `history`, where one is held.
    #[must_use]
    pub fn get(&self, history: &str) -> Option<&Migrations> {
        self.lists
            .iter()
            .map(Arc::as_ref)
            .find(|list| list.history() == history)
    }

    /// The lists, in the order they were added.
    pub fn lists(&self) -> impl Iterator<Item = &Migrations> {
        self.lists.iter().map(Arc::as_ref)
    }
}

/// The migrations of the files in a directory of the crate, embedded in
/// the program as it is built, as [`Migrations`] under a history.
///
/// The directory is named from the crate's own, the one its `Cargo.toml`
/// is in, and each file by its name, which says its version and its name:
///
/// ```text
/// let migrations = lunarlight_sql::migrations!("app", "migrations", [
///     "0001_notes.sql",
///     "0002_tags.sql",
/// ])?;
/// ```
///
/// A file is named one by one, since a declarative macro cannot list a
/// directory, and a file that is not named is not embedded. Its answer is
/// [`Migrations::from_files`]'s.
#[macro_export]
macro_rules! migrations {
    ($history:expr, $directory:literal, [$($file:literal),* $(,)?]) => {
        $crate::Migrations::from_files(
            $history,
            [$((
                $file,
                ::core::include_str!(::core::concat!(
                    ::core::env!("CARGO_MANIFEST_DIR"),
                    "/",
                    $directory,
                    "/",
                    $file
                )),
            )),*],
        )
    };
}

/// Why migrations are not a list, or a list is not one of an
/// application's.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum SetError {
    /// A version that is not from 1 to 2^53 - 1.
    Version {
        /// The version.
        version: i64,
    },
    /// Two migrations have one version.
    Twice {
        /// The version.
        version: i64,
    },
    /// A file is not named for a version and a name, as `0001_notes.sql`.
    File {
        /// Its name.
        file: String,
    },
    /// A list was added to [`Histories`] that holds one of its history,
    /// which would be run over one record, and which a command could not
    /// tell apart.
    History {
        /// The history.
        history: String,
    },
}

impl SetError {
    /// The kind of the error, in `snake_case`: the name a caller matches,
    /// whatever its message is worded as.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Version { .. } => "version",
            Self::Twice { .. } => "twice",
            Self::File { .. } => "file",
            Self::History { .. } => "history",
        }
    }
}

impl SetError {
    fn message(&self) -> Message<'_> {
        match self {
            Self::Version { version } => messages::set_version(EXACT_INTEGER, *version),
            Self::Twice { version } => messages::set_twice(*version),
            Self::File { file } => messages::set_file(file),
            Self::History { history } => messages::set_history(history),
        }
    }
}

lunarlight_said::says!(SetError);

impl std::error::Error for SetError {}

#[cfg(test)]
mod tests;
