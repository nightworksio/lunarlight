//! Files a format must give back as they are.
//!
//! A writer that keeps what it does not understand is worth most where it is
//! hardest to see: the comment it would drop, the order it would sort, the
//! line ending it would change. Real files hold those, so a [`Golden`] reads
//! every file of a directory with a format's reader, writes what it read with
//! its writer, and asks for the same bytes back.
//!
//! The directory is read whole, so a file that is added is held to it without
//! being named anywhere. Files and directories whose names start with `.` are
//! passed over.
//!
//! A format whose writer puts a file in its own form, and so does not give the
//! same bytes back, keeps beside a fixture `name` the file `name.golden` with
//! the bytes it must write instead. With [`REFRESH`] set to `1`, every
//! `.golden` file whose fixture is written otherwise is written anew, with
//! what the writer gave; the change is then read in the diff, like any other.
//!
//! This module reaches the filesystem and one variable of the environment,
//! [`REFRESH`], which is all a fixture is. Git rewrites the line endings of a
//! file its attributes call `text`, so a directory of fixtures whose line
//! endings matter is marked `-text` in `.gitattributes`.
//!
//! ```
//! use lunarlight_testkit::golden::Golden;
//! use lunarlight_testkit::round_trip;
//!
//! let lines = round_trip(
//!     |bytes: &[u8]| String::from_utf8(bytes.to_vec()),
//!     |text: &String| Ok(text.clone().into_bytes()),
//! );
//! let fixtures = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/lines");
//! let checked = Golden::new(fixtures).check(&lines).unwrap();
//! assert_eq!(checked.fixtures(), 2);
//! ```

use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::{env, fmt, fs, io};

use crate::difference::first_difference;
use crate::round_trip::{RoundTrip, Trip, trip};

/// The variable of the environment that, set to `1`, writes the `.golden` files
/// anew, and a crate's [`tables`](crate::tables) file where that is built. It
/// is off unless it is set to exactly that.
///
/// CI must never set it: a check that refreshes passes whatever the writer
/// gives.
pub const REFRESH: &str = "LUNARLIGHT_REFRESH_GOLDEN";

/// What the name of a fixture's golden file ends with, after the fixture's own
/// name.
pub const SUFFIX: &str = ".golden";

/// How deep a directory of fixtures goes. A tree deeper than this is more
/// likely a link that leads back up than fixtures.
const MOST_DEPTH: usize = 16;

/// How many files a directory of fixtures holds at most.
const MOST_FILES: usize = 4096;

/// How many failures are listed. A writer that breaks every file says so in the
/// first few.
const LISTED: usize = 20;

/// A directory of fixtures, and whether to refresh their golden files.
#[derive(Debug, Clone)]
pub struct Golden {
    root: PathBuf,
    refresh: bool,
}

impl Golden {
    /// The fixtures under `root`, refreshed when [`REFRESH`] is set to `1`.
    #[must_use]
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            refresh: asks_refresh(env::var_os(REFRESH).as_deref()),
        }
    }

    /// Refreshes the golden files, or does not, whatever [`REFRESH`] says.
    #[must_use]
    pub fn refreshing(mut self, refresh: bool) -> Self {
        self.refresh = refresh;
        self
    }

    /// Every fixture under the root, by its name, which is its path from the
    /// root with `/` between the parts. They are the inputs of a
    /// [`Mutator`](crate::mutate::Mutator) as well.
    ///
    /// # Errors
    ///
    /// When the directory cannot be read, or holds no fixture, more than 4096
    /// files or directories more than 16 deep, or a golden file whose fixture
    /// is not there.
    pub fn fixtures(&self) -> Result<Vec<Fixture>, Failures> {
        let mut files = BTreeMap::new();
        walk(&self.root, "", 0, &mut files).map_err(|why| self.failed(&why))?;
        let stale: Vec<&str> = files
            .keys()
            .filter_map(|name| {
                let fixture = name.strip_suffix(SUFFIX)?;
                (!files.contains_key(fixture)).then_some(name.as_str())
            })
            .collect();
        if !stale.is_empty() {
            return Err(self.failed(&format!(
                "a golden file has no fixture: {}",
                stale.join(", ")
            )));
        }
        let mut fixtures = Vec::new();
        for (name, path) in files.iter().filter(|(name, _)| !name.ends_with(SUFFIX)) {
            let golden = match files.get(&format!("{name}{SUFFIX}")) {
                Some(golden) => Some(read(golden).map_err(|why| self.failed(&why))?),
                None => None,
            };
            fixtures.push(Fixture {
                name: name.clone(),
                golden_path: golden_path(path),
                bytes: read(path).map_err(|why| self.failed(&why))?,
                golden,
            });
        }
        if fixtures.is_empty() {
            return Err(self.failed("there is no fixture"));
        }
        Ok(fixtures)
    }

    /// Reads every fixture with `format` and writes what was read: each gives
    /// back its golden file, or else its own bytes. Every fixture is tried, so
    /// one answer names all that fail.
    ///
    /// # Errors
    ///
    /// Each fixture that was not read, was not written, made the format panic
    /// or was written otherwise, with the first line where it was. And the
    /// errors of [`fixtures`](Self::fixtures).
    pub fn check<F: RoundTrip>(&self, format: &F) -> Result<Checked, Failures> {
        let fixtures = self.fixtures()?;
        let mut failed = Vec::new();
        let mut refreshed = Vec::new();
        for fixture in &fixtures {
            match self.hold(format, fixture) {
                Ok(Some(golden)) => refreshed.push(golden),
                Ok(None) => {}
                Err(why) => failed.push(format!("{}: {why}", fixture.name)),
            }
        }
        if failed.is_empty() {
            return Ok(Checked {
                fixtures: fixtures.len(),
                refreshed,
            });
        }
        let more = failed.len().saturating_sub(LISTED);
        let mut listed: Vec<String> = failed
            .iter()
            .take(LISTED)
            .map(|why| format!("- {why}"))
            .collect();
        if more > 0 {
            listed.push(format!("- and {more} more"));
        }
        Err(self.failed(&format!(
            "{} of {} fixtures failed\n{}",
            failed.len(),
            fixtures.len(),
            listed.join("\n")
        )))
    }

    /// Holds one fixture to `format`. The name of its golden file when that was
    /// written anew.
    fn hold<F: RoundTrip>(&self, format: &F, fixture: &Fixture) -> Result<Option<String>, String> {
        let written = match trip(format, &fixture.bytes) {
            Trip::Written(written) => written,
            Trip::Refused(why) => return Err(format!("it was not read: {why}")),
            Trip::Unwritten(why) => return Err(format!("it was read, and not written: {why}")),
            Trip::Panicked(why) => return Err(why),
        };
        let Some(at) = first_difference(fixture.expected(), &written) else {
            return Ok(None);
        };
        let golden = format!("{}{SUFFIX}", fixture.name);
        if self.refresh {
            return match fs::write(&fixture.golden_path, &written) {
                Ok(()) => Ok(Some(golden)),
                Err(error) => Err(format!("its golden file was not refreshed: {error}")),
            };
        }
        let against = if fixture.golden.is_some() {
            golden.as_str()
        } else {
            "it was read"
        };
        Err(format!("it was written otherwise than {against}, at {at}"))
    }

    fn failed(&self, why: &str) -> Failures {
        Failures(format!("the fixtures in `{}`: {why}", self.root.display()))
    }
}

/// Whether the value of [`REFRESH`] asks for the golden files to be written.
pub(crate) fn asks_refresh(value: Option<&OsStr>) -> bool {
    value.is_some_and(|value| value == "1")
}

/// Puts every file under `directory` into `files`, by its name from the root.
pub(crate) fn walk(
    directory: &Path,
    prefix: &str,
    depth: usize,
    files: &mut BTreeMap<String, PathBuf>,
) -> Result<(), String> {
    if depth > MOST_DEPTH {
        return Err(format!(
            "`{prefix}` is more than {MOST_DEPTH} directories deep"
        ));
    }
    let entries = fs::read_dir(directory).map_err(|error| unreadable(directory, &error))?;
    for entry in entries {
        let entry = entry.map_err(|error| unreadable(directory, &error))?;
        let file_name = entry.file_name();
        let file_name = file_name.to_string_lossy();
        if file_name.starts_with('.') {
            continue;
        }
        let name = if prefix.is_empty() {
            file_name.into_owned()
        } else {
            format!("{prefix}/{file_name}")
        };
        let path = entry.path();
        if path.is_dir() {
            walk(&path, &name, depth.saturating_add(1), files)?;
        } else if files.len() < MOST_FILES {
            files.insert(name, path);
        } else {
            return Err(format!("it holds more than {MOST_FILES} files"));
        }
    }
    Ok(())
}

pub(crate) fn read(path: &Path) -> Result<Vec<u8>, String> {
    fs::read(path).map_err(|error| unreadable(path, &error))
}

fn unreadable(path: &Path, error: &io::Error) -> String {
    format!("`{}` cannot be read: {error}", path.display())
}

/// Where the golden file of the fixture at `path` is.
fn golden_path(path: &Path) -> PathBuf {
    let mut golden = OsString::from(path.as_os_str());
    golden.push(SUFFIX);
    PathBuf::from(golden)
}

/// A file of the directory, and its golden file if it has one.
#[derive(Clone)]
pub struct Fixture {
    name: String,
    golden_path: PathBuf,
    bytes: Vec<u8>,
    golden: Option<Vec<u8>>,
}

impl Fixture {
    /// Its path from the root, with `/` between the parts.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// What it holds.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// What its golden file holds, if it has one.
    #[must_use]
    pub fn golden(&self) -> Option<&[u8]> {
        self.golden.as_deref()
    }

    /// What the writer must give: the golden file, or else the fixture itself.
    #[must_use]
    pub fn expected(&self) -> &[u8] {
        self.golden().unwrap_or(&self.bytes)
    }
}

/// Its name and its size: a fixture can be large.
impl fmt::Debug for Fixture {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Fixture")
            .field("name", &self.name)
            .field("bytes", &self.bytes.len())
            .field("golden", &self.golden.as_ref().map(Vec::len))
            .finish_non_exhaustive()
    }
}

/// What [`Golden::check`] held to the format.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checked {
    fixtures: usize,
    refreshed: Vec<String>,
}

impl Checked {
    /// How many fixtures there were.
    #[must_use]
    pub fn fixtures(&self) -> usize {
        self.fixtures
    }

    /// The golden files that were written anew, by name.
    #[must_use]
    pub fn refreshed(&self) -> &[String] {
        &self.refreshed
    }
}

/// Why the fixtures did not hold, as sentences, each failure on a line of its
/// own.
#[derive(Clone, PartialEq, Eq)]
pub struct Failures(String);

impl Failures {
    /// The kind of the error, in `snake_case`: the name it has in every
    /// language, whatever its message is worded as. It has one.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "fixtures_failed"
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

#[cfg(test)]
mod tests;
