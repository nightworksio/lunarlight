//! Secrets from a process's environment and the files it names.
//!
//! This is the one place in the component that reaches outside what it is
//! handed, and it reaches two things. [`EnvSecrets::from_env`] reads the
//! process's environment, once, with `std::env::vars_os`. A lookup asks
//! whether the secrets directory holds the secret, with
//! `std::fs::metadata`, and reads the file a secret is in, with
//! `std::fs::read_to_string`. The crate's `clippy.toml` leaves those three
//! bans of the workspace out and keeps the rest.
//!
//! What that means on each target:
//!
//! - On a native target, and on `wasm32-wasip2`, a process has an
//!   environment and files. Under WASI a file can be read only below a
//!   directory the host opened for the component, so a secrets directory
//!   outside one is a file that cannot be read, and the error says so.
//! - On `wasm32-unknown-unknown` there is neither. `from_env` does not exist
//!   there, because the standard library would answer it with an empty
//!   environment and every secret would be reported missing for the wrong
//!   reason. [`EnvSecrets::from_vars`] does exist, for the host that holds
//!   its bindings as pairs. A secret named through a file is then refused
//!   with the reason that the target has no files, rather than looked for
//!   and not found.

use std::collections::BTreeMap;
#[cfg(not(all(target_family = "wasm", target_os = "unknown")))]
use std::ffi::OsString;
use std::fmt;
use std::future::{Future, ready};
use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf};

use zeroize::Zeroizing;

use crate::error::SecretError;
use crate::port::Secrets;
use crate::secret::Secret;

/// What a variable naming the file one secret is in ends with.
const FILE_SUFFIX: &str = "_FILE";

/// Whether this target has files to read a secret from.
const FILES: bool = cfg!(not(all(target_family = "wasm", target_os = "unknown")));

/// Why a file is not read on a target that has none.
const NO_FILES: &str = "this target has no files";

/// Secrets from the environment, read once when it is made, and from the
/// files it names, read each time one is asked for: a secret `NAME` is the
/// variable `NAME`, the content of the file the variable `NAME_FILE` names,
/// or the content of a file named `NAME` in the secrets directory. Beside
/// them it may hold what a secret store answered, read before it was made,
/// with [`EnvSecrets::holding`].
///
/// The secrets directory is named by a variable the caller chooses with
/// [`EnvSecrets::with_directory_variable`], because the variable's name
/// belongs to the application: `MYAPP_SECRETS_DIR`, not a name of this
/// library's. Without one, no directory is looked in.
///
/// A secret given more than one of these ways is refused rather than one
/// of them being preferred, since which is meant is the operator's to say.
/// A secrets directory that cannot be asked what it holds, one that is not
/// there or may not be read, is why a secret given no other way is
/// unreadable, and not missing: nobody can say that it is not set.
/// A variable that is set to nothing is not set, and nor is a secret a
/// store holds as nothing.
///
/// Its `Debug` names the variables and the stored secrets it holds, the
/// variable that names the secrets directory and whether the target has
/// files, and shows no value. The values it holds are zeroed when it is
/// dropped.
#[derive(Clone)]
pub struct EnvSecrets {
    values: BTreeMap<String, Zeroizing<String>>,
    held: BTreeMap<String, Zeroizing<String>>,
    directory_variable: Option<String>,
    files: bool,
}

impl Default for EnvSecrets {
    fn default() -> Self {
        Self::from_vars([])
    }
}

impl fmt::Debug for EnvSecrets {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EnvSecrets")
            .field("names", &self.values.keys().collect::<Vec<_>>())
            .field("held", &self.held.keys().collect::<Vec<_>>())
            .field("directory_variable", &self.directory_variable)
            .field("files", &self.files)
            .finish()
    }
}

impl EnvSecrets {
    /// The secrets `vars` holds, as `(name, value)`.
    ///
    /// The environment is handed in rather than read here, so a test, or a
    /// host whose environment is not the process's, says what it is.
    #[must_use]
    pub fn from_vars(vars: impl IntoIterator<Item = (String, String)>) -> Self {
        Self {
            values: vars
                .into_iter()
                .map(|(name, value)| (name, Zeroizing::new(value)))
                .collect(),
            held: BTreeMap::new(),
            directory_variable: None,
            files: FILES,
        }
    }

    /// The secrets the process's environment holds, read now.
    ///
    /// A variable whose name or value is not UTF-8 is left out, so no secret
    /// has its name: a secret is a `String`, and one environment variable
    /// that is not text must not stop every other from being read.
    ///
    /// It does not exist on `wasm32-unknown-unknown`, which has no
    /// environment to read.
    #[cfg(not(all(target_family = "wasm", target_os = "unknown")))]
    #[must_use]
    pub fn from_env() -> Self {
        Self::from_vars(texts(std::env::vars_os()))
    }

    /// The same secrets, with `variable` naming the directory that holds a
    /// file per secret, each named as its secret is.
    #[must_use]
    pub fn with_directory_variable(mut self, variable: impl Into<String>) -> Self {
        self.directory_variable = Some(variable.into());
        self
    }

    /// The same secrets, and those a secret store holds, `held` as
    /// `(name, value)`, in place of any it held before.
    ///
    /// For a platform whose secret manager is read once, before the
    /// application starts its work, so that a secret is asked for the same
    /// way wherever it is kept, and a lookup reads nothing over the network.
    /// A secret the store holds and the environment also gives clashes, as
    /// any secret given two ways does: an operator who moved a secret into
    /// the store and left the variable behind is told, rather than one of the
    /// two being used.
    #[must_use]
    pub fn holding(self, held: impl IntoIterator<Item = (String, String)>) -> Self {
        Self {
            held: held
                .into_iter()
                .map(|(name, value)| (name, Zeroizing::new(value)))
                .collect(),
            ..self
        }
    }

    /// The value of the variable `name`, where it is set and not empty.
    fn set(&self, name: &str) -> Option<&str> {
        self.values
            .get(name)
            .map(|value| value.as_str())
            .filter(|value| !value.is_empty())
    }

    /// Where the secret `name` would be in the secrets directory, where one
    /// is named.
    fn in_directory(&self, name: &str) -> Option<PathBuf> {
        let directory = self.set(self.directory_variable.as_deref()?)?;
        filed(name).then(|| Path::new(directory).join(name))
    }

    /// The value a secret store holds for `name`, where it holds one that
    /// is not empty.
    fn stored(&self, name: &str) -> Option<&str> {
        self.held
            .get(name)
            .map(|value| value.as_str())
            .filter(|value| !value.is_empty())
    }

    fn read(&self, name: &str) -> Result<Secret<String>, SecretError> {
        let given = self.set(name);
        let stored = self.stored(name);
        let named = self.set(&format!("{name}{FILE_SUFFIX}")).map(PathBuf::from);
        // Where there are no files, or the directory is not there or may not
        // be read, it cannot be asked whether it holds the secret. It is then
        // where a secret given no other way is looked for, so that reading
        // it says why it cannot be, and it clashes with nothing.
        let held = self.in_directory(name).filter(|path| {
            self.files
                .then(|| holds(path))
                .flatten()
                .unwrap_or(given.is_none() && stored.is_none() && named.is_none())
        });
        let ways = [
            given.is_some(),
            stored.is_some(),
            named.is_some(),
            held.is_some(),
        ];
        if ways.into_iter().filter(|way| *way).count() > 1 {
            return Err(SecretError::Clashing {
                name: name.to_owned(),
            });
        }
        let value = match (given.or(stored), named.or(held)) {
            (Some(value), _) => Some(value.to_owned()),
            (None, Some(path)) => self.file(name, &path)?,
            (None, None) => None,
        };
        value
            .map(|value| Secret::named(name, value))
            .ok_or_else(|| SecretError::Missing {
                name: name.to_owned(),
            })
    }

    /// The secret in the file at `path`, less one line ending, where it
    /// holds one.
    fn file(&self, name: &str, path: &Path) -> Result<Option<String>, SecretError> {
        let unreadable = |reason: &dyn fmt::Display| {
            SecretError::unreadable(name, path.display().to_string(), reason)
        };
        if !self.files {
            return Err(unreadable(&NO_FILES));
        }
        let text = std::fs::read_to_string(path)
            .map(Zeroizing::new)
            .map_err(|error| unreadable(&error.kind()))?;
        Ok(Some(line(&text).to_owned()).filter(|value| !value.is_empty()))
    }
}

/// `text` less one line ending, where it ends with one.
///
/// One and not all of them: an editor adds one newline to a file, and a
/// secret that itself ends in a newline keeps it.
fn line(text: &str) -> &str {
    text.strip_suffix('\n')
        .map_or(text, |line| line.strip_suffix('\r').unwrap_or(line))
}

/// Whether the secrets directory holds a file at `path`, or nothing where
/// it cannot be asked: it is not there, it is no directory, or this process
/// may not look in it.
///
/// A file that is not there and a directory that is not are one error, so
/// the directory is asked for itself.
fn holds(path: &Path) -> Option<bool> {
    match std::fs::metadata(path) {
        Ok(found) => Some(found.is_file()),
        Err(error) => (error.kind() == ErrorKind::NotFound
            && path.parent().is_some_and(Path::is_dir))
        .then_some(false),
    }
}

/// Whether `name` names a file in the secrets directory itself, and not one
/// under or above it.
///
/// It is one name and nothing else on every system. A `\` parts a path on
/// Windows, and a `:` there ends a drive, which a path joined to the
/// directory would leave it for, or begins another stream of a file.
fn filed(name: &str) -> bool {
    let mut parts = Path::new(name).components();
    let alone = match (parts.next(), parts.next()) {
        (Some(Component::Normal(part)), None) => part == name,
        _ => false,
    };
    alone && !name.contains(['\\', ':'])
}

/// The variables among `vars` whose name and value are both UTF-8.
#[cfg(not(all(target_family = "wasm", target_os = "unknown")))]
fn texts(
    vars: impl IntoIterator<Item = (OsString, OsString)>,
) -> impl Iterator<Item = (String, String)> {
    vars.into_iter()
        .filter_map(|(name, value)| Some((name.into_string().ok()?, value.into_string().ok()?)))
}

impl Secrets for EnvSecrets {
    fn get(&self, name: &str) -> impl Future<Output = Result<Secret<String>, SecretError>> + Send {
        ready(self.read(name))
    }
}

#[cfg(test)]
mod tests;
