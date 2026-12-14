//! The migrations an application carries: each a version, a name and the
//! text of its statements, with a checksum of that text.

use std::fmt;

use lunarlight_store::{Dialect, EXACT_INTEGER};

use crate::text;

/// Where FNV-1a starts, its offset basis for 64 bits.
const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;

/// What FNV-1a multiplies by, its prime for 64 bits.
const PRIME: u64 = 0x0000_0100_0000_01b3;

/// The checksum of a migration's `text`: the 64-bit FNV-1a hash of its
/// UTF-8, with each `\r\n` read as `\n`.
///
/// It tells a migration that was changed after it ran from the one that
/// ran, which an accident does and nobody does on purpose, so a hash that
/// is quick and the same in every build is enough, and no key is needed.
/// A checkout that writes its line ends as `\r\n` has changed nothing, so
/// those are read as the `\n` another checkout writes.
#[must_use]
pub fn checksum(text: &str) -> u64 {
    let mut hash = OFFSET;
    let mut bytes = text.bytes().peekable();
    while let Some(byte) = bytes.next() {
        if byte == b'\r' && bytes.peek() == Some(&b'\n') {
            continue;
        }
        hash = (hash ^ u64::from(byte)).wrapping_mul(PRIME);
    }
    hash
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
    checksum: u64,
}

impl fmt::Debug for Migration {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Migration")
            .field("version", &self.version)
            .field("name", &self.name)
            .field("checksum", &format_args!("{:016x}", self.checksum))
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
    /// [`SetError::File`] where `file` is not named so, and as
    /// [`new`](Self::new) where its version is not one.
    pub fn from_file(file: &str, text: impl Into<String>) -> Result<Self, SetError> {
        let unnamed = || SetError::File {
            file: file.to_owned(),
        };
        let stem = file.strip_suffix(".sql").ok_or_else(unnamed)?;
        let (digits, name) = stem.split_once('_').ok_or_else(unnamed)?;
        if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) || name.is_empty() {
            return Err(unnamed());
        }
        let version = digits.parse().map_err(|_| SetError::Version {
            version: i64::MAX,
        })?;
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
    pub const fn checksum(&self) -> u64 {
        self.checksum
    }

    /// Its statements, as a database that speaks `dialect` reads the text.
    #[must_use]
    pub fn statements(&self, dialect: Dialect) -> Vec<&str> {
        text::statements(&self.text, dialect)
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

/// The migrations of the files in a directory of the crate, embedded in
/// the program as it is built, as [`Migrations`] under a history.
///
/// The directory is named from the crate's own, the one its `Cargo.toml`
/// is in, and each file by its name, which says its version and its name:
///
/// ```text
/// let migrations = lunarlight_moth_sql::migrations!("app", "migrations", [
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

/// Why migrations are not a list.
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
        }
    }
}

impl fmt::Display for SetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Version { version } => write!(
                f,
                "a migration's version is from 1 to {EXACT_INTEGER}, and {version} is not"
            ),
            Self::Twice { version } => write!(f, "two migrations have the version {version}"),
            Self::File { file } => write!(
                f,
                "the file {file} is not named for a version and a name, as 0001_notes.sql is"
            ),
        }
    }
}

impl std::error::Error for SetError {}

#[cfg(test)]
mod tests;
