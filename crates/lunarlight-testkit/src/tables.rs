//! The constants a component's twins in other languages hold themselves to.
//!
//! The patterns, the word lists and the limits of an engine are written in
//! Rust and again in each twin. A twin's test reads them from
//! [`FILE`] at the root of the crate, and a unit test of the crate writes
//! that file from the constants themselves. So a constant that is private,
//! or made by a `const fn` or a macro, is read as the value it is, and the
//! layout of the Rust source is no interface of another language's suite.
//! The file is no vector: a runner reads every file under `vectors/`.
//!
//! The test fails when the file is not what the constants make, which is
//! how a run of the suite finds one that is stale. With [`REFRESH`] set to
//! `1` it writes the file anew instead; the change is then read in the
//! diff, like any other.
//!
//! The file is the tables as `serde_json` writes a value with two spaces of
//! indent, and a line feed at its end. `serde_json` keeps an object's
//! members in the order of their names, unless its `preserve_order` feature
//! is on, when it keeps the order they were put in: a project checks its
//! tables from builds that agree on that feature.
//!
//! ```no_run
//! use lunarlight_testkit::tables::Tables;
//! use serde_json::json;
//!
//! /// The longest line a reader takes, which the twins read too.
//! const LONGEST: usize = 64 * 1024;
//!
//! Tables::new(env!("CARGO_MANIFEST_DIR"))
//!     .check(&json!({ "LONGEST": LONGEST }))
//!     .unwrap();
//! ```

use std::path::{Path, PathBuf};
use std::{env, fmt, fs, io};

use serde_json::Value;

use crate::difference::first_difference;
use crate::golden::{REFRESH, asks_refresh};

/// Every variant of the enum `$kind`, in the order listed, each with what
/// it holds, for a table its twins read. The list is matched too, with no
/// wildcard, so a variant added to the enum fails to build where its table
/// is written until it has its place there, where the twins would
/// otherwise never learn of it; a variant listed twice fails as well, as a
/// pattern that is never reached.
///
/// ```
/// #[derive(Debug, PartialEq)]
/// enum Fault {
///     Empty,
///     Long { most: usize },
///     Named(&'static str),
/// }
///
/// let faults = lunarlight_testkit::every!(Fault: Empty, Long { most: 8 }, Named("x"));
/// assert_eq!(faults, [Fault::Empty, Fault::Long { most: 8 }, Fault::Named("x")]);
/// ```
#[macro_export]
macro_rules! every {
    (
        $kind:ident:
        $($variant:ident $(($($held:expr),*))? $({ $($field:ident: $value:expr),* })?),+ $(,)?
    ) => {{
        fn listed(kind: $kind) -> $kind {
            match kind {
                $($kind::$variant { .. })|+ => kind,
            }
        }
        [$($kind::$variant $(($($held),*))? $({ $($field: $value),* })?),+].map(listed)
    }};
}

/// The name of the file, at the root of the crate whose constants it holds.
pub const FILE: &str = "tables.json";

/// The tables of one crate, and whether to write them anew.
#[derive(Debug, Clone)]
pub struct Tables {
    path: PathBuf,
    refresh: bool,
}

impl Tables {
    /// The tables of the crate at `root`, written anew when [`REFRESH`] is
    /// set to `1`.
    #[must_use]
    pub fn new(root: impl AsRef<Path>) -> Self {
        Self {
            path: root.as_ref().join(FILE),
            refresh: asks_refresh(env::var_os(REFRESH).as_deref()),
        }
    }

    /// The tables in the file at `path`, written anew as those of
    /// [`Tables::new`] are: for what a crate writes that is no list of its
    /// constants, such as a vector of texts drawn from a seed with what the
    /// crate answers to each.
    #[must_use]
    pub fn at(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            refresh: asks_refresh(env::var_os(REFRESH).as_deref()),
        }
    }

    /// Writes the file anew, or does not, whatever [`REFRESH`] says.
    #[must_use]
    pub fn refreshing(mut self, refresh: bool) -> Self {
        self.refresh = refresh;
        self
    }

    /// Where the file is.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Holds the file to `tables`: it must be what they are written as, or
    /// it is written anew when that was asked.
    ///
    /// # Errors
    ///
    /// When the file is not there or is another, with the first line where
    /// it is, and no refresh was asked; and when it cannot be read, or was
    /// to be written and was not.
    pub fn check(&self, tables: &Value) -> Result<Held, Failures> {
        let written = format!("{tables:#}\n").into_bytes();
        let difference = match fs::read(&self.path) {
            Ok(kept) => Some(first_difference(&kept, &written)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            Err(error) => return Err(self.failed(&format!("it cannot be read: {error}"))),
        };
        if difference == Some(None) {
            return Ok(Held::Unchanged);
        }
        if self.refresh {
            return fs::write(&self.path, &written)
                .map(|()| Held::Refreshed)
                .map_err(|error| self.failed(&format!("it was not written: {error}")));
        }
        let why = match difference.flatten() {
            Some(at) => format!("it is not what the constants are, at {at}"),
            None => "it is not there".to_owned(),
        };
        Err(self.failed(&format!(
            "{why}\nRun the test with {REFRESH}=1 to write it, and read the change in the diff."
        )))
    }

    fn failed(&self, why: &str) -> Failures {
        Failures(format!("the tables in `{}`: {why}", self.path.display()))
    }
}

/// The test of a crate whose tables are its default limits alone, of
/// bytes and of depth: `LIMITS` as `{ "bytes", "depth" }`, read from
/// `<$limits>::new()`, which has `most_bytes` and `most_depth`. Each reader
/// of a document with such limits writes this one test, so it is written
/// once here, in the crate the macro is called in and of its manifest.
///
/// ```no_run
/// /// A reader's bounds, as a crate's own `Limits` has them.
/// struct Limits;
///
/// impl Limits {
///     const fn new() -> Self {
///         Self
///     }
///     const fn most_bytes(&self) -> usize {
///         1024
///     }
///     const fn most_depth(&self) -> usize {
///         64
///     }
/// }
///
/// lunarlight_testkit::limits_tables!(Limits);
/// ```
#[macro_export]
macro_rules! limits_tables {
    ($limits:ty) => {
        #[test]
        fn the_tables_are_the_constants() -> Result<(), $crate::tables::Failures> {
            let limits = <$limits>::new();
            $crate::tables::Tables::new(env!("CARGO_MANIFEST_DIR"))
                .check(&$crate::tables::limits(
                    limits.most_bytes(),
                    limits.most_depth(),
                ))
                .map(|_| ())
        }
    };
}

/// The tables of a crate whose constants are its default limits of
/// `bytes` and of `depth` alone, as [`limits_tables`]
/// checks them.
#[must_use]
pub fn limits(bytes: usize, depth: usize) -> Value {
    serde_json::json!({ "LIMITS": { "bytes": bytes, "depth": depth } })
}

/// What [`Tables::check`] found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Held {
    /// The file was what the tables are written as.
    Unchanged,
    /// The file was written anew, as was asked.
    Refreshed,
}

/// Why the file did not hold, as sentences.
#[derive(Clone, PartialEq, Eq)]
pub struct Failures(String);

impl Failures {
    /// The kind of the error, in `snake_case`: the name it has in every
    /// language, whatever its message is worded as. It has one.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "tables_failed"
    }
}

impl fmt::Display for Failures {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// The sentences, so that a test that unwraps a failure shows them as they read.
impl fmt::Debug for Failures {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}
