//! A directory of one test's own, on the host's file system.

use std::collections::BTreeSet;
use std::collections::hash_map::RandomState;
use std::ffi::{OsStr, OsString};
use std::fs::{DirEntry, File, Metadata, TryLockError};
use std::hash::BuildHasher as _;
use std::io;
use std::ops::Deref;
use std::path::{Component, Path, PathBuf, is_separator};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime};

/// How many names are drawn before no directory is made: another is drawn
/// only where something already stands at one.
const MOST_ATTEMPTS: u32 = 16;

/// How many hexadecimal digits are drawn for a name.
const DIGITS: usize = 16;

/// What [`Scratch::unmade`] names the path at which nothing stands.
const UNMADE: &str = "unmade";

/// The names of the directories this process made and has not removed: a
/// sweep asks here whether one is its own, which a lock says too, but only
/// where the platform locks a directory at all.
static OWN: Mutex<BTreeSet<OsString>> = Mutex::new(BTreeSet::new());

/// The names in [`OWN`], also after a test panicked with them in hand: each
/// change of them is one call, so none is left half made.
fn own() -> MutexGuard<'static, BTreeSet<OsString>> {
    OWN.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A directory of one test's own, made where nothing stood, so it holds
/// nothing but what the test writes, and removed with all it holds when its
/// last holder is dropped, however the test ends.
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
///
/// A clone holds the same directory, and so does one that stands for a path
/// [`within`](Self::within) it, so each part of a test that needs the
/// directory keeps it there, and none has to outlive the others.
///
/// ```
/// use lunarlight_testkit::Scratch;
///
/// let made = Scratch::new("a-test")?;
/// let data = made.within("data")?;
/// drop(made);
/// data.write("one.txt", "1")?;
/// assert!(data.join("one.txt").is_file());
/// # Ok::<(), std::io::Error>(())
/// ```
#[derive(Debug, Clone)]
pub struct Scratch {
    /// The path it stands for: the directory's, or one within it.
    path: PathBuf,
    made: Arc<Made>,
}

/// A directory made for a test, removed as this is dropped.
#[derive(Debug)]
struct Made {
    path: PathBuf,
    /// What it is called in [`OWN`].
    name: OsString,
    /// The directory, opened and locked for as long as it is held, which is
    /// how another process's sweep tells that it is. The system lets a lock
    /// go as its process ends, however it ends. Nothing where the platform
    /// opens or locks no directory, as Windows does not.
    held: Option<File>,
}

impl Made {
    /// The directory made at `path`, where nothing stands.
    fn at(path: PathBuf) -> io::Result<Self> {
        let name = path.file_name().unwrap_or_default().to_owned();
        // Made and named as this process's own in one step, so that a sweep
        // that sees it there finds its name too.
        let mut names = own();
        std::fs::create_dir(&path)?;
        names.insert(name.clone());
        drop(names);
        let held = File::open(&path)
            .ok()
            .filter(|directory| directory.try_lock().is_ok());
        Ok(Self { path, name, held })
    }
}

/// What a test made is not kept: it would be read by the next run's. It is
/// let go once it is gone, so that no sweep meets it half removed.
impl Drop for Made {
    fn drop(&mut self) {
        drop(std::fs::remove_dir_all(&self.path));
        self.held = None;
        own().remove(&self.name);
    }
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
        for _ in 0..MOST_ATTEMPTS {
            match Made::at(parent.join(format!("{name}-{:0DIGITS$x}", draw()))) {
                Ok(mut made) => {
                    // Made, so it is removed where its path cannot be read.
                    made.path = made.path.canonicalize()?;
                    return Ok(Self {
                        path: made.path.clone(),
                        made: Arc::new(made),
                    });
                }
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error),
            }
        }
        Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            format!("something stood at each of {MOST_ATTEMPTS} names drawn for `{name}`"),
        ))
    }

    /// A path of the test's own where nothing exists yet, for what makes
    /// its own directory or file, or is to say that there is none. It is in
    /// a directory made for it, named `name` and drawn digits, so nothing
    /// else makes anything there first, and whatever is made there is
    /// removed with that directory.
    ///
    /// # Errors
    ///
    /// As [`new`](Self::new).
    pub fn unmade(name: &str) -> io::Result<Self> {
        Self::new(name)?.within(UNMADE)
    }

    /// The same directory, held as this one holds it, standing for the path
    /// `relative` below this one's. Nothing is made there: what stands
    /// there is used as it is, and there may be nothing.
    ///
    /// # Errors
    ///
    /// [`InvalidInput`](io::ErrorKind::InvalidInput) where the path leads
    /// out of the directory, so that a test writes nowhere else by it: an
    /// absolute path; one with a `..` in it, wherever that leads, since
    /// after a link it leads elsewhere than it reads; and one through a
    /// link whose target is outside the directory or is not there.
    pub fn within(&self, relative: impl AsRef<Path>) -> io::Result<Self> {
        let relative = relative.as_ref();
        let below = relative
            .components()
            .all(|part| matches!(part, Component::Normal(_) | Component::CurDir));
        let path = self.path.join(relative);
        // The last thing on the way that stands there, a link as the link
        // it is: what is below it does not stand yet, and so leads nowhere.
        let inside = path
            .ancestors()
            .find(|part| part.symlink_metadata().is_ok())
            .and_then(|part| part.canonicalize().ok())
            .is_some_and(|part| part.starts_with(&self.made.path));
        if !(below && inside) {
            let said = format!(
                "`{}` leads out of the scratch directory",
                relative.display()
            );
            return Err(io::Error::new(io::ErrorKind::InvalidInput, said));
        }
        Ok(Self {
            path,
            made: Arc::clone(&self.made),
        })
    }

    /// Removes the directories earlier processes left in the system's
    /// temporary directory, each with all it holds: those [`new`](Self::new)
    /// named by a name that begins with `prefix`, last touched longer than
    /// `older` ago. Answers the path of each one removed.
    ///
    /// A process that is killed drops nothing, so it leaves its directories.
    /// A run of tests sweeps them as it starts, under the prefix its tests
    /// name theirs by.
    ///
    /// A directory is left, whatever its age, where it is:
    ///
    /// - one of this process's own;
    /// - known to be held by a living process, which is told by a lock on
    ///   the directory that the system lets go as the process that made it
    ///   ends;
    /// - a symbolic link, or what one leads to: a link is never followed,
    ///   and one in a directory that is removed goes as the link it is;
    /// - one this process may not remove, as another user's.
    ///
    /// Where a lock tells nothing, as on Windows, which opens no directory,
    /// and on a file system that locks none, the age alone decides: what
    /// cannot be judged is removed once it is old, and never piles up. So
    /// `older` is to be longer than any run of the tests takes.
    ///
    /// A directory was last touched when it was last modified, which is as
    /// something is made, renamed or removed directly in it, and not as a
    /// file deeper in it is written. Its age is the difference of two times
    /// the file system wrote, by its own clock and not by one this process
    /// reads: that one, and the same of a directory made for this sweep. One
    /// that reads as touched after the sweep is left.
    ///
    /// # Errors
    ///
    /// [`InvalidInput`](io::ErrorKind::InvalidInput) where `prefix` is empty,
    /// which every name begins with, or holds a separator of paths; and where
    /// the temporary directory is not read, or no directory is made in it.
    pub fn sweep(prefix: &str, older: Duration) -> io::Result<Vec<PathBuf>> {
        if prefix.is_empty() || prefix.contains(is_separator) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("`{prefix}` is not how a directory's name begins"),
            ));
        }
        // Named by the prefix, so that one this leaves is swept as well.
        let asked = Self::new(&format!("{prefix}-sweep"))?;
        let now = asked.symlink_metadata()?.modified()?;
        Self::swept(prefix, older, now)
    }

    /// [`sweep`](Self::sweep), at the time `now` of the file system's clock.
    fn swept(prefix: &str, older: Duration, now: SystemTime) -> io::Result<Vec<PathBuf>> {
        let mut gone = Vec::new();
        for entry in std::fs::read_dir(std::env::temp_dir().canonicalize()?)? {
            let entry = entry?;
            if left_by_another(&entry, prefix) && aged(&entry, older, now) && removed(&entry) {
                gone.push(entry.path());
            }
        }
        Ok(gone)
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

/// Whether `entry` is named as [`Scratch::new`] names a directory by a name
/// that begins with `prefix`, and is not one of this process's own.
fn left_by_another(entry: &DirEntry, prefix: &str) -> bool {
    let name = entry.file_name();
    drawn_for(&name, prefix) && !own().contains(&name)
}

/// Whether `name` is one that begins with `prefix` and ends with `-` and
/// drawn digits.
fn drawn_for(name: &OsStr, prefix: &str) -> bool {
    name.to_str()
        .and_then(|name| name.rsplit_once('-'))
        .is_some_and(|(given, digits)| {
            given.starts_with(prefix)
                && digits.len() == DIGITS
                && digits
                    .bytes()
                    .all(|digit| matches!(digit, b'0'..=b'9' | b'a'..=b'f'))
        })
}

/// Whether `entry` is a directory, and no link to one, last modified longer
/// than `older` before `now`. An entry's metadata is its own, whatever it
/// leads to.
fn aged(entry: &DirEntry, older: Duration, now: SystemTime) -> bool {
    entry
        .metadata()
        .ok()
        .filter(Metadata::is_dir)
        .and_then(|told| now.duration_since(told.modified().ok()?).ok())
        .is_some_and(|age| age > older)
}

/// Removes the directory `entry` with all it holds, where no process is
/// known to hold it, and says whether it is gone. Its lock is kept as it is
/// removed, so that another process's sweep leaves it to this one.
fn removed(entry: &DirEntry) -> bool {
    let path = entry.path();
    let directory = File::open(&path);
    let locked = directory.as_ref().ok().map(File::try_lock);
    !known_held(locked.as_ref()) && std::fs::remove_dir_all(&path).is_ok()
}

/// Whether `locked`, the answer to a try at a directory's lock, says that a
/// process holds it. A directory that is not opened, or not locked for any
/// other reason, says nothing of who holds it, and is not known to be held.
const fn known_held(locked: Option<&Result<(), TryLockError>>) -> bool {
    matches!(locked, Some(Err(TryLockError::WouldBlock)))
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
            if draws < MOST_ATTEMPTS {
                held
            } else {
                held ^ 1
            }
        };
        let made = Scratch::drawn_by(stem, &mut again).unwrap();
        assert_eq!(draws, MOST_ATTEMPTS);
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
        assert_eq!(std::fs::read(made.join("a/b/c.txt")).unwrap(), b"deep");
        assert_eq!(std::fs::read(made.join("top.txt")).unwrap(), b"top");
        made.write("a/b/c.txt", "again").unwrap();
        assert_eq!(std::fs::read(made.join("a/b/c.txt")).unwrap(), b"again");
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
    #[test]
    fn a_directory_stays_until_its_last_holder_is_dropped() {
        let made = Scratch::new("lunarlight-testkit-scratch").unwrap();
        let root = made.path().to_path_buf();
        let clone = made.clone();
        assert_eq!(clone.path(), made.path());
        let data = clone.within("data/./deep").unwrap();
        assert_eq!(data.path(), root.join("data/deep"));
        assert!(!data.exists());
        drop(made);
        drop(clone);
        data.write("one.txt", "1").unwrap();
        assert_eq!(std::fs::read(root.join("data/deep/one.txt")).unwrap(), b"1");
        let below = data.within("below").unwrap();
        assert_eq!(below.path(), root.join("data/deep/below"));
        drop(data);
        assert!(root.is_dir());
        drop(below);
        assert!(!root.exists());
    }

    #[test]
    fn a_path_that_leads_out_is_refused() {
        let made = Scratch::new("lunarlight-testkit-scratch").unwrap();
        made.write("a/one.txt", "1").unwrap();
        let data = made.within("a").unwrap();
        let absolute = made.join("a");
        for out in [
            Path::new(".."),
            Path::new("a/.."),
            Path::new("a/../a"),
            Path::new("../elsewhere"),
            &absolute,
        ] {
            for holder in [&made, &data] {
                let error = holder.within(out).unwrap_err();
                assert_eq!(error.kind(), io::ErrorKind::InvalidInput, "{out:?}");
                let said = error.to_string();
                assert!(said.contains(&*out.to_string_lossy()), "{said}");
            }
        }
        assert_eq!(made.within("").unwrap().path(), made.path());
        assert!(made.within("a/one.txt").unwrap().is_file());
    }

    #[cfg(unix)]
    #[test]
    fn a_path_through_a_link_is_held_to_where_it_leads() {
        use std::os::unix::fs::symlink;

        let made = Scratch::new("lunarlight-testkit-scratch").unwrap();
        let other = Scratch::new("lunarlight-testkit-scratch").unwrap();
        made.write("a/one.txt", "1").unwrap();
        symlink(made.join("a"), made.join("in")).unwrap();
        symlink(other.path(), made.join("out")).unwrap();
        symlink(made.join("nothing"), made.join("nowhere")).unwrap();
        assert!(made.within("in/one.txt").unwrap().is_file());
        assert!(!made.within("in/two.txt").unwrap().exists());
        for out in ["out", "out/two.txt", "nowhere", "nowhere/two.txt"] {
            let error = made.within(out).unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::InvalidInput, "{out}");
        }
    }

    #[test]
    fn nothing_exists_at_an_unmade_path_and_what_is_made_there_goes_with_it() {
        let unmade = Scratch::unmade("lunarlight-testkit-scratch").unwrap();
        let other = Scratch::unmade("lunarlight-testkit-scratch").unwrap();
        assert_ne!(unmade.path(), other.path());
        assert!(!unmade.exists());
        let parent = unmade.parent().unwrap().to_path_buf();
        assert!(parent.is_dir());
        std::fs::create_dir(&unmade).unwrap();
        unmade.write("one.txt", "1").unwrap();
        drop(unmade);
        assert!(!parent.exists());
        assert!(other.parent().unwrap().is_dir());
    }

    /// The age a sweep of these tests is given.
    const HOUR: Duration = Duration::from_hours(1);

    /// When `path` was last modified.
    fn touched(path: &Path) -> SystemTime {
        path.symlink_metadata().unwrap().modified().unwrap()
    }

    /// Two hours after `made` was last modified, when whatever its test
    /// made is older than [`HOUR`].
    fn later(made: &Scratch) -> SystemTime {
        touched(made).checked_add(Duration::from_hours(2)).unwrap()
    }

    /// A prefix no other test sweeps by: the name drawn for `made`.
    fn prefix(made: &Scratch) -> String {
        made.file_name().unwrap().to_str().unwrap().to_owned()
    }

    /// A path in the temporary directory, named as another process's
    /// scratch directory is: the prefix of `made`, `more` and digits.
    fn left(made: &Scratch, more: &str) -> PathBuf {
        let name = format!("{}{more}-00000000000000af", prefix(made));
        made.parent().unwrap().join(name)
    }

    #[test]
    fn what_another_process_left_is_swept_once_it_is_old() {
        let made = Scratch::new("lunarlight-testkit-sweep").unwrap();
        let mut both = [left(&made, ""), left(&made, "-more")];
        for path in &both {
            std::fs::create_dir_all(path.join("deep")).unwrap();
            std::fs::write(path.join("deep/file"), b"1").unwrap();
        }
        // As the sweep looks, they are new; and one touched after it has no
        // age, so no age is less than it.
        let now = touched(&made);
        for (older, now) in [(HOUR, now), (Duration::ZERO, now - HOUR)] {
            let none = Scratch::swept(&prefix(&made), older, now).unwrap();
            assert_eq!(none, Vec::<PathBuf>::new());
        }
        assert!(both.iter().all(|path| path.is_dir()));
        let mut gone = Scratch::swept(&prefix(&made), HOUR, later(&made)).unwrap();
        gone.sort();
        both.sort();
        assert_eq!(gone, both);
        assert!(both.iter().all(|path| !path.exists()));
        assert!(made.is_dir());
    }

    #[test]
    fn a_directory_of_just_the_age_given_is_left() {
        let made = Scratch::new("lunarlight-testkit-sweep").unwrap();
        let one = left(&made, "");
        std::fs::create_dir(&one).unwrap();
        let exact = touched(&one) + HOUR;
        let none = Scratch::swept(&prefix(&made), HOUR, exact).unwrap();
        assert_eq!(none, Vec::<PathBuf>::new());
        let past = exact + Duration::from_secs(1);
        let gone = Scratch::swept(&prefix(&made), HOUR, past).unwrap();
        assert_eq!(gone, [one]);
    }

    #[test]
    fn a_process_s_own_is_never_swept_however_old() {
        let holder = Scratch::new("lunarlight-testkit-sweep").unwrap();
        let mut made = Scratch::new(&prefix(&holder)).unwrap();
        // As where a lock tells nothing, and the age alone would decide.
        drop(Arc::get_mut(&mut made.made).unwrap().held.take());
        let swept = || Scratch::swept(&prefix(&holder), HOUR, later(&holder)).unwrap();
        assert_eq!(swept(), Vec::<PathBuf>::new());
        assert!(made.is_dir());
        // A name is its own for no longer than its directory is.
        let path = made.path().to_path_buf();
        drop(made);
        std::fs::create_dir(&path).unwrap();
        assert_eq!(swept(), [path]);
    }

    #[cfg(unix)]
    #[test]
    fn a_directory_a_living_process_is_known_to_hold_is_left_however_old() {
        let holder = Scratch::new("lunarlight-testkit-sweep").unwrap();
        let one = left(&holder, "");
        std::fs::create_dir(&one).unwrap();
        // Another open of a directory locks it apart from this process's
        // own, as another process does.
        let held = File::open(&one).unwrap();
        held.try_lock().unwrap();
        let swept = || Scratch::swept(&prefix(&holder), HOUR, later(&holder)).unwrap();
        assert_eq!(swept(), Vec::<PathBuf>::new());
        assert!(one.is_dir());
        drop(held);
        assert_eq!(swept(), [one]);
        // What is made here is known to be held, as others see it.
        let seen = File::open(holder.path()).unwrap().try_lock();
        assert!(known_held(Some(&seen)));
    }

    #[test]
    fn what_a_lock_says_nothing_of_is_not_known_to_be_held() {
        let unlocked = Err(TryLockError::Error(io::ErrorKind::Unsupported.into()));
        assert!(!known_held(None));
        assert!(!known_held(Some(&unlocked)));
        assert!(!known_held(Some(&Ok(()))));
        assert!(known_held(Some(&Err(TryLockError::WouldBlock))));
    }

    #[cfg(unix)]
    #[test]
    fn no_link_is_followed_by_a_sweep() {
        use std::os::unix::fs::symlink;

        let holder = Scratch::new("lunarlight-testkit-sweep").unwrap();
        holder.write("kept/file", "1").unwrap();
        let (link, one) = (left(&holder, "-link"), left(&holder, ""));
        symlink(holder.join("kept"), &link).unwrap();
        std::fs::create_dir(&one).unwrap();
        symlink(holder.join("kept"), one.join("in")).unwrap();
        let gone = Scratch::swept(&prefix(&holder), HOUR, later(&holder)).unwrap();
        assert_eq!(gone, [one]);
        assert!(link.is_symlink());
        assert_eq!(std::fs::read(holder.join("kept/file")).unwrap(), b"1");
        // Given a link, this removes the link alone.
        std::fs::remove_dir_all(&link).unwrap();
        assert!(!link.is_symlink());
        assert!(holder.join("kept/file").is_file());
    }

    #[test]
    fn only_a_name_drawn_for_the_prefix_is_swept() {
        let named = |name: &str| drawn_for(OsStr::new(name), "app");
        for name in ["app-0123456789abcdef", "app-one-0123456789abcdef"] {
            assert!(named(name), "{name}");
        }
        for name in [
            "app",
            "app-",
            "app-0123456789abcde",
            "app-0123456789abcdef0",
            "app-0123456789ABCDEF",
            "app-0123456789abcdeg",
            "app0123456789abcdef",
            "my-app-0123456789abcdef",
        ] {
            assert!(!named(name), "{name}");
        }
    }

    #[test]
    fn a_prefix_that_names_everything_or_a_path_is_refused() {
        for prefix in ["", "a/b", "/"] {
            let error = Scratch::sweep(prefix, HOUR).unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::InvalidInput, "{prefix}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_sweep_tells_an_age_by_what_the_file_system_wrote() {
        let holder = Scratch::new("lunarlight-testkit-sweep").unwrap();
        let (old, young) = (left(&holder, "-old"), left(&holder, "-young"));
        std::fs::create_dir(&old).unwrap();
        std::fs::create_dir(&young).unwrap();
        let before = touched(&holder) - HOUR * 2;
        File::open(&old).unwrap().set_modified(before).unwrap();
        let gone = Scratch::sweep(&prefix(&holder), HOUR).unwrap();
        assert_eq!(gone, [old]);
        assert!(young.is_dir());
        std::fs::remove_dir_all(&young).unwrap();
    }
}
