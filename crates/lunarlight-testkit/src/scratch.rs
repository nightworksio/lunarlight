//! A directory of one test's own, on the host's file system.

use std::collections::hash_map::RandomState;
use std::hash::BuildHasher as _;
use std::io;
use std::ops::Deref;
use std::path::{Path, PathBuf};

/// How many names are drawn before no directory is made: another is drawn
/// only where something already stands at one.
const ATTEMPTS: u32 = 16;

/// A directory of one test's own, made where nothing stood, so it holds
/// nothing but what the test writes, and removed with all it holds when it
/// is dropped, however the test ends.
///
/// Its name is the one a test gives it and digits drawn for it. A name the
/// test makes up alone, or from its process's id, may be one an earlier run
/// gave: the system's temporary directory and a target directory outlive a
/// run where CI keeps them, and a fresh runner hands its processes the ids
/// the last one did. What that run left would then be read as this one's.
/// So the digits are drawn anew for each, and a name is taken only where the
/// system makes its directory anew.
///
/// It derefs to its path, so it is handed to whatever takes a `&Path`.
#[derive(Debug)]
pub struct Scratch {
    path: PathBuf,
}

impl Scratch {
    /// A directory under the system's temporary directory, named `name`
    /// and drawn digits.
    ///
    /// Its path is the one the file system resolves it to: the temporary
    /// directory may be reached through a link, as macOS's is, and a test
    /// that compares paths below it compares them as they resolve.
    ///
    /// # Errors
    ///
    /// Where the directory cannot be made, or something stood at each name
    /// drawn for it.
    pub fn new(name: &str) -> io::Result<Self> {
        Self::drawn_by(name, &mut drawn)
    }

    /// [`new`](Self::new), with digits that `draw` draws.
    fn drawn_by(name: &str, draw: &mut dyn FnMut() -> u64) -> io::Result<Self> {
        let parent = std::env::temp_dir();
        for _ in 0..ATTEMPTS {
            let path = parent.join(format!("{name}-{:016x}", draw()));
            match std::fs::create_dir(&path) {
                Ok(()) => {
                    // Made, so it is removed where its path cannot be read.
                    let mut made = Self { path };
                    made.path = made.path.canonicalize()?;
                    return Ok(made);
                }
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error),
            }
        }
        Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            format!("something stood at each of {ATTEMPTS} names drawn for `{name}`"),
        ))
    }

    /// Its path.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Writes `contents` to the file at `path` below it, and makes the
    /// directories `path` names first: a test lays out a tree by the files
    /// it holds, and a directory is there because a file is in it.
    ///
    /// # Errors
    ///
    /// Where a directory or the file cannot be made, as where a file stands
    /// at a directory's name.
    pub fn write(&self, path: impl AsRef<Path>, contents: impl AsRef<[u8]>) -> io::Result<()> {
        let path = self.path.join(path);
        path.parent().map_or(Ok(()), std::fs::create_dir_all)?;
        std::fs::write(path, contents)
    }
}

impl Deref for Scratch {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.path
    }
}

impl AsRef<Path> for Scratch {
    fn as_ref(&self) -> &Path {
        &self.path
    }
}

/// What a test made is not kept: it would be read by the next run's.
impl Drop for Scratch {
    fn drop(&mut self) {
        drop(std::fs::remove_dir_all(&self.path));
    }
}

/// Sixty-four bits drawn anew, from the keys the standard library draws
/// from the system for its hash maps: each state's keys are the last
/// one's moved on, and the first are drawn as the thread starts.
fn drawn() -> u64 {
    RandomState::new().hash_one(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_directory_is_made_empty_under_a_name_of_its_own_and_removed_when_dropped() {
        let one = Scratch::new("lunarlight-testkit-scratch").unwrap();
        let other = Scratch::new("lunarlight-testkit-scratch").unwrap();
        assert_ne!(one.path(), other.path());
        assert!(one.is_dir());
        assert_eq!(std::fs::read_dir(&one).unwrap().count(), 0);
        let name = one.file_name().unwrap().to_str().unwrap();
        let digits = name.strip_prefix("lunarlight-testkit-scratch-").unwrap();
        assert_eq!(digits.len(), 16);
        assert!(
            digits.bytes().all(|byte| byte.is_ascii_hexdigit()),
            "{name}"
        );
        // Its path is the one the file system resolves it to.
        assert_eq!(one.path(), one.canonicalize().unwrap());
        assert_eq!(one.as_ref(), one.path());
        std::fs::write(one.join("left.txt"), b"left").unwrap();
        let path = one.path().to_path_buf();
        drop(one);
        assert!(!path.exists());
        assert!(other.is_dir());
    }

    #[test]
    fn a_name_where_something_stands_is_drawn_again_as_often_as_it_may_be() {
        let taken = Scratch::new("lunarlight-testkit-scratch").unwrap();
        let name = taken.file_name().unwrap().to_str().unwrap();
        let (stem, digits) = name.rsplit_once('-').unwrap();
        let held = u64::from_str_radix(digits, 16).unwrap();
        let mut draws = 0;
        let mut again = || {
            draws += 1;
            if draws < ATTEMPTS { held } else { held ^ 1 }
        };
        let made = Scratch::drawn_by(stem, &mut again).unwrap();
        assert_eq!(draws, ATTEMPTS);
        assert_ne!(made.path(), taken.path());
        let error = Scratch::drawn_by(stem, &mut || held).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
        assert!(error.to_string().contains("16 names"), "{error}");
    }

    #[test]
    fn a_file_is_written_with_the_directories_it_is_in() {
        let made = Scratch::new("lunarlight-testkit-scratch").unwrap();
        made.write("a/b/c.txt", "deep").unwrap();
        made.write("top.txt", b"top").unwrap();
        assert_eq!(
            std::fs::read(made.join("a/b/c.txt")).unwrap(),
            b"deep"
        );
        assert_eq!(std::fs::read(made.join("top.txt")).unwrap(), b"top");
        made.write("a/b/c.txt", "again").unwrap();
        assert_eq!(
            std::fs::read(made.join("a/b/c.txt")).unwrap(),
            b"again"
        );
        assert!(made.write("top.txt/below.txt", "").is_err());
        assert!(!made.join("top.txt/below.txt").exists());
    }

    #[test]
    fn no_directory_is_made_where_none_can_be() {
        let made = Scratch::new("lunarlight-testkit-scratch").unwrap();
        std::fs::write(made.join("file"), b"").unwrap();
        let below = made.join("file").join("scratch");
        let error = Scratch::new(below.to_str().unwrap()).unwrap_err();
        assert_ne!(error.kind(), io::ErrorKind::AlreadyExists);
    }
}
